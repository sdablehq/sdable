#![cfg(test)]
use super::*;

#[test]
fn pause_reconciles_orphan_turn_and_leaves_queue_paused() {
    use sdable_core::{
        error::ErrorScope,
        session::{
            AgentTurnOutcome, AgentTurnStatus, QueueMessageState, QueuePauseReason,
            QueuedMessageInput, TurnId,
        },
    };
    let root = tempfile::tempdir().unwrap();
    let controller = Arc::new(SessionController::new());
    let (project, session, path) = register(&controller, root.path(), "pause-orphan");
    let turn = TurnId::from("orphan-turn".to_string());
    let (cancel, _) = mpsc::channel();
    let mut guard = controller
        .register_turn(
            "orphan-stream".into(),
            project.clone(),
            session.clone(),
            "model".into(),
            None,
            None,
            None,
            turn.clone(),
            "input".into(),
            "assistant:orphan".into(),
            cancel,
        )
        .unwrap();
    guard.mark_running().unwrap();
    controller
        .mark_session_turn_dispatched(session.as_str())
        .unwrap();
    {
        let mut store = controller.lock_family(&session).unwrap();
        let mut next = store.clone();
        next.enqueue_message(
            &session,
            TurnId::from("queued-after-orphan".to_string()),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: "fixture".into(),
                reasoning_effort: None,
                service_tier: None,
                content: "do not replay".into(),
                images: vec![],
                output_locale: "zh-CN".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
        store.persist(next).unwrap();
    }
    let lock = rusqlite::Connection::open(&path).unwrap();
    lock.execute_batch("BEGIN IMMEDIATE").unwrap();
    let mut error = ErrorScope::named("hostTaskPanicked").message("original worker panic");
    assert!(guard.observe_interruption(&mut error).is_err());
    drop(guard);
    lock.execute_batch("ROLLBACK").unwrap();
    assert_eq!(
        SessionStore::read_project_snapshot(&path, &project)
            .unwrap()
            .turn(&turn)
            .unwrap()
            .status,
        AgentTurnStatus::Running
    );
    controller.cancel_turn(session.as_str()).unwrap();
    let stored = SessionStore::read_project_snapshot(&path, &project).unwrap();
    let recorded = stored.turn(&turn).unwrap();
    assert_eq!(recorded.status, AgentTurnStatus::Interrupted);
    assert_eq!(recorded.outcome, Some(AgentTurnOutcome::Unknown));
    assert_eq!(stored.turns_for_session(&session).len(), 1);
    let queue = stored.message_queue(&session).unwrap();
    assert!(queue.paused);
    assert_eq!(queue.pause_reason, Some(QueuePauseReason::Interrupted));
    assert_eq!(queue.messages.len(), 1);
    assert_eq!(queue.messages[0].state, QueueMessageState::Suspended);
    assert_eq!(queue.messages[0].input.content, "do not replay");
}

#[test]
fn pause_does_not_settle_turn_while_its_worker_still_runs() {
    use sdable_core::session::{AgentTurnOutcome, AgentTurnStatus, TurnId};
    let root = tempfile::tempdir().unwrap();
    let controller = Arc::new(SessionController::new());
    let (project, session, path) = register(&controller, root.path(), "pause-worker");
    let turn = TurnId::from("worker-turn".to_string());
    let (cancel, _) = mpsc::channel();
    let mut guard = controller
        .register_turn(
            "worker-stream".into(),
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
    guard.mark_running().unwrap();
    controller
        .mark_session_turn_dispatched(session.as_str())
        .unwrap();
    let worker = controller.begin_turn_work(session.as_str()).unwrap();
    guard.retain_interruption("observed before worker ended".into());
    drop(guard);
    let error = controller.cancel_turn(session.as_str()).unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("worker has not finished")
    );
    assert_eq!(
        SessionStore::read_project_snapshot(&path, &project)
            .unwrap()
            .turn(&turn)
            .unwrap()
            .status,
        AgentTurnStatus::Running
    );
    drop(worker);
    controller.cancel_turn(session.as_str()).unwrap();
    let stored = SessionStore::read_project_snapshot(&path, &project).unwrap();
    let recorded = stored.turn(&turn).unwrap();
    assert_eq!(recorded.status, AgentTurnStatus::Interrupted);
    assert_eq!(recorded.outcome, Some(AgentTurnOutcome::Unknown));
}

#[test]
fn stop_reconciliation_reports_unwritable_store_then_recovers() {
    use sdable_core::{
        error::ErrorScope,
        session::{AgentTurnOutcome, AgentTurnStatus, TurnId},
    };
    let root = tempfile::tempdir().unwrap();
    let controller = Arc::new(SessionController::new());
    let (project, session, path) = register(&controller, root.path(), "stop-recovery");
    let turn = TurnId::from("stop-recovery-turn".to_string());
    let (cancel, _) = mpsc::channel();
    let mut guard = controller
        .register_turn(
            "stop-recovery-stream".into(),
            project.clone(),
            session.clone(),
            "model".into(),
            None,
            None,
            None,
            turn.clone(),
            "input".into(),
            "assistant:stop-recovery".into(),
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
    assert!(guard.observe_interruption(&mut error).is_err());
    drop(guard);
    lock.execute_batch("ROLLBACK").unwrap();
    lock.execute_batch("BEGIN IMMEDIATE").unwrap();
    let failure = controller
        .reconcile_stopped_session_turns(std::slice::from_ref(&session))
        .unwrap_err();
    assert!(
        failure
            .as_error()
            .to_string()
            .contains("One or more Agent Turns were not settled")
    );
    assert_eq!(
        SessionStore::read_project_snapshot(&path, &project)
            .unwrap()
            .turn(&turn)
            .unwrap()
            .status,
        AgentTurnStatus::Running
    );
    lock.execute_batch("ROLLBACK").unwrap();
    controller
        .reconcile_stopped_session_turns(&[session.clone()])
        .unwrap();
    let recorded = SessionStore::read_project_snapshot(&path, &project)
        .unwrap()
        .turn(&turn)
        .unwrap();
    assert_eq!(recorded.status, AgentTurnStatus::Interrupted);
    assert_eq!(recorded.outcome, Some(AgentTurnOutcome::Unknown));
}

#[test]
fn batch_stop_reconciliation_pauses_queue_before_settling_orphan_turn() {
    use sdable_core::{
        error::ErrorScope,
        session::{
            AgentTurnOutcome, AgentTurnStatus, QueueMessageState, QueuePauseReason,
            QueuedMessageInput, TurnId,
        },
    };
    let root = tempfile::tempdir().unwrap();
    let controller = Arc::new(SessionController::new());
    let (project, session, path) = register(&controller, root.path(), "batch-queue");
    let turn = TurnId::from("batch-queue-turn".to_string());
    let (cancel, _) = mpsc::channel();
    let mut guard = controller
        .register_turn(
            "batch-queue-stream".into(),
            project.clone(),
            session.clone(),
            "model".into(),
            None,
            None,
            None,
            turn.clone(),
            "input".into(),
            "assistant:batch-queue".into(),
            cancel,
        )
        .unwrap();
    guard.mark_running().unwrap();
    controller
        .mark_session_turn_dispatched(session.as_str())
        .unwrap();
    {
        let mut store = controller.lock_family(&session).unwrap();
        let mut next = store.clone();
        next.enqueue_message(
            &session,
            TurnId::from("queued-old-prompt".to_string()),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: "fixture".into(),
                reasoning_effort: None,
                service_tier: None,
                content: "old prompt must not replay".into(),
                images: vec![],
                output_locale: "zh-CN".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
        store.persist(next).unwrap();
    }
    let lock = rusqlite::Connection::open(&path).unwrap();
    lock.execute_batch("BEGIN IMMEDIATE").unwrap();
    let mut error = ErrorScope::named("hostTaskPanicked").message("original worker panic");
    assert!(guard.observe_interruption(&mut error).is_err());
    drop(guard);
    lock.execute_batch("ROLLBACK").unwrap();
    controller
        .reconcile_stopped_session_turns(std::slice::from_ref(&session))
        .unwrap();
    let mut stored = SessionStore::read_project_snapshot(&path, &project).unwrap();
    let recorded = stored.turn(&turn).unwrap();
    assert_eq!(recorded.status, AgentTurnStatus::Interrupted);
    assert_eq!(recorded.outcome, Some(AgentTurnOutcome::Unknown));
    {
        let queue = stored.message_queue(&session).unwrap();
        assert!(queue.paused);
        assert_eq!(queue.pause_reason, Some(QueuePauseReason::Interrupted));
        assert_eq!(queue.messages.len(), 1);
        assert_eq!(queue.messages[0].state, QueueMessageState::Suspended);
    }
    assert!(stored.claim_queued_message(&session).unwrap().is_none());
}

#[test]
fn guard_drop_without_observed_cause_also_pauses_orphan_queue() {
    use sdable_core::session::{
        AgentTurnOutcome, AgentTurnStatus, QueueMessageState, QueuePauseReason, QueuedMessageInput,
        TurnId,
    };
    let root = tempfile::tempdir().unwrap();
    let controller = Arc::new(SessionController::new());
    let (project, session, path) = register(&controller, root.path(), "drop-queue");
    let turn = TurnId::from("drop-queue-turn".to_string());
    let (cancel, _) = mpsc::channel();
    let guard = controller
        .register_turn(
            "drop-queue-stream".into(),
            project.clone(),
            session.clone(),
            "model".into(),
            None,
            None,
            None,
            turn.clone(),
            "input".into(),
            "assistant:drop-queue".into(),
            cancel,
        )
        .unwrap();
    guard.mark_running().unwrap();
    controller
        .mark_session_turn_dispatched(session.as_str())
        .unwrap();
    {
        let mut store = controller.lock_family(&session).unwrap();
        let mut next = store.clone();
        next.enqueue_message(
            &session,
            TurnId::from("queued-after-drop".to_string()),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: "fixture".into(),
                reasoning_effort: None,
                service_tier: None,
                content: "old prompt must not replay".into(),
                images: vec![],
                output_locale: "zh-CN".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
        store.persist(next).unwrap();
    }
    let lock = rusqlite::Connection::open(&path).unwrap();
    lock.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(guard.mark_settling().is_err());
    lock.execute_batch("ROLLBACK").unwrap();
    drop(guard);
    let mut stored = SessionStore::read_project_snapshot(&path, &project).unwrap();
    let recorded = stored.turn(&turn).unwrap();
    assert_eq!(recorded.status, AgentTurnStatus::Interrupted);
    assert_eq!(recorded.outcome, Some(AgentTurnOutcome::Unknown));
    {
        let queue = stored.message_queue(&session).unwrap();
        assert!(queue.paused);
        assert_eq!(queue.pause_reason, Some(QueuePauseReason::Interrupted));
        assert_eq!(queue.messages.len(), 1);
        assert_eq!(queue.messages[0].state, QueueMessageState::Suspended);
    }
    assert!(stored.claim_queued_message(&session).unwrap().is_none());
}

#[test]
fn stop_family_uses_same_durable_cancellation_during_quiescing_and_preserves_failed_parent() {
    use sdable_core::session::{AgentTurnStatus, TurnId};
    for quiescing in [false, true] {
        for fail_parent in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let controller = Arc::new(SessionController::new());
            let (project, parent, path) = register(&controller, dir.path(), "family");
            let parent_turn = TurnId::from("parent-turn".to_string());
            let (parent_tx, parent_rx) = mpsc::channel();
            let mut parent_guard = controller
                .register_turn(
                    "parent-stream".into(),
                    project.clone(),
                    parent.clone(),
                    "model".into(),
                    None,
                    None,
                    None,
                    parent_turn.clone(),
                    "parent-input".into(),
                    "parent-event".into(),
                    parent_tx,
                )
                .unwrap();
            let child = {
                let mut store = controller.lock_family(&parent).unwrap();
                let mut next = store.clone();
                let child = next
                    .admit_delegated_session(
                        &parent,
                        &parent_turn,
                        "child-invocation",
                        "task",
                        "codex",
                        "model",
                        None,
                        None,
                    )
                    .unwrap()
                    .session
                    .id;
                next.bind_delegated_workspace(&child, dir.path().to_string_lossy().into_owned())
                    .unwrap();
                store.persist(next).unwrap();
                child
            };
            let child_turn = TurnId::from("child-turn".to_string());
            let (child_tx, child_rx) = mpsc::channel();
            let mut child_guard = controller
                .register_turn(
                    "child-stream".into(),
                    project.clone(),
                    child.clone(),
                    "model".into(),
                    None,
                    None,
                    None,
                    child_turn.clone(),
                    "child-input".into(),
                    "child-event".into(),
                    child_tx,
                )
                .unwrap();
            let parent_before = SessionStore::read_project_snapshot(&path, &project)
                .unwrap()
                .turn(&parent_turn)
                .unwrap()
                .status;
            if fail_parent {
                FAIL_TURN_PERSIST.with(|fault| *fault.borrow_mut() = Some(parent_turn.clone()));
            }
            if quiescing {
                parent_guard.continuation().set_phase_for_test("Quiescing");
            }
            let result = if quiescing {
                controller.signal_sessions_with_continuation(
                    &project,
                    &[parent.clone()],
                    parent_guard.continuation(),
                )
            } else {
                controller.cancel_turn(parent.as_str())
            };
            if fail_parent {
                let error = result.unwrap_err();
                assert!(
                    error
                        .as_error()
                        .to_string()
                        .contains("injected parent turn persistence failure")
                );
                FAIL_TURN_PERSIST.with(|fault| assert!(fault.borrow().is_none()));
            } else {
                result.unwrap();
            }
            let actual = SessionStore::read_project_snapshot(&path, &project).unwrap();
            assert_eq!(
                actual.turn(&child_turn).unwrap().status,
                AgentTurnStatus::Cancelling
            );
            assert!(child_rx.try_recv().is_ok());
            if fail_parent {
                assert_eq!(actual.turn(&parent_turn).unwrap().status, parent_before);
                assert!(parent_rx.try_recv().is_err());
            } else {
                assert_eq!(
                    actual.turn(&parent_turn).unwrap().status,
                    AgentTurnStatus::Cancelling
                );
                assert!(parent_rx.try_recv().is_ok());
            }
            parent_guard.mark_terminal_persisted_for_test();
            child_guard.mark_terminal_persisted_for_test();
        }
    }
}
