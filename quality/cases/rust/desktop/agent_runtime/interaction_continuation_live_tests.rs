#![cfg(test)]
use super::*;
use sdable_core::session::{
    AgentTurnStatus, InteractionContinuation, InteractionKind, InteractionResult,
    QueuedMessageInput, SessionMessageSource, SessionSpace, TurnId,
};
use sdable_core::session_context::{AgentInput, OutputLocale};

#[test]
#[ignore = "requires installed authenticated Codex ACP and network access"]
fn real_codex_continuation_reads_saved_answer_and_replays_predefined_message() {
    run_saved_continuation(false);
}

#[test]
#[ignore = "requires installed authenticated Codex ACP and network access"]
fn real_codex_async_answer_starts_followup_and_survives_cold_replay() {
    run_saved_continuation(true);
}

fn run_saved_continuation(questions: bool) {
    let executable =
        PathBuf::from(std::env::var_os("SDABLE_CODEX_EXECUTABLE").expect("Codex executable"));
    let connector =
        PathBuf::from(std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR").expect("Codex ACP connector"));
    assert!(executable.is_file() && connector.is_file());
    let directory = tempfile::tempdir().unwrap();
    let workspace = directory.path().join("workspace");
    std::fs::create_dir(&workspace).unwrap();
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let config = codex_acp_launch_config(Path::new("node"), &connector, &executable, &bridge, None);
    let model = std::env::var("SDABLE_HISTORY_MODEL").unwrap_or_else(|_| "gpt-6-sol".into());
    let project = ProjectId::from("project:continuation-live".to_owned());
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap()
        .id;
    let interaction = "continuation-fixture";
    let (kind, payload, response) = if questions {
        (
            InteractionKind::Questions,
            json!({"kind":"questions","arguments":{"questions":[{
                "id":"q1","header":"Token","question":"Return only the selected token, using the saved humanInteractions answer.",
                "options":[{"label":"SDABLE_INTERACTION_583"},{"label":"OTHER"}]
            }]}}),
            json!({"cancelled":false,"answers":{"q1":{"answers":["SDABLE_INTERACTION_583"]}}}),
        )
    } else {
        (
            InteractionKind::DefinitionRevision,
            json!({"kind":"definitionRevision","arguments":{"proposalRevision":1,"proposalFingerprint":"exact","submissionFingerprint":"isolated"}}),
            json!({"content":"SDABLE_INTERACTION_583"}),
        )
    };
    store
        .submit_interaction(interaction, &session, None, kind, payload, !questions)
        .unwrap();
    store
        .process_interaction(interaction, 0, InteractionResult::Answered { response })
        .unwrap();
    let target = TurnId::from("interaction-continue:live".to_owned());
    let command = crate::i18n::continue_interaction_command(OutputLocale::EnUs);
    let content = if questions {
        SessionController::ordinary_continuation_content(&store.interaction(interaction).unwrap())
            .unwrap()
            .unwrap()
    } else {
        format!(
            "{}\nInteraction: {interaction}\nReturn only the exact response.content value in this interaction's saved answer. Do not use tools.",
            command.content
        )
    };
    store
        .enqueue_message(
            &session,
            target.clone(),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: model.clone(),
                reasoning_effort: Some("low".into()),
                service_tier: None,
                content: content.clone(),
                images: vec![],
                output_locale: "en-US".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
    store
        .record_interaction_continuation(
            interaction,
            InteractionContinuation {
                command_id: target.as_str().into(),
                turn_id: Some(target.clone()),
                error: None,
            },
        )
        .unwrap();
    store.claim_queued_message(&session).unwrap().unwrap();
    store.release_queued_message(&session, &target, "old source conflict".into());
    let path = directory.path().join("project.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, path.clone()).unwrap();
    let source = {
        let mut store = controller.lock(&project).unwrap();
        let mut next = store.clone();
        next.retry_queued_message(&session, &target).unwrap();
        next.record_interaction_dispatch_error(&session, &target, None);
        assert_eq!(
            next.claim_queued_message(&session)
                .unwrap()
                .unwrap()
                .turn_id,
            target
        );
        let source = next.queued_message_source(&session, &target);
        store.persist(next).unwrap();
        source
    };
    assert_eq!(source, SessionMessageSource::Sdable);
    let display = AgentInputDisplay {
        image_offsets: Vec::new(),
        kind: SessionEventKind::UserMessage,
        source,
        display_text: if questions {
            None
        } else {
            Some(command.title.into())
        },
        human_input: None,
        image_count: 0,
    };
    let event_id = format!("user:{}", target.as_str());
    let fingerprint = "sha256:isolated-continuation";
    let (cancel_sender, cancel) = mpsc::channel();
    let mut guard = controller
        .register_turn_with_human_event(
            session.as_str().into(),
            project.clone(),
            session.clone(),
            model.clone(),
            Some("low".into()),
            None,
            Some("requestApproval".into()),
            target.clone(),
            fingerprint.into(),
            "assistant:continuation-live".into(),
            Some(display.to_session_event(event_id.clone(), 0, &content, &[])),
            None,
            cancel_sender.clone(),
        )
        .unwrap();
    let input_answers =
        json!({"humanInteractions":controller.interaction_answers(&session).unwrap()});
    let mut input = AgentInput {
        instructions:
            "Answer the request using the supplied saved Human interaction. Do not use tools."
                .into(),
        context: input_answers,
        user_message: content.clone(),
    };
    let observation = if questions {
        crate::commands::agent_turn_execution::prepare_interaction_input(
            &mut input,
            controller
                .read_session(&session)
                .unwrap()
                .interaction(interaction)
                .as_ref(),
        )
        .unwrap()
    } else {
        crate::commands::agent_turn_execution::prompt_answer_observation(&input)
    };
    let prompt = PreparedAgentInput::new(
        input,
        AgentInputBinding {
            session_id: session.as_str().into(),
            turn_id: target.as_str().into(),
            user_event_id: event_id.clone(),
        },
        display,
    )
    .unwrap();
    let owners = Arc::new(AcpProcessOwners::default());
    let host = Arc::new(AcpHost::start_owned(config.clone(), Arc::clone(&owners)).unwrap());
    controller
        .runtime
        .acp
        .lock()
        .unwrap()
        .insert("codex".into(), Arc::clone(&host));
    guard.mark_running().unwrap();
    let (finished, done) = mpsc::channel();
    let watchdog = thread::spawn(move || {
        if done.recv_timeout(Duration::from_secs(120)).is_err() {
            let _ = cancel_sender.send(());
        }
    });
    let result = controller
        .begin_turn_work(session.as_str())
        .unwrap()
        .run_turn_with_rework(
            "codex",
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: &workspace,
                prompt: &prompt,
                provider_title: Some("Isolated interaction continuation verification"),
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                permission_handler: Some(Arc::new(|_, respond| {
                    respond(agents::AgentPermissionResponse::Cancelled)?;
                    Ok(Box::new(|| {}))
                })),

                writable_roots: &[],
                model: Some(&model),
                reasoning_effort: Some("low"),
                service_tier: None,
                images: &[],
                cancel,
                dynamic_tools: &[],
            },
            None,
            |_| {},
        );
    let _ = finished.send(());
    watchdog.join().unwrap();
    let result = result.expect("real continuation completion");
    controller
        .observe_interaction_delivery(&session, &target, &observation)
        .unwrap();
    {
        let mut store = controller.lock(&project).unwrap();
        let mut next = store.clone();
        next.finish_turn(
            &target,
            AgentTurnStatus::Completed,
            None,
            None,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64,
        )
        .unwrap();
        store.persist(next).unwrap();
    }
    guard.mark_terminal_persisted_for_test();
    drop(guard);
    let final_answer = result
        .parts
        .iter()
        .filter(|part| {
            part.kind == SessionMessagePartKind::Text
                && part.message_phase
                    == Some(sdable_core::session::SessionMessagePhase::FinalAnswer)
        })
        .map(|part| part.text.as_str())
        .collect::<Vec<_>>()
        .join("");
    if questions {
        let text = result
            .parts
            .iter()
            .filter(|part| part.kind == SessionMessagePartKind::Text)
            .map(|part| part.text.as_str())
            .collect::<Vec<_>>()
            .join("");
        assert_eq!(text.trim(), "SDABLE_INTERACTION_583");
    } else {
        assert_eq!(
            final_answer.trim(),
            "SDABLE_INTERACTION_583",
            "Provider Parts: {:?}",
            result
                .parts
                .iter()
                .map(|part| (part.kind, part.message_phase, part.text.len()))
                .collect::<Vec<_>>()
        );
    }
    let non_final_text_parts = result
        .parts
        .iter()
        .filter(|part| {
            part.kind == SessionMessagePartKind::Text
                && part.message_phase
                    != Some(sdable_core::session::SessionMessagePhase::FinalAnswer)
        })
        .count();
    let provider_id = result
        .provider_session_id
        .expect("observed Provider Session");
    owners
        .shutdown(Duration::from_secs(30))
        .expect("reap the completed test transport before starting another writer");
    drop(host);
    drop(controller);
    let restored = SessionStore::load_project(&path, &project).unwrap();
    assert_eq!(
        restored
            .interaction(interaction)
            .unwrap()
            .delivered_to_turn_id,
        Some(target.clone())
    );
    let reader = SessionController::new();
    reader.register(&project, path).unwrap();
    let replay_owners = Arc::new(AcpProcessOwners::default());
    let replay_host = Arc::new(AcpHost::start_owned(config, Arc::clone(&replay_owners)).unwrap());
    reader
        .runtime
        .acp
        .lock()
        .unwrap()
        .insert("codex".into(), Arc::clone(&replay_host));
    let AgentHistoryReadResult::Replay(messages) = replay_host
        .read_full_history(
            session.as_str(),
            &provider_id,
            &workspace,
            &model,
            agents::AgentPermissionMode::RequestApproval,
        )
        .unwrap()
    else {
        panic!("Official Codex replay must be available");
    };
    let replay = input_replay::project_replayed_inputs(&session, messages, &restored).unwrap();
    if questions {
        assert!(
            replay
                .messages
                .iter()
                .filter(|event| event.kind == SessionEventKind::AssistantMessage)
                .flat_map(|event| &event.parts)
                .any(|part| part.kind == SessionMessagePartKind::Text
                    && part.text.trim() == "SDABLE_INTERACTION_583")
        );
    }
    let visible = replay
        .messages
        .iter()
        .find(|event| event.event_id == event_id)
        .unwrap();
    assert_eq!(visible.source, Some(SessionMessageSource::Sdable));
    if questions {
        assert_eq!(visible.content, content);
    } else {
        assert_eq!(visible.content, command.title);
        assert_eq!(visible.parts[0].text, content);
    }
    replay_owners
        .shutdown(Duration::from_secs(30))
        .expect("reap the replay test transport");
    if let Some(path) = std::env::var_os("SDABLE_CONTINUATION_EVIDENCE") {
        std::fs::write(path, serde_json::to_vec_pretty(&json!({
            "provider":"codex", "model":model, "questions":questions, "savedAnswerObserved":true,
            "oldUnadmittedRetry":true, "coreTurnAdmitted":true, "deliveryObserved":true,
            "replaySource":visible.source, "replayTitle":visible.content, "nativeUiVerified":false, "nonFinalTextParts":non_final_text_parts,
        })).unwrap()).unwrap();
    }
}
