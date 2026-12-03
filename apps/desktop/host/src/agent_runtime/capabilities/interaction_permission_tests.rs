#![cfg(test)]
use super::*;
use crate::agent_runtime::capabilities::interaction_event;
use crate::agent_runtime::session_controller::user_input::tests::fixture;
use sdable_core::session::InteractionResponseValue;

impl SessionController {
    pub(in crate::agent_runtime) fn register_permission_for_test(
        self: &Arc<Self>,
        session_id: &str,
        turn_id: &str,
        request: agents::AgentPermissionRequest,
        respond: agents::AgentPermissionResponder,
    ) -> Result<agents::AgentPermissionCancellation, ErrorInput> {
        self.register_permission(session_id, turn_id, request, respond, Arc::new(|| {}))
    }
}

fn native_request(id: &str) -> agents::AgentPermissionRequest {
    serde_json::from_value(json!({
        "toolCall":{"toolCallId":id,"title":"Write requested report", "kind":"execute",
            "rawInput":{"command":"write-report", "cwd":"/fixture", "reason":"Requested report"},
            "content":[{"type":"text", "text":"Write the requested report"}], "_meta":{"origin":"tool"}},
        "_meta":{"origin":"request"},
        "options":[
            {"optionId":"turn", "name":"Allow for this Turn", "kind":"allow_once"},
            {"optionId":"session", "name":"Allow for this Session", "kind":"allow_once"},
            {"optionId":"reject", "name":"Decline", "kind":"reject_once"}
        ]
    }))
    .unwrap()
}
fn register(
    controller: &Arc<SessionController>,
    session: &SessionId,
    id: &str,
    respond: agents::AgentPermissionResponder,
) -> agents::AgentPermissionCancellation {
    controller
        .register_permission(
            session.as_str(),
            "turn:input",
            native_request(id),
            respond,
            Arc::new(|| {}),
        )
        .unwrap()
}
fn first(controller: &SessionController, session: &SessionId) -> InteractionRequest {
    controller
        .pending_interaction_for_family(session.as_str(), None)
        .unwrap()
        .unwrap()
}

