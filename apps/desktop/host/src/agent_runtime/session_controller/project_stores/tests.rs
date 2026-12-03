#![cfg(test)]
use super::*;
#[test]
fn candidate_session_store_is_not_visible_to_business_or_other_project_snapshots() {
    let dir = tempfile::tempdir().unwrap();
    let controller = SessionController::new();
    let (active, _, _) = register(&controller, dir.path(), "active");
    let candidate = ProjectId::from("candidate".to_owned());
    let path = dir.path().join("candidate.sqlite");
    let mut initial = SessionStore::default();
    let session = initial
        .open_global_session(
            &candidate,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "original-session".into(),
        )
        .unwrap()
        .id;
    initial
        .enqueue_message(
            &session,
            sdable_core::session::TurnId::from("original-turn".to_owned()),
            sdable_core::session::QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: "fixture".into(),
                reasoning_effort: None,
                service_tier: None,
                content: "original pending input".into(),
                images: vec![],
                output_locale: "zh-CN".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
    SessionStore::create_project_database(&path, &candidate, &initial).unwrap();
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::preparing();
    controller
        .register_with_lifecycle(&candidate, path, lifecycle.clone())
        .unwrap();
    lifecycle.set("Activating");
    assert!(controller.lock(&candidate).is_err());
    assert!(controller.project_stop_sessions(&candidate).is_err());
    assert!(
        controller
            .project_stop_sessions_with_recovery(&candidate, Some(&lifecycle))
            .unwrap()
            .is_empty()
    );
    controller
        .signal_project_session_families_with_recovery(&candidate, Some(&lifecycle))
        .unwrap();
    let recovered = controller
        .read_scope_with_recovery(
            &candidate,
            &sdable_core::session::SessionReadScope::Family(session.clone()),
            Some(&lifecycle),
        )
        .unwrap();
    let queue = recovered.message_queue(&session).unwrap();
    assert!(queue.paused);
    assert_eq!(queue.messages[0].input.content, "original pending input");
    assert_eq!(
        queue.messages[0].state,
        sdable_core::session::QueueMessageState::Suspended
    );
    drop(recovered);
    assert!(controller.lock(&active).is_ok());
    assert_eq!(controller.all_snapshots().unwrap().len(), 1);
    lifecycle.set("Active");
    assert!(controller.lock(&candidate).is_ok());
    assert_eq!(controller.all_snapshots().unwrap().len(), 2);
}
fn register(
    controller: &SessionController,
    root: &Path,
    name: &str,
) -> (ProjectId, SessionId, PathBuf) {
    let project = ProjectId::from(name.to_string());
    let mut initial = SessionStore::default();
    let session = initial
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "same-command".into(),
        )
        .unwrap();
    let path = root.join(format!("{name}.sqlite"));
    SessionStore::create_project_database(&path, &project, &initial).unwrap();
    controller.register(&project, path.clone()).unwrap();
    (project, session.id, path)
}
#[test]
fn strict_registry_routes_commands_and_rejects_wrong_or_missing_database() {
    let dir = tempfile::tempdir().unwrap();
    let controller = SessionController::new();
    let (a, session_a, path_a) = register(&controller, dir.path(), "a");
    let (b, session_b, path_b) = register(&controller, dir.path(), "b");
    assert!(
        controller
            .register(&ProjectId::from("wrong".to_string()), path_a.clone())
            .is_err()
    );
    let missing = dir.path().join("missing.sqlite");
    assert!(
        controller
            .register(&ProjectId::from("missing".to_string()), missing.clone())
            .is_err()
    );
    assert!(!missing.exists());
    assert_eq!(controller.all_snapshots().unwrap().len(), 2);
    assert_eq!(
        controller.lock_session(&session_a).unwrap().project_id(),
        &a
    );
    assert_eq!(controller.lock_session(&session_b).unwrap().path(), path_b);
    let mut a_store = controller.lock(&a).unwrap();
    let mut next = a_store.clone();
    next.record_model_selection(&session_a, "pick".into(), 0, "model-a".into(), None, None)
        .unwrap();
    a_store.persist(next).unwrap();
    drop(a_store);
    assert_eq!(
        controller
            .snapshot(&b)
            .unwrap()
            .session(&session_b)
            .unwrap()
            .model,
        None
    );
    let mut a_store = controller.lock(&a).unwrap();
    let mut next = a_store.clone();
    std::fs::remove_file(&path_a).unwrap();
    next.record_model_selection(
        &session_a,
        "pick2".into(),
        1,
        "model-next".into(),
        None,
        None,
    )
    .unwrap();
    assert!(a_store.persist(next).is_err());
    drop(a_store);
    assert!(!path_a.exists());
    assert!(SessionStore::load_project(&path_b, &b).is_ok());
}
#[test]
fn active_turn_keeps_original_project_and_removal_rejects_late_checkpoint() {
    let dir = tempfile::tempdir().unwrap();
    let controller = Arc::new(SessionController::new());
    let (a, session_a, path_a) = register(&controller, dir.path(), "a");
    let (b, session_b, path_b) = register(&controller, dir.path(), "b");
    let (cancel, _) = mpsc::channel();
    let turn = sdable_core::session::TurnId::from("turn-a".to_string());
    let guard = controller
        .register_turn(
            "a-stream".into(),
            a.clone(),
            session_a.clone(),
            "model".into(),
            None,
            None,
            None,
            turn.clone(),
            "input".into(),
            "event".into(),
            cancel,
        )
        .unwrap();
    guard.mark_running().unwrap();
    assert!(controller.remove(&a).is_err());
    assert!(controller.snapshot(&b).unwrap().turn(&turn).is_none());
    let (cancel, _) = mpsc::channel();
    assert!(
        controller
            .register_turn(
                "wrong-project".into(),
                a.clone(),
                session_b,
                "model".into(),
                None,
                None,
                None,
                sdable_core::session::TurnId::from("wrong".to_string()),
                "input".into(),
                "event".into(),
                cancel
            )
            .is_err()
    );
    drop(guard);
    assert!(
        SessionStore::read_project_snapshot(&path_a, &a)
            .unwrap()
            .turn(&turn)
            .unwrap()
            .status
            .is_terminal()
    );
    controller.remove(&a).unwrap();
    std::fs::remove_file(&path_a).unwrap();
    assert!(controller.cancel_turn(session_a.as_str()).is_err());
    assert!(controller.lock_session(&session_a).is_err());
    assert!(!path_a.exists());
    assert!(SessionStore::load_project(&path_b, &b).is_ok());
}

