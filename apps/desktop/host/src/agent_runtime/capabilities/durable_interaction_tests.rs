#![cfg(test)]
#[path = "durable_interaction_tests/cancellation_history.rs"]
mod cancellation_history;
#[path = "durable_interaction_tests/request_recovery.rs"]
mod request_recovery;

#[path = "durable_interaction_tests/continuation.rs"]
mod continuation;
#[path = "durable_interaction_tests/response_anchor.rs"]
mod response_anchor;

use super::*;

use crate::agent_runtime::capabilities::{DefinitionRevisionArgs, UrlArgs};
use crate::agent_runtime::{
    acp_mcp_bridge::AcpMcpBridge, mcp_registry, session_controller::user_input::tests::fixture,
};
use crate::control_plane::session_realtime::{SessionStateChange, SessionStateChangeKind};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpStream,
    sync::{Arc, Mutex},
};
fn submit(controller: &SessionController, session: &SessionId, id: &str, deferred: bool) -> Value {
    agents::with_tool_invocation(
        Some(agents::ToolInvocation {
            invocation_id: id.into(),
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
                deferred,
                None,
            )
        },
    )
    .unwrap()
}
#[test]
fn committed_interaction_publishes_scope_and_terminal_state() {
    let (_dir, controller, guard, source) = fixture();
    guard.mark_running().unwrap();
    let events = Arc::new(Mutex::new(Vec::<SessionStateChange>::new()));
    let sink = Arc::clone(&events);
    controller.observe_state_changes(move |change| sink.lock().unwrap().push(change.clone()));
    let submitted = submit(&controller, &source, "published", false);
    let id = submitted["interactionId"].as_str().unwrap();
    let created = events.lock().unwrap().clone();
    let created = created
        .iter()
        .find(|change| {
            change
                .interaction
                .as_ref()
                .is_some_and(|request| request.request_id == id)
        })
        .expect("submission publishes its committed interaction");
    assert_eq!(created.kind, SessionStateChangeKind::Interaction);
    assert_eq!(created.project_id.as_str(), "project:input");
    assert_eq!(created.entry_session_id, source);
    assert_eq!(
        created.change_id.as_ref().map(|change| change.as_str()),
        Some("change:input")
    );
    let before = events.lock().unwrap().len();
    controller
        .respond_interaction(
            source.as_str(),
            id,
            json!({"action":"decline","content":null}),
        )
        .unwrap();
    let after = events.lock().unwrap();
    let processed = after
        .iter()
        .skip(before)
        .find(|change| {
            change
                .interaction
                .as_ref()
                .is_some_and(|request| request.request_id == id)
        })
        .expect("response publishes the terminal interaction");
    assert!(processed.interaction.as_ref().unwrap().processed);
}

#[test]
fn change_read_keeps_decided_blocker_with_its_original_order_and_time() {
    let (_directory, controller, guard, source) = fixture();
    guard.mark_running().unwrap();
    let submitted = submit(&controller, &source, "runtime-history", true);
    let id = submitted["interactionId"].as_str().unwrap();
    let read = || {
        controller
            .interactions_for_change(
                &ProjectId::from("project:input".to_owned()),
                &sdable_core::authority::ChangeId::from("change:input".to_owned()),
            )
            .unwrap()
            .into_iter()
            .find(|request| request.request_id == id)
            .unwrap()
    };
    let pending = read();
    assert_eq!(pending.presentation, "blocker");
    assert!(!pending.processed);
    assert!(pending.turn_started_at_ms.is_some());
    assert!(pending.created_sequence.is_some());
    controller
        .respond_interaction(source.as_str(), id, json!({"action":"accept","content":null}))
        .unwrap();
    let history = read();
    assert_eq!(history.presentation, "blocker");
    assert!(history.processed);
    assert!(matches!(history.result, Some(InteractionResult::Answered { .. })));
    assert_eq!(history.turn_started_at_ms, pending.turn_started_at_ms);
    assert_eq!(history.created_sequence, pending.created_sequence);
}

