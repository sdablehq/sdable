#![cfg(test)]
use super::*;
use std::{net::Shutdown, sync::Barrier};

pub(super) fn cases() -> [(InteractionPayload, Value, Value); 3] {
    [
        (
            json!({"kind":"questions","arguments":{"questions":[{"id":"choice","header":"Choice","question":"Choose a value","options":[{"label":"A"},{"label":"B"}]}]}}),
            json!({"answers":{"choice":{"answers":["A"]}},"cancelled":false}),
            json!({"answers":{"choice":{"answers":["B"]}},"cancelled":false}),
        ),
        (
            json!({"kind":"form","arguments":{"message":"Supply a value","requestedSchema":{"type":"object","properties":{"value":{"type":"string","title":"Value"}},"required":["value"]}}}),
            json!({"action":"accept","content":{"value":"first"}}),
            json!({"action":"accept","content":{"value":"second"}}),
        ),
        (
            json!({"kind":"url","arguments":{"message":"Review","url":"https://example.com/review"}}),
            json!({"action":"accept","content":null}),
            json!({"action":"decline","content":null}),
        ),
    ]
    .map(|(payload, answer, conflict)| (serde_json::from_value(payload).unwrap(), answer, conflict))
}

fn production_tool(
    controller: &Arc<SessionController>,
    source: &SessionId,
    payload: &InteractionPayload,
) -> agents::DynamicTool {
    let controller = Arc::clone(controller);
    let source = source.as_str().to_owned();
    match payload {
        InteractionPayload::Questions(_) => {
            crate::commands::agent_user_input::tool(controller, source, "turn:input".into())
        }
        InteractionPayload::Form(_) => {
            crate::commands::agent_interaction::tool(controller, source, "turn:input".into(), true)
        }
        InteractionPayload::Url(_) => {
            crate::commands::agent_interaction::tool(controller, source, "turn:input".into(), false)
        }
        _ => unreachable!("this test family covers durable Questions, Form and URL"),
    }
}

fn answer_tool(controller: &Arc<SessionController>, source: &SessionId) -> agents::DynamicTool {
    let controller = Arc::clone(controller);
    let source = source.clone();
    agents::DynamicTool {
        name: agents::ToolName::test("read_saved_answers"),
        description: "Read through the production durable answer projection".into(),
        input_schema: json!({"type":"object"}),
        effects: agents::ToolEffects::read_only(None),
        action_execution_id: None,
        handler: agents::tool_handler(move |_| {
            Ok(json!({"humanInteractions":controller.interaction_answers(&source)?}))
        }),
    }
}

fn connect(bridge: &AcpMcpBridge) -> (TcpStream, BufReader<TcpStream>) {
    let socket = TcpStream::connect(&bridge.endpoint).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let reader = BufReader::new(socket.try_clone().unwrap());
    (socket, reader)
}

fn exchange_frame(
    socket: &mut TcpStream,
    reader: &mut BufReader<TcpStream>,
    frame: Value,
) -> Value {
    writeln!(socket, "{frame}").unwrap();
    let mut line = String::new();
    assert!(reader.read_line(&mut line).unwrap() > 0);
    let response: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(response["id"], frame["id"]);
    response
}

