#![cfg(test)]
use super::*;
use sdable_core::session::{
    AgentTurnStatus, QueuedMessageInput, SessionAnchorKind, SessionMessageSource,
};

#[test]
#[ignore = "requires authenticated official ACP and native Agent; explicit isolated live path"]
fn real_safe_steering_survives_cold_host_replay() {
    let adapter = std::env::var("SDABLE_STEERING_AGENT").unwrap();
    let mode = std::env::var("SDABLE_STEERING_MODE").unwrap_or_else(|_| "text".into());
    let executable = PathBuf::from(std::env::var_os("SDABLE_STEERING_EXECUTABLE").unwrap());
    let entry = PathBuf::from(std::env::var_os("SDABLE_STEERING_CONNECTOR").unwrap());
    let node = Path::new("node");
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let (directory, controller, mut guard, id) = super::delivery_tests::fixture_for(&adapter);
    let project = ProjectId::from("project:steering-history".to_owned());
    let config = if adapter == "codex" {
        codex_acp_launch_config(node, &entry, &executable, &bridge, None)
    } else {
        assert_eq!(adapter, "claude");
        claude_acp_launch_config(node, &entry, &executable, directory.path(), &bridge, None)
    };
    let start = |controller: &SessionController| {
        let host = Arc::new(
            AcpHost::start_owned(config.clone(), Arc::clone(&controller.runtime.owners)).unwrap(),
        );
        controller
            .runtime
            .acp
            .lock()
            .unwrap()
            .insert(adapter.clone(), Arc::clone(&host));
        host
    };
    let host = start(&controller);
    guard.mark_running().unwrap();
    let initial = if mode == "tool" {
        "Write BEFORE_TOOL, then run sleep 3 with your built-in shell (no files), then say DONE unless a later instruction arrives."
    } else {
        "Use no tools. Write eight numbered short arithmetic facts, one sentence per line, starting BEFORE_STEER. Follow later human instructions."
    };
    let display = AgentInputDisplay {
        image_offsets: Vec::new(),
        kind: SessionEventKind::UserMessage,
        source: SessionMessageSource::Composer,
        display_text: None,
        human_input: None,
        image_count: 0,
    };
    {
        let mut store = controller.lock_session(&id).unwrap();
        let mut next = store.clone();
        next.admit_human_anchor(
            &id,
            guard.turn_id(),
            "user:turn:input",
            SessionAnchorKind::UserMessage,
            SessionMessageSource::Composer,
            initial,
        )
        .unwrap();
        store.persist(next).unwrap();
    }
    let prompt = PreparedAgentInput::new(
        sdable_core::session_context::AgentInput {
            instructions: String::new(),
            context: json!({}),
            user_message: initial.into(),
        },
        AgentInputBinding {
            session_id: id.as_str().into(),
            turn_id: guard.turn_id().as_str().into(),
            user_event_id: "user:turn:input".into(),
        },
        display.clone(),
    )
    .unwrap();
    controller
        .append_history_input(
            id.as_str(),
            display.to_session_event("user:turn:input".into(), 0, initial, &[]),
        )
        .unwrap();
    let (cancel, receiver) = mpsc::channel();
    let (done, timeout) = mpsc::channel();
    let watchdog = std::thread::spawn(move || {
        if timeout.recv_timeout(Duration::from_secs(150)).is_err() {
            let _ = cancel.send(());
        }
    });
    let mut delivery = None;
    let owner = guard.turn_id().clone();
    let output = controller
        .begin_turn_work(id.as_str())
        .unwrap()
        .run_turn_with_rework(
            &adapter,
            AgentTurnRequest {
                                 image_offsets: &[],
                elicitation_handler: None,
                cwd: directory.path(),
                prompt: &prompt,
                provider_title: Some("Safe steering Host verification"),
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::FullAccess,
                permission_handler: None,
                writable_roots: &[],
                model: Some(if adapter == "codex" {
                    "gpt-6.1-sol"
                } else {
                    "sonnet"
                }),
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                cancel: receiver,
                dynamic_tools: &[],
            },
            None,
            |update| {
                let ready = update.parts.iter().any(|p| {
                    if mode == "tool" {
                        p.part.kind == SessionMessagePartKind::ToolCall
                    } else {
                        p.part.kind == SessionMessagePartKind::Text && !p.part.text.is_empty()
                    }
                });
                if delivery.is_some() || !ready {
                    return;
                }
                let controller = Arc::clone(&controller);
                let id = id.clone();
                let adapter = adapter.clone();
                let owner = owner.clone();
                let interaction_answer = mode == "interaction";
                delivery = Some(std::thread::spawn(move || {
                    let input_id = TurnId::from("turn:followup".to_owned());
                    let answer = if interaction_answer {
                        use crate::agent_runtime::capabilities::InteractionPayload;
                        let payload = InteractionPayload::Questions(serde_json::from_value(json!({
                            "questions":[{"id":"q1","header":"Token","question":"Reply with the interactionId from humanInteractions context, then this exact token. No tools.",
                            "options":[{"label":"STEER_ACCEPTED"},{"label":"OTHER"}]}]
                        })).unwrap());
                        controller.submit_durable_interaction(id.as_str(), owner.as_str(), payload, false, Some("interaction:live-answer")).unwrap();
                        controller.respond_interaction(id.as_str(), "interaction:live-answer", json!({"cancelled":false,"answers":{"q1":{"answers":["STEER_ACCEPTED"]}}})).unwrap();
                        Some(controller.read_session(&id).unwrap().interaction("interaction:live-answer").unwrap())
                    } else { None };
                    let queued = {
                        let mut store = controller.lock_session(&id).unwrap();
                        let mut next = store.clone();
                        if let Some(item) = &answer {
                            next.record_interaction_continuation(&item.interaction_id, sdable_core::session::InteractionContinuation {
                                command_id: SessionController::interaction_continuation_command(&item.interaction_id), turn_id: Some(input_id.clone()), error: None,
                            }).unwrap();
                        }
                        next.enqueue_message(
                            &id,
                            input_id.clone(),
                            QueuedMessageInput {
                                image_offsets: Vec::new(),
                                intent_snapshot: None,
                                model: "default".into(),
                                reasoning_effort: None,
                                service_tier: None,
                                content: answer.as_ref().map(|item| SessionController::ordinary_continuation_content(item).unwrap().unwrap())
                                    .unwrap_or_else(|| "Reply exactly STEER_ACCEPTED and finish. No more tools.".into()),
                                images: vec![],
                                output_locale: "en-US".into(),
                                permission_mode: "fullAccess".into(),
                            },
                        )
                        .unwrap();
                        let queued = next
                            .claim_steering_message(&id, &input_id, 0, &owner)
                            .unwrap();
                        store.persist(next).unwrap();
                        queued
                    };
                    let connection = controller
                        .steering_connection(&adapter, &id, true)
                        .unwrap()
                        .unwrap();
                    connection.require_compatible().unwrap();
                    let input = controller.prepare_steering_input(&id, &queued).unwrap();
                    let SteeringResult::Injected { boundary_id } = connection.inject(input, &[], &[]).unwrap() else {
                        panic!("the live Provider did not inject the input");
                    };
                    connection.flush_output().unwrap();
                    controller
                        .settle_steering_delivery(&id, &input_id, &owner, SteeringSettlement::Injected, None)
                        .unwrap();
                    let boundary = controller
                        .history_page(id.as_str(), None, 50)
                        .unwrap()
                        .steering_boundaries[0]
                        .clone();
                    connection.commit_boundary(&boundary_id, true).unwrap();
                    boundary
                }));
            },
        );
    let _ = done.send(());
    watchdog.join().unwrap();
    let output = output.unwrap();
    let boundary = delivery
        .expect("Steering must run while generating")
        .join()
        .unwrap();
    assert!(!output.interrupted);
    if adapter == "claude" {
        assert!(
            output.provider_duration_ms.is_some(),
            "A real SDK result must provide duration"
        );
    }
    assert!(output.assistant_message.contains("STEER_ACCEPTED"));
    if mode == "interaction" {
        assert!(
            output.assistant_message.contains("interaction:live-answer"),
            "Agent must consume exact supplemental answer identity"
        );
        assert_eq!(
            controller
                .read_session(&id)
                .unwrap()
                .interaction("interaction:live-answer")
                .unwrap()
                .delivered_to_turn_id,
            Some(owner.clone())
        );
    }
    let provider_id = output.provider_session_id.clone().unwrap();
    controller
        .set_final_history_assistant(
            id.as_str(),
            "assistant:input",
            output.assistant_message,
            output.parts,
        )
        .unwrap();
    controller
        .finish_history_assistant(
            id.as_str(),
            "assistant:input",
            false,
            output.provider_turn_id.clone(),
        )
        .unwrap();
    {
        let mut store = controller.lock_session(&id).unwrap();
        let mut next = store.clone();
        next.finish_turn(
            guard.turn_id(),
            AgentTurnStatus::Completed,
            output.provider_turn_id,
            None,
            guard.started_at_ms() + 5000,
        )
        .unwrap();
        next.settle_assistant_anchor(guard.turn_id(), None, false, None)
            .unwrap();
        store.persist(next).unwrap();
    }
    guard.mark_terminal_persisted_for_test();
    drop(guard);
    let live = controller.history_page(id.as_str(), None, 50).unwrap();
    assert_eq!(live.steering_boundaries, [boundary]);
    let closing = controller
        .close_session_runtimes(
            &[id.as_str().into()],
            None,
            Instant::now() + Duration::from_secs(15),
            None,
        )
        .unwrap();
    assert!(closing.remaining.is_empty());
    drop(host);
    drop(controller);
    let cold = SessionController::new();
    cold.register(&project, directory.path().join("sessions.sqlite3"))
        .unwrap();
    let host = start(&cold);
    let AgentHistoryReadResult::Replay(messages) = host
        .read_full_history(
            id.as_str(),
            &provider_id,
            directory.path(),
            "",
            agents::AgentPermissionMode::FullAccess,
        )
        .unwrap()
    else {
        panic!("Official replay required");
    };
    let projected = cold.project_history_inputs(&id, messages).unwrap();
    cold.finish_projected_history_load(id.as_str(), projected)
        .unwrap();
    let replay = cold.history_page(id.as_str(), None, 50).unwrap();
    let body = |page: &crate::AgentEventPage| {
        page.messages
            .iter()
            .find(|e| e.event_id == "assistant:input")
            .unwrap()
            .clone()
    };
    if let Some(path) = std::env::var_os("SDABLE_STEERING_HISTORY_PROOF_PATH") {
        std::fs::write(path,serde_json::to_vec_pretty(&json!({"adapter":adapter,"mode":mode,"providerSessionId":provider_id,"live":live,"cold":replay})).unwrap()).unwrap();
    }
    assert_eq!(
        body(&live).content,
        body(&replay).content,
        "Every displayed byte must survive"
    );
    assert_eq!(
        body(&live).provider_duration_ms,
        body(&replay).provider_duration_ms
    );
    let steering_parts = |page: &crate::AgentEventPage| {
        let mut parts = body(page).parts;
        for part in &mut parts {
            if part.kind == SessionMessagePartKind::ToolCall {
                part.result = None;
                if let Some(tool) = &mut part.tool_data {
                    tool.content = None;
                }
            }
        }
        parts
    };
    assert_eq!(
        steering_parts(&live),
        steering_parts(&replay),
        "Body, item identity and completion facts must survive"
    );
    assert_eq!(
        live.steering_boundaries, replay.steering_boundaries,
        "Live and cold cuts must agree"
    );
    assert_eq!(
        cold.read_session(&id).unwrap().turns_for_session(&id).len(),
        1
    );
    assert_eq!(
        replay
            .messages
            .iter()
            .filter(|e| e.event_id == "user:turn:followup")
            .count(),
        1
    );
    let closing = cold
        .close_session_runtimes(
            &[id.as_str().into()],
            None,
            Instant::now() + Duration::from_secs(15),
            None,
        )
        .unwrap();
    assert!(closing.remaining.is_empty());
}
