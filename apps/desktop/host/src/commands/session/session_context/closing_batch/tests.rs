#![cfg(test)]
use super::*;
use sdable_core::{
    acceptance::AcceptClosing,
    authority::Stage,
    session::{SessionReadScope, SessionSpace, SessionStore},
};

struct Fixture {
    _dir: tempfile::TempDir,
    path: PathBuf,
    project: ProjectId,
    change: ChangeId,
    ids: Vec<SessionId>,
    unrelated: SessionId,
    controller: Arc<agent_runtime::SessionController>,
}
impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.sqlite");
        let project = ProjectId::from("batch-project".to_owned());
        let change = ChangeId::from("batch-change".to_owned());
        let mut store = SessionStore::default();
        let ids: Vec<SessionId> = (0..25)
            .map(|n| {
                let session = store
                    .open_change_session(
                        &project,
                        change.clone(),
                        vec![],
                        Stage::Ready,
                        None,
                        "codex".into(),
                        format!("open:{n}"),
                    )
                    .unwrap();
                session.id
            })
            .collect();
        let unrelated = store
            .open_global_session(
                &project,
                SessionSpace::Changes,
                "codex".into(),
                "unrelated".into(),
            )
            .unwrap()
            .id;
        SessionStore::create_project_database(&path, &project, &store).unwrap();
        let controller = Arc::new(agent_runtime::SessionController::new());
        controller
            .register_with_lifecycle(
                &project,
                path.clone(),
                crate::control_plane::project_handle::ProjectLifecycle::active_for_test(),
            )
            .unwrap();
        {
            let mut guard = controller.lock_change(&project, &change).unwrap();
            let mut next = guard.clone();
            for (n, id) in ids.iter().enumerate() {
                let session = next.session(id).unwrap();
                next.record_connection(
                    id,
                    format!("connect:{n}"),
                    session.revision,
                    SessionStatus::Connected,
                    None,
                )
                .unwrap();
            }
            guard.persist(next).unwrap();
        }
        Self {
            _dir: dir,
            path,
            project,
            change,
            ids,
            unrelated,
            controller,
        }
    }
    fn save(&self, closing: Option<&AcceptClosing>) -> Result<ClosingBatch, ErrorInput> {
        settle_closed_sessions(
            &self.controller,
            &self.project,
            &self.change,
            &self.ids,
            closing,
            None,
        )
    }
    fn read(&self) -> SessionStore {
        SessionStore::read_project_scope(&self.path, &self.project, &SessionReadScope::Project)
            .unwrap()
    }
}
fn closed() -> AcceptClosing {
    AcceptClosing {
        remaining: vec![],
        observed_at_ms: 1,
    }
}

#[test]
fn twenty_five_sessions_commit_once_and_recovery_does_not_write_again() {
    let f = Fixture::new();
    let before = f.read();
    let result = f.save(Some(&closed())).unwrap();
    assert_eq!(result.updated.len(), 25);
    let saved = f.read();
    for id in &f.ids {
        assert_eq!(
            saved.session(id).unwrap().revision,
            before.session(id).unwrap().revision + 1
        );
        assert_eq!(
            saved.session(id).unwrap().status,
            SessionStatus::Disconnected
        );
    }
    assert_eq!(saved.session(&f.unrelated), before.session(&f.unrelated));
    // A restart releases the old writer lease before the next controller takes it.
    f.controller.remove(&f.project).unwrap();
    let restarted = agent_runtime::SessionController::new();
    restarted
        .register_with_lifecycle(
            &f.project,
            f.path.clone(),
            crate::control_plane::project_handle::ProjectLifecycle::active_for_test(),
        )
        .unwrap();
    let replay = settle_closed_sessions(
        &restarted,
        &f.project,
        &f.change,
        &f.ids,
        Some(&closed()),
        None,
    )
    .unwrap();
    assert_eq!(replay.unchanged.len(), 25);
    assert!(replay.updated.is_empty());
    for id in &f.ids {
        assert_eq!(f.read().session(id), saved.session(id));
    }
}

