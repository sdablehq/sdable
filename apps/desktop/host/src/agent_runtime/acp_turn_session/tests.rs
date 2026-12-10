#![cfg(test)]
use super::*;
use std::io::{BufRead, BufReader, Write};

#[test]
fn a_new_operation_never_inherits_another_operation_provider_session() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let script = root.join("agent.mjs");
    let log = root.join("requests.jsonl");
    std::fs::write(
            &script,
            r#"
import { appendFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
let opened = 0;
const configOptions = value => [{id:'mode',category:'mode',type:'select',currentValue:value,options:[{value:'plan',name:'Plan'},{value:'build',name:'Build'}]}];
const send = (id, result) => process.stdout.write(JSON.stringify({jsonrpc:'2.0', id, result})+'\n');
createInterface({input:process.stdin}).on('line', line => {
  const r = JSON.parse(line);
  if(r.method==='initialize') send(r.id,{protocolVersion:1,agentInfo:{name:'OpenCode',version:'test'},agentCapabilities:{}});
  else if(r.method==='session/new') { appendFileSync(process.env.FAKE_LOG, JSON.stringify({method:r.method, cwd:r.params.cwd})+'\n'); send(r.id,{sessionId:`provider-${++opened}`,configOptions:configOptions('plan')}); }
  else if(r.method==='session/set_config_option') send(r.id,{configOptions:configOptions(r.params.value)});
  else if(r.id) send(r.id,{});
});
"#,
        )
        .unwrap();
    let mut config = direct_acp_launch_config(
        "opencode",
        "OpenCode",
        AcpProviderId::OpenCode,
        Some(Path::new("node")),
        &script,
        &root.join("mcp-host.mjs"),
    );
    config.program = PathBuf::from("node");
    config.args = vec![script.as_os_str().to_owned()];
    config
        .environment
        .insert("FAKE_LOG".into(), log.as_os_str().to_owned());
    let host = AcpHost::start(config).unwrap();

    let turn = |session: &str| {
        let (_sender, cancel) = mpsc::channel();
        let request = AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: root,
            prompt: "continue",
            provider_title: None,
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: None,

            writable_roots: &[],
            model: Some(""),
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel,
            dynamic_tools: &[],
        };
        host.open_turn_session(session, &request, &mut |_, _| Ok(()))
            .unwrap()
            .0
    };

    let project = sdable_core::ProjectId::from("draft-project".to_owned());
    let permission = agents::AgentPermissionMode::RequestApproval;
    assert!(
        host.prepare_draft_transport(&project, "business-draft", "draft-operation", permission)
            .unwrap()
    );
    assert!(
        host.prepare_draft_transport(
            &project,
            "business-abandoned",
            "abandoned-draft",
            permission
        )
        .unwrap()
    );
    assert!(!log.exists(), "preparation opened a Provider Session");
    assert!(
        !host
            .owned_session_ids()
            .unwrap()
            .iter()
            .any(|id| id == "draft-operation")
    );
    let prepared = host
        .ensure_session_server("draft-operation", "", permission)
        .unwrap();
    let abandoned = host
        .ensure_session_server("abandoned-draft", "", permission)
        .unwrap();
    host.discard_draft_transports(&project, Some("business-abandoned"))
        .unwrap();
    let replacement = host
        .ensure_session_server("abandoned-draft", "", permission)
        .unwrap();
    assert!(!Arc::ptr_eq(&abandoned, &replacement));
    abandoned.process.request_normal_close().unwrap();

    let draft = turn("draft-operation");
    host.discard_draft_transports(&project, Some("business-draft"))
        .unwrap();
    assert!(Arc::ptr_eq(
        &prepared,
        &host
            .ensure_session_server("draft-operation", "", permission)
            .unwrap()
    ));
    let execution = turn("execution-operation");
    assert_eq!(draft.provider_session_id, "provider-1");
    assert_eq!(execution.provider_session_id, "provider-1");
    let lines = std::fs::read_to_string(&log).unwrap();
    let methods = lines
        .lines()
        .map(|line| {
            serde_json::from_str::<Value>(line).unwrap()["method"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect::<Vec<_>>();
    assert_eq!(
        methods,
        vec!["session/new".to_string(), "session/new".to_string()]
    );
    assert_eq!(
        turn("draft-operation").provider_session_id,
        draft.provider_session_id
    );
    assert_eq!(std::fs::read_to_string(&log).unwrap().lines().count(), 2);

    // Releasing a draft scope reclaims its current transport but must not turn
    // the draft identity into a permanent ban: switching adapters and coming back
    // prepares the same draft again.
    assert!(
        host.prepare_draft_transport(&project, "reprepare", "reprepare-session", permission)
            .unwrap()
    );
    host.discard_draft_transports(&project, Some("reprepare"))
        .unwrap();
    assert!(
        host.prepare_draft_transport(&project, "reprepare", "reprepare-session", permission)
            .unwrap(),
        "a released draft scope can be prepared again"
    );
    host.discard_draft_transports(&project, Some("reprepare"))
        .unwrap();
}

#[test]
fn session_reuses_one_provider_session_and_resolves_current_turn_handlers() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let script = root.join("agent.mjs");
    let log = root.join("requests.jsonl");
    std::fs::write(&script, r#"
import { appendFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
let resumes = 0;
let closed = false;
const configOptions = value => [{id:'mode',category:'mode',type:'select',currentValue:value,options:[{value:'plan',name:'Plan'},{value:'build',name:'Build'}]}];
const send = (id, result) => process.stdout.write(JSON.stringify({jsonrpc:'2.0', id, result})+'\n');
createInterface({input:process.stdin}).on('line', line => {
  const r = JSON.parse(line);
  if(r.method==='initialize') send(r.id,{protocolVersion:1,agentInfo:{name:'OpenCode',version:'test'},agentCapabilities:{sessionCapabilities:{resume:{},close:{}}}});
  else if(r.method==='session/close') { closed = true; send(r.id,{}); }
  else if(r.method==='session/new' || r.method==='session/resume') {
    if(r.method==='session/resume' && !closed) { process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,error:{code:-32603,message:'live session retained old tools'}})+'\n'); return; }
    closed = false;
    appendFileSync(process.env.FAKE_LOG, JSON.stringify(r)+'\n');
    if(r.method==='session/resume' && ++resumes===2) process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,error:{code:-32603,message:'restore failed'}})+'\n');
    else send(r.id,{sessionId:'provider-one',configOptions:configOptions('plan')});
  } else if(r.method==='session/set_config_option') send(r.id,{configOptions:configOptions(r.params.value)});
  else if(r.id) send(r.id,{});
});
"#).unwrap();
    let mut config = direct_acp_launch_config(
        "opencode",
        "OpenCode",
        AcpProviderId::OpenCode,
        Some(Path::new("node")),
        &script,
        &root.join("mcp-host.mjs"),
    );
    config.program = PathBuf::from("node");
    config.args = vec![script.as_os_str().to_owned()];
    config
        .environment
        .insert("FAKE_LOG".into(), log.as_os_str().to_owned());
    let host = AcpHost::start(config).unwrap();
    let mut sessions = sdable_core::session::SessionStore::default();
    let project = sdable_core::ProjectId::from("acp-surface-reuse".to_owned());
    let surface_session = sessions
        .open_change_session(
            &project,
            "change".to_owned().into(),
            vec![],
            sdable_core::authority::Stage::Running,
            Some("attempt".to_owned().into()),
            "opencode".into(),
            "surface".into(),
        )
        .unwrap();
    let role = crate::agent_runtime::capabilities::for_session(&surface_session);
    for turn in 1..=3 {
        let mut tools = vec![agents::DynamicTool {
            effects: agents::ToolEffects::unknown(),
            name: agents::ToolName::test("current_turn"),
            description: "Current Turn identity".into(),
            input_schema: json!({"type":"object","properties":{}}),
            action_execution_id: None,
            handler: agents::tool_handler(move |_| Ok(json!({"turn":turn}))),
        }];
        if turn == 3 {
            tools.push(agents::DynamicTool {
                effects: agents::ToolEffects::read_only(None),
                name: agents::ToolName::test("extra_turn"),
                description: "Surface added by a later Turn".into(),
                input_schema: json!({"type":"object","properties":{}}),
                action_execution_id: None,
                handler: agents::tool_handler(move |_| Ok(json!({"extra":turn}))),
            });
        }
        let surface = Arc::new(crate::agent_runtime::capabilities::TurnSurface::assemble(
            &role,
            &sdable_core::session::TurnId::from(format!("surface-turn-{turn}")),
            tools.iter().map(|tool| tool.name.to_string()),
            crate::agent_runtime::capabilities::execution_boundary(root, &[]),
            agents::AgentPermissionMode::RequestApproval,
        ));
        mcp_registry::publish_surface_with_delivery(
            "same-session",
            Some(surface),
            Arc::new(tools.clone()),
            None,
            None,
        );
        let (_sender, cancel) = mpsc::channel();
        let request = AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: root,
            prompt: "continue",
            provider_title: None,
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: None,

            writable_roots: &[],
            model: Some(""),
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel,
            dynamic_tools: &tools,
        };
        let opened = host.open_turn_session("same-session", &request, &mut |_, _| Ok(()));
        let (record, _, recreated) = opened.unwrap();
        assert_eq!(record.provider_session_id, "provider-one");
        assert!(!recreated);
        let lines = std::fs::read_to_string(&log).unwrap();
        assert_eq!(lines.lines().count(), 1);
        let entry: Value = serde_json::from_str(lines.lines().last().unwrap()).unwrap();
        assert_eq!(entry["method"], "session/new");
        let args = entry.pointer("/params/mcpServers/0/args").unwrap();
        assert_eq!(args.as_array().unwrap().len(), 3);
        let mut stream = std::net::TcpStream::connect(args[1].as_str().unwrap()).unwrap();
        writeln!(
            stream,
            "{}",
            json!({"token":args[2],"id":"probe","name":"current_turn","arguments":{}})
        )
        .unwrap();
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).unwrap();
        let result: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(result["result"]["isError"], false);
        assert_eq!(result["result"]["data"]["turn"], turn);
        if turn == 3 {
            let mut stream = std::net::TcpStream::connect(args[1].as_str().unwrap()).unwrap();
            writeln!(
                stream,
                "{}",
                json!({"token":args[2],"id":"probe-extra","name":"extra_turn","arguments":{}})
            )
            .unwrap();
            let mut line = String::new();
            BufReader::new(stream).read_line(&mut line).unwrap();
            let result: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(result["result"]["isError"], false);
            assert_eq!(result["result"]["data"]["extra"], 3);
        }
    }
}