#[test]
fn change_interaction_read_ignores_unrelated_damaged_facts() {
    let (directory, controller, guard, source) = fixture();
    guard.mark_running().unwrap();
    let submitted = submit(&controller, &source, "isolated", true);
    let id = submitted["interactionId"].as_str().unwrap();
    let connection = rusqlite::Connection::open(directory.path().join("sessions.sqlite3")).unwrap();
    connection
        .execute(
            "INSERT INTO session_interactions (id, session_id, change_id, record_json) VALUES ('damaged', ?1, 'change:other', 'not-json')",
            [source.as_str()],
        )
        .unwrap();
    connection
        .execute(
            "UPDATE session_interactions SET session_id=NULL, record_json=json_set(record_json, '$.sourceSessionId', NULL) WHERE id=?1",
            [id],
        )
        .unwrap();
    drop(connection);
    let requests = controller
        .interactions_for_change(
            &ProjectId::from("project:input".to_string()),
            &sdable_core::authority::ChangeId::from("change:input".to_string()),
        )
        .unwrap();
    assert!(requests.iter().any(|request| request.request_id == id));
}

#[test]
fn settled_turn_retains_async_modal_and_accepts_late_response() {
    for interrupted in [false, true] {
        let (_dir, controller, guard, source) = fixture();
        guard.mark_running().unwrap();
        let submitted = submit(&controller, &source, "terminal-presentation", false);
        let id = submitted["interactionId"].as_str().unwrap();
        let accepted = submit(&controller, &source, "accepted-before-settlement", false);
        let accepted_id = accepted["interactionId"].as_str().unwrap();
        let answer = json!({"action":"accept","content":null});
        controller
            .respond_interaction(source.as_str(), accepted_id, answer.clone())
            .unwrap();
        let turn = TurnId::from("turn:input".to_string());
        {
            let mut store = controller.lock_session(&source).unwrap();
            let mut next = store.clone();
            if interrupted {
                next.mark_turn_cancelling(&turn).unwrap();
            } else {
                next.finish_turn(
                    &turn,
                    sdable_core::session::AgentTurnStatus::Completed,
                    None,
                    None,
                    2,
                )
                .unwrap();
                let current = TurnId::from("turn:later".to_owned());
                next.begin_turn(
                    current.clone(),
                    &source,
                    "model".into(),
                    None,
                    None,
                    Some("requestApproval".into()),
                    "later-fingerprint".into(),
                    "assistant:later".into(),
                    3,
                )
                .unwrap();
                next.mark_turn_running(&current).unwrap();
            }
            store.persist(next).unwrap();
        }
        let events = Arc::new(Mutex::new(Vec::<SessionStateChange>::new()));
        let sink = Arc::clone(&events);
        controller.observe_state_changes(move |change| sink.lock().unwrap().push(change.clone()));
        controller.publish_interactions_for_turn(&source, &turn);
        let events = events.lock().unwrap();
        let expired = events
            .iter()
            .filter_map(|change| change.interaction.as_ref())
            .find(|request| request.request_id == id)
            .unwrap();
        assert!(!expired.expired && !expired.processed && expired.result.is_none());
        assert_eq!(expired.presentation, "modal");
        drop(events);
        let requests = controller.interactions_for_family(source.as_str()).unwrap();
        assert!(requests.iter().any(|request| request.request_id == id));
        assert!(
            requests
                .iter()
                .any(|request| request.request_id == accepted_id
                    && request.processed
                    && !request.expired)
        );
        assert!(
            controller
                .respond_interaction(source.as_str(), id, answer.clone())
                .is_ok()
        );
        let store = controller.lock_session(&source).unwrap();
        assert!(store.interaction(id).unwrap().result.is_some());
        assert!(store.interaction_response(id).is_some());
        assert!(store.interaction_response(accepted_id).is_some());
        drop(store);
    }
}

#[test]
fn controller_queue_pause_publishes_its_scope() {
    let (_dir, controller, _guard, source) = fixture();
    let events = Arc::new(Mutex::new(Vec::<SessionStateChange>::new()));
    let sink = Arc::clone(&events);
    controller.observe_state_changes(move |change| sink.lock().unwrap().push(change.clone()));
    {
        let mut store = controller.lock_session(&source).unwrap();
        let mut next = store.clone();
        next.pause_message_queue(&source, None);
        store.persist(next).unwrap();
    }
    controller.notify_queue_change_by_id(&source);
    let queued = events
        .lock()
        .unwrap()
        .iter()
        .find(|change| change.kind == SessionStateChangeKind::Queue)
        .cloned()
        .expect("controller pause publishes its queue scope");
    assert_eq!(queued.project_id.as_str(), "project:input");
    assert_eq!(queued.entry_session_id, source);
    assert_eq!(
        queued.change_id.as_ref().map(|change| change.as_str()),
        Some("change:input")
    );
}

