#![cfg(test)]
use super::*;
use sdable_core::session::TurnLifecycleCommand;

#[test]
fn warmup_skips_an_adapter_with_an_admitted_turn() {
    let project = ProjectId::from("project:warmup-busy".to_owned());
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "busy".into(),
        )
        .unwrap()
        .id;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, path).unwrap();
    let _guard = register(&controller, project, session, "warmup-busy").unwrap();
    assert_eq!(controller.warmup_if_idle("codex", || Ok(1)).unwrap(), None);
    assert_eq!(
        controller.warmup_if_idle("other", || Ok(2)).unwrap(),
        Some(2)
    );
}

#[test]
fn reviewer_admission_failure_leaves_no_turn_or_queued_message() {
    use sdable_core::session::{
        AgentIntent, AgentTrigger, IntentPromptSnapshot, QueuedMessageInput, SessionEvent,
        SessionEventKind, SessionMessageSource,
    };
    let project = ProjectId::from("project:review-atomic".to_string());
    let mut store = SessionStore::default();
    let reviewer = store
        .open_change_session(
            &project,
            "change:review".to_string().into(),
            vec![],
            sdable_core::authority::Stage::Running,
            Some("attempt:review".to_string().into()),
            "codex".into(),
            "reviewer".into(),
        )
        .unwrap();
    let reviewer = store
        .bind_intent(&reviewer.id, AgentTrigger::EvidenceReview)
        .unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, path.clone()).unwrap();
    let turn = sdable_core::session::TurnId::from("turn:resume".to_string());
    let snapshot = IntentPromptSnapshot {
        intent: AgentIntent::Review,
        configuration_revision: 1,
        prompt: "review".into(),
        subagent_model_preference: None,
    };
    let input = QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: Some(snapshot.clone()),
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: "inspect this".into(),
        images: vec![],
        output_locale: "en-US".into(),
        permission_mode: "requestApproval".into(),
    };
    let event = SessionEvent {
        image_offsets: Vec::new(),
        provider_duration_ms: None,
        provider_turns: Vec::new(),
        event_id: format!("user:{}", turn.as_str()),
        sequence: 0,
        kind: SessionEventKind::UserMessage,
        source: Some(SessionMessageSource::Composer),
        content: input.content.clone(),
        images: vec![],
        parts: vec![],
        provider_turn_id: None,
        interrupted: false,
        replaces_event_id: None,
    };
    let mut commit = |previous: &SessionStore, next: &SessionStore| -> Result<(), ErrorInput> {
        assert!(previous.turn(&turn).is_none());
        assert_eq!(next.active_turn_for_session(&reviewer.id).unwrap().id, turn);
        assert_eq!(
            next.message_queue(&reviewer.id).unwrap().messages[0].state,
            sdable_core::session::QueueMessageState::Dispatched
        );
        Err("injected transaction failure".into())
    };
    let (cancel, _) = mpsc::channel();
    let result = controller.register_turn_with_review_event(
        "review".into(),
        project.clone(),
        reviewer.id.clone(),
        "model".into(),
        None,
        None,
        Some("requestApproval".into()),
        turn.clone(),
        "fingerprint".into(),
        "assistant:resume".into(),
        Some(event),
        Some(snapshot),
        cancel,
        || Ok(()),
        Some((input, &mut commit)),
        None,
        false,
    );
    assert!(result.is_err());
    let restored = SessionStore::read_project_snapshot(&path, &project).unwrap();
    assert!(restored.turn(&turn).is_none());
    assert!(
        restored
            .message_queue(&reviewer.id)
            .unwrap()
            .messages
            .is_empty()
    );
    controller
        .inspect_session_turn(&reviewer.id, |sessions, live| {
            assert!(live.is_none());
            assert!(sessions.turn(&turn).is_none());
            Ok(())
        })
        .unwrap();
}

