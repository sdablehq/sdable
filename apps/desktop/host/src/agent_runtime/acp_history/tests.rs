#![cfg(test)]
use super::*;
use crate::agent_runtime::acp_history_replay::ReplayMessages;
use std::fs;

#[cfg(unix)]
fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = fs::metadata(path).expect("script metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).expect("executable test script");
}

#[test]
fn complete_history_replay_collects_every_update_before_response_and_never_prompts() {
    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("claude-history.mjs");
    let log = directory.path().join("history.log");
    std::fs::write(&script, r#"
import {appendFileSync} from 'node:fs';
import {createInterface} from 'node:readline';
const send = value => process.stdout.write(JSON.stringify(value)+'\n');
createInterface({input:process.stdin}).on('line', line => {
  const request = JSON.parse(line);
  appendFileSync(process.env.HISTORY_LOG, request.method+'\n');
  if (request.method === 'initialize') {
    send({jsonrpc:'2.0',id:request.id,result:{
      protocolVersion:1,
      agentInfo:{name:'@agentclientprotocol/claude-agent-acp',version:'0.100.0'},
      agentCapabilities:{loadSession:true,sessionCapabilities:{resume:{},close:{}}},
    }});
  } else if (request.method === 'session/load') {
    send({jsonrpc:'2.0',method:'session/update',params:{sessionId:request.params.sessionId,
      update:{sessionUpdate:'user_message_chunk',messageId:'user-1',content:{type:'text',text:'Human'}}}});
    send({jsonrpc:'2.0',method:'session/update',params:{sessionId:request.params.sessionId,
      update:{sessionUpdate:'agent_message_chunk',messageId:'assistant-1',content:{type:'text',text:'Answer'}}}});
    send({jsonrpc:'2.0',id:request.id,result:{sessionId:request.params.sessionId}});
  } else if (request.method === 'session/prompt') {
    throw new Error('History replay must not prompt');
  }
});
"#).unwrap();
    let mut config = claude_acp_launch_config(
        Path::new("node"),
        &script,
        Path::new("/bin/true"),
        directory.path(),
        &directory.path().join("unused-mcp.mjs"),
        None,
    );
    config.program = PathBuf::from("node");
    config.args = vec![script.into_os_string()];
    config.current_dir = directory.path().to_path_buf();
    config.mcp_launcher = None;
    config
        .environment
        .insert("HISTORY_LOG".into(), log.as_os_str().to_owned());
    let host = AcpHost::start(config).unwrap();
    assert_eq!(
        host.history_read_mode("session", "", agents::AgentPermissionMode::RequestApproval)
            .unwrap(),
        AgentHistoryReadMode::FullReplay
    );
    let AgentHistoryReadResult::Replay(messages) = host
        .read_full_history(
            "session",
            "provider-session",
            directory.path(),
            "",
            agents::AgentPermissionMode::RequestApproval,
        )
        .unwrap()
    else {
        panic!("Claude loadSession must be exposed as complete replay")
    };
    assert_eq!(
        messages
            .iter()
            .map(|message| message.event.content.as_str())
            .collect::<Vec<_>>(),
        ["Human", "Answer"]
    );
    let requests = std::fs::read_to_string(log).unwrap();
    assert_eq!(
        requests.lines().collect::<Vec<_>>(),
        ["initialize", "session/load"]
    );
}

#[test]
fn failed_complete_replay_does_not_publish_or_replace_the_provider_binding() {
    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("claude-history-failure.mjs");
    std::fs::write(&script, r#"
import {createInterface} from 'node:readline';
const send = value => process.stdout.write(JSON.stringify(value)+'\n');
createInterface({input:process.stdin}).on('line', line => {
  const request = JSON.parse(line);
  if (request.method === 'initialize') {
    send({jsonrpc:'2.0',id:request.id,result:{
      protocolVersion:1,
      agentInfo:{name:'@agentclientprotocol/claude-agent-acp',version:'0.100.0'},
      agentCapabilities:{loadSession:true,sessionCapabilities:{resume:{}}},
    }});
  } else if (request.method === 'session/load') {
    send({jsonrpc:'2.0',method:'session/update',params:{sessionId:request.params.sessionId,
      update:{sessionUpdate:'agent_message_chunk',messageId:'partial',content:{type:'text',text:'partial'}}}});
    send({jsonrpc:'2.0',id:request.id,error:{code:-32000,message:'replay failed'}});
  }
});
"#).unwrap();
    let mut config = claude_acp_launch_config(
        Path::new("node"),
        &script,
        Path::new("/bin/true"),
        directory.path(),
        &directory.path().join("unused-mcp.mjs"),
        None,
    );
    config.program = PathBuf::from("node");
    config.args = vec![script.into_os_string()];
    config.current_dir = directory.path().to_path_buf();
    config.mcp_launcher = None;
    let host = AcpHost::start(config).unwrap();
    let original = AcpSessionRecord {
        cwd: directory.path().to_path_buf(),
        permission_mode: agents::AgentPermissionMode::RequestApproval,
        writable_roots: Vec::new(),
        provider_session_id: "provider-session".into(),
        mcp_launcher: None,
        projection_digest: Some("original".into()),
        material_receipt: Default::default(),
    };
    host.sessions
        .lock()
        .unwrap()
        .insert("session".into(), original.clone());
    let error = host
        .read_full_history(
            "session",
            "provider-session",
            directory.path(),
            "",
            agents::AgentPermissionMode::RequestApproval,
        )
        .unwrap_err();
    assert!(error.as_error().to_string().contains("replay failed"));
    let retained = host.sessions.lock().unwrap()["session"].clone();
    assert_eq!(retained.cwd, original.cwd);
    assert_eq!(retained.permission_mode, original.permission_mode);
    assert_eq!(retained.provider_session_id, original.provider_session_id);
    assert_eq!(retained.projection_digest, original.projection_digest);
}

#[test]
fn verified_pagination_is_preferred_over_complete_replay() {
    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("claude-pagination-preference.mjs");
    std::fs::write(&script, r#"
import {createInterface} from 'node:readline';
const send = value => process.stdout.write(JSON.stringify(value)+'\n');
createInterface({input:process.stdin}).on('line', line => {
  const request = JSON.parse(line);
  if (request.method === 'initialize') send({jsonrpc:'2.0',id:request.id,result:{
    protocolVersion:1,
    agentInfo:{name:'@agentclientprotocol/claude-agent-acp',version:'0.100.0'},
    agentCapabilities:{loadSession:true,sessionCapabilities:{resume:{}},_meta:{
      'sdable.com/history-read':{version:1,pagination:{version:1,method:'_sdable/read-history'},exactTurn:{version:1}}
    }},
  }});
  else throw new Error('Mode negotiation must not read history');
});
"#).unwrap();
    let mut config = claude_acp_launch_config(
        Path::new("node"),
        &script,
        Path::new("/bin/true"),
        directory.path(),
        &directory.path().join("unused-mcp.mjs"),
        None,
    );
    config.program = PathBuf::from("node");
    config.args = vec![script.into_os_string()];
    config.current_dir = directory.path().to_path_buf();
    config.mcp_launcher = None;
    let host = AcpHost::start(config).unwrap();
    assert_eq!(
        host.history_read_mode("session", "", agents::AgentPermissionMode::RequestApproval)
            .unwrap(),
        AgentHistoryReadMode::Paginated
    );
}

#[test]
fn execution_restore_discards_replay_and_denies_replay_permissions() {
    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("history-agent.mjs");
    let log = directory.path().join("replay.log");
    std::fs::write(&script, r#"#!/usr/bin/env node
import { appendFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
const send = value => process.stdout.write(JSON.stringify(value)+'\n');
let waiting = null;
createInterface({input:process.stdin}).on('line', line => {
  const r = JSON.parse(line);
  if (r.method === 'initialize') send({jsonrpc:'2.0',id:r.id,result:{protocolVersion:1,agentInfo:{name:'OpenCode',version:'test'},agentCapabilities:{loadSession:true}}});
  else if (r.method === 'session/load') {
    appendFileSync(process.env.FAKE_LOG, 'load:'+r.params.sessionId+'\n');
    if (r.params.sessionId === 'bad') {
      send({jsonrpc:'2.0',id:r.id,error:{code:-32000,message:'unavailable'}});
    } else {
      send({jsonrpc:'2.0',method:'session/update',params:{sessionId:r.params.sessionId,update:{sessionUpdate:'user_message_chunk',content:{type:'text',text:'Human'}}}});
      send({jsonrpc:'2.0',method:'session/update',params:{sessionId:r.params.sessionId,update:{sessionUpdate:'agent_message_chunk',content:{type:'text',text:'Assistant'}}}});
      send({jsonrpc:'2.0',method:'session/update',params:{sessionId:r.params.sessionId,update:{sessionUpdate:'tool_call',toolCallId:'still-running',title:'Unfinished tool',status:'in_progress'}}});
      waiting = r.id;
      send({jsonrpc:'2.0',id:700,method:'session/request_permission',params:{sessionId:r.params.sessionId,toolCall:{toolCallId:'replay-tool',title:'Replay tool'},options:[{kind:'allow_once',optionId:'allow',name:'Allow'},{kind:'reject_once',optionId:'reject',name:'Reject'}]}});
    }
  } else if (r.id === 700 && waiting !== null) {
    appendFileSync(process.env.FAKE_LOG, 'permission:'+JSON.stringify(r.result)+'\n');
    send({jsonrpc:'2.0',id:waiting,result:{sessionId:'good'}});
    waiting = null;
  } else if (r.method === 'session/new') {
    appendFileSync(process.env.FAKE_LOG, 'unexpected-new\n');
    send({jsonrpc:'2.0',id:r.id,result:{sessionId:'unexpected-new'}});
  }
});
"#).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(&script).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&script, permissions).unwrap();
    }
    let mut config = direct_acp_launch_config(
        "opencode",
        "OpenCode",
        AcpProviderId::OpenCode,
        Some(Path::new("node")),
        &script,
        &directory.path().join("mcp-host.mjs"),
    );
    config.mcp_launcher = None;
    config
        .environment
        .insert("FAKE_LOG".into(), log.as_os_str().to_owned());
    let owners = AcpProcessOwners::default();
    let server = AcpServer::start_owned(
        &config,
        "",
        agents::AgentPermissionMode::RequestApproval,
        "sdable-bad",
        &owners,
    )
    .unwrap();
    let error = server
        .history_request(
            "sdable-bad",
            "bad",
            "session/load",
            json!({"sessionId":"bad","cwd":directory.path(),"mcpServers":[]}),
            ACP_STARTUP_TIMEOUT,
            false,
        )
        .unwrap_err();
    let error = sdable_core::error::ErrorScope::named("agentTurnFailed").capture(error);
    let response = serde_json::to_value(crate::response::AppResponse::failure(
        sdable_core::session_context::OutputLocale::ZhCn,
        error.clone(),
    ))
    .unwrap();
    let restored = crate::response::error_from_response(&response).unwrap();
    assert_eq!(restored.error_id(), error.error_id());
    let data = restored.diagnostic_data();
    assert_eq!(data["context"]["acp"]["sdableSessionId"], "sdable-bad");
    assert_eq!(data["context"]["acp"]["providerSessionId"], "bad");
    assert_eq!(data["context"]["acp"]["method"], "session/load");
    assert_eq!(data["context"]["acp"]["phase"], "response");
    assert_eq!(data["context"]["acp"]["rpcError"]["code"], -32000);
    assert!(data["context"]["acp"]["requestId"].as_i64().is_some());
    let mut identity_bound = false;
    assert!(
        server
            .open_session(
                Some("bad"),
                directory.path(),
                "",
                None,
                None,
                None,
                &[],
                None,
                None,
                &mut |_, _| {
                    identity_bound = true;
                    Ok(())
                },
            )
            .is_err()
    );
    assert!(!identity_bound);
    server
        .restore_for_turn(
            "session/load",
            "good",
            json!({
                "sessionId":"good", "cwd":directory.path(), "mcpServers":[]
            }),
        )
        .unwrap();
    let calls = std::fs::read_to_string(&log).unwrap();
    assert!(calls.contains("load:bad\nload:bad\nload:good\n"));
    let permission = calls
        .lines()
        .find_map(|line| line.strip_prefix("permission:"))
        .expect("replay permission response");
    assert_eq!(
        serde_json::from_str::<Value>(permission)
            .unwrap()
            .pointer("/outcome/outcome")
            .and_then(Value::as_str),
        Some("cancelled")
    );
    assert!(!calls.contains("unexpected-new"));
}

#[test]
fn replay_boundary_does_not_complete_unterminated_tool_or_compaction() {
    let mut replay = ReplayMessages::default();
    for update in [
        json!({"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"prior answer"}}),
        json!({"sessionUpdate":"tool_call","toolCallId":"ordinary","status":"in_progress"}),
        json!({"sessionUpdate":"tool_call","toolCallId":"compaction","kind":"think",
                "status":"in_progress","_meta":{"contextCompaction":{"version":1}}}),
    ] {
        replay
            .update(
                &json!({"jsonrpc":"2.0","method":"session/update",
                    "params":{"sessionId":"provider-one","update":update}}),
                AcpProviderId::Codex,
            )
            .unwrap();
    }
    let messages = replay.finish().unwrap();
    let parts = &messages[0].event.parts;
    assert_eq!(
        parts
            .iter()
            .find(|part| part.id == "ordinary")
            .unwrap()
            .status,
        SessionMessagePartStatus::Incomplete
    );
    let compaction = parts.iter().find(|part| part.id == "compaction").unwrap();
    assert_eq!(compaction.status, SessionMessagePartStatus::Incomplete);
    assert_eq!(
        compaction.activity_kind,
        Some(sdable_core::session::SessionActivityKind::ContextCompaction)
    );
}

#[test]
fn failed_provider_identity_binding_prevents_first_prompt() {
    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("identity-agent.mjs");
    let log = directory.path().join("identity.log");
    fs::write(&script, r#"#!/usr/bin/env node
import { appendFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
const send = (id, result) => process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\n');
createInterface({input:process.stdin}).on('line', line => {
  const r = JSON.parse(line);
  if (r.method === 'initialize') send(r.id,{protocolVersion:1,agentInfo:{name:'OpenCode',version:'test'},agentCapabilities:{}});
  else if (r.method === 'session/new') {
    appendFileSync(process.env.FAKE_LOG,'new\n');
    send(r.id,{sessionId:'provider-one'});
  } else if (r.method === 'session/prompt') {
    appendFileSync(process.env.FAKE_LOG,'unexpected-prompt\n');
    send(r.id,{stopReason:'end_turn'});
  }
});
"#).unwrap();
    let mut config = direct_acp_launch_config(
        "opencode",
        "OpenCode",
        AcpProviderId::OpenCode,
        Some(Path::new("node")),
        &script,
        &directory.path().join("mcp-host.mjs"),
    );
    config.program = PathBuf::from("node");
    config.args = vec![script.as_os_str().to_owned()];
    config.mcp_launcher = None;
    config
        .environment
        .insert("FAKE_LOG".into(), log.as_os_str().to_owned());
    let host = AcpHost::start(config).unwrap();
    let (_cancel, receiver) = mpsc::channel();
    let mut claimed_id = None;
    let result = host.run_turn_bound(
        "identity-failure",
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: directory.path(),
            prompt: "must not send",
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
            cancel: receiver,
            dynamic_tools: &[],
        },
        &mut |id, _| {
            claimed_id = Some(id.to_owned());
            Err("Provider identity persistence failed".into())
        },
        &mut || Ok(()),
        &mut |_, _| {},
    );
    assert!(result.is_err());
    assert_eq!(claimed_id.as_deref(), Some("provider-one"));
    assert_eq!(fs::read_to_string(log).unwrap(), "new\n");
}

#[cfg(unix)]
#[test]
fn acp_host_resumes_and_closes_the_same_provider_session_when_advertised() {
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-acp-resume-")
        .tempdir()
        .unwrap();
    let root = temporary_root.path().to_path_buf();

    let cli = root.join("fake-acp.mjs");
    let log = root.join("requests.log");
    fs::write(
            &cli,
            r#"#!/usr/bin/env node
import { appendFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
const rl = createInterface({ input: process.stdin });
const modes=value=>[{id:'mode',category:'mode',type:'select',currentValue:value,options:[{value:'build',name:'Build'}]}];
function send(value) { process.stdout.write(JSON.stringify(value) + '\n'); }
rl.on('line', (line) => {
  const request = JSON.parse(line);
  if (request.method === 'initialize') {
    send({ jsonrpc: '2.0', id: request.id, result: {
      protocolVersion: 1,
      agentInfo: { name: 'OpenCode', version: 'test' },
      agentCapabilities: { sessionCapabilities: { resume: {}, close: {} } }
    }});
  } else if (request.method === 'session/resume' || request.method === 'session/close') {
    appendFileSync(process.env.FAKE_ACP_LOG, request.method + ':' + request.params.sessionId + '\n');
    if (request.id) send({ jsonrpc: '2.0', id: request.id, result: {configOptions:modes('plan')} });
  } else if (request.method === 'session/set_config_option') send({jsonrpc:'2.0',id:request.id,result:{configOptions:modes(request.params.value)}});
  else if (request.method === 'session/new') {
    send({ jsonrpc: '2.0', id: request.id, result: { sessionId: 'unexpected-new' } });
  }
});
"#,
        )
        .expect("fake ACP runtime");
    make_executable(&cli);
    let mut config = direct_acp_launch_config(
        "opencode",
        "OpenCode",
        AcpProviderId::OpenCode,
        Some(Path::new("node")),
        &cli,
        &root.join("mcp-host.mjs"),
    );
    config
        .environment
        .insert("FAKE_ACP_LOG".to_string(), log.as_os_str().to_os_string());
    let host = AcpHost::start(config).expect("start ACP host");
    let server = host
        .ensure_server("", agents::AgentPermissionMode::RequestApproval)
        .expect("prepared ACP server");
    let (provider_session_id, recreated) = server
        .reopen_session(
            "provider-session",
            &root,
            "",
            None,
            None,
            None,
            &[],
            host.config.mcp_launcher.as_ref(),
            None,
            &mut |_, _| Ok(()),
        )
        .expect("refresh resumed provider session");
    assert_eq!(provider_session_id, "provider-session");
    assert!(!recreated);
    server.close_session("provider-session").unwrap();
    for _ in 0..50 {
        if fs::read_to_string(&log).is_ok_and(|contents| contents.lines().count() == 2) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        fs::read_to_string(&log).expect("ACP request log"),
        "session/resume:provider-session\nsession/close:provider-session\n"
    );
    drop(host);
    temporary_root.close().expect("temporary ACP cleanup");
}

#[cfg(unix)]
#[test]
fn claude_first_turn_opens_without_a_premature_provider_resume() {
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-claude-tools-")
        .tempdir()
        .unwrap();
    let root = temporary_root.path().to_path_buf();

    let script = root.join("fake-claude-acp.mjs");
    fs::write(&script, r#"
import { createInterface } from "node:readline";
const lines = createInterface({ input: process.stdin });
function send(value) { process.stdout.write(JSON.stringify(value) + "\n"); }
const state = { model: "default", effort: "default", fast: false, mode: "plan" };
function configOptions() { return [
  { id: "model", category: "model", type: "select", currentValue: state.model,
    options: [{ value: "default", name: "Default" }] },
  { id: "effort", category: "thought_level", type: "select", currentValue: state.effort,
    options: [{ value: "default", name: "Default" }, { value: "low", name: "Low" }] },
  { id: "fast", category: "model_config", type: "boolean", currentValue: state.fast },
  { id: "mode", category: "mode", type: "select", currentValue: state.mode,
    options: [
      { value: "plan", name: "Plan" },
      { value: "default", name: "Default" },
      { value: "auto", name: "Auto" },
      { value: "bypassPermissions", name: "Bypass" }
    ] }
]; }
lines.on("line", (line) => {
  const request = JSON.parse(line);
  if (request.method === "initialize") send({ jsonrpc: "2.0", id: request.id, result: {
    protocolVersion: 1,
    agentInfo: { name: "@agentclientprotocol/claude-agent-acp", version: "test" },
    agentCapabilities: { promptCapabilities: { image: true }, sessionCapabilities: { resume: {}, close: {} } }
  }});
  else if (request.method === "session/new") send({ jsonrpc: "2.0", id: request.id, result: { sessionId: "claude:one", configOptions: configOptions() } });
  else if (request.method === "session/resume") send({ jsonrpc: "2.0", id: request.id, error: { code: -32603, message: "premature resume" } });
  else if (request.method === "session/set_config_option") {
    const booleanOption = request.params.configId === "fast";
    const valid = booleanOption
      ? request.params.type === "boolean" && typeof request.params.value === "boolean"
      : request.params.type === undefined && typeof request.params.value === "string";
    if (!valid) send({ jsonrpc: "2.0", id: request.id, error: { code: -32602, message: "invalid config request shape" } });
    else {
      state[request.params.configId] = request.params.value;
      send({ jsonrpc: "2.0", id: request.id, result: { configOptions: configOptions() } });
    }
  }
  else if (request.method === "session/close") send({ jsonrpc: "2.0", id: request.id, result: {} });
  else if (request.method === "session/prompt") {
    send({ jsonrpc: "2.0", method: "session/update", params: { sessionId: request.params.sessionId, update: { sessionUpdate: "agent_message_chunk", content: { type: "text", text: "Claude over ACP" } } } });
    send({ jsonrpc: "2.0", method: "session/update", params: { sessionId: request.params.sessionId, update: {
      sessionUpdate: "tool_call", toolCallId: "large-tool", name: "Read", kind: "read",
      status: "in_progress", content: [{ type: "content", content: { type: "text", text: "界".repeat(100000) } }]
    } } });
    send({ jsonrpc: "2.0", method: "session/update", params: { sessionId: request.params.sessionId, update: {
      sessionUpdate: "tool_call_update", toolCallId: "large-tool", status: "completed"
    } } });
    send({ jsonrpc: "2.0", id: request.id, result: { stopReason: "end_turn" } });
  }
});
"#).expect("fake Claude host");
    crate::agent_runtime::acp_profiles::install_fixture_managed_entry(&root);
    let supervisor = AgentRuntimeSupervisor::default();
    supervisor
        .prepare(
            "claude",
            Path::new("/bin/true"),
            None,
            Some(Path::new("node")),
            Some(&script),
            Some(&root.join("mcp-host.mjs")),
            None,
        )
        .expect("prepare Claude ACP host");
    let (_cancel_sender, cancel_receiver) = mpsc::channel();
    let output = supervisor
        .run_turn(
            "session:claude-tools",
            "claude",
            agents::AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: &root,
                prompt: "reply",
                provider_title: None,
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::default(),
                permission_handler: None,

                writable_roots: &[],
                model: Some("default"),
                reasoning_effort: Some("low"),
                service_tier: Some("fast"),
                images: &[],
                cancel: cancel_receiver,
                dynamic_tools: &[],
            },
            || Ok(()),
            |_| {},
        )
        .expect("Claude ACP turn");
    assert_eq!(output.assistant_message, "Claude over ACP");
    let tool = output
        .parts
        .iter()
        .find(|part| part.id == "large-tool")
        .unwrap();
    assert_eq!(tool.status, SessionMessagePartStatus::Complete);
    assert!(tool.tool_data.as_ref().unwrap().content_truncated);
    assert!(
        serde_json::to_vec(tool.tool_data.as_ref().unwrap().content.as_ref().unwrap())
            .unwrap()
            .len()
            <= agents::TOOL_RESULT_BYTES
    );
    assert!(
        supervisor
            .acp
            .lock()
            .expect("ACP map")
            .contains_key("claude")
    );
    supervisor.invalidate("claude", || {});
    temporary_root
        .close()
        .expect("temporary Claude host cleanup");
}

#[test]
fn history_after_workspace_cleanup_preserves_provider_failure_and_retry_identity() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    fs::remove_dir(&workspace).unwrap();
    let script = root.path().join("reclaimed-history.mjs");
    let log = root.path().join("requests.log");
    fs::write(&script, r#"
import { appendFileSync, existsSync } from 'node:fs';
import { createInterface } from 'node:readline';
const send = value => process.stdout.write(JSON.stringify(value)+'\n');
let loads = 0;
createInterface({input:process.stdin}).on('line', line => {
  const r = JSON.parse(line);
  if (r.method === 'initialize') send({jsonrpc:'2.0',id:r.id,result:{protocolVersion:1,agentInfo:{name:'@agentclientprotocol/codex-acp',version:'test'},agentCapabilities:{_meta:{'sdable.com/native-facts':{version:1},'sdable.com/history-read':{version:1,pagination:{version:1,method:'_sdable/read-history'},exactTurn:{version:1}}}}}});
  else if (r.method === '_sdable/read-history') {
    appendFileSync(process.env.FAKE_LOG, JSON.stringify(r.params)+'\n');
    if (++loads === 1) {
      send({jsonrpc:'2.0',id:r.id,error:{code:-32000,message:'Provider history temporarily unavailable'}});
    } else {
      send({jsonrpc:'2.0',id:r.id,result:{...r.params,nextCursor:null,backwardsCursor:null,hasEarlier:false,rangeComplete:true,updates:[{sessionUpdate:'agent_message_chunk',messageId:'original-item',content:{type:'text',text:'Original Agent reply'},_meta:{'sdable.com/native-facts':{version:1,sessionId:r.params.sessionId,turn:{id:'original-turn'},itemId:'original-item'}}}]}});
    }
  } else if (r.method === 'session/new' || r.method === 'session/prompt') {
    throw Error('history loading attempted execution');
  }
});
"#).unwrap();
    let mut config = codex_acp_launch_config(
        Path::new("node"),
        &script,
        Path::new("codex"),
        &root.path().join("mcp-host.mjs"),
        None,
    );
    config.current_dir = root.path().to_path_buf();
    config.program = PathBuf::from("node");
    config.args = vec![script.as_os_str().to_owned()];
    config.mcp_launcher = None;
    config
        .environment
        .insert("FAKE_LOG".into(), log.as_os_str().to_owned());
    let host = AcpHost::start(config).unwrap();
    let failure = host
        .read_native_history_page(
            "done-session",
            &workspace,
            "",
            agents::AgentPermissionMode::RequestApproval,
            crate::agent_runtime::AgentNativeHistoryRequest::latest("provider-original", 50),
        )
        .err()
        .expect("Provider failure");
    assert!(
        failure
            .as_error()
            .to_string()
            .contains("Provider history temporarily unavailable")
    );
    let result = host
        .read_native_history_page(
            "done-session",
            &workspace,
            "",
            agents::AgentPermissionMode::RequestApproval,
            crate::agent_runtime::AgentNativeHistoryRequest::latest("provider-original", 50),
        )
        .unwrap();
    let AgentHistoryReadResult::Page(messages) = result else {
        panic!("Agent must return history");
    };
    let messages = messages.messages;
    assert_eq!(
        messages
            .iter()
            .map(|message| message.event.content.as_str())
            .collect::<Vec<_>>(),
        ["Original Agent reply"]
    );
    let requests = fs::read_to_string(log)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(requests.len(), 2);
    for request in requests {
        assert_eq!(request["sessionId"], "provider-original");
        assert_eq!(request["scope"], "messages");
    }
    assert!(
        !workspace.exists(),
        "history loading must not recreate the workspace"
    );
}