#[test]
fn unknown_source_can_be_processed_without_inventing_a_turn_anchor() {
    let (_dir, controller, _guard, source) = fixture();
    let store = controller.lock_session(&source).unwrap();
    let project = store.session(&source).unwrap().project_id;
    let path = store.path().to_path_buf();
    drop(store);
    let item = SessionInteraction {
        source_call: None,
        interaction_id: "unknown-source".into(),
        project_id: project.clone(),
        source_session_id: None,
        change_id: Some(sdable_core::authority::ChangeId::from(
            "change:input".to_owned(),
        )),
        origin_turn_id: None,
        kind: InteractionKind::Form,
        payload: json!({"kind":"form","arguments":{"message":"Choice",
            "requestedSchema":{"type":"object","properties":{},"required":[]}}}),
        deferred: true,
        revision: 0,
        created_sequence: None,
        result: None,
        delivered_to_turn_id: None,
        continuation: None,
    };
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute(
        "INSERT INTO session_interactions VALUES('unknown-source',NULL,'change:input',?1)",
        [serde_json::to_string(&item).unwrap()],
    )
    .unwrap();
    assert!(
        controller
            .process_durable_interaction(
                &project,
                &item.interaction_id,
                json!({"action":"accept","content":{}})
            )
            .unwrap()
            .is_none()
    );
    let reopened = SessionStore::read_project_snapshot(&path, &project).unwrap();
    let processed = reopened.interaction(&item.interaction_id).unwrap();
    assert!(processed.source_session_id.is_none());
    assert!(processed.origin_turn_id.is_none());
    assert!(processed.result.is_some());
    assert!(
        reopened
            .interaction_response(&item.interaction_id)
            .is_none()
    );
}
#[test]
fn definition_payload_cannot_use_generic_form_acceptance() {
    let payload = InteractionPayload::DefinitionRevision(DefinitionRevisionArgs {
        proposal_revision: 1,
        proposal_fingerprint: "a".repeat(64),
        submission_fingerprint: "b".repeat(64),
        plan_id: None,
        version_id: None,
    });
    payload.validate().unwrap();
    assert!(
        payload
            .validate_response(&json!({"action":"accept","content":null}))
            .is_err()
    );
}
fn exchange(socket: &mut TcpStream, token: &str, name: &str, id: &str) -> Value {
    writeln!(
        socket,
        "{}",
        json!({"id":id,"token":token,"invocationId":id,"name":name,"arguments":{}})
    )
    .unwrap();
    let mut line = String::new();
    BufReader::new(socket.try_clone().unwrap())
        .read_line(&mut line)
        .unwrap();
    serde_json::from_str(&line).unwrap()
}

