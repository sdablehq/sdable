#![cfg(test)]
use super::*;

struct Fixture {
    host: AcpHost,
    root: tempfile::TempDir,
    bound: Mutex<BTreeMap<String, String>>,
}

impl Fixture {
    fn new(provider: AcpProviderId) -> Self {
        Self::with_close(provider, true)
    }

    fn with_close(provider: AcpProviderId, supports_close: bool) -> Self {
        let root = tempfile::tempdir().unwrap();
        let script = root.path().join("provider.mjs");
        std::fs::write(&script, r#"
import {createInterface} from 'node:readline';
import {appendFileSync, existsSync, readFileSync, unlinkSync, watch} from 'node:fs';
const kind=process.env.FIXTURE_PROVIDER;
const sessions=new Map();
const fault=()=>existsSync('fault')?readFileSync('fault','utf8'):'';
const send=(id,result)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\n');
const fail=(id,message)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,error:{code:-32602,message}})+'\n');
const effortId=kind==='codex'?'reasoning_effort':'effort';
const fastId=kind==='codex'?'fast-mode':'fast';
const initial=()=>({model:'a',effort:kind==='claude'?'default':'low',fast:false});
function options(s) {
  const result=[{id:'model',category:'model',type:'select',currentValue:s.model,options:[{value:'a',name:'A'},{value:'b',name:'B'}]}];
  if(kind!=='cursor')result.push({id:effortId,category:'thought_level',type:'select',currentValue:s.effort,
    options:['low','high',...(kind==='claude'?['default']:[])].map(value=>({value,name:value})),
    _meta:kind==='codex'?{jetbrains:{air:{version:1,recommendedValue:'low'}}}:{}});
  if(kind==='codex'||kind==='claude')result.push({id:fastId,category:'model_config',type:'boolean',currentValue:s.fast});
  if(kind==='codex'||kind==='claude'){
    const mode=kind==='codex'?'read-only':'default';
    result.push({id:'mode',category:'mode',type:'select',currentValue:mode,options:[{value:mode,name:mode}]});
  }
  return result;
}
const opened=(s,id)=>({...(id?{sessionId:id}:{}),configOptions:options(s),modes:{currentModeId:'agent',availableModes:[{id:'agent',name:'Agent'}]}});
createInterface({input:process.stdin}).on('line',line=>{
  const r=JSON.parse(line),p=r.params??{};
  appendFileSync('wire.jsonl',JSON.stringify({pid:process.pid,method:r.method,params:p})+'\n');
  if(r.method==='initialize')send(r.id,{protocolVersion:1,
    agentInfo:{name:{codex:'@agentclientprotocol/codex-acp',claude:'@agentclientprotocol/claude-agent-acp',opencode:'OpenCode',cursor:'Cursor'}[kind],version:'fixture'},
    agentCapabilities:{loadSession:fault()!=='no-restore',sessionCapabilities:process.env.SUPPORT_CLOSE==='yes'?{close:{}}:{}},
    authMethods:kind==='cursor'?[{id:'cursor_login',name:'Login'}]:[]});
  else if(r.method==='authenticate')send(r.id,{});
  else if(r.method==='session/new'){
    const id=`provider-${process.pid}`;sessions.set(id,initial());send(r.id,opened(sessions.get(id),id));
  }else if(r.method==='session/load'){
    if(fault()==='restore-rejected')return fail(r.id,'restore refused');
    sessions.set(p.sessionId,initial());send(r.id,opened(sessions.get(p.sessionId)));
  }else if(r.method==='session/set_config_option'){
    const s=sessions.get(p.sessionId),f=fault();
    if(f==='reject'&&p.configId==='model')return fail(r.id,'model rejected');
    if(f==='partial'&&p.configId===effortId)return fail(r.id,'effort rejected after model');
    if(f==='disconnect'&&p.configId===effortId){
      unlinkSync('fault');process.stdout.end();
      const released=()=>{if(existsSync('release-disconnected')){changes.close();process.exit(0)}};
      const changes=watch('.',released);released();return;
    }
    if(p.configId==='model'&&f!=='mismatch'){
      s.model=p.value;
      if(kind==='opencode')s.effort='low';
    }else if(p.configId===effortId)s.effort=p.value;
    else if(p.configId===fastId)s.fast=p.value;
    send(r.id,{configOptions:options(s)});
  }else if(r.method==='session/prompt'){
    appendFileSync('prompts.jsonl',JSON.stringify({pid:process.pid,id:p.sessionId,...sessions.get(p.sessionId)})+'\n');
    send(r.id,{stopReason:'end_turn'});
  }else if(r.id)send(r.id,{});
});
"#).unwrap();
        let name = match provider {
            AcpProviderId::Codex => "codex",
            AcpProviderId::Claude => "claude",
            AcpProviderId::OpenCode => "opencode",
            AcpProviderId::Cursor => "cursor",
            AcpProviderId::Custom => unreachable!(),
        };
        let node = Path::new("node");
        let mcp_script = root.path().join("mcp.mjs");
        let mut config = match provider {
            AcpProviderId::Codex => {
                codex_acp_launch_config(node, &script, &script, &mcp_script, None)
            }
            AcpProviderId::Claude => {
                claude_acp_launch_config(node, &script, &script, root.path(), &mcp_script, None)
            }
            AcpProviderId::OpenCode | AcpProviderId::Cursor => {
                direct_acp_launch_config(name, name, provider, Some(node), &script, &mcp_script)
            }
            AcpProviderId::Custom => unreachable!(),
        };
        config.program = "node".into();
        config.args = vec![script.into_os_string()];
        config.current_dir = root.path().to_owned();
        config.mcp_launcher = None;
        config
            .environment
            .insert("FIXTURE_PROVIDER".into(), name.into());
        config.environment.insert(
            "SUPPORT_CLOSE".into(),
            if supports_close { "yes" } else { "no" }.into(),
        );
        Self {
            host: AcpHost::start(config).unwrap(),
            root,
            bound: Mutex::new(BTreeMap::new()),
        }
    }

    fn run(
        &self,
        session: &str,
        model: &str,
        effort: Option<&str>,
        tier: Option<&str>,
    ) -> Result<AgentTurnOutput, agents::AgentTurnFailure> {
        self.run_on_opened(session, model, effort, tier, &mut |_, _| Ok(()))
    }

    fn run_on_opened<F>(
        &self,
        session: &str,
        model: &str,
        effort: Option<&str>,
        tier: Option<&str>,
        on_opened: &mut F,
    ) -> Result<AgentTurnOutput, agents::AgentTurnFailure>
    where
        F: FnMut(&str, &Path) -> Result<(), ErrorInput>,
    {
        let (_sender, cancel) = mpsc::channel();
        let provider_id = self.bound.lock().unwrap().get(session).cloned();
        self.host.run_turn_bound(
            session,
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: self.root.path(),
                prompt: "continue",
                provider_title: None,
                provider_session_id: provider_id.as_deref(),
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                permission_handler: None,

                writable_roots: &[],
                model: Some(model),
                reasoning_effort: effort,
                service_tier: tier,
                images: &[],
                cancel,
                dynamic_tools: &[],
            },
            &mut |id, cwd| {
                on_opened(id, cwd)?;
                self.bound
                    .lock()
                    .unwrap()
                    .insert(session.to_owned(), id.to_owned());
                Ok(())
            },
            &mut || Ok(()),
            &mut |_, _| {},
        )
    }

    fn records(&self, name: &str) -> Vec<Value> {
        std::fs::read_to_string(self.root.path().join(name))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn fail_next(&self, fault: &str) {
        std::fs::write(self.root.path().join("fault"), fault).unwrap();
    }

    fn clear_fault(&self) {
        let _ = std::fs::remove_file(self.root.path().join("fault"));
    }
}