#[test]
fn correction_is_rejected_before_cold_or_live_provider_protocol_activity() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let script = root.join("agent.mjs");
    let log = root.join("requests.jsonl");
    std::fs::write(
            &script,
            r#"
import { appendFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
const send = (id, result) => process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\n');
const configOptions = value => [{id:'mode',category:'mode',type:'select',currentValue:value,options:[{value:'read-only',name:'Ask for approval'},{value:'agent',name:'Approve for me'},{value:'agent-full-access',name:'Full access'}]}];
createInterface({input:process.stdin}).on('line', line => {
  const r = JSON.parse(line);
  if (r.method !== 'initialize') appendFileSync(process.env.FAKE_LOG, r.method+'\n');
  if (r.method === 'initialize') send(r.id,{protocolVersion:1,agentInfo:{name:'@agentclientprotocol/codex-acp',version:'test'},agentCapabilities:{sessionCapabilities:{resume:{}}}});
  else if (r.method === 'session/new' || r.method === 'session/resume') {
    send(r.id,{sessionId:'provider-one',configOptions:configOptions('agent')});
  } else if (r.method === 'session/prompt') {
    send(r.id,{stopReason:'cancelled'});
  } else if (r.method === 'session/set_config_option') {
    send(r.id,{configOptions:configOptions(r.params.value)});
  } else if (r.id) send(r.id,{});
});
"#,
        )
        .unwrap();
    let mut config = codex_acp_launch_config(
        Path::new("node"),
        &script,
        &root.join("codex"),
        &root.join("mcp-host.mjs"),
        None,
    );
    config.program = PathBuf::from("node");
    config.args = vec![script.as_os_str().to_owned()];
    config
        .environment
        .insert("FAKE_LOG".into(), log.as_os_str().to_owned());
    let host = AcpHost::start(config).unwrap();
    let attempt = |provider_session_id: Option<&str>, fork_before_turn_id: Option<&str>| {
        let (_sender, cancel) = mpsc::channel();
        let request = AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: root,
            prompt: "continue",
            provider_title: None,
            provider_session_id,
            fork_before_turn_id,
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: None,

            writable_roots: &[],
            model: Some(""),
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel,
            dynamic_tools: &[],
        };
        host.open_turn_session("same-session", &request, &mut |_, _| Ok(()))
            .map(|(record, _, _)| record)
    };

    assert!(attempt(Some("provider-one"), Some("acp:old-turn")).is_err());
    assert!(host.servers.lock().unwrap().is_empty());
    assert!(host.sessions.lock().unwrap().is_empty());
    assert!(!log.exists());

    let opened = attempt(None, None).unwrap();
    assert_eq!(opened.provider_session_id, "provider-one");
    let normal_open_log = std::fs::read_to_string(&log).unwrap();
    assert!(normal_open_log.contains("session/new\n"));
    assert!(attempt(Some("provider-one"), Some("acp:old-turn")).is_err());
    assert_eq!(std::fs::read_to_string(&log).unwrap(), normal_open_log);
    assert_eq!(host.sessions.lock().unwrap().len(), 1);

    let continued = attempt(Some("provider-one"), None).unwrap();
    assert_eq!(continued.provider_session_id, "provider-one");
    assert_eq!(std::fs::read_to_string(&log).unwrap(), normal_open_log);

    let (_sender, cancel) = mpsc::channel();
    let output = host
        .run_turn(
            "same-session",
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: root,
                prompt: "interrupt",
                provider_title: None,
                provider_session_id: Some("provider-one"),
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::RequestApproval,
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
        .unwrap();
    assert!(output.interrupted);
    assert!(output.provider_turn_id.is_none());
    assert_eq!(
        std::fs::read_to_string(&log).unwrap(),
        format!("{normal_open_log}session/prompt\n")
    );
}

