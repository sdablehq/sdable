#![cfg(test)]
use super::*;
use crate::agent_runtime::{
    capabilities::{InteractionPayload, UrlArgs},
    providers::AcpProviderId,
    providers::codex_native_facts::LiveNativeFacts,
    session_controller::user_input::tests::fixture,
};
use crate::control_plane::session_realtime::SessionStateChange;
use crate::control_plane::session_realtime::SessionStateChangeKind;
use std::sync::{Arc, Mutex};

mod mixed;
mod rejection;
#[path = "../../../commands/session/agent_turn_settlement/attribution_tests/wire.rs"]
mod wire;

fn receipt(invocation: &str, item: &str) -> AgentTurnSnapshot {
    let mut live = LiveNativeFacts::new("provider-session", "actual-prompt");
    use crate::agent_runtime::connection_capabilities::{
        CapabilityStatus, ConnectionCapabilities, ConnectionCapability as C,
    };
    let mut capabilities = ConnectionCapabilities::negotiate(
        &json!({"agentInfo":{"version":"fixture"}, "agentCapabilities":{"_meta":{"sdable.com/native-facts":{"version":1}}}}),
        crate::agent_runtime::provider_definition(AcpProviderId::Codex),
    );
    assert_eq!(
        capabilities.facts[&C::McpIdentity].status,
        CapabilityStatus::Unknown
    );
    let mut snapshot = AgentTurnSnapshot::default();
    for update in [
        json!({"sessionUpdate":"session_info_update","_meta":{"sdable.com/native-facts":{
            "version":1,"sessionId":"provider-session","requestId":"actual-prompt","binding":true,
            "turn":{"id":"native-turn","startedAtMs":1000}}}}),
        json!({"sessionUpdate":"tool_call","toolCallId":item,"name":"sdable_request_user_input",
            "title":"Ask Human","kind":"other","status":"completed","_meta":{"sdable.com/native-facts":{
            "version":1,"sessionId":"provider-session","requestId":"actual-prompt","itemId":item,
            "invocationId":invocation,"mcpServer":"sdable","mcpTool":"sdable_request_user_input",
            "turn":{"id":"native-turn"}}}}),
    ] {
        let notification = json!({"method":"session/update","params":{"sessionId":"provider-session","update":update}});
        crate::agent_runtime::acp_updates::apply_acp_session_update_with_capabilities(
            &mut snapshot,
            &notification,
            AcpProviderId::Codex,
            &mut capabilities,
        )
        .unwrap();
        live.apply(&mut snapshot, &notification, &mut capabilities)
            .unwrap();
    }
    assert_eq!(
        capabilities.facts[&C::McpIdentity].status,
        CapabilityStatus::Supported
    );
    snapshot
}