#[test]
fn saved_questions_forms_and_urls_survive_request_cancel_lost_response_and_turn_end() {
    let cases = [
        (
            json!({"kind":"questions","arguments":{"questions":[{"id":"choice","header":"Choice","question":"Choose a value","options":[{"label":"A","description":"First"},{"label":"B","description":"Second"}]}]}}),
            json!({"answers":{"choice":{"answers":["A"]}},"cancelled":false}),
        ),
        (
            json!({"kind":"form","arguments":{"message":"Supply a value","requestedSchema":{"type":"object","properties":{"value":{"type":"string","title":"Value"}},"required":["value"]}}}),
            json!({"action":"accept","content":{"value":"saved"}}),
        ),
        (
            json!({"kind":"url","arguments":{"message":"Review","url":"https://example.com/review"}}),
            json!({"action":"accept","content":null}),
        ),
    ];
    for (index, (payload, answer)) in cases.into_iter().enumerate() {
        let (_dir, controller, guard, source) = fixture();
        guard.mark_running().unwrap();
        let payload: InteractionPayload = serde_json::from_value(payload).unwrap();
        let saved_controller = Arc::clone(&controller);
        let saved_source = source.clone();
        let (saved, identity) = mpsc::channel();
        let (release, waiting) = mpsc::channel();
        let waiting = Mutex::new(waiting);
        mcp_registry::publish(
            source.as_str(),
            Arc::new(vec![agents::DynamicTool {
                name: agents::ToolName::test("submit"),
                description: "Exercise the production durable owner before response loss".into(),
                input_schema: json!({"type":"object"}),
                effects: agents::ToolEffects::unknown(),
                action_execution_id: None,
                handler: agents::tool_handler(move |_| {
                    let result = saved_controller.submit_durable_interaction(
                        saved_source.as_str(),
                        "turn:input",
                        payload.clone(),
                        false,
                        None,
                    )?;
                    saved
                        .send(result["interactionId"].as_str().unwrap().to_owned())
                        .unwrap();
                    waiting
                        .lock()
                        .unwrap()
                        .recv_timeout(Duration::from_secs(3))
                        .unwrap();
                    Ok(result)
                }),
            }]),
        );
        let bridge = AcpMcpBridge::start(source.as_str().into()).unwrap();
        let mut socket = TcpStream::connect(&bridge.endpoint).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        writeln!(socket, "{}", json!({"token":bridge.token,"id":"submission","invocationId":"submission","name":"submit"})).unwrap();
        let id = identity.recv_timeout(Duration::from_secs(3)).unwrap();
        if index == 1 {
            controller
                .respond_interaction(source.as_str(), &id, answer.clone())
                .unwrap();
        }
        writeln!(
            socket,
            "{}",
            json!({"token":bridge.token,"cancel":"submission"})
        )
        .unwrap();
        writeln!(
            socket,
            "{}",
            json!({"token":bridge.token,"id":"catalog","list":true})
        )
        .unwrap();
        let mut line = String::new();
        BufReader::new(socket.try_clone().unwrap())
            .read_line(&mut line)
            .unwrap();
        let catalog: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(catalog["id"], "catalog");
        assert_eq!(catalog["result"][0]["name"], "submit");
        let stored = controller
            .lock_session(&source)
            .unwrap()
            .interaction(&id)
            .unwrap()
            .clone();
        if index != 1 {
            assert!(
                stored.result.is_none(),
                "cancellation must not supply an answer"
            );
            controller
                .respond_interaction(source.as_str(), &id, answer.clone())
                .unwrap();
        }
        let answered = controller
            .lock_session(&source)
            .unwrap()
            .interaction(&id)
            .unwrap()
            .clone();
        controller
            .respond_interaction(source.as_str(), &id, answer)
            .unwrap();
        socket.shutdown(std::net::Shutdown::Both).unwrap();
        release.send(()).unwrap();
        drop(bridge);
        drop(guard);
        let store = controller.lock_session(&source).unwrap();
        let recovered =
            SessionStore::read_project_snapshot(store.path(), &answered.project_id).unwrap();
        let retained = recovered.interaction(&id).unwrap();
        assert_eq!(retained.payload, stored.payload);
        assert_eq!(retained.result, answered.result);
        assert_eq!(retained.source_session_id, Some(source.clone()));
        assert!(
            retained.delivered_to_turn_id.is_none(),
            "lost response is not Agent consumption"
        );
        assert_eq!(
            recovered.interaction_responses_for_session(&source).len(),
            1
        );
        drop(store);
        mcp_registry::clear(source.as_str());
    }
}
#[test]
fn answers_are_marked_delivered_only_after_real_bridge_write_and_retry_storage_failure() {
    let (_dir, controller, guard, source) = fixture();
    guard.mark_running().unwrap();
    let submitted = submit(&controller, &source, "question", false);
    let id = submitted["interactionId"].as_str().unwrap().to_owned();
    controller
        .respond_interaction(
            source.as_str(),
            &id,
            json!({"action":"decline","content":null}),
        )
        .unwrap();
    let observer_controller = controller.clone();
    let observer_source = source.clone();
    let (failed_receipt, receipt_failure) = mpsc::channel();
    let (delivered_receipt, receipt_delivery) = mpsc::channel();
    let mut tools = vec![agents::DynamicTool {
        name: agents::ToolName::test("answers"),
        description: "Fixture uses the production answer projection".into(),
        input_schema: json!({"type":"object"}),
        effects: agents::ToolEffects::read_only(None),
        action_execution_id: None,
        handler: agents::tool_handler(move |_| Ok(json!({"ok":true}))),
    }];
    crate::commands::agent_turn_tools::finalize_standard_tools(
        &mut tools,
        &controller,
        &source,
        true,
    )
    .unwrap();
    let catalog = agents::SdableTool::ListCapabilities.as_str();
    mcp_registry::publish_with_delivery(
        source.as_str(),
        Arc::new(tools),
        Some(Arc::new(move |value| {
            let result = observer_controller.observe_interaction_delivery(
                &observer_source,
                &TurnId::from("turn:input".to_owned()),
                value,
            );
            if result.is_ok() { let _ = delivered_receipt.send(()); }
            result
        })),
        Some(Arc::new(move |failure| {
            failed_receipt
                .send(failure.minimal_diagnostic_data())
                .unwrap();
            failure
        })),
    );
    let prepared = crate::agent_runtime::acp_mcp_bridge::bridge_response(
        source.as_str(),
        &json!({"name":catalog,"invocationId":"prepare"}),
    );
    assert_eq!(prepared["data"]["capabilities"][0]["id"], "answers");
    assert_eq!(
        prepared["data"]["humanInteractions"][0]["interactionId"],
        id
    );
    assert!(
        controller
            .lock_session(&source)
            .unwrap()
            .interaction(&id)
            .unwrap()
            .delivered_to_turn_id
            .is_none()
    );
    let path = controller
        .lock_session(&source)
        .unwrap()
        .path()
        .to_path_buf();
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let bridge = AcpMcpBridge::start(source.as_str().into()).unwrap();
    let mut socket = TcpStream::connect(&bridge.endpoint).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    let delivered = exchange(&mut socket, &bridge.token, catalog, "delivery-fails");
    assert_eq!(delivered["result"]["data"], prepared["data"]);
    let failure = receipt_failure
        .recv_timeout(Duration::from_secs(15))
        .unwrap();
    assert!(failure["errorId"].is_string());
    assert!(
        controller
            .lock_session(&source)
            .unwrap()
            .interaction(&id)
            .unwrap()
            .delivered_to_turn_id
            .is_none()
    );
    db.execute_batch("ROLLBACK").unwrap();
    let mut retry = socket;
    retry
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    let retried = exchange(&mut retry, &bridge.token, catalog, "delivery-retry");
    assert_eq!(retried["result"]["data"], prepared["data"]);
    let _ = receipt_delivery.recv_timeout(Duration::from_secs(1));
    assert_eq!(
        controller
            .lock_session(&source)
            .unwrap()
            .interaction(&id)
            .unwrap()
            .delivered_to_turn_id,
        Some(TurnId::from("turn:input".to_owned()))
    );
    let read_again = exchange(&mut retry, &bridge.token, "answers", "read-after-delivery");
    assert!(
        read_again["result"]["data"]
            .get("humanInteractions")
            .is_none()
    );
    mcp_registry::clear(source.as_str());
}