#[test]
fn configuration_change_before_write_is_known_unsent_and_keeps_the_owner_for_retry() {
    let fixture = Fixture::new(AcpProviderId::OpenCode);
    fixture.run("main", "a", None, None).unwrap();
    let owner = fixture.host.servers.lock().unwrap()["main"].clone();
    let identity = fixture.host.sessions.lock().unwrap()["main"]
        .provider_session_id
        .clone();
    let failure = fixture
        .run_on_opened("main", "b", None, None, &mut |session, _| {
            let mut configurations = owner.configurations.lock().unwrap();
            let mut current = configurations.current(session)?;
            current["configOptions"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|option| option["id"] == "model")
                .unwrap()["currentValue"] = json!("a");
            configurations.notification(&json!({
                "params":{"sessionId":session,"update":{
                    "sessionUpdate":"config_option_update",
                    "configOptions":current["configOptions"]
                }}
            }));
            Ok(())
        })
        .unwrap_err();
    assert!(!failure.outcome_unknown);
    assert_eq!(fixture.records("prompts.jsonl").len(), 1);
    assert!(owner.is_alive());
    assert!(Arc::ptr_eq(
        &owner,
        &fixture.host.servers.lock().unwrap()["main"]
    ));
    assert_eq!(
        fixture.host.sessions.lock().unwrap()["main"].provider_session_id,
        identity
    );
    fixture.run("main", "b", None, None).unwrap();
    let prompts = fixture.records("prompts.jsonl");
    assert_eq!(prompts.len(), 2);
    assert_eq!(prompts[0]["pid"], prompts[1]["pid"]);
    assert_eq!(prompts[1]["model"], "b");
}