fn submit(controller: &SessionController, session: &SessionId) -> String {
    agents::with_tool_invocation(
        Some(agents::ToolInvocation {
            invocation_id: "original-call".into(),
            session_id: session.as_str().into(),
        }),
        || {
            controller.submit_durable_interaction(
                session.as_str(),
                "turn:input",
                InteractionPayload::Url(UrlArgs {
                    message: "Review".into(),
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

#[test]
fn late_native_receipt_persists_the_source_and_publishes_the_actual_interaction_consumer() {
    let (_directory, controller, guard, session) = fixture();
    guard.mark_running().unwrap();
    let id = submit(&controller, &session);
    let published = Arc::new(Mutex::new(Vec::<SessionStateChange>::new()));
    let sink = Arc::clone(&published);
    controller.observe_state_changes(move |change| sink.lock().unwrap().push(change.clone()));
    let native = receipt("original-call", "real-native-tool");
    controller
        .record_native_observation(
            session.as_str(),
            "turn:input",
            "provider-session",
            &native.provider_turns,
            &native.native_tool_bindings,
            &native.parts,
            &native.tool_invocation_bindings,
            None,
        )
        .unwrap();
    let request = controller
        .interaction_for_source(&session, &id)
        .unwrap()
        .unwrap();
    let anchor = request.source_anchor.unwrap();
    assert_eq!(anchor.assistant_event_id, "assistant:input");
    assert_eq!(anchor.after_part_id, "real-native-tool");
    let events = published.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, SessionStateChangeKind::Interaction);
    assert_eq!(
        events[0]
            .interaction
            .as_ref()
            .unwrap()
            .source_anchor
            .as_ref(),
        Some(&anchor)
    );
    drop(events);
    controller
        .record_native_observation(
            session.as_str(),
            "turn:input",
            "provider-session",
            &native.provider_turns,
            &native.native_tool_bindings,
            &native.parts,
            &native.tool_invocation_bindings,
            None,
        )
        .unwrap();
    assert_eq!(
        published.lock().unwrap().len(),
        1,
        "same receipt is not a second publication"
    );
}

#[test]
fn an_invalid_companion_receipt_cannot_partially_commit_or_publish_a_source() {
    let (_directory, controller, _guard, session) = fixture();
    let id = submit(&controller, &session);
    let published = Arc::new(Mutex::new(Vec::<SessionStateChange>::new()));
    let sink = Arc::clone(&published);
    controller.observe_state_changes(move |change| sink.lock().unwrap().push(change.clone()));
    let mut native = receipt("original-call", "real-native-tool");
    let mut invalid = native.native_tool_bindings[0].clone();
    invalid.provider_session_id = "another-provider-session".into();
    native.native_tool_bindings.push(invalid);
    let input = controller
        .record_native_observation(
            session.as_str(),
            "turn:input",
            "provider-session",
            &native.provider_turns,
            &native.native_tool_bindings,
            &native.parts,
            &native.tool_invocation_bindings,
            None,
        )
        .unwrap_err();
    let original = ErrorScope::named("agentTransportFailed").capture(input);
    let command = ErrorScope::named("send_agent_message").capture(original.clone());
    assert_eq!(command.error_id(), original.error_id());
    assert!(published.lock().unwrap().is_empty());
    assert!(
        controller
            .interaction_for_source(&session, &id)
            .unwrap()
            .unwrap()
            .source_anchor
            .is_none()
    );
    assert!(
        controller
            .read_session(&session)
            .unwrap()
            .turn(&sdable_core::session::TurnId::from("turn:input".to_owned()))
            .unwrap()
            .provider_turns
            .is_empty()
    );
}

fn thin_receipt(invocation: &str, part: &str) -> AgentTurnSnapshot {
    let mut snapshot = AgentTurnSnapshot::default();
    crate::agent_runtime::apply_acp_session_update(
        &mut snapshot,
        &json!({
            "method":"session/update","params":{"sessionId":"provider-session","update":{
                "sessionUpdate":"tool_call_update","toolCallId":part,"status":"completed",
                "_meta":{"sdable.com/tool-invocation":{"version":1,"invocationId":invocation}}
            }}
        }),
        AcpProviderId::Custom,
    )
    .unwrap();
    snapshot
}

#[test]
fn provider_neutral_receipt_commits_and_reloads_without_native_history_or_turn_facts() {
    let (_directory, controller, guard, session) = fixture();
    guard.mark_running().unwrap();
    let id = submit(&controller, &session);
    let snapshot = thin_receipt("original-call", "custom-provider-tool");
    controller
        .record_native_observation(
            session.as_str(),
            "turn:input",
            "provider-session",
            &[],
            &[],
            &snapshot.parts,
            &snapshot.tool_invocation_bindings,
            None,
        )
        .unwrap();
    let anchor = controller
        .interaction_for_source(&session, &id)
        .unwrap()
        .unwrap()
        .source_anchor
        .unwrap();
    assert_eq!(anchor.assistant_event_id, "assistant:input");
    assert_eq!(anchor.after_part_id, "custom-provider-tool");
    assert!(anchor.provider_session_id.is_none());
    assert!(anchor.provider_turn_id.is_none());
    let store = controller.read_session(&session).unwrap();
    let turn = store
        .turn(&sdable_core::session::TurnId::from("turn:input".to_owned()))
        .unwrap();
    assert!(turn.provider_turns.is_empty());
    assert!(turn.provider_session_id.is_none());
    drop(store);
    let mut replay = crate::agent_runtime::acp_history_replay::ReplayMessages::default();
    replay.update(&json!({"method":"session/update","params":{"sessionId":"provider-session","update":{
        "sessionUpdate":"tool_call","toolCallId":"custom-provider-tool","status":"completed",
        "_meta":{"sdable.com/tool-invocation":{"version":1,"invocationId":"original-call"}}
    }}}), AcpProviderId::Custom).unwrap();
    let projected = controller
        .project_history_inputs(&session, replay.finish().unwrap())
        .unwrap();
    assert_eq!(projected.messages.len(), 1);
    assert_eq!(projected.messages[0].event_id, anchor.assistant_event_id);
    assert!(projected.messages[0].provider_turns.is_empty());
    controller
        .finish_projected_history_load(session.as_str(), projected)
        .unwrap();
    assert_eq!(
        controller
            .interaction_for_source(&session, &id)
            .unwrap()
            .unwrap()
            .source_anchor,
        Some(anchor)
    );
}

#[test]
fn thin_receipt_conflict_rejects_the_whole_batch_and_keeps_the_original_diagnostic() {
    let (_directory, controller, _guard, session) = fixture();
    let id = submit(&controller, &session);
    let mut snapshot = thin_receipt("original-call", "actual");
    snapshot.parts.push({
        let mut part = snapshot.parts[0].clone();
        part.id = "conflict".into();
        part
    });
    snapshot
        .tool_invocation_bindings
        .push(agents::AgentToolInvocationBinding {
            invocation_id: "original-call".into(),
            part_id: "conflict".into(),
        });
    let error = controller
        .record_native_observation(
            session.as_str(),
            "turn:input",
            "provider-session",
            &[],
            &[],
            &snapshot.parts,
            &snapshot.tool_invocation_bindings,
            None,
        )
        .unwrap_err();
    let scoped = ErrorScope::named("agentTransportFailed").capture(error);
    assert!(scoped.context.get("nativeObservation").is_some());
    assert!(
        controller
            .interaction_for_source(&session, &id)
            .unwrap()
            .unwrap()
            .source_anchor
            .is_none()
    );
    let unrelated = thin_receipt("read-context-call", "read-context-part");
    let error = controller
        .record_native_observation(
            session.as_str(),
            "turn:input",
            "provider-session",
            &[],
            &[],
            &unrelated.parts,
            &unrelated.tool_invocation_bindings,
            None,
        )
        .unwrap_err();
    assert_eq!(
        ErrorScope::named("agentTransportFailed")
            .capture(error)
            .context["toolInvocation"]["invocationId"],
        "read-context-call"
    );
    assert!(
        controller
            .interaction_for_source(&session, &id)
            .unwrap()
            .unwrap()
            .source_anchor
            .is_none()
    );
}

#[test]
fn repeated_history_receipts_keep_one_actual_part_and_one_persistent_anchor() {
    let (_directory, controller, _guard, session) = fixture();
    let id = submit(&controller, &session);
    let mut replay = crate::agent_runtime::acp_history_replay::ReplayMessages::default();
    replay.update(&json!({"method":"session/update","params":{"sessionId":"provider-session","update":{
        "sessionUpdate":"tool_call_update","toolCallId":"replayed-tool","status":"completed",
        "_meta":{"sdable.com/tool-invocation":{"version":1,"invocationId":"original-call"}}
    }}}), AcpProviderId::Custom).unwrap();
    let message = replay.finish().unwrap().remove(0);
    let projected = controller
        .project_history_inputs(&session, vec![message.clone(), message])
        .unwrap();
    assert_eq!(projected.messages.len(), 1);
    assert_eq!(projected.messages[0].parts.len(), 1);
    controller
        .finish_projected_history_load(session.as_str(), projected)
        .unwrap();
    assert_eq!(
        controller
            .interaction_for_source(&session, &id)
            .unwrap()
            .unwrap()
            .source_anchor
            .unwrap()
            .after_part_id,
        "replayed-tool"
    );
}

#[test]
fn reasoning_category_and_tool_binding_share_snapshot_commit_and_rejection_recovery() {
    let (directory, controller, guard, session) = fixture();
    guard.mark_running().unwrap();
    controller
        .bind_opened_provider_session(session.as_str(), "provider-session", Path::new("/work"))
        .unwrap();
    let interaction = submit(&controller, &session);
    let mut snapshot = thin_receipt("unknown-call", "tool-part");
    let update = json!({"method":"session/update","params":{
    "sessionId":"provider-session","update":{
        "sessionUpdate":"agent_thought_chunk","messageId":"summary-item",
        "content":{"type":"text","text":"Observed public summary"},
        "_meta":{"sdable":{"reasoning":{"version":1,"kind":"summary"}},
            "sdable.com/native-facts":{"version":1,"sessionId":"provider-session",
                "turn":{"id":"native-turn"},"itemId":"summary-item"}}
    }}});
    crate::agent_runtime::acp_updates::apply_acp_session_update(
        &mut snapshot,
        &update,
        AcpProviderId::Codex,
    )
    .unwrap();
    crate::agent_runtime::native_facts::apply(&mut snapshot, &update, AcpProviderId::Codex)
        .unwrap();
    let error = controller
        .update_stream(
            session.as_str(),
            &snapshot,
            AcpSessionUpdateEffect::VisibleChanged.with_native_change(true),
        )
        .unwrap_err();
    assert_eq!(
        ErrorScope::named("agentTransportFailed")
            .capture(error)
            .context["toolInvocation"]["invocationId"],
        "unknown-call"
    );
    assert!(
        controller
            .read_session(&session)
            .unwrap()
            .part_categories_for_session(&session)
            .is_empty()
    );
    assert!(
        controller
            .interaction_for_source(&session, &interaction)
            .unwrap()
            .unwrap()
            .source_anchor
            .is_none()
    );
    assert!(
        controller
            .history_messages(session.as_str())
            .unwrap()
            .0
            .is_empty()
    );
    snapshot.tool_invocation_bindings[0].invocation_id = "original-call".into();
    controller
        .update_stream(
            session.as_str(),
            &snapshot,
            AcpSessionUpdateEffect::VisibleChanged.with_native_change(true),
        )
        .unwrap()
        .unwrap();
    let category = controller
        .read_session(&session)
        .unwrap()
        .part_categories_for_session(&session);
    assert_eq!(category.len(), 1);
    assert_eq!(
        category[0].activity_kind,
        sdable_core::session::SessionActivityKind::ReasoningSummary
    );
    let anchor = controller
        .interaction_for_source(&session, &interaction)
        .unwrap()
        .unwrap()
        .source_anchor
        .unwrap();
    assert_eq!(anchor.after_part_id, "tool-part");
    let live = controller.history_messages(session.as_str()).unwrap().0;
    assert_eq!(live[0].parts, snapshot.parts);
    drop(guard);
    drop(controller);
    let reopened = SessionController::new();
    reopened
        .register(
            &ProjectId::from("project:input".to_owned()),
            directory.path().join("sessions.sqlite3"),
        )
        .unwrap();
    assert_eq!(
        reopened
            .read_session(&session)
            .unwrap()
            .part_categories_for_session(&session),
        category
    );
    assert_eq!(
        reopened
            .interaction_for_source(&session, &interaction)
            .unwrap()
            .unwrap()
            .source_anchor,
        Some(anchor)
    );
}

#[test]
fn committed_plan_anchor_notifies_only_its_source_session_once() {
    use sdable_core::session::{DefinitionPlanRepository, ProjectPlanSubmission, TurnId};

    let (directory, controller, guard, session) = fixture();
    guard.mark_running().unwrap();
    let project = controller
        .read_session(&session)
        .unwrap()
        .session(&session)
        .unwrap()
        .project_id;
    let repo = DefinitionPlanRepository::open(&directory.path().join("sessions.sqlite3"), &project)
        .unwrap();
    let turn = TurnId::from("turn:input".to_owned());
    let review = serde_json::from_value(json!({
        "version":1, "locale":"en-US", "title":"Plan", "description":"Description",
        "documents":{"proposal":"Proposal","design":"Design","tasks":"Tasks","specs":[]}
    }))
    .unwrap();
    let plan = repo
        .publish_project_submission(
            ProjectPlanSubmission {
                request_id: "original-call",
                target: None,
                review: &review,
                material_commit: "commit",
                source_ref: "HEAD",
                source_session: Some(session.as_str()),
                source_turn: Some(&turn),
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();
    let native = receipt("original-call", "source-tool");
    let published = Arc::new(Mutex::new(Vec::new()));
    let sink = published.clone();
    controller.observe_state_changes(move |change| sink.lock().unwrap().push(change.clone()));
    for _ in 0..2 {
        controller
            .record_native_observation(
                session.as_str(),
                turn.as_str(),
                "provider-session",
                &native.provider_turns,
                &native.native_tool_bindings,
                &native.parts,
                &native.tool_invocation_bindings,
                None,
            )
            .unwrap();
    }
    let events = published.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].entry_session_id, session);
    assert_eq!(
        events[0].kind,
        SessionStateChangeKind::ProjectPlan {
            plan_id: plan.plan_id
        }
    );
    let plans = repo.linked_project_plans(session.as_str()).unwrap();
    assert_eq!(
        plans[0].source_anchor.as_ref().unwrap().after_part_id,
        "source-tool"
    );
}
