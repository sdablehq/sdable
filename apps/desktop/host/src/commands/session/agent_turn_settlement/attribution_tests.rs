#![cfg(test)]
use super::*;
use crate::agent_runtime::{
    SessionController,
    capabilities::{InteractionPayload, UrlArgs},
};
use sdable_core::{
    ProjectId,
    session::{AgentTurnStatus, SessionId, SessionSpace, SessionStore, TurnId},
};
use std::{
    path::Path,
    sync::{Arc, mpsc},
};

mod mixed;
mod wire;

fn submit(controller: &SessionController, session: &SessionId, turn: &str, call: &str) -> String {
    agents::with_tool_invocation(
        Some(agents::ToolInvocation {
            session_id: session.as_str().into(),
            invocation_id: call.into(),
        }),
        || {
            controller.submit_durable_interaction(
                session.as_str(),
                turn,
                InteractionPayload::Url(UrlArgs {
                    message: "检查同一材料".into(),
                    url: "https://example.com/review".into(),
                }),
                false,
                None,
            )
        },
    )
    .unwrap()["interactionId"]
        .as_str()
        .unwrap()
        .into()
}

#[cfg(unix)]
#[test]
fn attribution_rejection_normal_provider_end_fails_settlement_and_next_legal_turn_recovers() {
    use std::os::unix::fs::PermissionsExt;
    for invalid in ["unknown-call", "foreign-call"] {
        let root = tempfile::tempdir().unwrap();
        let script = root.path().join("controlled-acp.mjs");
        let observed = root.path().join("prompt-results.jsonl");
        std::fs::write(&script, format!(r#"#!/usr/bin/env node
import {{createInterface}} from 'node:readline';
import {{appendFileSync}} from 'node:fs';
const send=v=>process.stdout.write(JSON.stringify(v)+'\n');
let prompts=0;
createInterface({{input:process.stdin}}).on('line',line=>{{
 const r=JSON.parse(line),reply=result=>send({{jsonrpc:'2.0',id:r.id,result}});
 if(r.method==='initialize')reply({{protocolVersion:1,agentInfo:{{name:'OpenCode',version:'fixture'}},agentCapabilities:{{}}}});
 else if(r.method==='session/new'||r.method==='session/load')reply({{sessionId:'controlled-session'}});
 else if(r.method==='session/prompt'){{
  prompts++;
  const calls=prompts===1?[{},'original-call']:['retry-call'];
  for(const [index,call] of calls.entries())send({{jsonrpc:'2.0',method:'session/update',params:{{sessionId:'controlled-session',update:{{sessionUpdate:'tool_call',toolCallId:'part-'+index,title:'Review',status:'completed',_meta:{{'sdable.com/tool-invocation':{{version:1,invocationId:call}}}}}}}}}});
  send({{jsonrpc:'2.0',method:'session/update',params:{{sessionId:'controlled-session',update:{{sessionUpdate:'agent_message_chunk',content:{{type:'text',text:'provider completed'}}}}}}}});
  appendFileSync({},JSON.stringify({{prompt:prompts,stopReason:'end_turn'}})+'\n');
  reply({{stopReason:'end_turn'}});
 }} else if(r.id!=null)reply({{}});
}});
"#, serde_json::json!(invalid), serde_json::json!(observed))).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let project = ProjectId::from("attribution-worker".to_owned());
        let database = root.path().join("sessions.sqlite3");
        let mut store = SessionStore::default();
        let session = store
            .open_global_session(
                &project,
                SessionSpace::Changes,
                "opencode".into(),
                "main".into(),
            )
            .unwrap()
            .id;
        let foreign = store
            .open_global_session(
                &project,
                SessionSpace::Changes,
                "opencode".into(),
                "foreign".into(),
            )
            .unwrap()
            .id;
        SessionStore::create_project_database(&database, &project, &store).unwrap();
        let controller = Arc::new(SessionController::new());
        controller.register(&project, database.clone()).unwrap();
        {
            let mut owner = controller.lock_session(&foreign).unwrap();
            let mut next = owner.clone();
            next.begin_turn(
                TurnId::from("foreign-turn".to_owned()),
                &foreign,
                "model".into(),
                None,
                None,
                None,
                "foreign-input".into(),
                "foreign-assistant".into(),
                1,
            )
            .unwrap();
            owner.persist(next).unwrap();
        }
        submit(&controller, &foreign, "foreign-turn", "foreign-call");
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
        let mut original_interaction = String::new();
        for retry in [false, true] {
            let turn = if retry { "retry-turn" } else { "invalid-turn" };
            let assistant = format!("assistant:{turn}");
            let (cancel_sender, cancel) = mpsc::channel();
            let mut guard = controller
                .register_turn(
                    turn.into(),
                    project.clone(),
                    session.clone(),
                    String::new(),
                    None,
                    None,
                    None,
                    TurnId::from(turn.to_owned()),
                    format!("input:{turn}"),
                    assistant.clone(),
                    cancel_sender,
                )
                .unwrap();
            guard.mark_running().unwrap();
            let interaction = submit(
                &controller,
                &session,
                turn,
                if retry { "retry-call" } else { "original-call" },
            );
            if !retry {
                original_interaction = interaction.clone();
            }
            let mut deltas = Vec::new();
            let run_result = controller
                .begin_turn_work(session.as_str())
                .unwrap()
                .run_turn_with_rework(
                    "opencode",
                    agents::AgentTurnRequest {
                        image_offsets: &[],
                        cwd: root.path(),
                        prompt: "检查归属",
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
            eprintln!("worker result invalid={invalid}, retry={retry}: {run_result:?}");
            let primary = run_result.as_ref().err().map(|failure| {
                ErrorScope::named("agentTurnFailed").capture(failure.clone().into_error())
            });
            if run_result.is_ok() {
                guard.mark_settling().unwrap();
            }
            let result = settle_agent_turn(
                &controller,
                run_result,
                assistant.clone(),
                session.clone(),
                root.path().display().to_string(),
                sdable_core::session_context::OutputLocale::ZhCn,
                None,
                format!("user:{turn}"),
                "检查归属".into(),
                &mut guard,
            );
            let persisted = SessionStore::load_project(&database, &project).unwrap();
            let durable = persisted.turn(&TurnId::from(turn.to_owned())).unwrap();
            assert_eq!(
                durable.status,
                if retry {
                    AgentTurnStatus::Completed
                } else {
                    AgentTurnStatus::Failed
                },
                "{invalid}, retry={retry}, result={result:?}"
            );
            assert!(
                persisted
                    .interaction(&original_interaction)
                    .unwrap()
                    .source_call
                    .unwrap()
                    .anchor
                    .is_none()
            );
            if retry {
                result.unwrap();
                let anchor = persisted
                    .interaction(&interaction)
                    .unwrap()
                    .source_call
                    .unwrap()
                    .anchor
                    .unwrap();
                assert_eq!(anchor.assistant_event_id, assistant);
                assert_eq!(anchor.after_part_id, "part-0");
                assert!(!deltas.is_empty());
            } else {
                let primary = primary.expect("worker must propagate the rejection");
                let returned = ErrorScope::named("send_agent_message").capture(result.unwrap_err());
                assert_eq!(returned.error_id(), primary.error_id());
                assert_eq!(returned.context["toolInvocation"]["invocationId"], invalid);
                assert_eq!(returned.context["toolInvocation"]["partId"], "part-0");
                assert_eq!(
                    durable.error.as_deref(),
                    Some(returned.technical_detail.as_str())
                );
                assert!(
                    deltas.is_empty(),
                    "nothing after the rejected snapshot may publish as success"
                );
                let messages = controller.history_messages(session.as_str()).unwrap().0;
                assert!(
                    messages.iter().all(|event| event.event_id != assistant
                        || event.content != "provider completed")
                );
            }
            let records = std::fs::read_to_string(&observed).unwrap();
            assert_eq!(records.lines().count(), if retry { 2 } else { 1 });
            assert!(records.lines().all(|line| {
                serde_json::from_str::<serde_json::Value>(line).unwrap()["stopReason"] == "end_turn"
            }));
            eprintln!(
                "controlled ACP invalid={invalid}, retry={retry}, persisted={:?}, provider=end_turn",
                durable.status
            );
        }
    }
}