#[test]
fn one_project_sql_guard_does_not_block_another_and_closed_handle_cannot_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let controller = Arc::new(SessionController::new());
    let (a, _, _) = register(&controller, dir.path(), "a");
    let (b, session_b, _) = register(&controller, dir.path(), "b");
    let (cancel, _) = mpsc::channel();
    let b_turn = sdable_core::session::TurnId::from("b-turn".to_string());
    let _turn_guard = controller
        .register_turn(
            "b-stream".into(),
            b.clone(),
            session_b.clone(),
            "model".into(),
            None,
            None,
            None,
            b_turn.clone(),
            "input".into(),
            "event".into(),
            cancel,
        )
        .unwrap();
    let old_a = controller.stores.lock().unwrap().get(&a).unwrap().clone();
    let held_a = controller.lock(&a).unwrap();
    let other = Arc::clone(&controller);
    let (sent, received) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        sent.send(
            other.snapshot(&b).unwrap().session(&session_b).is_some()
                && other.lock_session(&session_b).is_ok()
                && other.lock_turn(&b_turn).is_ok(),
        )
        .unwrap();
    });
    assert!(received.recv_timeout(Duration::from_secs(2)).unwrap());
    worker.join().unwrap();
    drop(held_a);
    controller.remove(&a).unwrap();
    assert!(old_a.writer.lock().is_err());
    assert!(old_a.reader.lock().is_err());
    assert!(controller.lock(&a).is_err());
}