#[test]
fn missing_close_proof_preserves_all_sessions() {
    let f = Fixture::new();
    let result = f.save(None).unwrap();
    assert_eq!(result.unconfirmed.len(), 25);
    assert!(result.updated.is_empty());
    for id in &f.ids {
        assert_eq!(
            f.read().session(id).unwrap().status,
            SessionStatus::Connected
        );
    }
}

#[test]
fn sqlite_write_admission_failure_preserves_whole_batch_then_retry_succeeds() {
    let f = Fixture::new();
    let before = f.read();
    let connection = rusqlite::Connection::open(&f.path).unwrap();
    connection.execute_batch("BEGIN IMMEDIATE").unwrap();
    let error = f.save(Some(&closed())).unwrap_err();
    assert!(
        error
            .find_source::<sdable_core::session::SessionError>()
            .is_some_and(|error| error.is_project_begin_busy()),
        "{error:?}"
    );
    for id in &f.ids {
        assert_eq!(f.read().session(id), before.session(id));
    }
    connection.execute_batch("ROLLBACK").unwrap();
    assert_eq!(f.save(Some(&closed())).unwrap().updated.len(), 25);
}

#[test]
fn mixed_archive_unchanged_and_unconfirmed_results_remain_distinct() {
    let f = Fixture::new();
    {
        let mut guard = f.controller.lock_change(&f.project, &f.change).unwrap();
        let mut next = guard.clone();
        let archived = next.session(&f.ids[0]).unwrap();
        next.archive_session(&archived.id, "archive".into(), archived.revision)
            .unwrap();
        let disconnected = next.session(&f.ids[1]).unwrap();
        next.record_connection(
            &disconnected.id,
            "already-closed".into(),
            disconnected.revision,
            SessionStatus::Disconnected,
            None,
        )
        .unwrap();
        guard.persist(next).unwrap();
    }
    let before = f.read();
    let closing = AcceptClosing {
        remaining: vec![sdable_core::acceptance::AcceptClosingRemaining {
            session_id: f.ids[2].as_str().into(),
            instance_id: "original-instance".into(),
            observation_id: "original-observation".into(),
            phase: sdable_core::acceptance::AcceptClosingPhase::OutputDrain,
            reason: "still draining".into(),
            diagnostic: None,
        }],
        observed_at_ms: 2,
    };
    let result = f.save(Some(&closing)).unwrap();
    assert_eq!(result.updated.len(), 22);
    assert_eq!(result.unchanged, f.ids[..2]);
    assert_eq!(result.unconfirmed, f.ids[2..3]);
    for id in &f.ids[..3] {
        assert_eq!(f.read().session(id), before.session(id));
    }
}

#[test]
fn wrong_scope_rejects_the_whole_batch_before_persistence() {
    let f = Fixture::new();
    let before = f.read();
    let mut checked = f.ids.clone();
    checked.push(f.unrelated.clone());
    assert!(
        settle_closed_sessions(
            &f.controller,
            &f.project,
            &f.change,
            &checked,
            Some(&closed()),
            None
        )
        .is_err()
    );
    for id in &checked {
        assert_eq!(f.read().session(id), before.session(id));
    }
}

#[test]
fn child_start_failure_survives_batch_and_retry() {
    use sdable_core::session::{AgentTurnStatus, TurnId};
    let mut f = Fixture::new();
    let child = {
        let mut guard = f.controller.lock_change(&f.project, &f.change).unwrap();
        let mut next = guard.clone();
        let turn = TurnId::from("parent-turn".to_owned());
        next.begin_turn(
            turn.clone(),
            &f.ids[0],
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "event".into(),
            1,
        )
        .unwrap();
        next.mark_turn_running(&turn).unwrap();
        let child = next
            .admit_delegated_session(
                &f.ids[0],
                &turn,
                "child-create",
                "work",
                "codex",
                "model",
                None,
                None,
            )
            .unwrap()
            .session;
        next.mark_delegation_start_failed(&child.id, "original launch failure".into())
            .unwrap();
        next.finish_turn(&turn, AgentTurnStatus::Completed, None, None, 2)
            .unwrap();
        guard.persist(next).unwrap();
        child.id
    };
    f.ids.push(child.clone());
    let before = f.read().session(&child).unwrap();
    let result = f.save(Some(&closed())).unwrap();
    assert!(result.unchanged.contains(&child));
    assert_eq!(f.read().session(&child), Some(before.clone()));
    f.save(Some(&closed())).unwrap();
    assert_eq!(f.read().session(&child), Some(before));
}

