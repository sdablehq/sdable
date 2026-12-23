#![cfg(test)]
use super::*;

struct Fixture {
    root: tempfile::TempDir,
    host: AcpHost,
    server: Arc<AcpServer>,
    owners: Arc<AcpProcessOwners>,
    session: String,
}

impl Fixture {
    fn new() -> Self {
        Self::with_protocol_close(true)
    }

    fn with_protocol_close(supported: bool) -> Self {
        let root = tempfile::tempdir().unwrap();
        let script = root.path().join("delayed-history.mjs");
        std::fs::write(&script, r#"
import { createInterface } from 'node:readline';
import { appendFileSync } from 'node:fs';
const input = createInterface({input:process.stdin});
const send = (id,result) => process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\n');
let waiting, delayed = true;
input.on('line',line => {
  const r = JSON.parse(line);
  appendFileSync('requests.log',JSON.stringify(r)+'\n');
  if (r.method === 'initialize') send(r.id,{protocolVersion:1,agentInfo:{name:'OpenCode',version:'fixture'},
    agentCapabilities:{loadSession:true,sessionCapabilities:{resume:{},...(SUPPORTS_CLOSE ? {close:{}} : {})}}});
  else if (r.method === 'session/load' || r.method === 'session/resume') {
    if (delayed) waiting = r;
    else send(r.id,{sessionId:r.params.sessionId});
  } else if (r.method === 'test/release') {
    delayed = false;
    send(waiting.id,{sessionId:waiting.params.sessionId});
    send(r.id,{});
  } else if (r.method === 'test/barrier') send(r.id,{});
  else if (r.method === 'test/eof') process.exit(0);
  else if (r.method === 'session/close') send(r.id,{});
});
input.on('close',()=>process.exit(0));
"#.replace("SUPPORTS_CLOSE", if supported { "true" } else { "false" })).unwrap();
        let mut config = direct_acp_launch_config(
            "opencode",
            "delayed history",
            AcpProviderId::OpenCode,
            Some(Path::new("node")),
            Path::new("node"),
            &root.path().join("unused"),
        );
        config.args = vec![script.into_os_string()];
        config.current_dir = root.path().to_path_buf();
        let owners = Arc::new(AcpProcessOwners::default());
        let host = AcpHost::start_owned(config, Arc::clone(&owners)).unwrap();
        let session = format!("history-timeout:{}", root.path().display());
        let server = host
            .ensure_session_server(&session, "", agents::AgentPermissionMode::RequestApproval)
            .unwrap();
        host.sessions.lock().unwrap().insert(
            session.clone(),
            AcpSessionRecord {
                cwd: root.path().to_path_buf(),
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                writable_roots: vec![],
                provider_session_id: "original-provider".into(),
                mcp_launcher: None,
                projection_digest: None,
                material_receipt: Default::default(),
            },
        );
        Self {
            root,
            host,
            server,
            owners,
            session,
        }
    }

    fn restore(&self, timeout: Duration) -> Result<(i64, Value, bool), ErrorInput> {
        self.server
            .history_request(
                &self.session,
                "original-provider",
                "session/load",
                json!({"sessionId":"original-provider","cwd":self.root.path(),"mcpServers":[]}),
                timeout,
                false,
            )
            .map(|(id, value, _, acquired)| (id, value, acquired))
    }

    fn snapshot(&self) -> super::super::acp_host::AcpSessionRuntimeSnapshot {
        self.host
            .session_runtime_snapshot(&self.session)
            .unwrap()
            .unwrap()
    }

    fn restore_count(&self) -> usize {
        std::fs::read_to_string(self.root.path().join("requests.log"))
            .unwrap()
            .lines()
            .filter(|line| line.contains("session/load") || line.contains("session/resume"))
            .count()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if let Err(error) = self.owners.shutdown(Duration::from_secs(3)) {
            if thread::panicking() {
                eprintln!("History fixture cleanup also failed: {error:?}");
            } else {
                panic!("History fixture cleanup failed: {error:?}");
            }
        }
    }
}

fn assert_history_timeout(error: &ErrorInput, method: &str) {
    assert_eq!(
        error.find_source::<mpsc::RecvTimeoutError>(),
        Some(&mpsc::RecvTimeoutError::Timeout),
        "{error:?}"
    );
    let scoped = error
        .find_source::<sdable_core::error::ScopedError>()
        .unwrap();
    assert_eq!(scoped.context["acp"]["method"], method);
    assert_eq!(scoped.context["acp"]["phase"], "wait");
    assert_eq!(
        scoped.context["acp"]["providerSessionId"],
        "original-provider"
    );
}

#[test]
fn history_timeout_retains_actual_work_until_late_response_and_allows_original_retry() {
    let fixture = Fixture::new();
    let error = fixture.restore(Duration::from_millis(20)).unwrap_err();
    assert_history_timeout(&error, "session/load");
    fixture
        .server
        .cleanup_request("test/barrier", json!({}))
        .unwrap();
    assert_eq!(
        fixture.snapshot().pending_provider_requests,
        1,
        "UI timeout cannot finish Provider work"
    );
    assert!(mcp_registry::history_read_active(&fixture.session));
    let instance = fixture.snapshot().instance_id;
    assert!(
        fixture
            .host
            .begin_idle_close(&fixture.session, &instance, Instant::now())
            .is_err()
    );
    assert!(
        fixture.restore(Duration::from_millis(20)).is_err(),
        "a retry must not send a second load"
    );
    assert!(
        fixture
            .server
            .write_with_outcome(json!({"jsonrpc":"2.0","id":9001,"method":"session/prompt",
        "params":{"sessionId":"original-provider","prompt":[]}}))
            .is_err()
    );
    assert_eq!(fixture.restore_count(), 1);
    let released = Instant::now();
    fixture
        .server
        .cleanup_request("test/release", json!({}))
        .unwrap();
    assert_eq!(fixture.snapshot().pending_provider_requests, 0);
    assert!(!mcp_registry::history_read_active(&fixture.session));
    assert!(
        fixture
            .snapshot()
            .last_request_finished
            .is_some_and(|at| at >= released)
    );
    fixture.restore(Duration::from_secs(2)).unwrap();
    assert_eq!(fixture.restore_count(), 2);
    assert_eq!(
        fixture.host.sessions.lock().unwrap()[&fixture.session].provider_session_id,
        "original-provider"
    );
}

#[test]
fn history_timeout_keeps_replay_disabled_until_transport_close() {
    let fixture = Fixture::with_protocol_close(false);
    let error = fixture.restore(Duration::from_millis(20)).unwrap_err();
    assert_history_timeout(&error, "session/load");
    assert!(mcp_registry::history_read_active(&fixture.session));
    assert!(
        fixture
            .server
            .replaying
            .lock()
            .unwrap()
            .contains("original-provider")
    );
    fixture
        .server
        .write(json!({"jsonrpc":"2.0","method":"test/eof"}))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while fixture.server.alive.load(Ordering::Acquire) {
        assert!(Instant::now() < deadline, "transport close not received");
        thread::sleep(Duration::from_millis(2));
    }
    fixture.owners.shutdown(Duration::from_secs(3)).unwrap();
    assert!(!mcp_registry::history_read_active(&fixture.session));
    assert!(fixture.server.replaying.lock().unwrap().is_empty());
    assert!(fixture.server.by_session.lock().unwrap().is_empty());
    assert_eq!(fixture.snapshot().pending_provider_requests, 0);
}

#[test]
fn turn_restore_timeout_uses_the_same_retained_request_owner() {
    let fixture = Fixture::new();
    let error = fixture
        .server
        .history_request(
            &fixture.session,
            "original-provider",
            "session/resume",
            json!({"sessionId":"original-provider","cwd":fixture.root.path()}),
            Duration::from_millis(20),
            false,
        )
        .unwrap_err();
    assert_history_timeout(&error, "session/resume");
    assert!(fixture.server.require_history_request_idle().is_err());
    assert!(mcp_registry::history_read_active(&fixture.session));
    fixture
        .server
        .cleanup_request("test/release", json!({}))
        .unwrap();
    fixture.server.require_history_request_idle().unwrap();
    fixture.restore(Duration::from_secs(2)).unwrap();
    assert_eq!(fixture.restore_count(), 2);
}

#[test]
fn a_known_prewrite_rejection_does_not_leave_history_work_registered() {
    let fixture = Fixture::new();
    let original_stdin = fixture.server.stdin.lock().unwrap().take();
    assert!(fixture.restore(Duration::from_secs(2)).is_err());
    *fixture.server.stdin.lock().unwrap() = original_stdin;
    assert_eq!(fixture.snapshot().pending_provider_requests, 0);
    assert!(!mcp_registry::history_read_active(&fixture.session));
    assert!(fixture.server.by_session.lock().unwrap().is_empty());
    assert_eq!(fixture.restore_count(), 0);
}
