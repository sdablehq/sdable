#![cfg(test)]
use crate::agent_runtime::*;
use tempfile::TempDir;

struct Peer {
    directory: TempDir,
    controller: SessionController,
    host: AcpHost,
    server: Option<Arc<AcpServer>>,
}

impl Peer {
    fn start(provider: AcpProviderId, behavior: &str) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let script = directory.path().join("close-peer.mjs");
        std::fs::write(
            &script,
            r#"
import { createInterface } from 'node:readline';
import { existsSync, writeFileSync, watch } from 'node:fs';
const behavior = process.env.SDABLE_CLOSE_FIXTURE_BEHAVIOR;
let notifications = 0;
process.on('SIGTERM', () => {
  writeFileSync('notifications', String(++notifications));
  if (behavior !== 'refuse') process.exit(behavior === 'fail' ? 7 : 143);
});
process.stdin.on('end', () => writeFileSync('eof', 'observed'));
const lines = createInterface({input: process.stdin});
const send = (id, result, callback) => process.stdout.write(
  JSON.stringify({jsonrpc: '2.0', id, result}) + '\n', callback);
lines.on('line', line => {
  const request = JSON.parse(line);
  if (request.method === 'initialize') send(request.id, {
    protocolVersion: 1,
    agentInfo: {name: process.env.SDABLE_CLOSE_FIXTURE_AGENT_NAME, version: 'fixture'},
    agentCapabilities: {},
    authMethods: [{id: 'cursor_login', name: 'Cursor login'}]
  });
  else if (request.method === 'authenticate') send(request.id, {});
  else if (request.method === 'fixture/exit') {
    send(request.id, {}, () => process.exit(request.params.code));
  }
});
const released=()=>{if(existsSync('release')){changes.close();process.exit(143)}};
const changes=watch('.',released);
released();
"#,
        )
        .unwrap();
        let mut config = AcpLaunchConfig {
            adapter_id: "fixture".into(),
            display_name: "Cursor".into(),
            provider,
            profile_executable: PathBuf::from("node"),
            program: PathBuf::from("node"),
            node_runtime: Some(PathBuf::from("node")),
            args: vec![script.into_os_string()],
            current_dir: directory.path().to_path_buf(),
            environment: BTreeMap::from([(
                "SDABLE_CLOSE_FIXTURE_BEHAVIOR".into(),
                behavior.into(),
            )]),
            removed_environment: BTreeSet::new(),
            default_model: String::new(),
            mcp_launcher: None,
        };
        config.environment.insert(
            "SDABLE_CLOSE_FIXTURE_AGENT_NAME".into(),
            provider_definition(provider)
                .acp
                .expected_agent_name()
                .unwrap_or("fixture")
                .into(),
        );
        let controller = SessionController::default();
        let host = AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap();
        let server = host
            .ensure_server("", agents::AgentPermissionMode::RequestApproval)
            .unwrap();
        Self {
            directory,
            controller,
            host,
            server: Some(server),
        }
    }

    fn notifications(&self) -> Option<String> {
        std::fs::read_to_string(self.directory.path().join("notifications")).ok()
    }

    fn remaining(&self) -> usize {
        self.controller.connection_work_count().unwrap()
    }

    fn close(
        &self,
        timeout: Duration,
    ) -> Result<crate::control_plane::shutdown::CloseReport, sdable_core::error::ErrorInput> {
        self.controller.begin_exit().unwrap();
        self.controller.request_close_agent_connections(timeout)
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        let _ = self
            .controller
            .force_close_agent_connections(Duration::from_secs(2));
    }
}

fn wait_for(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "fixture did not reach the expected state"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn normal_close_uses_cursor_notification_and_reaps_its_expected_exit() {
    let peer = Peer::start(AcpProviderId::Cursor, "cooperate");
    assert_eq!(peer.remaining(), 1);
    let closed = peer.close(Duration::from_secs(2)).unwrap();
    assert!(closed.pending.is_empty());
    assert!(
        closed.recovery.is_empty(),
        "requested Cursor exit is not an abnormal recovery"
    );
    assert_eq!(peer.notifications().as_deref(), Some("1"));
    assert_eq!(peer.remaining(), 0);
}

#[test]
fn last_cursor_user_retirement_uses_the_same_provider_close() {
    let mut peer = Peer::start(AcpProviderId::Cursor, "cooperate");
    peer.host.servers.lock().unwrap().clear();
    assert_eq!(peer.notifications(), None);
    peer.server.take();
    wait_for(|| peer.remaining() == 0);
    assert_eq!(peer.notifications().as_deref(), Some("1"));
}

#[test]
fn other_providers_keep_eof_without_cursor_notification_even_with_cursor_label() {
    for provider in [
        AcpProviderId::Codex,
        AcpProviderId::Claude,
        AcpProviderId::OpenCode,
        AcpProviderId::Custom,
    ] {
        let peer = Peer::start(provider, "cooperate");
        let pending = peer.close(Duration::from_millis(30)).unwrap();
        assert_eq!(pending.pending.len(), 1, "{provider:?}");
        wait_for(|| peer.directory.path().join("eof").exists());
        assert_eq!(peer.notifications(), None, "{provider:?}");
        assert_eq!(peer.remaining(), 1, "{provider:?}");
    }
}

#[test]
fn refusing_cursor_remains_owned_and_retry_observes_the_original_notification() {
    let peer = Peer::start(AcpProviderId::Cursor, "refuse");
    let first = peer.close(Duration::from_millis(30)).unwrap();
    assert_eq!(first.pending.len(), 1);
    wait_for(|| peer.notifications().as_deref() == Some("1"));
    assert_eq!(peer.remaining(), 1);
    assert_eq!(
        peer.close(Duration::from_millis(30)).unwrap().pending.len(),
        1
    );
    assert_eq!(peer.notifications().as_deref(), Some("1"));
    std::fs::write(peer.directory.path().join("release"), "finish").unwrap();
    let closed = peer.close(Duration::from_secs(2)).unwrap();
    assert!(closed.pending.is_empty());
    assert!(closed.recovery.is_empty());
    assert_eq!(peer.notifications().as_deref(), Some("1"));
    assert_eq!(peer.remaining(), 0);
}

#[test]
fn cursor_keeps_unrequested_and_unrelated_exit_failures_for_explicit_retry() {
    for unrequested in [true, false] {
        let peer = Peer::start(
            AcpProviderId::Cursor,
            if unrequested { "cooperate" } else { "fail" },
        );
        if unrequested {
            let server = peer.server.as_ref().unwrap();
            server
                .request("fixture/exit", json!({"code": 143}))
                .unwrap();
            wait_for(|| !server.is_alive());
            wait_for(|| {
                crate::process_observation::observe(server.process.pid() as i32)
                    .unwrap()
                    .is_some_and(|member| member.status == libc::SZOMB)
            });
        }
        let error = peer.close(Duration::from_secs(2)).unwrap_err();
        let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(error.as_error());
        let mut abnormal = false;
        while let Some(error) = cause {
            abnormal |= error.to_string().contains("exited abnormally");
            cause = error.source();
        }
        assert!(
            abnormal,
            "original abnormal exit must remain in the cause chain: {error:?}"
        );
        assert_eq!(peer.remaining(), 1);
        let retried = peer.close(Duration::from_secs(2)).unwrap();
        assert!(retried.pending.is_empty());
        assert_eq!(retried.recovery.len(), 1);
        assert_eq!(peer.remaining(), 0);
        assert_eq!(
            peer.notifications().as_deref(),
            if unrequested { None } else { Some("1") }
        );
    }
}
