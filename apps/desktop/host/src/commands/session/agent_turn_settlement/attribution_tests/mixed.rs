#![cfg(test)]
use super::*;

#[cfg(unix)]
#[test]
fn mixed_ordinary_and_material_results_complete_the_same_turn_with_one_sqlite_anchor() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("controlled-acp.mjs");
    let project = ProjectId::from("mixed-attribution-worker".to_owned());
    let database = root.path().join("sessions.sqlite3");
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "opencode".into(),
            "mixed".into(),
        )
        .unwrap()
        .id;
    SessionStore::create_project_database(&database, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, database.clone()).unwrap();
    let (cancel_sender, cancel) = mpsc::channel();
    let mut guard = controller
        .register_turn(
            "mixed-stream".into(),
            project.clone(),
            session.clone(),
            String::new(),
            None,
            None,
            None,
            TurnId::from("mixed-turn".to_owned()),
            "mixed-input".into(),
            "mixed-assistant".into(),
            cancel_sender,
        )
        .unwrap();
    guard.mark_running().unwrap();
    let (interaction, updates) = wire::host_updates(&controller, &session, "mixed-turn");
    std::fs::write(&script, format!(r#"#!/usr/bin/env node
import {{createInterface}} from 'node:readline';
const updates={};
const send=v=>process.stdout.write(JSON.stringify(v)+'\n');
createInterface({{input:process.stdin}}).on('line',line=>{{
 const r=JSON.parse(line),reply=result=>send({{jsonrpc:'2.0',id:r.id,result}});
 if(r.method==='initialize')reply({{protocolVersion:1,agentInfo:{{name:'OpenCode',version:'fixture'}},agentCapabilities:{{}}}});
 else if(r.method==='session/new'||r.method==='session/load')reply({{sessionId:'controlled-session'}});
 else if(r.method==='session/prompt'){{
  for(const update of updates) {{
   const identity = update.rawOutput?.result?._meta?.['sdable.com/tool-invocation'];
   if (identity) update._meta = {{'sdable.com/tool-invocation': identity}};
   send({{jsonrpc:'2.0',method:'session/update',params:{{sessionId:'controlled-session',update}}}});
  }}
  send({{jsonrpc:'2.0',method:'session/update',params:{{sessionId:'controlled-session',update:{{sessionUpdate:'agent_message_chunk',content:{{type:'text',text:'mixed completed'}}}}}}}});
  reply({{stopReason:'end_turn'}});
 }} else if(r.id!=null)reply({{}});
}});
"#, serde_json::json!(updates))).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    controller
        .prepare(
            "opencode",
            &script,
            None,
            Some(Path::new("node")),
            None,
            Some(&root.path().join("unused-mcp.mjs")),
            None,
        )
        .unwrap();
    let mut deltas = Vec::new();
    let result = controller
        .begin_turn_work(session.as_str())
        .unwrap()
        .run_turn_with_rework(
            "opencode",
            agents::AgentTurnRequest {
                image_offsets: &[],
                cwd: root.path(),
                prompt: "检查混合调用",
                provider_title: None,
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                permission_handler: None,
                elicitation_handler: None,
                writable_roots: &[],
                model: None,
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                cancel,
                dynamic_tools: &[],
            },
            None,
            |delta| deltas.push(delta),
        );
    assert!(
        result.is_ok(),
        "normal mixed results must not reject: {result:?}"
    );
    guard.mark_settling().unwrap();
    settle_agent_turn(
        &controller,
        result,
        "mixed-assistant".into(),
        session.clone(),
        root.path().display().to_string(),
        sdable_core::session_context::OutputLocale::ZhCn,
        None,
        "mixed-user".into(),
        "检查混合调用".into(),
        &mut guard,
    )
    .unwrap();
    let persisted = SessionStore::load_project(&database, &project).unwrap();
    let durable = persisted
        .turn(&TurnId::from("mixed-turn".to_owned()))
        .unwrap();
    assert_eq!(durable.status, AgentTurnStatus::Completed);
    assert!(durable.error.is_none());
    let facts = persisted.interactions_for_session(&session);
    assert_eq!(
        facts.len(),
        1,
        "ordinary calls must not create material facts"
    );
    assert_eq!(facts[0].interaction_id, interaction);
    let anchor = facts[0]
        .source_call
        .as_ref()
        .unwrap()
        .anchor
        .as_ref()
        .unwrap();
    assert_eq!(anchor.assistant_event_id, "mixed-assistant");
    assert_eq!(anchor.after_part_id, "mixed-part-1");
    let messages = controller.history_messages(session.as_str()).unwrap().0;
    let assistants = messages
        .iter()
        .filter(|message| message.event_id == "mixed-assistant")
        .collect::<Vec<_>>();
    assert_eq!(assistants.len(), 1);
    for id in ["mixed-part-0", "mixed-part-1", "mixed-part-2"] {
        assert_eq!(
            assistants[0]
                .parts
                .iter()
                .filter(|part| part.id == id)
                .count(),
            1
        );
    }
    assert_eq!(assistants[0].content, "mixed completed");
    assert!(!deltas.is_empty());
}