fn submit_immediately(
    socket: &mut TcpStream,
    reader: &mut BufReader<TcpStream>,
    bridge: &AcpMcpBridge,
    tool: &agents::DynamicTool,
    payload: &InteractionPayload,
    deferred: bool,
) -> String {
    let mut arguments = serde_json::to_value(payload).unwrap()["arguments"].take();
    if deferred {
        arguments["deferred"] = json!(true);
    }
    let response = exchange_frame(
        socket,
        reader,
        json!({
            "token":bridge.token,"id":"submit","invocationId":"submit",
            "name":tool.name.as_str(),"arguments":arguments
        }),
    );
    assert_eq!(response["result"]["isError"], false, "{response}");
    assert_eq!(response["result"]["data"]["status"], "submitted");
    response["result"]["data"]["interactionId"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn readback(controller: &SessionController, source: &SessionId) -> SessionStore {
    let store = controller.lock_session(source).unwrap();
    let project = store.session(source).unwrap().project_id;
    SessionStore::read_project_snapshot(store.path(), &project).unwrap()
}

#[test]
fn declining_or_cancelling_a_blocker_does_not_request_continuation() {
    let (_dir, controller, guard, source) = fixture();
    guard.mark_running().unwrap();
    for action in ["decline", "cancel"] {
        let submitted = submit(&controller, &source, action, true);
        let id = submitted["interactionId"].as_str().unwrap();
        controller
            .respond_interaction(source.as_str(), id, json!({"action":action,"content":null}))
            .unwrap();
        let saved = readback(&controller, &source).interaction(id).unwrap();
        assert!(saved.result.is_some() && saved.continuation.is_none());
    }
}

#[test]
fn questions_return_immediately_and_unanswered_request_allows_same_connection_queries() {
    let (_dir, controller, guard, source) = fixture();
    guard.mark_running().unwrap();
    let (payload, _, _) = cases().into_iter().next().unwrap();
    let tool = production_tool(&controller, &source, &payload);
    let name = tool.name.to_string();
    mcp_registry::publish(
        source.as_str(),
        Arc::new(vec![tool.clone(), answer_tool(&controller, &source)]),
    );
    let bridge = AcpMcpBridge::start(source.as_str().into()).unwrap();
    let (mut socket, mut reader) = connect(&bridge);
    let id = submit_immediately(&mut socket, &mut reader, &bridge, &tool, &payload, false);
    let catalog = exchange_frame(
        &mut socket,
        &mut reader,
        json!({"token":bridge.token,"id":"catalog","list":true}),
    );
    assert!(
        catalog["result"]
            .as_array()
            .unwrap()
            .iter()
            .any(|tool| tool["name"] == name)
    );
    let query = exchange_frame(
        &mut socket,
        &mut reader,
        json!({
            "token":bridge.token,"id":"query","invocationId":"query","name":"read_saved_answers","arguments":{}
        }),
    );
    assert_eq!(query["result"]["isError"], false);
    assert_eq!(query["result"]["data"]["humanInteractions"], json!([]));
    let stored = readback(&controller, &source);
    let request = stored.interaction(&id).unwrap();
    assert_eq!(request.payload, serde_json::to_value(payload).unwrap());
    assert!(request.result.is_none());
    assert_eq!(request.revision, 0);
    assert!(stored.interaction_response(&id).is_none());
    assert_eq!(
        controller
            .pending_interaction(source.as_str())
            .unwrap()
            .unwrap()
            .request_id,
        id
    );
    socket.shutdown(Shutdown::Both).unwrap();
    drop(bridge);
    mcp_registry::clear(source.as_str());
}

#[test]
fn questions_forms_and_urls_survive_disconnect_turn_end_and_reload() {
    for (finish_turn, deferred) in [(false, false), (true, false), (false, true), (true, true)] {
        for (payload, answer, conflict) in cases() {
            let (_dir, controller, guard, source) = fixture();
            guard.mark_running().unwrap();
            let mut guard = Some(guard);
            let tool = production_tool(&controller, &source, &payload);
            mcp_registry::publish(source.as_str(), Arc::new(vec![tool.clone()]));
            let bridge = AcpMcpBridge::start(source.as_str().into()).unwrap();
            let (mut socket, mut reader) = connect(&bridge);
            let id =
                submit_immediately(&mut socket, &mut reader, &bridge, &tool, &payload, deferred);
            let original = readback(&controller, &source).interaction(&id).unwrap();
            assert!(original.result.is_none());
            let mut bridge = Some(bridge);
            if finish_turn {
                let mut store = controller.lock_session(&source).unwrap();
                let mut next = store.clone();
                next.finish_turn(
                    guard.as_ref().unwrap().turn_id(),
                    sdable_core::session::AgentTurnStatus::Completed,
                    None,
                    None,
                    1,
                )
                .unwrap();
                store.persist(next).unwrap();
                drop(store);
                guard.as_mut().unwrap().mark_terminal_persisted_for_test();
                drop(guard.take());
            } else {
                socket.shutdown(Shutdown::Both).unwrap();
                drop(bridge.take());
            }
            let recovered = readback(&controller, &source);
            let retained = recovered.interaction(&id).unwrap();
            assert_eq!(retained, original);
            assert!(retained.result.is_none());
            assert!(
                recovered
                    .interaction_responses_for_session(&source)
                    .is_empty()
            );
            let origin = recovered
                .turn(&TurnId::from("turn:input".to_owned()))
                .unwrap();
            assert_eq!(origin.status.is_terminal(), finish_turn);
            let pending = controller
                .pending_interaction(source.as_str())
                .unwrap()
                .unwrap();
            assert_eq!(pending.request_id, id);
            assert!(!pending.processed);
            assert_eq!(
                pending.presentation,
                if deferred { "blocker" } else { "modal" }
            );
            let event = controller
                .respond_interaction(source.as_str(), &id, answer.clone())
                .unwrap();
            assert_eq!(
                controller
                    .respond_interaction(source.as_str(), &id, answer.clone())
                    .unwrap(),
                event
            );
            assert!(
                controller
                    .respond_interaction(source.as_str(), &id, conflict)
                    .is_err()
            );
            let stored = readback(&controller, &source);
            let answered = stored.interaction(&id).unwrap();
            assert_eq!(answered.interaction_id, id);
            assert_eq!(answered.source_session_id, Some(source.clone()));
            assert_eq!(answered.payload, original.payload);
            assert_eq!(
                answered.result,
                Some(InteractionResult::Answered { response: answer })
            );
            assert_eq!(answered.revision, original.revision + 1);
            let handoff = answered
                .continuation
                .as_ref()
                .expect("reload retains saved but unqueued answer");
            assert_eq!(
                handoff.command_id,
                SessionController::interaction_continuation_command(&id)
            );
            assert!(handoff.turn_id.is_none() && handoff.error.is_none());

            let continuation =
                crate::agent_runtime::SessionController::ordinary_continuation_content(&answered)
                    .unwrap()
                    .unwrap();
            assert!(!continuation.contains(&id));
            assert!(serde_json::from_str::<Value>(&continuation).is_err());
            let projected = SessionController::interaction_answer_projection(&answered).unwrap();
            assert_eq!(projected["request"], answered.payload);
            assert_eq!(
                projected["result"],
                serde_json::to_value(&answered.result).unwrap()
            );
            let mut queued = sdable_core::session::QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: "model".into(),
                reasoning_effort: None,
                service_tier: None,
                content: continuation,
                images: vec![],
                output_locale: "en-US".into(),
                permission_mode: "requestApproval".into(),
            };
            let source_kind = sdable_core::session::SessionMessageSource::Sdable;
            assert!(
                crate::agent_runtime::AgentInputDisplay::for_queued_interaction(
                    &queued,
                    source_kind,
                    Some(&answered)
                )
                .unwrap()
                .display_text
                .is_none()
            );
            queued.content = "old queued command".into();
            assert!(
                crate::agent_runtime::AgentInputDisplay::for_queued_interaction(
                    &queued,
                    source_kind,
                    Some(&answered)
                )
                .unwrap()
                .display_text
                .is_some()
            );
            assert!(
                answered.delivered_to_turn_id.is_none(),
                "saving an answer does not deliver or consume it"
            );
            assert_eq!(stored.interactions_for_session(&source).len(), 1);
            let responses = stored.interaction_responses_for_session(&source);
            assert_eq!(responses.len(), 1);
            assert_eq!(responses[0].request_id, id);
            assert_eq!(responses[0].event_id, event.event_id);
            drop(bridge.take());
            drop(guard);
            mcp_registry::clear(source.as_str());
        }
    }
}

#[test]
fn concurrent_answers_and_request_cancel_preserve_one_result_and_separate_delivery_facts() {
    for (payload, first_answer, other_answer) in cases() {
        let (_dir, controller, guard, source) = fixture();
        guard.mark_running().unwrap();
        let mut tool = production_tool(&controller, &source, &payload);
        let original_handler = Arc::clone(&tool.handler);
        let (saved, identity) = mpsc::channel();
        let (cancelled, cancellation_seen) = mpsc::channel();
        let (release, waiting) = mpsc::channel();
        let waiting = Mutex::new(waiting);
        tool.handler = Arc::new(move |arguments| {
            let result = original_handler(arguments)?;
            assert!(!result.is_error);
            let request = agents::current_tool_request().unwrap();
            let observed = cancelled.clone();
            let _registration = request.on_cancel(move || {
                let _ = observed.send(());
            });
            saved
                .send(
                    result.data.as_ref().unwrap()["interactionId"]
                        .as_str()
                        .unwrap()
                        .to_owned(),
                )
                .unwrap();
            waiting
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(3))
                .unwrap();
            Ok(result)
        });
        let delivery_controller = Arc::clone(&controller);
        let delivery_source = source.clone();
        let (delivered, receipt) = mpsc::channel();
        mcp_registry::publish_with_delivery(
            source.as_str(),
            Arc::new(vec![tool.clone(), answer_tool(&controller, &source)]),
            Some(Arc::new(move |result| {
                if result.pointer("/data/humanInteractions").is_some() {
                    delivery_controller.observe_interaction_delivery(
                        &delivery_source,
                        &TurnId::from("turn:input".to_owned()),
                        result,
                    )?;
                    delivered.send(()).unwrap();
                }
                Ok(())
            })),
            None,
        );
        let bridge = AcpMcpBridge::start(source.as_str().into()).unwrap();
        let (mut socket, mut reader) = connect(&bridge);
        writeln!(socket, "{}", json!({
            "token":bridge.token,"id":"submit","invocationId":"submit",
            "name":tool.name.as_str(),"arguments":serde_json::to_value(&payload).unwrap()["arguments"]
        })).unwrap();
        let id = identity.recv_timeout(Duration::from_secs(3)).unwrap();
        assert!(
            readback(&controller, &source)
                .interaction(&id)
                .unwrap()
                .result
                .is_none()
        );
        let start = Arc::new(Barrier::new(4));
        let mut cancel_socket = socket.try_clone().unwrap();
        let token = bridge.token.clone();
        let outcomes = thread::scope(|scope| {
            let gate = Arc::clone(&start);
            let cancel = scope.spawn(move || {
                gate.wait();
                writeln!(
                    cancel_socket,
                    "{}",
                    json!({"token":token,"cancel":"submit"})
                )
                .unwrap();
            });
            let mut answers = Vec::new();
            for answer in [first_answer.clone(), other_answer.clone()] {
                let gate = Arc::clone(&start);
                let controller = Arc::clone(&controller);
                let source = source.clone();
                let id = id.clone();
                answers.push(scope.spawn(move || {
                    gate.wait();
                    (
                        answer.clone(),
                        controller.respond_interaction(source.as_str(), &id, answer),
                    )
                }));
            }
            start.wait();
            cancel.join().unwrap();
            answers
                .into_iter()
                .map(|answer| answer.join().unwrap())
                .collect::<Vec<_>>()
        });
        cancellation_seen
            .recv_timeout(Duration::from_secs(3))
            .unwrap();
        release.send(()).unwrap();
        assert_eq!(
            outcomes.iter().filter(|(_, result)| result.is_ok()).count(),
            1
        );
        let winner = outcomes.iter().find(|(_, result)| result.is_ok()).unwrap();
        let stored = readback(&controller, &source);
        let saved = stored.interaction(&id).unwrap();
        assert_eq!(
            saved.result,
            Some(InteractionResult::Answered {
                response: winner.0.clone()
            })
        );
        assert_eq!(saved.revision, 1);
        assert!(saved.delivered_to_turn_id.is_none());
        assert_eq!(stored.interaction_responses_for_session(&source).len(), 1);
        let fact = stored.interaction_response(&id).unwrap();
        let retry = controller
            .respond_interaction(source.as_str(), &id, winner.0.clone())
            .unwrap();
        assert_eq!(retry.event_id, fact.event_id);
        assert_eq!(
            readback(&controller, &source).interaction(&id).unwrap(),
            saved
        );
        let answer_frame = exchange_frame(
            &mut socket,
            &mut reader,
            json!({
                "token":bridge.token,"id":"answers","invocationId":"answers","name":"read_saved_answers","arguments":{}
            }),
        );
        assert_eq!(answer_frame["result"]["isError"], false);
        assert_eq!(
            answer_frame["result"]["data"]["humanInteractions"][0]["interactionId"],
            id
        );
        assert_eq!(
            answer_frame["result"]["data"]["humanInteractions"][0]["result"],
            serde_json::to_value(&saved.result).unwrap()
        );
        receipt.recv_timeout(Duration::from_secs(3)).unwrap();
        let after_delivery = readback(&controller, &source);
        let delivered = after_delivery.interaction(&id).unwrap();
        assert_eq!(delivered.result, saved.result);
        assert_eq!(delivered.revision, 1);
        assert_eq!(
            delivered.delivered_to_turn_id,
            Some(TurnId::from("turn:input".to_owned()))
        );
        assert_eq!(after_delivery.interaction_response(&id).unwrap(), fact);
        assert_eq!(
            controller
                .interaction_answers(&source)
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            1
        );
        socket.shutdown(Shutdown::Both).unwrap();
        drop(bridge);
        mcp_registry::clear(source.as_str());
    }
}
