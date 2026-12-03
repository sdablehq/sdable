#![cfg(test)]
use super::*;
use sdable_core::session::{AgentTurnStatus, SessionSpace, TurnId};

struct Fixture {
    root: tempfile::TempDir,
    controller: SessionController,
    host: Arc<AcpHost>,
    session_id: SessionId,
    log: PathBuf,
}

impl Fixture {
    fn new(turns: &[(&str, u64, Option<&str>, AgentTurnStatus)], fail_first: bool) -> Self {
        let root = tempfile::tempdir().unwrap();
        let project = ProjectId::from("history-permission".to_owned());
        let mut store = SessionStore::default();
        let session_id = store
            .open_global_session(
                &project,
                SessionSpace::Changes,
                "codex".into(),
                "open".into(),
            )
            .unwrap()
            .id;
        for (id, started, permission, status) in turns {
            let id = TurnId::from((*id).to_owned());
            store
                .begin_turn(
                    id.clone(),
                    &session_id,
                    "".into(),
                    None,
                    None,
                    permission.map(str::to_owned),
                    format!("fingerprint:{}", id.as_str()),
                    format!("assistant:{}", id.as_str()),
                    *started,
                )
                .unwrap();
            store
                .finish_turn(&id, *status, None, None, started + 1)
                .unwrap();
        }
        store
            .record_provider_session(
                &session_id,
                "provider-original".into(),
                root.path().to_string_lossy().into_owned(),
            )
            .unwrap();
        let database = root.path().join("project.sqlite3");
        SessionStore::create_project_database(&database, &project, &store).unwrap();
        drop(store);
        let controller = SessionController::new();
        controller.register(&project, database).unwrap();

        let script = root.path().join("history-permission.mjs");
        let log = root.path().join("requests.log");
        std::fs::write(
            &script,
            r#"
import { appendFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
const send = value => process.stdout.write(JSON.stringify(value)+'\n');
const log = value => appendFileSync(process.env.FAKE_LOG, JSON.stringify(value)+'\n');
const modes = value => [{id:'mode',category:'mode',type:'select',currentValue:value,
  options:['read-only','agent','agent-full-access'].map(value=>({value,name:value}))}];
let mode = process.env.INITIAL_AGENT_MODE;
let loads = 0;
createInterface({input:process.stdin}).on('line', line => {
  const r = JSON.parse(line);
  log({method:r.method,params:r.params,pid:process.pid,mode});
  if (r.method === 'initialize') send({jsonrpc:'2.0',id:r.id,result:{
    protocolVersion:1,agentInfo:{name:'@agentclientprotocol/codex-acp',version:'test'},
    agentCapabilities:{loadSession:true,sessionCapabilities:{close:{}},_meta:{'sdable.com/native-facts':{version:1},'sdable.com/history-read':{version:1,pagination:{version:1,method:'_sdable/read-history'},exactTurn:{version:1}}}}}});
  else if (r.method === '_sdable/read-history') {
    if (++loads === 1 && process.env.FAIL_FIRST === 'true') {
      send({jsonrpc:'2.0',id:r.id,error:{code:-32000,message:'History temporarily unavailable'}});
    } else {
      send({jsonrpc:'2.0',id:r.id,result:{...r.params,nextCursor:null,backwardsCursor:null,hasEarlier:false,rangeComplete:true,updates:[]}});
    }
  } else if (r.method === 'session/load') {
    send({jsonrpc:'2.0',id:r.id,result:{sessionId:r.params.sessionId,configOptions:modes(mode)}});
  } else if (r.method === 'session/set_config_option') {
    mode = r.params.value;
    send({jsonrpc:'2.0',id:r.id,result:{configOptions:modes(mode)}});
  } else if (r.method === 'session/prompt') {
    send({jsonrpc:'2.0',method:'session/update',params:{sessionId:r.params.sessionId,
      update:{sessionUpdate:'agent_message_chunk',content:{type:'text',text:mode}}}});
    send({jsonrpc:'2.0',id:r.id,result:{stopReason:'end_turn'}});
  } else if (r.method === 'session/close') {
    send({jsonrpc:'2.0',id:r.id,result:{}});
  } else if (r.method === 'session/new') {
    throw Error('must retain original Provider Session');
  }
});
"#,
        )
        .unwrap();
        let mut config = codex_acp_launch_config(
            Path::new("node"),
            &script,
            Path::new("codex"),
            &root.path().join("mcp-host.mjs"),
            None,
        );
        config.args = vec![script.as_os_str().to_owned()];
        config.current_dir = root.path().to_path_buf();
        config.mcp_launcher = None;
        config.default_model.clear();
        config
            .environment
            .insert("FAKE_LOG".into(), log.as_os_str().to_owned());
        config
            .environment
            .insert("FAIL_FIRST".into(), fail_first.to_string().into());
        let host = Arc::new(AcpHost::start(config).unwrap());
        controller
            .runtime
            .acp
            .lock()
            .unwrap()
            .insert("codex".into(), Arc::clone(&host));
        Self {
            root,
            controller,
            host,
            session_id,
            log,
        }
    }

    fn history(&self) -> Result<AgentHistoryReadResult, ErrorInput> {
        self.controller.read_agent_history_page(
            "codex",
            self.session_id.as_str(),
            self.root.path(),
            "",
            crate::agent_runtime::AgentNativeHistoryRequest::latest("provider-original", 50),
        )
    }

    fn requests(&self) -> Vec<Value> {
        std::fs::read_to_string(&self.log)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn turn(&self, permission_mode: agents::AgentPermissionMode) -> AgentTurnOutput {
        let (_sender, cancel) = mpsc::channel();
        self.host
            .run_turn(
                self.session_id.as_str(),
                AgentTurnRequest {
                    image_offsets: &[],
                    elicitation_handler: None,
                    cwd: self.root.path(),
                    prompt: "Return the configured permission mode.",
                    provider_title: None,
                    provider_session_id: Some("provider-original"),
                    fork_before_turn_id: None,
                    permission_mode,
                    permission_handler: None,

                    writable_roots: &[],
                    model: Some(""),
                    reasoning_effort: None,
                    service_tier: None,
                    images: &[],
                    cancel,
                    dynamic_tools: &[],
                },
                &mut || Ok(()),
                &mut |_| {},
            )
            .unwrap()
    }
}

#[test]
fn cold_history_uses_latest_persisted_permission_and_retries_same_identity() {
    for status in [AgentTurnStatus::Failed, AgentTurnStatus::Interrupted] {
        let fixture = Fixture::new(
            &[
                (
                    "turn:z-old",
                    1,
                    Some("requestApproval"),
                    AgentTurnStatus::Completed,
                ),
                (
                    "turn:a-new",
                    2,
                    Some("fullAccess"),
                    AgentTurnStatus::Completed,
                ),
                ("turn:b-new", 2, Some("approveForMe"), status),
            ],
            true,
        );
        assert!(
            fixture
                .history()
                .err()
                .expect("Provider history failure")
                .as_error()
                .to_string()
                .contains("History temporarily unavailable")
        );
        assert!(matches!(
            fixture.history().unwrap(),
            AgentHistoryReadResult::Page(_)
        ));
        let requests = fixture.requests();
        let starts = requests
            .iter()
            .filter(|r| r["method"] == "initialize")
            .collect::<Vec<_>>();
        assert_eq!(starts.len(), 1);
        assert_eq!(starts[0]["mode"], "agent");
        let loads = requests
            .iter()
            .filter(|r| r["method"] == "_sdable/read-history")
            .collect::<Vec<_>>();
        assert_eq!(loads.len(), 2);
        for load in loads {
            assert_eq!(load["params"]["sessionId"], "provider-original");
            assert_eq!(load["params"]["scope"], "messages");
        }
        assert!(!requests.iter().any(|r| r["method"] == "session/new"));
    }
}

#[test]
fn history_reuses_live_permission_and_same_permission_turn_connection() {
    let fixture = Fixture::new(
        &[(
            "turn:first",
            1,
            Some("approveForMe"),
            AgentTurnStatus::Completed,
        )],
        false,
    );
    fixture.history().unwrap();
    fixture
        .host
        .read_native_history_page(
            fixture.session_id.as_str(),
            fixture.root.path(),
            "",
            agents::AgentPermissionMode::RequestApproval,
            crate::agent_runtime::AgentNativeHistoryRequest::latest("provider-original", 50),
        )
        .unwrap();
    let first = fixture.turn(agents::AgentPermissionMode::ApproveForMe);
    assert_eq!(first.assistant_message, "agent");
    assert_eq!(
        first.provider_session_id.as_deref(),
        Some("provider-original")
    );
    let requests = fixture.requests();
    assert_eq!(
        requests
            .iter()
            .filter(|r| r["method"] == "initialize")
            .count(),
        1
    );
    assert!(!requests.iter().any(|r| r["method"] == "session/close"));
    let changed = fixture.turn(agents::AgentPermissionMode::FullAccess);
    assert_eq!(changed.assistant_message, "agent-full-access");
    assert_eq!(
        changed.provider_session_id.as_deref(),
        Some("provider-original")
    );
    assert_eq!(
        fixture
            .requests()
            .iter()
            .filter(|r| r["method"] == "initialize")
            .count(),
        2
    );
}

#[test]
fn cold_history_without_last_turn_permission_uses_read_only() {
    for turns in [
        vec![],
        vec![
            (
                "turn:old",
                1,
                Some("fullAccess"),
                AgentTurnStatus::Completed,
            ),
            ("turn:latest", 2, None, AgentTurnStatus::Interrupted),
        ],
    ] {
        let fixture = Fixture::new(&turns, false);
        fixture.history().unwrap();
        let starts = fixture
            .requests()
            .into_iter()
            .filter(|r| r["method"] == "initialize")
            .collect::<Vec<_>>();
        assert_eq!(starts.len(), 1);
        assert_eq!(starts[0]["mode"], "read-only");
    }
}
