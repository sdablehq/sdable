#![cfg(test)]
use super::*;
use crate::agent_runtime::{AgentNativeHistoryPage, ReplayedMessage};
use sdable_core::session::{SessionSpace, TurnId};

fn foreign_invocation(controller: &SessionController, session: &SessionId) {
    let foreign = {
        let mut store = controller.lock_session(session).unwrap();
        let mut next = store.clone();
        let foreign = next
            .open_global_session(
                &ProjectId::from("project:input".to_owned()),
                SessionSpace::Changes,
                "custom".into(),
                "foreign".into(),
            )
            .unwrap()
            .id;
        next.begin_turn(
            TurnId::from("foreign-turn".to_owned()),
            &foreign,
            "model".into(),
            None,
            None,
            None,
            "foreign-fingerprint".into(),
            "foreign-assistant".into(),
            1,
        )
        .unwrap();
        store.persist(next).unwrap();
        foreign
    };
    agents::with_tool_invocation(
        Some(agents::ToolInvocation {
            invocation_id: "foreign-call".into(),
            session_id: foreign.as_str().into(),
        }),
        || {
            controller.submit_durable_interaction(
                foreign.as_str(),
                "foreign-turn",
                InteractionPayload::Url(UrlArgs {
                    message: "Foreign review".into(),
                    url: "https://example.com/foreign".into(),
                }),
                false,
                None,
            )
        },
    )
    .unwrap();
}

fn snapshot(invalid: &str, mixed: bool) -> AgentTurnSnapshot {
    let mut incoming = if mixed {
        thin_receipt("original-call", "valid-part")
    } else {
        AgentTurnSnapshot::default()
    };
    let invalid = thin_receipt(invalid, "invalid-part");
    incoming.parts.extend(invalid.parts);
    incoming
        .tool_invocation_bindings
        .extend(invalid.tool_invocation_bindings);
    incoming
}

fn replay(snapshot: AgentTurnSnapshot) -> ReplayedMessage {
    ReplayedMessage {
        provider: crate::agent_runtime::providers::AcpProviderId::Custom,
        input_claim: None,
        input_match: None,
        event: SessionEvent {
            image_offsets: Vec::new(),
            provider_duration_ms: None,
            event_id: "provider-assistant".into(),
            sequence: 0,
            kind: SessionEventKind::AssistantMessage,
            content: String::new(),
            parts: snapshot.parts,
            provider_turn_id: None,
            provider_turns: Vec::new(),
            interrupted: false,
            replaces_event_id: None,
            images: Vec::new(),
            source: None,
        },
        tool_invocation_bindings: snapshot.tool_invocation_bindings,
        provider_session_id: None,
        message_id: None,
        user_content: Vec::new(),
    }
}

fn assert_unbound(directory: &tempfile::TempDir, session: &SessionId, id: &str) {
    let store = SessionStore::load_project(
        &directory.path().join("sessions.sqlite3"),
        &ProjectId::from("project:input".to_owned()),
    )
    .unwrap();
    assert!(
        store
            .interaction(id)
            .unwrap()
            .source_call
            .unwrap()
            .anchor
            .is_none()
    );
    assert!(
        store
            .turn(&TurnId::from("turn:input".to_owned()))
            .unwrap()
            .provider_turns
            .is_empty()
    );
    assert!(store.session(session).is_some());
}

fn accepted_case(
    controller: &SessionController,
    session: &SessionId,
    id: &str,
    invalid: &str,
    mixed: bool,
) -> String {
    let anchor = controller
        .interaction_for_source(session, id)
        .unwrap()
        .unwrap()
        .source_anchor;
    format!("{invalid}, mixed={mixed}, persistedAnchor={anchor:?}")
}

fn assert_rejection(error: ErrorInput, session: &SessionId, invalid: &str) {
    let diagnostic = ErrorScope::named("agentTransportFailed").capture(error);
    assert_eq!(diagnostic.context["toolInvocation"]["phase"], "attribution");
    assert_eq!(
        diagnostic.context["toolInvocation"]["sessionId"],
        session.as_str()
    );
    assert_eq!(
        diagnostic.context["toolInvocation"]["invocationId"],
        invalid
    );
    assert_eq!(
        diagnostic.context["toolInvocation"]["partId"],
        "invalid-part"
    );
    let propagated = ErrorScope::named("list_agent_events").capture(diagnostic.clone());
    assert_eq!(propagated.error_id(), diagnostic.error_id());
    assert_eq!(
        propagated.context["toolInvocation"],
        diagnostic.context["toolInvocation"]
    );
}