#[test]
fn acp_request_diagnostics_reach_native_response_without_replay() {
    use sdable_core::error::ErrorScope;
    for stage in [
        "initialize",
        "session/new",
        "session/set_config_option",
        "session/prompt",
        "bind",
        "hot-bind",
        "hot-image",
    ] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let script = root.join("diagnostics.mjs");
        let log = root.join("methods.jsonl");
        std::fs::write(&script, r#"
import {appendFileSync} from 'node:fs';
import {createInterface} from 'node:readline';
const options = [{id:'model',category:'model',type:'select',currentValue:'default',options:[{value:'default',name:'Default'},{value:'chosen',name:'Chosen'}]}];
createInterface({input:process.stdin}).on('line', line => {
 const r = JSON.parse(line);
 appendFileSync(process.env.FAKE_LOG, JSON.stringify(r.method)+'\n');
 if (r.method === process.env.FAIL_STAGE) {
  process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,error:{code:-32603,message:'Internal error',data:{details:'workspace routing discovery failed',token:'secret-token'},extra:{retry:false}}})+'\n');
  return;
 }
 const result = r.method==='initialize' ? {protocolVersion:1,agentInfo:{name:'OpenCode'},agentCapabilities:{}} : r.method==='session/new' ? {sessionId:'provider-known',configOptions:options} : r.method==='session/set_config_option' ? {configOptions:options} : {stopReason:'end_turn'};
 if(r.id) process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,result})+'\n');
});
"#).unwrap();
        let mut config = direct_acp_launch_config(
            "opencode",
            "OpenCode",
            AcpProviderId::OpenCode,
            Some(Path::new("node")),
            &script,
            &root.join("mcp.mjs"),
        );
        config.program = PathBuf::from("node");
        config.args = vec![script.as_os_str().to_owned()];
        config
            .environment
            .insert("FAKE_LOG".into(), log.as_os_str().to_owned());
        config.environment.insert("FAIL_STAGE".into(), stage.into());
        let host = AcpHost::start(config).unwrap();
        let (_cancel_sender, cancel) = mpsc::channel();
        let mut request = AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: root,
            prompt: "secret-prompt",
            provider_title: None,
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: None,

            writable_roots: &[],
            model: Some(""),
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel,
            dynamic_tools: &[],
        };
        let images = vec!["data:image/png;base64,c2VjcmV0".to_string()];
        if stage == "session/set_config_option" {
            request.model = Some("chosen");
        }
        if stage.starts_with("hot-") {
            host.open_turn_session("sdable-owned", &request, &mut |_, _| Ok(()))
                .unwrap();
            if stage == "hot-image" {
                request.images = &images;
            }
        }
        let mut primary =
            ErrorScope::named("changeStaleRevision").message("identity binding refused");
        primary.context = json!(["existing context"]);
        let primary_id = primary.error_id().map(str::to_owned);
        let mut dispatched = 0;
        let failure = host
            .run_turn_bound(
                "sdable-owned",
                request,
                &mut |_, _| {
                    if stage == "bind" {
                        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            let _guard = host.sessions.lock().unwrap();
                            panic!("poison cleanup owner");
                        }));
                        Err(primary.clone().into())
                    } else if stage == "hot-bind" {
                        Err(primary.clone().into())
                    } else {
                        Ok(())
                    }
                },
                &mut || {
                    dispatched += 1;
                    Ok(())
                },
                &mut |_, _| {},
            )
            .expect_err(&format!("diagnostic failure stage {stage}"));
        assert!(!failure.outcome_unknown);
        let diagnostic = ErrorScope::named("agentTurnFailed").capture(failure.into_error());
        let source_id = diagnostic.error_id().map(str::to_owned);
        let native = serde_json::to_value(crate::response::AppResponse::failure(
            sdable_core::session_context::OutputLocale::ZhCn,
            diagnostic.clone(),
        ))
        .unwrap();
        let rehydrated = crate::response::error_from_response(&native).unwrap();
        assert_eq!(rehydrated.error_id(), source_id.as_deref());
        let data = rehydrated.diagnostic_data();
        let acp = &data["context"]["acp"];
        assert_eq!(acp["sdableSessionId"], "sdable-owned");
        assert_eq!(acp["provider"], "OpenCode");
        if matches!(stage, "bind" | "hot-bind") {
            assert_eq!(source_id, primary_id);
            assert_eq!(acp["phase"], "bind");
            assert_eq!(acp["providerSessionId"], "provider-known");
            assert_eq!(
                data["context"]["sourceContext"],
                json!(["existing context"])
            );
            assert_eq!(
                data["handlingErrors"].as_array().unwrap().len(),
                usize::from(stage == "bind")
            );
            if stage == "hot-bind" {
                assert!(acp.get("method").is_none());
                assert!(acp.get("requestId").is_none());
            }
        } else if stage == "hot-image" {
            assert_eq!(acp["phase"], "prepare");
            assert_eq!(acp["providerSessionId"], "provider-known");
            assert!(acp.get("method").is_none());
            assert!(acp.get("requestId").is_none());
        } else {
            assert_eq!(acp["method"], stage);
            assert_eq!(acp["phase"], "response");
            assert!(acp["requestId"].as_i64().is_some());
            assert_eq!(acp["rpcError"]["code"], -32603);
            assert_eq!(
                acp["rpcError"]["data"]["details"],
                "workspace routing discovery failed"
            );
            assert_eq!(acp["rpcError"]["extra"]["retry"], false);
            assert_eq!(acp["rpcError"]["data"]["token"], "[redacted by Sdable]");
        }
        assert!(!native.to_string().contains("secret-token"));
        assert!(!native.to_string().contains("secret-prompt"));
        let methods = std::fs::read_to_string(log).unwrap();
        assert_eq!(
            methods.matches("session/prompt").count(),
            usize::from(stage == "session/prompt")
        );
        assert_eq!(dispatched, usize::from(stage == "session/prompt"));
    }
}

