#![cfg(test)]
use super::*;
use crate::agent_runtime::capabilities::interaction_event;

#[test]
fn answer_without_native_mapping_never_borrows_current_or_later_parts() {
    let (_dir, controller, guard, source) = fixture();
    guard.mark_running().unwrap();
    controller
        .mark_session_turn_dispatched(source.as_str())
        .unwrap();
    let snapshot = |id: &str| AgentTurnSnapshot {
        acp_message_parts: Default::default(),
        provider_duration_ms: None,
        internal_retry: None,
        provider_turns: Vec::new(),
        native_tool_bindings: Vec::new(),
        tool_invocation_bindings: Vec::new(),
        context_preparation: None,
        parts: vec![
            serde_json::from_value(json!({"id":id,"kind":"toolCall","status":"running"})).unwrap(),
        ],
    };
    controller
        .update_snapshot(source.as_str(), &snapshot("part:first"))
        .unwrap();
    let submitted = submit(&controller, &source, "anchor", false);
    let id = submitted["interactionId"].as_str().unwrap();
    controller
        .update_snapshot(source.as_str(), &snapshot("part:after-request"))
        .unwrap();
    let response = json!({"action":"accept","content":null});
    controller
        .respond_interaction(source.as_str(), id, response.clone())
        .unwrap();
    let original = controller
        .lock_session(&source)
        .unwrap()
        .interaction_response(id)
        .unwrap();
    assert!(original.assistant_event_id.is_none());
    assert!(original.after_part_id.is_none());
    controller
        .update_snapshot(source.as_str(), &snapshot("part:later"))
        .unwrap();
    controller
        .respond_interaction(source.as_str(), id, response)
        .unwrap();
    assert_eq!(
        controller
            .lock_session(&source)
            .unwrap()
            .interaction_response(id)
            .unwrap(),
        original
    );
    let late = submit(&controller, &source, "late", true);
    drop(guard);
    let (cancel, _) = mpsc::channel();
    let project_id = controller
        .lock_session(&source)
        .unwrap()
        .session(&source)
        .unwrap()
        .project_id;
    let newer = controller
        .register_turn(
            "stream:newer".into(),
            project_id,
            source.clone(),
            "model".into(),
            None,
            None,
            None,
            TurnId::from("newer".to_owned()),
            "new-input".into(),
            "assistant:newer".into(),
            cancel,
        )
        .unwrap();
    newer.mark_running().unwrap();
    controller
        .mark_session_turn_dispatched(source.as_str())
        .unwrap();
    controller
        .update_snapshot(source.as_str(), &snapshot("unrelated:newer-part"))
        .unwrap();
    controller
        .respond_interaction(
            source.as_str(),
            late["interactionId"].as_str().unwrap(),
            json!({"action":"cancel","content":null}),
        )
        .unwrap();
    let late = controller
        .lock_session(&source)
        .unwrap()
        .interaction_response(late["interactionId"].as_str().unwrap())
        .unwrap();
    assert!(late.assistant_event_id.is_none());
    assert!(late.after_part_id.is_none());
}

#[test]
fn question_projection_uses_fixed_source_after_late_native_receipt() {
    let (_dir, controller, guard, source) = fixture();
    guard.mark_running().unwrap();
    let submitted = submit(&controller, &source, "exact-source", false);
    let id = submitted["interactionId"].as_str().unwrap();
    {
        let mut store = controller.lock_session(&source).unwrap();
        let mut next = store.clone();
        next.record_provider_turns(
            guard.turn_id(),
            "native-session",
            &[sdable_core::session::SessionProviderTurn {
                provider_turn_id: "native-turn".into(),
                started_at_ms: None,
                completed_at_ms: None,
                duration_ms: None,
            }],
        )
        .unwrap();
        next.bind_tool_source(
            &source,
            guard.turn_id(),
            "exact-source",
            "native-session",
            "native-turn",
            "original-item",
        )
        .unwrap();
        store.persist(next).unwrap();
    }
    controller
        .respond_interaction(
            source.as_str(),
            id,
            json!({"action":"accept","content":null}),
        )
        .unwrap();
    let projected = controller
        .interaction_for_source(&source, id)
        .unwrap()
        .unwrap();
    let anchor = projected.source_anchor.unwrap();
    assert_eq!(anchor.assistant_event_id, "assistant:input");
    assert_eq!(anchor.after_part_id, "original-item");
}

fn anchor(event: &SessionEvent) -> Option<(String, String)> {
    let metadata: Value = serde_json::from_str(event.parts[0].arguments.as_deref()?).ok()?;
    Some((
        metadata["assistantEventId"].as_str()?.into(),
        metadata["afterPartId"].as_str()?.into(),
    ))
}

