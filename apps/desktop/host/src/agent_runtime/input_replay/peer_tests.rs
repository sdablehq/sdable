#![cfg(test)]
use super::super::{
    AcpHost, AgentHistoryReadResult, AgentTurnRequest, agents, codex_acp_launch_config,
};
use super::*;
use sdable_core::{
    ProjectId,
    session::{
        AgentTurnStatus, SessionAnchorKind, SessionEventKind, SessionMessageSource, SessionSpace,
        TurnId,
    },
};
use serde_json::json;
use std::{fs, path::Path, sync::mpsc};

#[test]
fn fake_native_send_restart_page_projects_against_persisted_core_facts() {
    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("replay-peer.mjs");
    let echoed = directory.path().join("echoed-input.txt");
    let claim_file = directory.path().join("input-claim.json");
    let database = directory.path().join("sessions.sqlite3");
    fs::write(&script, r#"#!/usr/bin/env node
import { readFileSync, writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
const send = value => process.stdout.write(JSON.stringify(value) + '\n');
const claimKey = 'sdable.com/input-claim';
const supplementKey = 'sdable.com/turn-supplement';
let selectedModel = 'model';
let selectedMode = 'read-only';
const options = () => [
  {id:'model',category:'model',type:'select',currentValue:selectedModel,options:[{value:'model',name:'Model'}]},
  {id:'mode',category:'mode',type:'select',currentValue:selectedMode,options:['read-only','agent','agent-full-access'].map(value=>({value,name:value}))}
];
createInterface({input:process.stdin}).on('line', line => {
  const request = JSON.parse(line);
  if (request.method === 'initialize') {
    send({jsonrpc:'2.0',id:request.id,result:{protocolVersion:1,agentInfo:{name:'@agentclientprotocol/codex-acp',version:'test'},_meta:{[supplementKey]:{version:1,supported:true}},agentCapabilities:{_meta:{'sdable.com/native-facts':{version:1},'sdable.com/history-read':{version:1,pagination:{version:1,method:'_sdable/read-history'},exactTurn:{version:1}}}}}});
  } else if (request.method === 'session/new') {
    send({jsonrpc:'2.0',id:request.id,result:{sessionId:'provider-peer',configOptions:options()}});
  } else if (request.method === 'session/set_config_option') {
    if (request.params.configId === 'model') selectedModel = request.params.value;
    if (request.params.configId === 'mode') selectedMode = request.params.value;
    send({jsonrpc:'2.0',id:request.id,result:{configOptions:options()}});
  } else if (request.method === 'session/prompt') {
    const text = request.params.prompt.map(block => block.type === 'text' ? block.text : '').join('');
    writeFileSync(process.env.FAKE_HISTORY_FILE, text);
    writeFileSync(process.env.FAKE_CLAIM_FILE, JSON.stringify(request.params._meta?.[claimKey] ?? null));
    send({jsonrpc:'2.0',method:'session/update',params:{sessionId:request.params.sessionId,update:{sessionUpdate:'agent_message_chunk',content:{type:'text',text:'ACK'}}}});
    send({jsonrpc:'2.0',id:request.id,result:{stopReason:'end_turn'}});
  } else if (request.method === '_sdable/read-history') {
    const text = readFileSync(process.env.FAKE_HISTORY_FILE, 'utf8');
    const claim = JSON.parse(readFileSync(process.env.FAKE_CLAIM_FILE, 'utf8'));
    const update = (kind,body,itemId) => ({sessionUpdate:kind,...body,_meta:{[claimKey]:claim,'sdable.com/native-facts':{
      version:1,sessionId:request.params.sessionId,turn:{id:'native-turn'},itemId}}});
    send({jsonrpc:'2.0',id:request.id,result:{...request.params,nextCursor:null,backwardsCursor:null,hasEarlier:false,rangeComplete:true,updates:[
      update('user_message_chunk',{content:{type:'text',text:text.slice(0,12)}},'input'),
      update('current_mode_update',{currentModeId:'read-only'},'input'),
      update('user_message_chunk',{content:{type:'text',text:text.slice(12)}},'input'),
      update('agent_message_chunk',{messageId:'answer',content:{type:'text',text:'ACK'}},'answer')
    ]}});
  }
});
"#).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(&script).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&script, permissions).unwrap();
    }

    let project = ProjectId::from("project".to_owned());
    let mut store = SessionStore::default();
    let session_id = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "open-peer".into(),
        )
        .unwrap()
        .id;
    let turn_id = TurnId::from("replay-peer-turn".to_owned());
    let user_event_id = format!("user:{}", turn_id.as_str());
    store
        .begin_turn(
            turn_id.clone(),
            &session_id,
            "model".into(),
            None,
            None,
            None,
            "sha256:accepted-peer-input".into(),
            format!("assistant:{}", turn_id.as_str()),
            1,
        )
        .unwrap();
    store
        .admit_human_anchor(
            &session_id,
            &turn_id,
            &user_event_id,
            SessionAnchorKind::UserMessage,
            SessionMessageSource::Composer,
            "hello",
        )
        .unwrap();
    store
        .finish_turn(&turn_id, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    SessionStore::create_project_database(&database, &project, &store).unwrap();
    drop(store);

    let user_message = "  literal User message: {json} 🟢  ";
    let prepared = crate::agent_runtime::PreparedAgentInput::new(
        sdable_core::session_context::AgentInput {
            instructions: "Harness private instruction".into(),
            context: json!({"scope":"session"}),
            user_message: user_message.into(),
        },
        crate::agent_runtime::AgentInputBinding {
            session_id: session_id.as_str().to_owned(),
            turn_id: turn_id.as_str().to_owned(),
            user_event_id: user_event_id.clone(),
        },
        crate::agent_runtime::AgentInputDisplay {
            image_offsets: Vec::new(),
            kind: SessionEventKind::UserMessage,
            source: SessionMessageSource::Composer,
            display_text: None,
            human_input: None,
            image_count: 0,
        },
    )
    .unwrap();
    let mut config = codex_acp_launch_config(
        Path::new("node"),
        &script,
        Path::new("codex"),
        &directory.path().join("mcp-host.mjs"),
        None,
    );
    config.args = vec![script.into_os_string()];
    config.current_dir = directory.path().to_path_buf();
    config.mcp_launcher = None;
    config
        .environment
        .insert("FAKE_HISTORY_FILE".into(), echoed.as_os_str().to_owned());
    config
        .environment
        .insert("FAKE_CLAIM_FILE".into(), claim_file.as_os_str().to_owned());

    let first_host = AcpHost::start(config.clone()).unwrap();
    let (_cancel_sender, cancel_receiver) = mpsc::channel();
    let first = first_host
        .run_turn(
            session_id.as_str(),
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: directory.path(),
                prompt: &prepared,
                provider_title: None,
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                permission_handler: None,

                writable_roots: &[],
                model: Some("model"),
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                cancel: cancel_receiver,
                dynamic_tools: &[],
            },
            &mut || Ok(()),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(first.assistant_message, "ACK");
    assert_eq!(fs::read_to_string(&echoed).unwrap(), user_message);
    let claim: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&claim_file).unwrap()).unwrap();
    assert_eq!(claim["turnId"], turn_id.as_str());
    assert_eq!(claim["display"]["source"], "composer");
    let provider_id = first.provider_session_id.expect("provider session");
    drop(first_host);

    let restored_host = AcpHost::start(config).unwrap();
    let AgentHistoryReadResult::Page(history) = restored_host
        .read_native_history_page(
            session_id.as_str(),
            directory.path(),
            "model",
            agents::AgentPermissionMode::RequestApproval,
            crate::agent_runtime::AgentNativeHistoryRequest::latest(&provider_id, 50),
        )
        .unwrap()
    else {
        panic!("fake peer must advertise native pages");
    };
    let history = history.messages;
    let restored_core = SessionStore::load_project(&database, &project).unwrap();
    let projected = project_replayed_inputs(&session_id, history, &restored_core).unwrap();
    assert_eq!(projected.messages.len(), 2);
    assert_eq!(projected.messages[0].event_id, user_event_id);
    assert_eq!(
        projected.messages[0].source,
        Some(SessionMessageSource::Composer)
    );
    assert_eq!(projected.messages[0].content, user_message);
    assert_eq!(projected.messages[1].content, "ACK");
    assert!(
        !projected.messages[0]
            .content
            .contains("Harness private instruction")
    );
}