#[test]
fn exact_rework_handoff_is_lazy_and_rebuilt_after_basis_change_or_restore() {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path();
    let script = root.join("rework-agent.mjs");
    let log = root.join("prompts.jsonl");
    std::fs::write(&script, r#"
import { appendFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
const send = (id, result) => process.stdout.write(JSON.stringify({jsonrpc:'2.0', id, result})+'\n');
createInterface({input:process.stdin}).on('line', line => {
  const r = JSON.parse(line);
  if (r.method === 'initialize') send(r.id,{protocolVersion:1,agentInfo:{name:'OpenCode',version:'test'},agentCapabilities:{sessionCapabilities:{resume:{},close:{}}}});
  else if (r.method === 'session/new' || r.method === 'session/resume') send(r.id,{sessionId:'provider-rework'});
  else if (r.method === 'session/prompt') {
    appendFileSync(process.env.FAKE_LOG, JSON.stringify(r.params.prompt[0].text)+'\n');
    send(r.id,{stopReason:'end_turn'});
  } else if (r.id) send(r.id,{});
});
"#).unwrap();
    let mut config = direct_acp_launch_config(
        "opencode",
        "OpenCode",
        AcpProviderId::OpenCode,
        Some(Path::new("node")),
        &script,
        &root.join("mcp-host.mjs"),
    );
    config.program = PathBuf::from("node");
    config.args = vec![script.as_os_str().to_owned()];
    config
        .environment
        .insert("FAKE_LOG".into(), log.as_os_str().to_owned());
    let host = AcpHost::start(config).unwrap();
    let turn = |basis: &str, full: &str, provider_session_id: Option<&str>| {
        let (_sender, cancel) = mpsc::channel();
        let full = full.to_owned();
        host.run_turn_bound_with_rework(
            "rework",
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: root,
                prompt: "reuse handoff",
                provider_title: None,
                provider_session_id,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                permission_handler: None,
                writable_roots: &[],
                model: Some(""),
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                cancel,
                dynamic_tools: &[],
            },
            Some(ReworkPrompt {
                basis: basis.into(),
                build: Box::new(move || Ok(Box::new(full))),
            }),
            &mut |_, _| Ok(()),
            &mut || Ok(()),
            &mut |_, _| {},
        )
        .unwrap();
    };
    turn("first", "first handoff", None);
    turn("first", "must not build", Some("provider-rework"));
    turn("second", "changed handoff", Some("provider-rework"));
    host.servers.lock().unwrap()["rework"]
        .alive
        .store(false, std::sync::atomic::Ordering::Release);
    turn("second", "restored handoff", Some("provider-rework"));
    let prompts = std::fs::read_to_string(log).unwrap();
    let received = prompts
        .lines()
        .map(|line| serde_json::from_str::<String>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        received,
        [
            "first handoff",
            "reuse handoff",
            "changed handoff",
            "restored handoff"
        ]
    );
}