#[test]
fn unknown_request_source_keeps_raw_answer_audit_but_factory_and_dto_do_not_place_it() {
    use sdable_core::session::{InteractionKind, InteractionResult};
    let (_dir, controller, guard, source) = fixture();
    guard.mark_running().unwrap();
    let payload =
        json!({"kind":"url","arguments":{"message":"Review","url":"https://example.com/review"}});
    let response = json!({"action":"accept","content":null});
    {
        let mut store = controller.lock_session(&source).unwrap();
        let mut next = store.clone();
        next.submit_interaction(
            "historical",
            &source,
            Some(guard.turn_id()),
            InteractionKind::Url,
            payload.clone(),
            true,
        )
        .unwrap();
        next.process_interaction(
            "historical",
            0,
            InteractionResult::Answered {
                response: response.clone(),
            },
        )
        .unwrap();
        next.record_interaction_response(
            "historical",
            &source,
            Some(guard.turn_id()),
            "url",
            payload,
            response.clone(),
            Some(("assistant:input", "later-guessed-part")),
        )
        .unwrap();
        store.persist(next).unwrap();
    }
    let store = controller.read_session(&source).unwrap();
    let fact = store.interaction_response("historical").unwrap();
    assert!(
        store
            .interaction("historical")
            .unwrap()
            .source_call
            .is_none()
    );
    let before = fact.clone();
    let event = interaction_event(&store, &fact).unwrap();
    assert!(anchor(&event).is_none());
    assert!(event.parts[0].text.contains("Review"));
    assert_eq!(store.interaction_response("historical"), Some(before));
    assert_eq!(fact.after_part_id.as_deref(), Some("later-guessed-part"));
    let item = store.interaction("historical").unwrap();
    drop(store);
    assert!(controller.durable_response_anchor(&item).unwrap().is_none());
    // A replay cannot retroactively dispatch a historical save-only answer.
    controller.respond_interaction(source.as_str(), "historical", response).unwrap();
    let dto = controller
        .interaction_for_source(&source, "historical")
        .unwrap()
        .unwrap();
    assert!(dto.source_anchor.is_none());
    assert!(dto.continuation.is_none());
    assert!(dto.history_text.unwrap().contains("Review"));
    assert!(dto.result.is_some());
}

#[test]
fn fixed_request_source_reaches_answer_factory_and_dto_after_late_receipt() {
    use crate::agents;
    use sdable_core::session::SessionProviderTurn;
    let (_dir, controller, guard, source) = fixture();
    guard.mark_running().unwrap();
    let submitted = agents::with_tool_invocation(Some(agents::ToolInvocation {
        session_id: source.as_str().into(), invocation_id: "fixed-call".into(),
    }), || controller.submit_durable_interaction(source.as_str(), guard.turn_id().as_str(),
        serde_json::from_value(json!({"kind":"url","arguments":{"message":"Review","url":"https://example.com/review"}})).unwrap(), false, None)).unwrap();
    let id = submitted["interactionId"].as_str().unwrap();
    controller
        .respond_interaction(
            source.as_str(),
            id,
            json!({"action":"accept","content":null}),
        )
        .unwrap();
    {
        let mut store = controller.lock_session(&source).unwrap();
        let mut next = store.clone();
        next.record_provider_turns(
            guard.turn_id(),
            "provider-session",
            &[SessionProviderTurn {
                provider_turn_id: "provider-turn".into(),
                started_at_ms: None,
                completed_at_ms: None,
                duration_ms: None,
            }],
        )
        .unwrap();
        next.bind_tool_source(
            &source,
            guard.turn_id(),
            "fixed-call",
            "provider-session",
            "provider-turn",
            "original-tool",
        )
        .unwrap();
        store.persist(next).unwrap();
    }
    let store = controller.read_session(&source).unwrap();
    let fact = store.interaction_response(id).unwrap();
    let event = interaction_event(&store, &fact).unwrap();
    let projected = anchor(&event).unwrap();
    assert_eq!(
        projected,
        ("assistant:input".into(), "original-tool".into())
    );
    drop(store);
    let dto = controller
        .interaction_for_source(&source, id)
        .unwrap()
        .unwrap();
    let source = dto.source_anchor.unwrap();
    assert_eq!((source.assistant_event_id, source.after_part_id), projected);
}

#[test]
fn native_permission_keeps_original_structured_request_tool_location() {
    use crate::agents;
    let (_dir, controller, guard, source) = fixture();
    guard.mark_running().unwrap();
    let request: agents::AgentPermissionRequest = serde_json::from_value(json!({
        "toolCall":{"toolCallId":"native-request-tool","title":"Execute"},
        "options":[{"optionId":"reject","name":"Decline","kind":"reject_once"}]
    }))
    .unwrap();
    let _cancel = controller
        .register_permission_for_test(
            source.as_str(),
            guard.turn_id().as_str(),
            request,
            Box::new(|_| Ok(())),
        )
        .unwrap();
    let request = controller
        .pending_interaction(source.as_str())
        .unwrap()
        .unwrap();
    controller
        .respond_interaction(
            source.as_str(),
            &request.request_id,
            json!({"outcome":"selected","optionId":"reject"}),
        )
        .unwrap();
    let store = controller.read_session(&source).unwrap();
    let fact = store.interaction_response(&request.request_id).unwrap();
    let event = interaction_event(&store, &fact).unwrap();
    assert_eq!(
        anchor(&event),
        Some(("assistant:input".into(), "native-request-tool".into()))
    );
    assert!(event.parts[0].text.contains("Decline"));
}