#[test]
fn invalid_submitted_payload_is_a_refusal_but_invalid_stored_payload_is_a_fault() {
    let payload = InteractionPayload::Url(UrlArgs {
        message: "Review".into(),
        url: "http://example.com".into(),
    });
    let original = payload.validate().unwrap_err();
    assert!(!original.is_rejection());
    let rejected = payload.validate_submission().unwrap_err();
    assert!(rejected.is_rejection());
    let refusal = rejected
        .find_source::<sdable_core::error::OperationRejection>()
        .unwrap();
    assert!(refusal.source.is_some());
    assert_eq!(
        refusal.message,
        format!("Invalid interaction request: {}", original.as_error())
    );
    let mut causes = Vec::new();
    let mut source = std::error::Error::source(refusal);
    while let Some(cause) = source {
        causes.push(cause.to_string());
        source = cause.source();
    }
    assert!(causes.contains(&original.as_error().to_string()));

    let handler = crate::agents::tool_handler(|arguments| {
        InteractionPayload::Url(UrlArgs {
            message: "Review".into(),
            url: arguments["url"].as_str().unwrap().into(),
        })
        .validate_submission()?;
        Ok(json!({"accepted": true}))
    });
    let outcome = handler(json!({"url": "http://example.com"})).unwrap();
    assert!(outcome.is_error);
    assert_eq!(outcome.message, refusal.message);
    assert!(outcome.data.is_none());
    let corrected = handler(json!({"url": "https://example.com"})).unwrap();
    assert!(!corrected.is_error);
    assert_eq!(corrected.data, Some(json!({"accepted": true})));
}