#[test]
fn reader_scope_remains_independent_from_the_same_project_session_writer() {
    let dir = tempfile::tempdir().unwrap();
    let controller = Arc::new(SessionController::new());
    let (project, session, _) = register(&controller, dir.path(), "reader-writer");
    let held_writer = controller.lock_session(&session).unwrap();
    let worker_controller = Arc::clone(&controller);
    let worker_project = project.clone();
    let worker_session = session.clone();
    let (sent, received) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        sent.send(worker_controller.read_scope(
            &worker_project,
            &sdable_core::session::SessionReadScope::Session(worker_session),
        ))
        .unwrap();
    });
    let observed = received.recv_timeout(Duration::from_secs(2));
    drop(held_writer);
    reader.join().unwrap();
    assert!(
        observed
            .expect("Session reader uses the independent Project reader handle")
            .is_ok()
    );
}

#[test]
fn recovery_writer_serializes_with_a_normal_session_writer() {
    let dir = tempfile::tempdir().unwrap();
    let controller = Arc::new(SessionController::new());
    let project = ProjectId::from("recovery-writer".to_owned());
    let mut initial = SessionStore::default();
    let session = initial
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "same-command".into(),
        )
        .unwrap()
        .id;
    let path = dir.path().join("recovery-writer.sqlite");
    SessionStore::create_project_database(&path, &project, &initial).unwrap();
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::active_for_test();
    controller
        .register_with_lifecycle(&project, path, lifecycle.clone())
        .unwrap();
    let held_writer = controller.lock_session(&session).unwrap();
    let worker = Arc::clone(&controller);
    let worker_project = project.clone();
    let worker_session = session.clone();
    let worker_lifecycle = lifecycle.clone();
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let recovery = std::thread::spawn(move || {
        let guard = worker.lock_writer_scope_with_recovery(
            &worker_project,
            &sdable_core::session::SessionReadScope::Session(worker_session),
            &worker_lifecycle,
        );
        done_tx.send(guard.is_ok()).unwrap();
    });
    assert!(
        done_rx.recv_timeout(Duration::from_millis(100)).is_err(),
        "recovery mutation must wait for the normal Session writer"
    );
    drop(held_writer);
    assert!(
        done_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("recovery writer acquires after the normal writer releases")
    );
    recovery.join().unwrap();
}

#[test]
fn concurrent_projects_cannot_persist_the_same_turn_identity() {
    let dir = tempfile::tempdir().unwrap();
    let controller = Arc::new(SessionController::new());
    let (a, session_a, path_a) = register(&controller, dir.path(), "a");
    let (b, session_b, path_b) = register(&controller, dir.path(), "b");
    let turn = sdable_core::session::TurnId::from("shared-turn".to_string());
    let barrier = Arc::new(std::sync::Barrier::new(3));
    let workers: Vec<_> = [
        (a.clone(), session_a, path_a),
        (b.clone(), session_b, path_b),
    ]
    .into_iter()
    .map(|(project, session, path)| {
        let controller = Arc::clone(&controller);
        let barrier = Arc::clone(&barrier);
        let turn = turn.clone();
        std::thread::spawn(move || {
            let mut guard = controller.lock(&project).unwrap();
            let mut next = guard.clone();
            next.begin_turn(
                turn.clone(),
                &session,
                "model".into(),
                None,
                None,
                None,
                "input".into(),
                "event".into(),
                1,
            )
            .unwrap();
            barrier.wait();
            let persisted = guard.persist(next).is_ok();
            (project, path, persisted)
        })
    })
    .collect();
    barrier.wait();
    let results: Vec<_> = workers
        .into_iter()
        .map(|worker| worker.join().unwrap())
        .collect();
    assert_eq!(
        results
            .iter()
            .filter(|(_, _, persisted)| *persisted)
            .count(),
        1
    );
    let winner = results.iter().find(|(_, _, persisted)| *persisted).unwrap();
    assert_eq!(controller.lock_turn(&turn).unwrap().project_id(), &winner.0);
    for (project, path, persisted) in results {
        assert_eq!(
            SessionStore::read_project_snapshot(&path, &project)
                .unwrap()
                .turn(&turn)
                .is_some(),
            persisted,
        );
    }
}