#[test]
fn admitted_turn_can_settle_during_close_without_opening_history_access() {
    let project = ProjectId::from("project:turn-close-continuation".to_owned());
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap()
        .id;
    let other = store
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "other".into(),
        )
        .unwrap()
        .id;
    let unopened = store
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "unopened".into(),
        )
        .unwrap()
        .id;
    let success_session = store
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "success".into(),
        )
        .unwrap()
        .id;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::active_for_test();
    controller
        .register_with_lifecycle(&project, path.clone(), lifecycle.clone())
        .unwrap();
    let mut owner = register(&controller, project.clone(), session.clone(), "closing").unwrap();
    let dropped = register(&controller, project.clone(), other, "drop").unwrap();
    let mut success = register(&controller, project.clone(), success_session, "success").unwrap();
    let receipt = owner.receipt_binding();
    lifecycle.set("Quiescing");
    assert!(controller.lock_family(&session).is_err());
    assert!(register(&controller, project.clone(), unopened, "new").is_err());
    owner.mark_running().unwrap();
    receipt("action:close".into()).unwrap();
    lifecycle.set("Closing");
    {
        let turn_id = success.turn_id().clone();
        controller
            .with_scope_continuation_owned(
                &project,
                &sdable_core::session::SessionReadScope::Turn(turn_id.clone()),
                success.continuation(),
                |saved| {
                    let mut next = saved.clone();
                    controller
                        .turn_authority
                        .apply(
                            &mut next,
                            TurnLifecycleCommand::Completed {
                                turn_id: turn_id.clone(),
                                provider_turn_id: None,
                                finished_at_ms: now_ms(),
                                anchor: None,
                            },
                        )
                        .unwrap();
                    saved.persist(next)
                },
            )
            .unwrap();
    }
    success.mark_terminal_persisted_for_test();
    drop(success);
    owner.mark_unknown("observed failure".into()).unwrap();
    drop(dropped);
    let stale_receipt = owner.receipt_binding();
    drop(owner);
    assert!(stale_receipt("action:late".into()).is_err());
    let snapshot = SessionStore::read_project_snapshot(&path, &project).unwrap();
    let turn = snapshot
        .turn(&sdable_core::session::TurnId::from(
            "turn:closing".to_owned(),
        ))
        .unwrap();
    assert_eq!(
        turn.outcome,
        Some(sdable_core::session::AgentTurnOutcome::Unknown)
    );
    assert_eq!(turn.error.as_deref(), Some("observed failure"));
    assert!(
        snapshot
            .turn(&sdable_core::session::TurnId::from("turn:drop".to_owned()))
            .unwrap()
            .status
            .is_terminal()
    );
    assert_eq!(
        snapshot
            .turn(&sdable_core::session::TurnId::from(
                "turn:success".to_owned()
            ))
            .unwrap()
            .status,
        sdable_core::session::AgentTurnStatus::Completed
    );
}

fn register(
    controller: &Arc<SessionController>,
    project: ProjectId,
    session: SessionId,
    key: &str,
) -> Result<SessionTurnGuard, sdable_core::error::ErrorInput> {
    let (cancel, _) = mpsc::channel();
    controller.register_turn(
        key.into(),
        project,
        session,
        "test-model".into(),
        None,
        None,
        None,
        sdable_core::session::TurnId::from(format!("turn:{key}")),
        format!("fingerprint:{key}"),
        format!("assistant:{key}"),
        cancel,
    )
}