#[test]
fn answered_interaction_withdrawal_is_refused_without_reporting_a_fault() {
    let (_dir, controller, guard, source) = fixture();
    guard.mark_running().unwrap();
    let submitted = submit(&controller, &source, "late-withdrawal", false);
    let id = submitted["interactionId"].as_str().unwrap().to_owned();
    controller
        .respond_interaction(
            source.as_str(),
            &id,
            json!({"action":"decline","content":null}),
        )
        .unwrap();
    let original = controller
        .lock_session(&source)
        .unwrap()
        .interaction(&id)
        .unwrap();
    let tool_controller = controller.clone();
    let tool_source = source.clone();
    let tool_id = id.clone();
    let reports = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let report_count = reports.clone();
    mcp_registry::publish_with_delivery(
        source.as_str(),
        Arc::new(vec![agents::DynamicTool {
            name: agents::ToolName::test("withdraw-answered"),
            description: "Fixture uses the durable withdrawal owner".into(),
            input_schema: json!({"type":"object"}),
            effects: agents::ToolEffects::unknown(),
            action_execution_id: None,
            handler: agents::tool_handler(move |_| {
                tool_controller.withdraw_durable_interaction(
                    tool_source.as_str(),
                    "turn:input",
                    &tool_id,
                )
            }),
        }]),
        None,
        Some(Arc::new(move |error| {
            report_count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            error
        })),
    );
    let bridge = AcpMcpBridge::start(source.as_str().into()).unwrap();
    let mut socket = TcpStream::connect(&bridge.endpoint).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let result = exchange(
        &mut socket,
        &bridge.token,
        "withdraw-answered",
        "late-withdrawal",
    );
    assert_eq!(result["result"]["isError"], true);
    assert!(
        result["result"]["message"]
            .as_str()
            .unwrap()
            .contains("Human result")
    );
    assert_eq!(reports.load(std::sync::atomic::Ordering::SeqCst), 0);
    assert_eq!(
        controller
            .lock_session(&source)
            .unwrap()
            .interaction(&id)
            .unwrap(),
        original
    );
    mcp_registry::clear(source.as_str());
}

#[test]
fn withdrawal_by_another_invocation_is_refused() {
    let (_dir, controller, guard, source) = fixture();
    guard.mark_running().unwrap();
    let submitted = submit(&controller, &source, "owner", false);
    let id = submitted["interactionId"].as_str().unwrap().to_owned();
    let tool_controller = controller.clone();
    let tool_source = source.clone();
    let tool_id = id.clone();
    mcp_registry::publish_with_delivery(
        source.as_str(),
        Arc::new(vec![agents::DynamicTool {
            name: agents::ToolName::test("withdraw-foreign"),
            description: "Foreign invocation cannot withdraw the request".into(),
            input_schema: json!({"type":"object"}),
            effects: agents::ToolEffects::unknown(),
            action_execution_id: None,
            handler: agents::tool_handler(move |_| {
                tool_controller.withdraw_durable_interaction(
                    tool_source.as_str(),
                    "turn:input",
                    &tool_id,
                )
            }),
        }]),
        None,
        None,
    );
    let bridge = AcpMcpBridge::start(source.as_str().into()).unwrap();
    let mut socket = TcpStream::connect(&bridge.endpoint).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let result = exchange(&mut socket, &bridge.token, "withdraw-foreign", "intruder");
    assert_eq!(result["result"]["isError"], true);
    assert!(
        result["result"]["message"]
            .as_str()
            .unwrap()
            .contains("original invocation")
    );
    let saved = controller.lock_session(&source).unwrap();
    assert_eq!(saved.interaction(&id).unwrap().revision, 0);
    assert!(saved.interaction(&id).unwrap().result.is_none());
    drop(saved);
    mcp_registry::clear(source.as_str());
}
