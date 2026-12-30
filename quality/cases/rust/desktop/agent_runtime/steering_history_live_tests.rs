#![cfg(test)]
use super::*;
use crate::agent_runtime::session_controller::{SessionTurnSettlement, TurnOutputSettlement};
use sdable_core::session::{
    AgentTurnStatus, QueuedMessageInput, SessionAnchorKind, SessionMessageSource,
};

#[test]
#[ignore = "requires authenticated official ACP and native Agent; explicit isolated live path"]
fn real_safe_steering_survives_cold_host_replay() {
    verify_steering_replay(ClaudeTiming::SingleResult);
}

#[test]
#[ignore = "requires authenticated Claude ACP with two timed SDK results for one prompt"]
fn real_claude_distinct_timed_results_keep_duration_unknown_after_cold_replay() {
    assert_eq!(std::env::var("SDABLE_STEERING_AGENT").unwrap(), "claude");
    // Run this case alone so the native observer's anonymous evidence cannot
    // come from another test. Only the child makes a real request.
    const CHILD: &str = "SDABLE_CLAUDE_TIMING_TEST_CHILD";
    if std::env::var_os(CHILD).is_some() {
        return verify_steering_replay(ClaudeTiming::DistinctTimedResults);
    }
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "--nocapture",
            std::thread::current().name().unwrap(),
        ])
        .env(CHILD, "1")
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut observed = false;
    for line in BufReader::new(child.stderr.take().unwrap()).lines() {
        let line = line.unwrap();
        if line
            == "Claude result second_distinct_uuid=true previous_has_duration=true incoming_has_duration=true"
        {
            observed = true;
        }
        eprintln!("{line}");
    }
    assert!(child.wait().unwrap().success(), "Claude replay failed");
    assert!(
        observed,
        "Expected two distinct SDK result UUIDs with durations"
    );
}

enum ClaudeTiming {
    SingleResult,
    DistinctTimedResults,
}