#[test]
fn inspecting_ownership_and_store_excludes_concurrent_registration() {
    let project = ProjectId::from("project:inspection-admission".to_string());
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap()
        .id;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, path).unwrap();

    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let inspecting = Arc::clone(&controller);
    let read_session = session.clone();
    let reader = std::thread::spawn(move || {
        inspecting.inspect_session_turn(&read_session, |store, owner| {
            entered_tx.send(()).map_err(ErrorInput::source)?;
            release_rx
                .recv_timeout(Duration::from_secs(5))
                .map_err(ErrorInput::source)?;
            Ok((owner.cloned(), store.turns_for_session(&read_session).len()))
        })
    });
    let entered = entered_rx.recv_timeout(Duration::from_secs(2));
    let (started_tx, started_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    let registering = Arc::clone(&controller);
    let write_project = project.clone();
    let write_session = session.clone();
    let writer = std::thread::spawn(move || {
        let _ = started_tx.send(());
        let result = register(&registering, write_project, write_session, "concurrent");
        let _ = done_tx.send(());
        result
    });
    let started = started_rx.recv_timeout(Duration::from_secs(2));
    let before_release = done_rx.recv_timeout(Duration::from_millis(50));
    let _ = release_tx.send(());
    let read_result = reader.join();
    let write_result = writer.join();
    entered.unwrap();
    started.unwrap();
    assert!(matches!(
        before_release,
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
    assert_eq!(read_result.unwrap().unwrap(), (None, 0));
    let guard = write_result.unwrap().unwrap();
    controller
        .inspect_session_turn(&session, |store, owner| {
            assert_eq!(owner, Some(guard.turn_id()));
            assert_eq!(store.turns_for_session(&session).len(), 1);
            assert_eq!(store.turn(guard.turn_id()).unwrap().session_id, session);
            Ok(())
        })
        .unwrap();
}

#[test]
fn one_session_waiting_for_load_does_not_block_another_turn() {
    let project = ProjectId::from("project:history-isolation".to_string());
    let mut store = SessionStore::default();
    let session_a = store
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "open-a".into(),
        )
        .unwrap()
        .id;
    let session_b = store
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "open-b".into(),
        )
        .unwrap()
        .id;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, path).unwrap();
    assert!(
        controller
            .begin_history_load(session_a.as_str(), "provider-a", "/work-a", false)
            .unwrap()
    );

    let (a_started_tx, a_started_rx) = mpsc::channel();
    let (a_done_tx, a_done_rx) = mpsc::channel();
    let waiting = Arc::clone(&controller);
    let a_project = project.clone();
    let a_session = session_a.clone();
    let a_thread = std::thread::spawn(move || {
        a_started_tx.send(()).unwrap();
        let outcome = register(&waiting, a_project, a_session, "a").map(|guard| drop(guard));
        a_done_tx.send(outcome).unwrap();
    });
    a_started_rx.recv_timeout(Duration::from_secs(1)).unwrap();
    assert!(a_done_rx.recv_timeout(Duration::from_millis(30)).is_err());

    let (b_done_tx, b_done_rx) = mpsc::channel();
    let independent = Arc::clone(&controller);
    let b_project = project.clone();
    let b_session = session_b.clone();
    let b_thread = std::thread::spawn(move || {
        let outcome = (|| {
            let mut guard = register(&independent, b_project.clone(), b_session, "b")?;
            independent.mutate_durable_turn(&b_project, |store| {
                store
                    .finish_turn(
                        guard.turn_id(),
                        sdable_core::session::AgentTurnStatus::Completed,
                        None,
                        None,
                        now_ms(),
                    )
                    .map(|_| ())
            })?;
            guard.mark_terminal_persisted_for_test();
            drop(guard);
            Ok::<(), sdable_core::error::ErrorInput>(())
        })();
        b_done_tx.send(outcome).unwrap();
    });
    let b_before_a_load_done = b_done_rx.recv_timeout(Duration::from_millis(500));
    let b_finished_while_a_loading = b_before_a_load_done.is_ok();
    controller
        .finish_history_load(session_a.as_str(), Err(("test load ended".into(), true)))
        .unwrap();
    let b_result = match b_before_a_load_done {
        Ok(result) => result,
        Err(_) => b_done_rx.recv_timeout(Duration::from_secs(2)).unwrap(),
    };
    b_result.unwrap();
    a_done_rx
        .recv_timeout(Duration::from_secs(2))
        .unwrap()
        .unwrap();
    b_thread.join().unwrap();
    a_thread.join().unwrap();
    assert!(
        b_finished_while_a_loading,
        "B waited for A's unrelated history load"
    );
    assert_eq!(
        controller
            .snapshot(&project)
            .unwrap()
            .turn(&sdable_core::session::TurnId::from("turn:b".to_string()))
            .unwrap()
            .status,
        sdable_core::session::AgentTurnStatus::Completed
    );
}