#[test]
fn attribution_rejection_live_unknown_and_foreign_receipts_are_atomic() {
    let mut accepted = Vec::new();
    for invalid in ["unknown-call", "foreign-call"] {
        for mixed in [false, true] {
            let (directory, controller, _guard, session) = fixture();
            let id = submit(&controller, &session);
            foreign_invocation(&controller, &session);
            let published = Arc::new(Mutex::new(Vec::<SessionStateChange>::new()));
            let sink = Arc::clone(&published);
            controller
                .observe_state_changes(move |change| sink.lock().unwrap().push(change.clone()));
            let incoming = snapshot(invalid, mixed);
            let native = receipt("original-call", "valid-part");
            let result = controller.record_native_observation(
                session.as_str(),
                "turn:input",
                "provider-session",
                &native.provider_turns,
                &[],
                &incoming.parts,
                &incoming.tool_invocation_bindings,
                None,
            );
            if result.is_ok() {
                accepted.push(accepted_case(&controller, &session, &id, invalid, mixed));
                continue;
            }
            assert_rejection(result.unwrap_err(), &session, invalid);
            assert_unbound(&directory, &session, &id);
            assert!(published.lock().unwrap().is_empty());
            let valid = thin_receipt("original-call", "valid-part");
            controller
                .record_native_observation(
                    session.as_str(),
                    "turn:input",
                    "provider-session",
                    &[],
                    &[],
                    &valid.parts,
                    &valid.tool_invocation_bindings,
                    None,
                )
                .unwrap();
            assert_eq!(published.lock().unwrap().len(), 1);
            assert_eq!(
                controller
                    .interaction_for_source(&session, &id)
                    .unwrap()
                    .unwrap()
                    .source_anchor
                    .unwrap()
                    .after_part_id,
                "valid-part"
            );
        }
    }
    assert!(
        accepted.is_empty(),
        "Rejected facts were accepted: {accepted:?}"
    );
}

#[test]
fn attribution_rejection_full_history_unknown_and_foreign_receipts_are_atomic() {
    let mut accepted = Vec::new();
    for invalid in ["unknown-call", "foreign-call"] {
        for mixed in [false, true] {
            let (directory, controller, _guard, session) = fixture();
            let id = submit(&controller, &session);
            foreign_invocation(&controller, &session);
            let before = controller.history_messages(session.as_str()).unwrap().0;
            let result = controller
                .project_history_inputs(&session, vec![replay(snapshot(invalid, mixed))])
                .and_then(|projected| {
                    controller.finish_projected_history_load(session.as_str(), projected)
                });
            if result.is_ok() {
                accepted.push(accepted_case(&controller, &session, &id, invalid, mixed));
                continue;
            }
            assert_rejection(result.unwrap_err(), &session, invalid);
            assert_unbound(&directory, &session, &id);
            assert_eq!(
                controller.history_messages(session.as_str()).unwrap().0,
                before
            );
        }
    }
    assert!(
        accepted.is_empty(),
        "Rejected facts were accepted: {accepted:?}"
    );
}

#[test]
fn attribution_rejection_paginated_history_unknown_and_foreign_receipts_are_atomic() {
    let mut accepted = Vec::new();
    for invalid in ["unknown-call", "foreign-call"] {
        for mixed in [false, true] {
            let (directory, controller, guard, session) = fixture();
            let id = submit(&controller, &session);
            foreign_invocation(&controller, &session);
            drop(guard);
            {
                let mut store = controller.lock_session(&session).unwrap();
                let mut next = store.clone();
                next.record_provider_session(&session, "provider-session".into(), "/work".into())
                    .unwrap();
                store.persist(next).unwrap();
            }
            let request = controller
                .begin_native_history_page(
                    session.as_str(),
                    "provider-session",
                    "/work",
                    None,
                    2,
                    false,
                )
                .unwrap()
                .unwrap();
            let before = controller.history_messages(session.as_str()).unwrap().0;
            let result = controller.finish_native_history_page(
                session.as_str(),
                AgentNativeHistoryPage {
                    request,
                    messages: vec![replay(snapshot(invalid, mixed))],
                    native_tool_bindings: Vec::new(),
                    next_cursor: None,
                    backwards_cursor: None,
                    has_earlier: false,
                    range_complete: true,
                },
            );
            if result.is_ok() {
                accepted.push(accepted_case(&controller, &session, &id, invalid, mixed));
                continue;
            }
            assert_rejection(result.unwrap_err(), &session, invalid);
            assert_unbound(&directory, &session, &id);
            assert_eq!(
                controller.history_messages(session.as_str()).unwrap().0,
                before
            );
        }
    }
    assert!(
        accepted.is_empty(),
        "Rejected facts were accepted: {accepted:?}"
    );
}

#[test]
fn attribution_rejection_stream_does_not_publish_or_checkpoint_a_mixed_batch() {
    let (directory, controller, _guard, session) = fixture();
    let id = submit(&controller, &session);
    {
        let mut store = controller.lock_session(&session).unwrap();
        let mut next = store.clone();
        next.record_provider_session(&session, "provider-session".into(), "/work".into())
            .unwrap();
        store.persist(next).unwrap();
    }
    let before = controller.history_messages(session.as_str()).unwrap().0;
    let error = controller
        .update_stream(
            session.as_str(),
            &snapshot("unknown-call", true),
            AcpSessionUpdateEffect::VisibleChanged.with_native_change(true),
        )
        .unwrap_err();
    assert_rejection(error, &session, "unknown-call");
    assert_unbound(&directory, &session, &id);
    assert_eq!(
        controller.history_messages(session.as_str()).unwrap().0,
        before
    );
}