fn verify_steering_replay(timing: ClaudeTiming) {
    let adapter = std::env::var("SDABLE_STEERING_AGENT").unwrap();
    let model = std::env::var("SDABLE_HISTORY_MODEL").unwrap_or_else(|_| {
        if adapter == "codex" {
            "gpt-6.1-sol"
        } else {
            "sonnet"
        }
        .to_owned()
    });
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
                model: Some(&model),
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
                    let delivery = connection.inject(input, &[], &[]).unwrap();
                    assert_eq!(delivery.result, SteeringResult::Injected);
                    controller
                        .settle_steering_delivery(&id, &input_id, &owner, SteeringSettlement::Injected, None)
                        .unwrap();
                    let boundary = controller
                        .history_page(id.as_str(), None, 50)
                        .unwrap()
                        .steering_boundaries[0]
                        .clone();
                    delivery.release(true).unwrap();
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
    if matches!(timing, ClaudeTiming::DistinctTimedResults) {
        assert!(output.provider_duration_ms.is_none());
    } else if adapter == "claude" {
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
    let settled = guard
        .settle(SessionTurnSettlement::Completed(TurnOutputSettlement {
            assistant_event_id: "assistant:input".into(),
            assistant_message: output.assistant_message,
            parts: output.parts,
            provider_turn_id: output.provider_turn_id,
            provider_turns: output.provider_turns,
            correction: None,
        }))
        .unwrap();
    assert_eq!(settled.status, AgentTurnStatus::Completed);
    assert_eq!(settled.provider_duration_ms, output.provider_duration_ms);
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
    start(&cold);
    let AgentHistoryReadResult::Replay(messages) = cold
        .runtime
        .read_full_history(
            &adapter,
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
    if matches!(timing, ClaudeTiming::DistinctTimedResults) {
        assert!(body(&live).provider_duration_ms.is_none());
        assert!(body(&replay).provider_duration_ms.is_none());
    }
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

#[test]
#[ignore = "requires authenticated Codex ACP with full history and no negotiated Steering"]
fn real_codex_without_steering_replays_the_same_native_session_after_restart() {
    let executable = PathBuf::from(std::env::var_os("SDABLE_CODEX_EXECUTABLE").unwrap());
    let entry = PathBuf::from(std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR").unwrap());
    let model = std::env::var("SDABLE_HISTORY_MODEL").unwrap();
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let config = codex_acp_launch_config(Path::new("node"), &entry, &executable, &bridge, None);
    let root = tempfile::tempdir().unwrap();
    let start = || {
        let controller = SessionController::new();
        let host =
            AcpHost::start_owned(config.clone(), Arc::clone(&controller.runtime.owners)).unwrap();
        controller
            .runtime
            .acp
            .lock()
            .unwrap()
            .insert("codex".into(), Arc::new(host));
        controller
    };
    let controller = start();
    let runtime = &controller.runtime;
    let id = SessionId::from("session:driver-proof".to_owned());
    let permission = agents::AgentPermissionMode::RequestApproval;
    let (cancel, receiver) = mpsc::channel();
    let (done, watch) = mpsc::channel();
    let watchdog = thread::spawn(move || {
        if watch.recv_timeout(Duration::from_secs(120)).is_err() {
            let _ = cancel.send(());
        }
    });
    let marker = format!(
        "SDABLE_{}",
        root.path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .trim_start_matches('.')
    );
    let prompt = format!("Use no tools. Reply with exactly this text and nothing else: {marker}");
    let mut checked = false;
    let output = runtime.run_turn(
        id.as_str(),
        "codex",
        AgentTurnRequest {
            cwd: root.path(),
            prompt: prompt.as_str(),
            provider_title: None,
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: permission,
            permission_handler: Some(Arc::new(|_, respond| {
                respond(agents::AgentPermissionResponse::Cancelled)?;
                Ok(Box::new(|| {}))
            })),
            elicitation_handler: None,
            writable_roots: &[],
            model: Some(&model),
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            image_offsets: &[],
            cancel: receiver,
            dynamic_tools: &[],
        },
        || Ok(()),
        |snapshot| {
            if checked || snapshot.parts.is_empty() {
                return;
            }
            assert!(!runtime.steering_supported("codex").unwrap());
            let route = controller
                .steering_connection("codex", &id, true)
                .unwrap()
                .unwrap();
            assert_eq!(
                route
                    .require_compatible()
                    .unwrap_err()
                    .as_error()
                    .to_string(),
                SteeringUnavailable::NotDeclared.to_string()
            );
            checked = true;
        },
    );
    let _ = done.send(());
    watchdog.join().unwrap();
    let output = output.unwrap();
    assert!(checked && !output.interrupted);
    let has_reply =
        |text: &str| text.trim_end().ends_with(&marker) && text.matches(&marker).count() == 1;
    assert!(has_reply(&output.assistant_message));
    eprintln!(
        "extra text before live marker: {}",
        output.assistant_message.trim() != marker
    );
    let native = output.provider_session_id.unwrap();
    let close = |control: &SessionController, stage: &str| {
        let started = Instant::now();
        let closing = control
            .close_session_runtimes(
                &[id.as_str().to_owned()],
                None,
                started + Duration::from_secs(15),
                None,
            )
            .unwrap();
        // Provider errors may carry paths or private session data. Emit
        // only the close phase, local error category and elapsed time.
        assert!(
            closing.remaining.is_empty(),
            "Codex close after {stage} elapsed={:?} pending={:?}",
            started.elapsed(),
            closing
                .remaining
                .iter()
                .map(|item| {
                    let category = if item.reason.ends_with("remains unconfirmed") {
                        "unconfirmed"
                    } else if item.reason.contains("timed out") || item.reason.contains("timeout") {
                        "timeout"
                    } else if item.reason.contains("not negotiated") {
                        "unnegotiated"
                    } else if item.reason.contains("refused") {
                        "refused"
                    } else if item.diagnostic.is_some() {
                        "close error"
                    } else {
                        "pending"
                    };
                    (item.phase, category, item.diagnostic.is_some())
                })
                .collect::<Vec<_>>()
        );
        assert!(
            control
                .steering_connection("codex", &id, true)
                .unwrap()
                .is_none()
        );
    };
    close(&controller, "turn");
    drop(controller);
    let cold = start();
    let runtime = &cold.runtime;
    assert_eq!(
        runtime
            .history_read_mode("codex", id.as_str(), &model, permission)
            .unwrap(),
        AgentHistoryReadMode::FullReplay
    );
    let AgentHistoryReadResult::Replay(messages) = runtime
        .read_full_history(
            "codex",
            id.as_str(),
            &native,
            root.path(),
            &model,
            permission,
        )
        .unwrap()
    else {
        panic!("expected full history");
    };
    assert!(messages.iter().any(|message| message.event.kind
        == SessionEventKind::AssistantMessage
        && has_reply(&message.event.content)));
    close(&cold, "cold replay");
}
