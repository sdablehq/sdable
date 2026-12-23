#![cfg(test)]
use super::*;
use crate::agent_runtime::acp_process::IdleCloseState;

struct Fixture {
    root: tempfile::TempDir,
    host: AcpHost,
    owners: Arc<AcpProcessOwners>,
    tools: Vec<agents::DynamicTool>,
    writable_roots: Vec<PathBuf>,
    restore: &'static str,
}

impl Fixture {
    fn new(restore: &'static str) -> Self {
        let root = tempfile::tempdir().unwrap();
        let git_admin = root.path().join("git-admin");
        std::fs::create_dir(&git_admin).unwrap();
        let script = root.path().join("idle-restore.mjs");
        std::fs::write(&script, r#"
import { appendFileSync, existsSync } from 'node:fs';
import { createInterface } from 'node:readline';
const input = createInterface({input:process.stdin});
const options = mode => [{id:'mode',category:'mode',type:'select',currentValue:mode,
  options:[{value:'plan',name:'Plan'},{value:'build',name:'Build'}]}];
const send = (id,result,error) => process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result,error})+'\n');
input.on('line', line => {
  const r = JSON.parse(line);
  appendFileSync('requests.log', JSON.stringify(r)+'\n');
  if (r.method === 'initialize') send(r.id,{protocolVersion:1,agentInfo:{name:'OpenCode',version:'fixture'},
    agentCapabilities:process.env.RESTORE==='load'
      ? {loadSession:true,sessionCapabilities:{close:{}}}
      : {sessionCapabilities:{resume:{},close:{}}}});
  else if (r.method === 'session/load' || r.method === 'session/resume') {
    if (existsSync('restore.fail')) send(r.id,undefined,{code:-32000,message:'original restore unavailable'});
    else send(r.id,{sessionId:r.params.sessionId,configOptions:options('plan')});
  } else if (r.method === 'session/set_config_option') send(r.id,{configOptions:options(r.params.value)});
  else if (r.method === 'session/prompt') send(r.id,{stopReason:'end_turn'});
  else if (r.method === 'session/close') send(r.id,{});
  else if (r.method === 'session/new') throw Error('must restore original Provider Session');
});
input.on('close',()=>process.exit(0));
"#).unwrap();
        let mut config = direct_acp_launch_config(
            "opencode",
            "idle restore fixture",
            AcpProviderId::OpenCode,
            Some(Path::new("node")),
            &script,
            &root.path().join("mcp-host.mjs"),
        );
        config.program = PathBuf::from("node");
        config.args = vec![script.into_os_string()];
        config.current_dir = root.path().to_path_buf();
        config.default_model.clear();
        config.environment.insert("RESTORE".into(), restore.into());
        let owners = Arc::new(AcpProcessOwners::default());
        let host = AcpHost::start_owned(config, Arc::clone(&owners)).unwrap();
        Self {
            root,
            host,
            owners,
            restore,
            writable_roots: vec![git_admin],
            tools: vec![agents::DynamicTool {
                effects: agents::ToolEffects::read_only(None),
                name: agents::ToolName::test("idle_history"),
                description: "Read fixture state".into(),
                input_schema: json!({"type":"object","properties":{}}),
                action_execution_id: None,
                handler: agents::tool_handler(|_| Ok(json!({}))),
            }],
        }
    }

    fn request(&self, cancel: mpsc::Receiver<()>) -> AgentTurnRequest<'_> {
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: self.root.path(),
            prompt: "only this new input",
            provider_title: None,
            provider_session_id: Some("provider-original"),
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: None,
            writable_roots: &self.writable_roots,
            model: Some(""),
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel,
            dynamic_tools: &self.tools,
        }
    }

    fn open(&self) -> Arc<AcpServer> {
        let (_sender, cancel) = mpsc::channel();
        self.host
            .open_turn_session("session", &self.request(cancel), &mut |_, _| Ok(()))
            .unwrap()
            .1
    }

    fn recycle(&self) -> Arc<AcpMcpBridge> {
        let server = self.open();
        let bridge = self.host.ensure_bridge("session").unwrap();
        let instance = &server.process.instance_id;
        self.host
            .begin_idle_close("session", instance, Instant::now())
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        match self
            .host
            .wait_idle_close("session", instance, deadline)
            .unwrap()
        {
            IdleCloseState::ResourcesReleased => {}
            IdleCloseState::Failed(error) => panic!("idle close failed: {error}"),
            _ => panic!("idle close did not finish"),
        }
        self.host
            .complete_idle_close("session", instance, || Ok(()))
            .unwrap();
        assert!(self.host.servers.lock().unwrap().is_empty());
        let record = &self.host.sessions.lock().unwrap()["session"];
        assert_eq!(record.provider_session_id, "provider-original");
        assert_eq!(record.cwd, self.root.path());
        assert_eq!(record.mcp_launcher, self.host.config.mcp_launcher);
        bridge
    }

    fn restore(&self) -> Result<Arc<AcpServer>, ErrorInput> {
        let (_sender, cancel) = mpsc::channel();
        self.host
            .open_turn_session("session", &self.request(cancel), &mut |_, _| Ok(()))
            .map(|(_, server, _)| server)
    }

    fn requests(&self) -> Vec<Value> {
        std::fs::read_to_string(self.root.path().join("requests.log"))
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn turn(&self) {
        let (_sender, cancel) = mpsc::channel();
        let output = self
            .host
            .run_turn("session", self.request(cancel), &mut || Ok(()), &mut |_| {})
            .unwrap();
        assert_eq!(
            output.provider_session_id.as_deref(),
            Some("provider-original")
        );
    }

    fn assert_original_requests(&self, prompts: usize) {
        let requests = self.requests();
        assert!(!requests.iter().any(|r| r["method"] == "session/new"));
        let restores = requests
            .iter()
            .filter(|r| r["method"] == format!("session/{}", self.restore));
        for r in restores {
            assert_eq!(r["params"]["sessionId"], "provider-original");
            assert_eq!(
                r["params"]["cwd"],
                self.root.path().to_string_lossy().as_ref()
            );
        }
        let dispatched = requests
            .iter()
            .filter(|r| r["method"] == "session/prompt")
            .collect::<Vec<_>>();
        assert_eq!(dispatched.len(), prompts);
        for r in dispatched {
            assert_eq!(r["params"]["sessionId"], "provider-original");
            assert_eq!(r["params"]["prompt"][0]["text"], "only this new input");
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.owners.shutdown(Duration::from_secs(3)).unwrap();
    }
}

#[test]
fn idle_execution_restore_recreates_bridge_and_reuses_session_for_next_turn() {
    let fixture = Fixture::new("load");
    let old_bridge = fixture.recycle();
    assert!(
        !old_bridge.is_running_for_test(),
        "idle close stops the original bridge"
    );
    fixture.restore().unwrap();
    let restored_bridge = fixture.host.ensure_bridge("session").unwrap();
    assert!(restored_bridge.is_running_for_test());
    assert!(!Arc::ptr_eq(&old_bridge, &restored_bridge));
    let requests = fixture.requests();
    let load = requests
        .iter()
        .rev()
        .find(|r| r["method"] == "session/load")
        .unwrap();
    assert_eq!(
        load["params"]["mcpServers"][0]["args"][1],
        restored_bridge.endpoint
    );
    assert_eq!(
        load["params"]["additionalDirectories"],
        json!(fixture.writable_roots)
    );
    fixture.assert_original_requests(0);
    fixture.turn();
    assert_eq!(
        fixture
            .requests()
            .iter()
            .filter(|r| r["method"] == "session/load")
            .count(),
        2
    );
    fixture.assert_original_requests(1);
}

#[test]
fn idle_resume_only_history_does_not_load_or_send_and_next_turn_resumes_original() {
    let fixture = Fixture::new("resume");
    fixture.recycle();
    assert!(matches!(
        fixture
            .host
            .read_native_history_page(
                "session",
                fixture.root.path(),
                "",
                agents::AgentPermissionMode::RequestApproval,
                AgentNativeHistoryRequest::latest("provider-original", 50)
            )
            .unwrap(),
        AgentHistoryReadResult::Unsupported
    ));
    assert_eq!(
        fixture
            .requests()
            .iter()
            .filter(|r| r["method"] == "session/resume")
            .count(),
        1
    );
    fixture.assert_original_requests(0);
    fixture.turn();
    assert_eq!(
        fixture
            .requests()
            .iter()
            .filter(|r| r["method"] == "session/resume")
            .count(),
        2
    );
    assert!(
        !fixture
            .requests()
            .iter()
            .any(|r| r["method"] == "session/load")
    );
    fixture.assert_original_requests(1);
}

#[test]
fn idle_execution_restore_failure_keeps_identity_and_retry_uses_the_same_bridge() {
    let fixture = Fixture::new("load");
    fixture.recycle();
    let failure = fixture.root.path().join("restore.fail");
    std::fs::write(&failure, "fail").unwrap();
    let error = fixture.restore().err().expect("Provider load must fail");
    assert!(
        error
            .as_error()
            .to_string()
            .contains("original restore unavailable")
    );
    assert_eq!(
        fixture.host.sessions.lock().unwrap()["session"].provider_session_id,
        "provider-original"
    );
    let bridge = fixture.host.ensure_bridge("session").unwrap();
    fixture.assert_original_requests(0);
    std::fs::remove_file(failure).unwrap();
    fixture.restore().unwrap();
    assert!(Arc::ptr_eq(
        &bridge,
        &fixture.host.ensure_bridge("session").unwrap()
    ));
    fixture.assert_original_requests(0);
}