fn concurrent_batch(admit: bool) {
    use std::sync::{Barrier, mpsc};
    let f = Arc::new(Fixture::new());
    let entered = Arc::new(Barrier::new(2));
    let release = Arc::new(Barrier::new(2));
    let (done, received) = mpsc::channel();
    let batch = {
        let f = f.clone();
        let entered = entered.clone();
        let release = release.clone();
        let done = done.clone();
        std::thread::spawn(move || {
            agent_runtime::SessionController::on_closing_admission_locked(move || {
                entered.wait();
                release.wait();
            });
            let result = f.save(Some(&closed())).unwrap();
            assert_eq!(result.updated.len(), 25);
            done.send(()).unwrap();
        })
    };
    entered.wait();
    let started = Arc::new(Barrier::new(2));
    let competitor = {
        let f = f.clone();
        let started = started.clone();
        std::thread::spawn(move || {
            started.wait();
            if admit {
                let (cancel, _) = mpsc::channel();
                let guard = f
                    .controller
                    .register_turn(
                        "concurrent".into(),
                        f.project.clone(),
                        f.unrelated.clone(),
                        "model".into(),
                        None,
                        None,
                        None,
                        "concurrent-turn".to_owned().into(),
                        "input".into(),
                        "event".into(),
                        cancel,
                    )
                    .unwrap();
                assert!(f.controller.has_active_turn(f.unrelated.as_str()));
                drop(guard);
            } else {
                f.controller
                    .inspect_project_session_turn(&f.project, &f.ids[0], |store, turn| {
                        assert!(turn.is_none());
                        assert_eq!(
                            store.session(&f.ids[0]).unwrap().status,
                            SessionStatus::Disconnected
                        );
                        Ok(())
                    })
                    .unwrap();
            }
            done.send(()).unwrap();
        })
    };
    started.wait();
    assert!(received.recv_timeout(Duration::from_millis(50)).is_err());
    release.wait();
    for _ in 0..2 {
        received.recv_timeout(Duration::from_secs(10)).unwrap();
    }
    batch.join().unwrap();
    competitor.join().unwrap();
    let replay = f.save(Some(&closed())).unwrap();
    assert_eq!(replay.unchanged.len(), 25);
    assert!(replay.updated.is_empty());
}

#[test]
fn batch_and_same_project_review_inspection_complete() {
    concurrent_batch(false);
}

#[test]
fn batch_and_other_session_turn_admission_complete() {
    concurrent_batch(true);
}

#[test]
fn active_task_remains_unconfirmed_until_owner_stops() {
    let f = Fixture::new();
    let (cancel, _) = std::sync::mpsc::channel();
    let guard = f
        .controller
        .register_turn(
            "active".into(),
            f.project.clone(),
            f.ids[0].clone(),
            "model".into(),
            None,
            None,
            None,
            "active-turn".to_owned().into(),
            "input".into(),
            "event".into(),
            cancel,
        )
        .unwrap();
    let before = f.read().session(&f.ids[0]);
    let result = f.save(Some(&closed())).unwrap();
    assert_eq!(result.updated.len(), 24);
    assert_eq!(result.unconfirmed, f.ids[..1]);
    assert_eq!(f.read().session(&f.ids[0]), before);
    drop(guard);
    let result = f.save(Some(&closed())).unwrap();
    assert_eq!(result.updated, f.ids[..1]);
    assert_eq!(result.unchanged.len(), 24);
}