#[test]
fn native_decision_is_persisted_before_delivery_and_duplicates_never_resend() {
    let (_directory, controller, _guard, session) = fixture();
    let deliveries = Arc::new(AtomicU64::new(0));
    let observed = deliveries.clone();
    let durable = controller.clone();
    let owner = session.clone();
    let cancel = register(
        &controller,
        &session,
        "operation",
        Box::new(move |answer| {
            assert_eq!(
                answer,
                agents::AgentPermissionResponse::Selected {
                    option_id: "session".into()
                }
            );
            let facts = durable
                .lock_session(&owner)
                .unwrap()
                .interaction_responses_for_session(&owner);
            assert_eq!(facts.len(), 1, "record is durable before native callback");
            let InteractionResponseValue::Validated { request, response } = &facts[0].value else {
                panic!("live native answer")
            };
            assert_eq!(
                request["arguments"]["toolCall"]["rawInput"]["cwd"],
                "/fixture"
            );
            assert_eq!(
                response,
                &json!({"outcome":"selected","optionId":"session"})
            );
            observed.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
    );
    let request = first(&controller, &session);
    let projected = serde_json::to_value(&request).unwrap();
    assert_eq!(projected["sourceAgent"], "codex");
    assert_eq!(projected["sessionId"], session.as_str());
    assert_eq!(projected["turnId"], "turn:input");
    assert_eq!(
        projected["payload"]["arguments"]["toolCall"],
        native_request("operation").tool_call
    );
    assert_eq!(
        projected["payload"]["arguments"]["_meta"],
        json!({"origin":"request"})
    );
    let attention = controller.permission_attention().unwrap();
    assert_eq!(attention.len(), 1);
    assert_eq!(attention[0].request_id, request.request_id);
    assert_eq!(attention[0].parent_session_id, session.as_str());
    for bad in [
        json!({"outcome":"selected","optionId":"foreign"}),
        json!({"action":"accept","content":null}),
        json!({"outcome":"cancelled","optionId":"session"}),
    ] {
        assert!(
            controller
                .respond_interaction(session.as_str(), &request.request_id, bad)
                .is_err()
        );
        assert_eq!(first(&controller, &session).request_id, request.request_id);
    }
    assert!(
        controller
            .respond_interaction(
                "wrong-session",
                &request.request_id,
                json!({"outcome":"cancelled"})
            )
            .is_err()
    );
    let selected = json!({"outcome":"selected","optionId":"session"});
    let recorded = controller
        .respond_interaction(session.as_str(), &request.request_id, selected.clone())
        .unwrap();
    assert_eq!(
        controller
            .respond_interaction(session.as_str(), &request.request_id, selected)
            .unwrap(),
        recorded
    );
    assert!(
        controller
            .respond_interaction(
                session.as_str(),
                &request.request_id,
                json!({"outcome":"selected","optionId":"turn"})
            )
            .is_err()
    );
    assert_eq!(deliveries.load(Ordering::SeqCst), 1);
    assert!(controller.permission_attention().unwrap().is_empty());
    assert!(
        controller
            .pending_interaction_for_family(session.as_str(), Some(&request.request_id))
            .unwrap()
            .is_none()
    );
    assert!(
        controller
            .lock_session(&session)
            .unwrap()
            .interaction_response(&request.request_id)
            .is_some()
    );
    cancel();
}

#[test]
fn multiple_native_requests_keep_order_and_do_not_consume_each_others_options() {
    let (_directory, controller, _guard, session) = fixture();
    let (sent, received) = mpsc::channel();
    let one = sent.clone();
    let cancel_one = register(
        &controller,
        &session,
        "first",
        Box::new(move |answer| {
            one.send((1, answer)).unwrap();
            Ok(())
        }),
    );
    let cancel_two = register(
        &controller,
        &session,
        "second",
        Box::new(move |answer| {
            sent.send((2, answer)).unwrap();
            Ok(())
        }),
    );
    let first = first(&controller, &session);
    let attention = controller.permission_attention().unwrap();
    assert_eq!(attention.len(), 2);
    assert_eq!(attention[0].request_id, first.request_id);
    controller
        .respond_interaction(
            session.as_str(),
            &attention[1].request_id,
            json!({"outcome":"selected","optionId":"reject"}),
        )
        .unwrap();
    assert_eq!(
        received.recv().unwrap(),
        (
            2,
            agents::AgentPermissionResponse::Selected {
                option_id: "reject".into()
            }
        )
    );
    assert_eq!(
        controller.permission_attention().unwrap()[0].request_id,
        first.request_id
    );
    controller
        .respond_interaction(
            session.as_str(),
            &first.request_id,
            json!({"outcome":"cancelled"}),
        )
        .unwrap();
    assert_eq!(
        received.recv().unwrap(),
        (1, agents::AgentPermissionResponse::Cancelled)
    );
    {
        let store = controller.lock_session(&session).unwrap();
        for (id, outcome) in [
            (&first.request_id, "cancelled"),
            (&attention[1].request_id, "selected"),
        ] {
            let fact = store.interaction_response(id).unwrap();
            let event = interaction_event(&store, &fact).unwrap();
            let metadata: Value =
                serde_json::from_str(event.parts[0].arguments.as_deref().unwrap()).unwrap();
            assert_eq!(metadata["permissionOutcome"], outcome);
        }
    }
    assert!(controller.permission_attention().unwrap().is_empty());
    cancel_one();
    cancel_two();
}

#[test]
fn lifecycle_cancellation_removes_attention_without_inventing_a_human_fact() {
    for end_turn in [false, true] {
        let (_directory, controller, guard, session) = fixture();
        let (sent, received) = mpsc::channel();
        let cancel = register(
            &controller,
            &session,
            "cancel",
            Box::new(move |answer| {
                sent.send(answer).unwrap();
                Ok(())
            }),
        );
        let request = first(&controller, &session);
        if end_turn {
            drop(guard);
        } else {
            cancel();
        }
        assert_eq!(
            received.recv_timeout(Duration::from_secs(1)).unwrap(),
            agents::AgentPermissionResponse::Cancelled
        );
        assert!(controller.permission_attention().unwrap().is_empty());
        assert!(
            controller
                .respond_interaction(
                    session.as_str(),
                    &request.request_id,
                    json!({"outcome":"selected","optionId":"turn"})
                )
                .is_err()
        );
        assert!(
            controller
                .lock_session(&session)
                .unwrap()
                .interaction_responses_for_session(&session)
                .is_empty()
        );
    }
}

#[test]
fn storage_failure_retains_request_and_only_explicit_retry_delivers() {
    let (directory, controller, _guard, session) = fixture();
    let deliveries = Arc::new(AtomicU64::new(0));
    let observed = deliveries.clone();
    let _cancel = register(
        &controller,
        &session,
        "persist",
        Box::new(move |_| {
            observed.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
    );
    let request = first(&controller, &session);
    let db = rusqlite::Connection::open(directory.path().join("sessions.sqlite3")).unwrap();
    db.execute_batch("BEGIN IMMEDIATE;").unwrap();
    let answer = json!({"outcome":"selected","optionId":"turn"});
    assert!(
        controller
            .respond_interaction(session.as_str(), &request.request_id, answer.clone())
            .is_err()
    );
    assert_eq!(deliveries.load(Ordering::SeqCst), 0);
    assert!(
        controller
            .lock_session(&session)
            .unwrap()
            .interaction_response(&request.request_id)
            .is_none()
    );
    assert_eq!(controller.permission_attention().unwrap().len(), 1);
    db.execute_batch("ROLLBACK;").unwrap();
    controller
        .respond_interaction(session.as_str(), &request.request_id, answer)
        .unwrap();
    assert_eq!(deliveries.load(Ordering::SeqCst), 1);
}

#[test]
fn delivery_failure_preserves_answer_and_retries_return_the_same_error_without_resending() {
    let (_directory, controller, _guard, session) = fixture();
    let deliveries = Arc::new(AtomicU64::new(0));
    let observed = deliveries.clone();
    let failure: ErrorInput = ErrorScope::named("agentInteractionDelivery")
        .message("native pipe closed after recording")
        .into();
    let source = failure.clone();
    let _cancel = register(
        &controller,
        &session,
        "delivery",
        Box::new(move |_| {
            observed.fetch_add(1, Ordering::SeqCst);
            Err(source)
        }),
    );
    let request = first(&controller, &session);
    let answer = json!({"outcome":"selected","optionId":"turn"});
    let one = controller
        .respond_interaction(session.as_str(), &request.request_id, answer.clone())
        .unwrap_err();
    let two = controller
        .respond_interaction(session.as_str(), &request.request_id, answer)
        .unwrap_err();
    let diagnostics = |error| {
        ErrorScope::named("respond_agent_interaction")
            .capture(error)
            .diagnostic_data()
    };
    assert_eq!(diagnostics(one), diagnostics(two));
    assert_eq!(deliveries.load(Ordering::SeqCst), 1);
    assert!(
        controller
            .lock_session(&session)
            .unwrap()
            .interaction_response(&request.request_id)
            .is_some()
    );
    assert!(controller.permission_attention().unwrap().is_empty());
}

#[test]
fn native_permission_source_is_fixed_before_later_output() {
    let (_directory, controller, guard, session) = fixture();
    guard.mark_running().unwrap();
    controller
        .mark_session_turn_dispatched(session.as_str())
        .unwrap();
    let _cancel = register(&controller, &session, "native-source", Box::new(|_| Ok(())));
    let request = first(&controller, &session);
    controller.update_snapshot(session.as_str(), &agents::AgentTurnSnapshot {
        acp_message_parts: Default::default(),
        provider_duration_ms: None,
                provider_turns: Vec::new(),
                native_tool_bindings: Vec::new(),
        tool_invocation_bindings: Vec::new(),
        context_preparation: None,
        internal_retry: None,
        parts: vec![serde_json::from_value(json!({"id":"later-unrelated", "kind":"text", "text":"later", "status":"complete"})).unwrap()],
    }).unwrap();
    controller
        .respond_interaction(
            session.as_str(),
            &request.request_id,
            json!({"outcome":"selected", "optionId":"reject"}),
        )
        .unwrap();
    let fact = controller
        .lock_session(&session)
        .unwrap()
        .interaction_response(&request.request_id)
        .unwrap();
    assert_eq!(fact.assistant_event_id.as_deref(), Some("assistant:input"));
    assert_eq!(fact.after_part_id.as_deref(), Some("native-source"));
}