#[test]
fn observed_turn_interruption_preserves_original_fact_and_committed_success() {
    use sdable_core::{
        error::ErrorScope,
        session::{AgentTurnOutcome, AgentTurnStatus, TurnId},
    };
    for already_committed in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let controller = Arc::new(SessionController::new());
        let (project, session, path) = register(&controller, root.path(), "interruption");
        let turn = TurnId::from("original-turn".to_string());
        let (cancel, _) = mpsc::channel();
        let mut guard = controller
            .register_turn(
                "original-stream".into(),
                project.clone(),
                session,
                "model".into(),
                None,
                None,
                None,
                turn.clone(),
                "input".into(),
                "original-event".into(),
                cancel,
            )
            .unwrap();
        guard.mark_running().unwrap();
        guard
            .dispatch_started_handle()
            .store(true, std::sync::atomic::Ordering::SeqCst);
        if already_committed {
            controller
                .mutate_durable_turn(&project, |store| {
                    store
                        .finish_turn(&turn, AgentTurnStatus::Completed, None, None, now_ms())
                        .map(|_| ())
                })
                .unwrap();
        }
        let mut error = ErrorScope::named("hostTaskPanicked").message("original worker panic");
        let id = error.error_id().unwrap().to_owned();
        guard.observe_interruption(&mut error).unwrap();
        drop(guard);
        let store = SessionStore::read_project_snapshot(&path, &project).unwrap();
        let recorded = store.turn(&turn).unwrap();
        assert_eq!(error.error_id(), Some(id.as_str()));
        assert_eq!(recorded.id, turn);
        assert_eq!(controller.active_turn_count(), 0);
        if already_committed {
            assert_eq!(recorded.status, AgentTurnStatus::Completed);
            assert_eq!(recorded.outcome, Some(AgentTurnOutcome::Completed));
            assert!(recorded.error.is_none());
        } else {
            assert_eq!(recorded.status, AgentTurnStatus::Interrupted);
            assert_eq!(recorded.outcome, Some(AgentTurnOutcome::Unknown));
            assert_eq!(recorded.error.as_deref(), Some("original worker panic"));
        }
        assert!(crate::control_plane::exit::pending_session_turns(&store, &project).is_empty());
    }
}