#[test]
fn four_provider_mappings_switch_a_b_a_on_one_owner_and_reset_defaults() {
    for provider in [
        AcpProviderId::Codex,
        AcpProviderId::Claude,
        AcpProviderId::OpenCode,
        AcpProviderId::Cursor,
    ] {
        let fixture = Fixture::new(provider);
        let effort = (provider != AcpProviderId::Cursor).then_some("high");
        let tier =
            matches!(provider, AcpProviderId::Codex | AcpProviderId::Claude).then_some("fast");
        fixture.run("main", "a", effort, tier).unwrap();
        let owner = fixture.host.servers.lock().unwrap()["main"].clone();
        let identity = fixture.host.sessions.lock().unwrap()["main"]
            .provider_session_id
            .clone();
        fixture.run("peer", "a", None, None).unwrap();
        fixture.run("main", "b", None, None).unwrap();
        fixture.run("peer", "a", effort, tier).unwrap();
        fixture.run("main", "a", None, None).unwrap();
        assert!(Arc::ptr_eq(
            &owner,
            &fixture.host.servers.lock().unwrap()["main"]
        ));
        assert_eq!(
            fixture.host.sessions.lock().unwrap()["main"].provider_session_id,
            identity
        );
        let prompts = fixture.records("prompts.jsonl");
        assert_eq!(
            prompts
                .iter()
                .map(|p| p["model"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["a", "a", "b", "a", "a"]
        );
        assert_eq!(prompts[0]["id"], prompts[2]["id"]);
        assert_eq!(prompts[0]["pid"], prompts[4]["pid"]);
        assert_ne!(prompts[0]["pid"], prompts[1]["pid"]);
        if provider != AcpProviderId::Cursor {
            assert_eq!(prompts[0]["effort"], "high");
            assert_eq!(
                prompts[2]["effort"],
                if provider == AcpProviderId::Claude {
                    "default"
                } else {
                    "low"
                }
            );
            assert_eq!(prompts[3]["effort"], "high");
        }
        assert_eq!(prompts[2]["fast"], false);
        assert_eq!(prompts[4]["fast"], false);
        let wire = fixture.records("wire.jsonl");
        assert_eq!(
            wire.iter().filter(|v| v["method"] == "session/new").count(),
            2
        );
        assert!(
            !wire
                .iter()
                .any(|v| v["method"] == "session/load" || v["method"] == "session/close")
        );
    }
}

#[test]
fn rejected_mismatched_partial_or_unsupported_configuration_retains_identity_without_prompt() {
    let fixture = Fixture::new(AcpProviderId::Codex);
    fixture
        .run("main", "a", Some("high"), Some("fast"))
        .unwrap();
    let owner = fixture.host.servers.lock().unwrap()["main"].clone();
    let identity = fixture.host.sessions.lock().unwrap()["main"]
        .provider_session_id
        .clone();
    for fault in ["reject", "mismatch", "partial"] {
        fixture
            .run("main", "a", Some("high"), Some("fast"))
            .unwrap();
        fixture.fail_next(fault);
        let before = fixture.records("prompts.jsonl").len();
        let failure = fixture.run("main", "b", None, None).unwrap_err();
        assert!(!failure.outcome_unknown);
        assert!(!failure.message.is_empty());
        let error = sdable_core::error::ErrorScope::named("agentTurnFailed").capture(failure.error);
        assert_eq!(
            error.code,
            sdable_core::error::ErrorScope::named("agentSessionConfigFailed")
                .descriptor()
                .code
        );
        let projected = crate::response::native::minimal_failure(&error);
        let consumed = crate::response::error_from_response(&json!(projected)).unwrap();
        assert_eq!(consumed.error_id(), error.error_id());
        assert_eq!(fixture.records("prompts.jsonl").len(), before);
        assert_eq!(
            fixture.host.sessions.lock().unwrap()["main"].provider_session_id,
            identity
        );
        assert!(Arc::ptr_eq(
            &owner,
            &fixture.host.servers.lock().unwrap()["main"]
        ));
        fixture.clear_fault();
        fixture.run("main", "b", None, None).unwrap();
        let prompt = fixture.records("prompts.jsonl").pop().unwrap();
        assert_eq!(prompt["model"], "b");
        assert_eq!(prompt["effort"], "low");
        assert_eq!(prompt["fast"], false);
    }
    let before = fixture.records("prompts.jsonl").len();
    assert!(fixture.run("main", "removed-model", None, None).is_err());
    assert_eq!(fixture.records("prompts.jsonl").len(), before);
    assert_eq!(
        fixture.host.sessions.lock().unwrap()["main"].provider_session_id,
        identity
    );
    assert_eq!(
        fixture
            .records("wire.jsonl")
            .iter()
            .filter(|v| v["method"] == "session/new")
            .count(),
        1
    );
}

#[test]
fn lost_configuration_response_requires_writer_release_and_restores_original_identity() {
    let fixture = Fixture::with_close(AcpProviderId::OpenCode, false);
    fixture.run("main", "a", Some("high"), None).unwrap();
    let owner = fixture.host.servers.lock().unwrap()["main"].clone();
    let identity = fixture.host.sessions.lock().unwrap()["main"]
        .provider_session_id
        .clone();
    fixture.fail_next("disconnect");
    let failure = fixture.run("main", "b", Some("high"), None).unwrap_err();
    assert!(!failure.outcome_unknown);
    assert_eq!(fixture.records("prompts.jsonl").len(), 1);
    assert!(!owner.is_alive());
    assert_eq!(
        fixture.host.sessions.lock().unwrap()["main"].provider_session_id,
        identity
    );
    assert!(fixture.run("main", "b", Some("high"), None).is_err());
    assert!(!owner.process.is_settled());
    assert_eq!(fixture.records("prompts.jsonl").len(), 1);
    assert_eq!(
        fixture
            .records("wire.jsonl")
            .iter()
            .filter(|frame| frame["method"] == "initialize")
            .count(),
        1
    );
    std::fs::write(fixture.root.path().join("release-disconnected"), "release").unwrap();
    owner.process.request_normal_close().unwrap();
    fixture.run("main", "b", Some("high"), None).unwrap();
    assert!(owner.process.is_settled());
    assert!(!Arc::ptr_eq(
        &owner,
        &fixture.host.servers.lock().unwrap()["main"]
    ));
    let prompts = fixture.records("prompts.jsonl");
    assert_eq!(prompts.len(), 2);
    assert_eq!(prompts[0]["id"], prompts[1]["id"]);
    assert_ne!(prompts[0]["pid"], prompts[1]["pid"]);
    assert_eq!(prompts[1]["model"], "b");
    assert_eq!(
        fixture
            .records("wire.jsonl")
            .iter()
            .filter(|v| v["method"] == "session/new")
            .count(),
        1
    );
}

#[test]
fn unavailable_or_rejected_restore_never_replaces_the_bound_session() {
    for fault in ["no-restore", "restore-rejected"] {
        let fixture = Fixture::new(AcpProviderId::OpenCode);
        fixture.run("main", "a", None, None).unwrap();
        let owner = fixture.host.servers.lock().unwrap()["main"].clone();
        let identity = fixture.host.sessions.lock().unwrap()["main"]
            .provider_session_id
            .clone();
        owner.alive.store(false, Ordering::Release);
        fixture.fail_next(fault);
        assert!(fixture.run("main", "b", None, None).is_err());
        assert_eq!(
            fixture.host.sessions.lock().unwrap()["main"].provider_session_id,
            identity
        );
        assert_eq!(fixture.records("prompts.jsonl").len(), 1);
        assert_eq!(
            fixture
                .records("wire.jsonl")
                .iter()
                .filter(|v| v["method"] == "session/new")
                .count(),
            1
        );
        assert!(owner.process.is_settled());
    }
}

#[test]
fn first_configuration_failure_retains_newly_bound_identity_for_explicit_retry() {
    let fixture = Fixture::new(AcpProviderId::Claude);
    fixture.fail_next("reject");
    assert!(fixture.run("main", "b", None, None).is_err());
    let identity = fixture.bound.lock().unwrap()["main"].clone();
    assert!(fixture.host.sessions.lock().unwrap().is_empty());
    assert!(fixture.host.servers.lock().unwrap().is_empty());
    assert!(fixture.records("prompts.jsonl").is_empty());
    fixture.clear_fault();
    fixture.run("main", "b", None, None).unwrap();
    assert_eq!(
        fixture.host.sessions.lock().unwrap()["main"].provider_session_id,
        identity
    );
    assert_eq!(
        fixture
            .records("wire.jsonl")
            .iter()
            .filter(|v| v["method"] == "session/new")
            .count(),
        1
    );
}