#[test]
fn interaction_continuation_uses_predefined_source_through_queue_and_admission() {
    use sdable_core::session::{
        AgentTurnStatus, InteractionContinuation, InteractionKind, InteractionResult,
        QueuedMessageInput, SessionMessageSource, SessionSpace, TurnId,
    };
    for busy in [false, true] {
        let project = ProjectId::from(format!("project:continue-source-{busy}"));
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
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("sessions.sqlite3");
        SessionStore::create_project_database(&path, &project, &store).unwrap();
        let controller = Arc::new(SessionController::new());
        controller.register(&project, path.clone()).unwrap();
        let target = TurnId::from("interaction-continue:answered".to_owned());
        let busy_turn = TurnId::from("turn:busy".to_owned());
        let content = "Continue after the Human processed this interaction";
        let answer = InteractionResult::Answered {
            response: serde_json::json!({"content":"saved answer"}),
        };
        controller
            .mutate_durable_turn(&project, |store| {
                if busy {
                    store.begin_turn(
                        busy_turn.clone(),
                        &session,
                        "model".into(),
                        None,
                        None,
                        None,
                        "busy input".into(),
                        "assistant:busy".into(),
                        1,
                    )?;
                }
                store.submit_interaction(
                    "question",
                    &session,
                    None,
                    InteractionKind::DefinitionRevision,
                    serde_json::json!({}),
                    true,
                )?;
                store.process_interaction("question", 0, answer.clone())?;
                store
                    .record_interaction_continuation(
                        "question",
                        InteractionContinuation {
                            command_id: target.as_str().into(),
                            turn_id: Some(target.clone()),
                            error: None,
                        },
                    )
                    .unwrap();
                store
                    .enqueue_message(
                        &session,
                        target.clone(),
                        QueuedMessageInput {
                            image_offsets: Vec::new(),
                            intent_snapshot: None,
                            model: "model".into(),
                            reasoning_effort: None,
                            service_tier: None,
                            content: content.into(),
                            images: vec![],
                            output_locale: "en-US".into(),
                            permission_mode: "requestApproval".into(),
                        },
                    )
                    .unwrap();
                if busy {
                    assert!(store.claim_queued_message(&session).unwrap().is_none());
                    store.finish_turn(&busy_turn, AgentTurnStatus::Completed, None, None, 2)?;
                }
                assert_eq!(
                    store
                        .claim_queued_message(&session)
                        .unwrap()
                        .unwrap()
                        .turn_id,
                    target
                );
                Ok(())
            })
            .unwrap();
        let event_id = format!("user:{}", target.as_str());
        let (cancel, _) = mpsc::channel();
        let mut guard = controller
            .register_turn_with_human_event(
                "continue".into(),
                project.clone(),
                session.clone(),
                "model".into(),
                None,
                None,
                Some("requestApproval".into()),
                target.clone(),
                "continued-input".into(),
                "assistant:continue".into(),
                Some(
                    crate::agent_runtime::AgentInputDisplay {
                        image_offsets: Vec::new(),
                        source: SessionMessageSource::Sdable,
                        kind: SessionEventKind::UserMessage,
                        display_text: Some("Continue after interaction".into()),
                        human_input: None,
                        image_count: 0,
                    }
                    .to_session_event(event_id.clone(), 0, content, &[]),
                ),
                None,
                cancel,
            )
            .unwrap_or_else(|error| {
                panic!(
                    "predefined continuation admission failed: {error}",
                    error = error.as_error()
                )
            });
        let snapshot = controller.snapshot(&project).unwrap();
        assert_eq!(
            snapshot.anchor(&session, &event_id).unwrap().source,
            Some(SessionMessageSource::Sdable)
        );
        assert_eq!(
            snapshot.interaction("question").unwrap().result,
            Some(answer.clone())
        );
        let history = controller.history_messages(session.as_str()).unwrap().0;
        let visible = history
            .iter()
            .find(|event| event.event_id == event_id)
            .unwrap();
        assert_eq!(visible.content, "Continue after interaction");
        assert_eq!(visible.parts[0].text, content);
        controller
            .mutate_durable_turn(&project, |store| {
                store.finish_turn(&target, AgentTurnStatus::Completed, None, None, now_ms())?;
                Ok(())
            })
            .unwrap();
        guard.mark_terminal_persisted_for_test();
        drop(guard);
        let restored = SessionStore::load_project(&path, &project).unwrap();
        assert_eq!(
            restored.anchor(&session, &event_id).unwrap().source,
            Some(SessionMessageSource::Sdable)
        );
        assert_eq!(
            restored.interaction("question").unwrap().result,
            Some(answer)
        );
        assert!(restored.turn(&target).is_some());
    }
}

#[test]
fn refine_session_title_uses_the_admitted_human_direction() {
    use sdable_core::session::{AgentTrigger, SessionEventKind, SessionMessageSource, TurnId};
    let project = ProjectId::from("project:refine-title".to_owned());
    let mut store = SessionStore::default();
    let directory = tempfile::tempdir().unwrap();
    let mut sessions = Vec::new();
    for name in ["with-direction", "default"] {
        let session = store
            .open_change_session(
                &project,
                "change:plan".to_owned().into(),
                vec![],
                sdable_core::authority::Stage::Running,
                None,
                "codex".into(),
                name.into(),
            )
            .unwrap();
        sessions.push(
            store
                .bind_intent(&session.id, AgentTrigger::RefinePlan)
                .unwrap()
                .id,
        );
    }
    let path = directory.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, path).unwrap();
    for (index, session) in sessions.into_iter().enumerate() {
        let turn = TurnId::from(format!("turn:{index}"));
        let (cancel, _receiver) = mpsc::channel();
        let display = crate::agent_runtime::AgentInputDisplay {
            image_offsets: Vec::new(),
            source: SessionMessageSource::Sdable,
            kind: SessionEventKind::UserMessage,
            display_text: Some("调整方案".into()),
            human_input: (index == 0).then(|| crate::agent_runtime::PredefinedHumanInput {
                text: "缩小范围\n补充取消场景".into(),
                task_bytes: Some("默认任务".len()),
            }),
            image_count: 0,
        };
        let body = if index == 0 {
            "默认任务\n\n缩小范围\n补充取消场景"
        } else {
            "默认任务"
        };
        let _guard = controller
            .register_turn_with_human_event(
                session.as_str().into(),
                project.clone(),
                session.clone(),
                "model".into(),
                None,
                None,
                None,
                turn.clone(),
                format!("fingerprint:{index}"),
                format!("assistant:{}", turn.as_str()),
                Some(display.to_session_event(format!("user:{}", turn.as_str()), 0, body, &[])),
                None,
                cancel,
            )
            .unwrap();
        let title = controller
            .read_session(&session)
            .unwrap()
            .session(&session)
            .unwrap()
            .title;
        assert_eq!(
            title.as_deref(),
            Some(if index == 0 {
                "调整方案 | 缩小范围 补充取消场景"
            } else {
                "调整方案"
            })
        );
    }
}