#[test]
fn failed_turn_save_remains_an_exit_fact_after_guard_drop_and_recovery_does_not_replay() {
    use sdable_core::{
        error::ErrorScope,
        session::{AgentTurnOutcome, AgentTurnStatus, TurnId},
    };
    let root = tempfile::tempdir().unwrap();
    let controller = Arc::new(SessionController::new());
    let (project, session, path) = register(&controller, root.path(), "write-failure");
    let turn = TurnId::from("original-turn".to_string());
    let (cancel, _) = mpsc::channel();
    let mut guard = controller
        .register_turn(
            "original-stream".into(),
            project.clone(),
            session.clone(),
            "model".into(),
            None,
            None,
            None,
            turn.clone(),
            "input".into(),
            "original-event".into(),
            cancel,
        )
        .unwrap();
    guard.mark_running().unwrap();
    controller
        .mark_session_turn_dispatched(session.as_str())
        .unwrap();
    let lock = rusqlite::Connection::open(&path).unwrap();
    lock.execute_batch("BEGIN IMMEDIATE").unwrap();
    let mut error = ErrorScope::named("hostTaskPanicked").message("original worker panic");
    let failure = guard.observe_interruption(&mut error).unwrap_err();
    error.handling_failed(ErrorScope::named("errorHandlingFailed").capture(failure));
    drop(guard);
    lock.execute_batch("ROLLBACK").unwrap();
    assert_eq!(controller.active_turn_count(), 0);
    let stored = SessionStore::read_project_snapshot(&path, &project).unwrap();
    assert_eq!(stored.turn(&turn).unwrap().status, AgentTurnStatus::Running);
    assert_eq!(
        crate::control_plane::exit::pending_session_turns(&stored, &project).len(),
        1
    );
    assert_eq!(error.technical_detail, "original worker panic");
    assert_eq!(
        error.minimal_diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    controller.reconcile_stopped_turn(&session).unwrap();
    let mut recovered = SessionStore::read_project_snapshot(&path, &project).unwrap();
    let terminal = recovered.turn(&turn).unwrap();
    assert_eq!(terminal.status, AgentTurnStatus::Interrupted);
    assert_eq!(terminal.outcome, Some(AgentTurnOutcome::Unknown));
    assert_eq!(recovered.reconcile_interrupted_turns(now_ms()), 0);
    let reopened = SessionStore::load_project(&path, &project).unwrap();
    assert_eq!(reopened.turn(&turn), Some(terminal));
    assert!(crate::control_plane::exit::pending_session_turns(&reopened, &project).is_empty());
}

#[test]
fn stopped_turn_retry_requires_both_live_guard_and_queued_worker_to_end() {
    let root = tempfile::tempdir().unwrap();
    let controller = Arc::new(SessionController::new());
    let (project, session, path) = register(&controller, root.path(), "queued-worker");
    let turn = sdable_core::session::TurnId::from("original-worker-turn".to_owned());
    let (cancel, _) = mpsc::channel();
    let mut live = controller
        .register_turn(
            "original-worker-stream".into(),
            project.clone(),
            session.clone(),
            "model".into(),
            None,
            None,
            None,
            turn.clone(),
            "input".into(),
            "assistant:worker".into(),
            cancel,
        )
        .unwrap();
    live.mark_running().unwrap();
    controller
        .mark_session_turn_dispatched(session.as_str())
        .unwrap();
    let worker = controller.begin_turn_work(session.as_str()).unwrap();
    assert!(controller.reconcile_stopped_turn(&session).is_err());
    live.retain_interruption("original worker unwound".into());
    drop(live);
    assert_eq!(controller.active_turn_count(), 0);
    assert!(controller.reconcile_stopped_turn(&session).is_err());
    assert_eq!(
        SessionStore::read_project_snapshot(&path, &project)
            .unwrap()
            .turn(&turn)
            .unwrap()
            .status,
        sdable_core::session::AgentTurnStatus::Running
    );
    let unwind = crate::response::unwind::sync(
        "queued-worker",
        std::panic::AssertUnwindSafe(|| {
            let _worker = worker;
            panic!("original worker unwound");
        }),
    );
    assert!(unwind.is_err());
    controller.reconcile_stopped_turn(&session).unwrap();
    let stored = SessionStore::read_project_snapshot(&path, &project).unwrap();
    let completed = stored.turn(&turn).unwrap();
    assert_eq!(
        completed.outcome,
        Some(sdable_core::session::AgentTurnOutcome::Unknown)
    );
    assert_eq!(completed.id, turn);
    controller.reconcile_stopped_turn(&session).unwrap();
    assert_eq!(
        SessionStore::read_project_snapshot(&path, &project)
            .unwrap()
            .turn(&turn)
            .as_ref(),
        Some(&completed)
    );
}

#[test]
fn guard_drop_retries_failed_terminal_write_with_retained_cause() {
    use sdable_core::{
        error::ErrorScope,
        session::{AgentTurnOutcome, AgentTurnStatus, TurnId},
    };
    let root = tempfile::tempdir().unwrap();
    let controller = Arc::new(SessionController::new());
    let (project, session, path) = register(&controller, root.path(), "guard-retry");
    let turn = TurnId::from("guard-retry-turn".to_string());
    let (cancel, _) = mpsc::channel();
    let mut guard = controller
        .register_turn(
            "guard-retry-stream".into(),
            project.clone(),
            session.clone(),
            "model".into(),
            None,
            None,
            None,
            turn.clone(),
            "input".into(),
            "assistant:guard-retry".into(),
            cancel,
        )
        .unwrap();
    guard.mark_running().unwrap();
    controller
        .mark_session_turn_dispatched(session.as_str())
        .unwrap();
    let lock = rusqlite::Connection::open(&path).unwrap();
    lock.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(guard.mark_settling().is_err());
    let mut error = ErrorScope::named("hostTaskPanicked").message("original worker panic");
    assert!(guard.observe_interruption(&mut error).is_err());
    lock.execute_batch("ROLLBACK").unwrap();
    drop(guard);
    assert_eq!(controller.active_turn_count(), 0);
    let stored = SessionStore::read_project_snapshot(&path, &project).unwrap();
    let recorded = stored.turn(&turn).unwrap();
    assert_eq!(recorded.status, AgentTurnStatus::Interrupted);
    assert_eq!(recorded.outcome, Some(AgentTurnOutcome::Unknown));
    assert_eq!(recorded.error.as_deref(), Some("original worker panic"));
}

#[test]
fn late_settlement_does_not_rewrite_committed_turn_or_history() {
    let root = tempfile::tempdir().unwrap();
    let controller = Arc::new(SessionController::new());
    let (project, session, path) = register(&controller, root.path(), "late-settlement");
    let turn = sdable_core::session::TurnId::from("late-settlement-turn".to_owned());
    let (cancel, _) = mpsc::channel();
    let mut guard = controller
        .register_turn(
            "late-settlement-stream".into(),
            project.clone(),
            session.clone(),
            "model".into(),
            None,
            None,
            None,
            turn.clone(),
            "input".into(),
            "assistant:late-settlement".into(),
            cancel,
        )
        .unwrap();
    guard.mark_running().unwrap();
    let running = controller
        .with_family_owned(&session, |store| Ok((**store).clone()))
        .unwrap();
    let first = guard
        .settle(crate::agent_runtime::SessionTurnSettlement::Completed(
            crate::agent_runtime::TurnOutputSettlement {
                assistant_event_id: "assistant:late-settlement".into(),
                assistant_message: "committed output".into(),
                parts: Vec::new(),
                provider_turn_id: Some("provider:first".into()),
                provider_turns: Vec::new(),
                correction: None,
            },
        ))
        .unwrap();
    let history = controller.history_messages(session.as_str()).unwrap().0;
    let rejected = controller
        .with_family_owned(&session, |store| store.persist(running))
        .unwrap_err();
    assert_eq!(
        rejected.find_source::<sdable_core::session::SessionError>(),
        Some(&sdable_core::session::SessionError::TurnWriterMismatch)
    );
    let late = guard
        .settle(crate::agent_runtime::SessionTurnSettlement::Unknown(
            crate::agent_runtime::TurnFailureSettlement {
                assistant_event_id: "assistant:late-settlement".into(),
                diagnostic: "late unknown".into(),
                correction: None,
            },
        ))
        .unwrap();
    assert_eq!(late, first);
    assert_eq!(
        late.outcome,
        Some(sdable_core::session::AgentTurnOutcome::Completed)
    );
    assert_eq!(
        controller.history_messages(session.as_str()).unwrap().0,
        history
    );
    assert_eq!(
        SessionStore::read_project_snapshot(&path, &project)
            .unwrap()
            .turn(&turn)
            .as_ref(),
        Some(&first)
    );
}

#[test]
fn guard_drop_settles_while_an_unrelated_session_use_is_active() {
    use sdable_core::{
        error::ErrorScope,
        session::{AgentTurnOutcome, AgentTurnStatus, TurnId},
    };
    let root = tempfile::tempdir().unwrap();
    let controller = Arc::new(SessionController::new());
    let (project, session, path) = register(&controller, root.path(), "session-use");
    let turn = TurnId::from("session-use-turn".to_string());
    let (cancel, _) = mpsc::channel();
    let mut guard = controller
        .register_turn(
            "session-use-stream".into(),
            project.clone(),
            session.clone(),
            "model".into(),
            None,
            None,
            None,
            turn.clone(),
            "input".into(),
            "assistant:session-use".into(),
            cancel,
        )
        .unwrap();
    guard.mark_running().unwrap();
    controller
        .mark_session_turn_dispatched(session.as_str())
        .unwrap();
    let session_use = controller.begin_session_use(session.as_str()).unwrap();
    assert!(
        controller
            .runtime
            .has_session_turn_work(session.as_str())
            .unwrap()
    );
    let lock = rusqlite::Connection::open(&path).unwrap();
    lock.execute_batch("BEGIN IMMEDIATE").unwrap();
    let mut error = ErrorScope::named("hostTaskPanicked").message("original worker panic");
    assert!(guard.observe_interruption(&mut error).is_err());
    lock.execute_batch("ROLLBACK").unwrap();
    drop(guard);
    let stored = SessionStore::read_project_snapshot(&path, &project).unwrap();
    let recorded = stored.turn(&turn).unwrap();
    assert_eq!(recorded.status, AgentTurnStatus::Interrupted);
    assert_eq!(recorded.outcome, Some(AgentTurnOutcome::Unknown));
    assert_eq!(recorded.error.as_deref(), Some("original worker panic"));
    drop(session_use);
}

#[test]
fn unknown_reviewer_settlement_releases_only_the_admission_fence() {
    let root = tempfile::tempdir().unwrap();
    let controller = Arc::new(SessionController::new());
    let project = ProjectId::from("review-recovery".to_owned());
    let mut initial = SessionStore::default();
    let session = initial
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "reviewer".into(),
        )
        .unwrap();
    let turn = sdable_core::session::TurnId::from("unknown-review".to_owned());
    initial
        .begin_turn(
            turn.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "input".into(),
            "event".into(),
            1,
        )
        .unwrap();
    initial
        .finish_turn_unknown(&turn, "Host exited after dispatch".into(), 2)
        .unwrap();
    let path = root.path().join("review-recovery.sqlite");
    SessionStore::create_project_database(&path, &project, &initial).unwrap();
    controller.register(&project, path).unwrap();
    let recovered = controller.snapshot(&project).unwrap();
    assert_eq!(
        recovered.turn(&turn).unwrap().outcome,
        Some(sdable_core::session::AgentTurnOutcome::Unknown)
    );
    assert!(recovered.message_queue(&session.id).unwrap().paused);
    let stale = controller
        .settle_unknown_reviewer_execution(&project, &session.id, |_, _| {
            Err(ErrorInput::message("review basis changed"))
        })
        .unwrap_err();
    assert!(
        stale
            .as_error()
            .to_string()
            .contains("review basis changed")
    );
    assert!(
        controller
            .snapshot(&project)
            .unwrap()
            .message_queue(&session.id)
            .unwrap()
            .paused,
        "a stale validation must not release the delivery fence"
    );
    assert!(
        controller
            .settle_unknown_reviewer_execution(&project, &session.id, |_, _| Ok(()))
            .unwrap()
    );
    let settled = controller.snapshot(&project).unwrap();
    let queue = settled.message_queue(&session.id).unwrap();
    assert!(!queue.paused);
    assert_eq!(
        queue.pause_reason,
        Some(sdable_core::session::QueuePauseReason::Uncertain)
    );
    assert_eq!(
        settled.turn(&turn).unwrap().outcome,
        Some(sdable_core::session::AgentTurnOutcome::Unknown)
    );
    assert_eq!(
        settled.turn(&turn).unwrap().error.as_deref(),
        Some("Host exited after dispatch")
    );
    assert!(
        !controller
            .settle_unknown_reviewer_execution(&project, &session.id, |_, _| Ok(()))
            .unwrap()
    );
    let (cancel, _) = mpsc::channel();
    let live = controller
        .register_turn(
            "live-review".into(),
            project.clone(),
            session.id.clone(),
            "model".into(),
            None,
            None,
            None,
            sdable_core::session::TurnId::from("live-review-turn".to_owned()),
            "live-input".into(),
            "assistant:live-review".into(),
            cancel,
        )
        .unwrap();
    live.mark_running().unwrap();
    let error = controller
        .settle_unknown_reviewer_execution(&project, &session.id, |_, _| Ok(()))
        .unwrap_err();
    assert!(error.as_error().to_string().contains("still active"));
}

#[cfg(test)]
mod activity_notifications;
mod stop_reconciliation;
