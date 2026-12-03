#![cfg(test)]
use super::*;
use crate::commands::definition_projection_fence::acquire;
use sdable_core::{
    authority::{ChangeId, Stage},
    session::{AgentSession, SessionStore, TurnId},
};

fn fixture() -> (
    tempfile::TempDir,
    RegistrationState,
    AgentSession,
    AgentSession,
) {
    let directory = tempfile::tempdir().unwrap();
    let project = ProjectId::from("project:projection-admission".to_string());
    let mut store = SessionStore::default();
    let mut open = |name: &str| {
        store
            .open_change_session(
                &project,
                ChangeId::from(format!("change:{name}")),
                vec![],
                Stage::Running,
                None,
                "codex".into(),
                name.into(),
            )
            .unwrap()
    };
    let first = open("first");
    let second = open("second");
    let path = directory.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let sessions = Arc::new(agent_runtime::SessionController::new());
    sessions.register(&project, path).unwrap();
    let state = RegistrationState {
        exit: Default::default(),
        registry: Default::default(),
        sessions,
        runtime: None,
    };
    (directory, state, first, second)
}

fn fenced(state: &RegistrationState, session: &AgentSession) -> bool {
    state.registry.lock().unwrap().revising_changes.contains(&(
        session.project_id.clone(),
        session.change_id().unwrap().clone(),
    ))
}

fn wait_for_fence(state: &RegistrationState, session: &AgentSession) {
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while !fenced(state, session) {
        assert!(
            std::time::Instant::now() < deadline,
            "admission must close before waiting"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn settle(mut turn: agent_runtime::SessionTurnGuard) {
    turn.mark_unknown("isolated admission test finished".into())
        .unwrap();
    drop(turn);
}

#[test]
fn projection_closes_real_turn_and_start_admission_but_not_other_changes() {
    let (_directory, state, first, second) = fixture();
    let project = &first.project_id;
    let change = first.change_id().unwrap();
    let before = serde_json::to_vec(&state.sessions.snapshot(project).unwrap()).unwrap();
    let fence = acquire(&state.registry, &state.sessions, project, change).unwrap();
    assert!(register(&state, &first, "turn:fenced").is_err());
    assert!(
        state
            .registry
            .lock()
            .unwrap()
            .begin_scoped_start(project, Some(change))
            .is_err()
    );
    assert!(acquire(&state.registry, &state.sessions, project, change).is_err());
    assert!(
        fenced(&state, &first),
        "duplicate acquisition cannot release its peer"
    );
    assert_eq!(
        before,
        serde_json::to_vec(&state.sessions.snapshot(project).unwrap()).unwrap()
    );
    {
        let mut registry = state.registry.lock().unwrap();
        registry
            .begin_scoped_start(project, second.change_id())
            .unwrap();
        assert!(registry.begin_change_stop(project, change).is_err());
        assert!(registry.begin_stop(project).is_err());
    }
    settle(register(&state, &second, "turn:other-change").unwrap());
    state
        .registry
        .lock()
        .unwrap()
        .finish_scoped_start(project, second.change_id());
    drop(fence);
    assert!(!fenced(&state, &first));
    settle(register(&state, &first, "turn:after-projection").unwrap());
    let persisted =
        SessionStore::load_project(&state.sessions.store_path(project).unwrap(), project).unwrap();
    assert!(
        persisted
            .turn(&TurnId::from("turn:fenced".to_string()))
            .is_none()
    );
    assert!(
        persisted
            .turn(&TurnId::from("turn:other-change".to_string()))
            .is_some()
    );
    assert!(
        persisted
            .turn(&TurnId::from("turn:after-projection".to_string()))
            .is_some()
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "The isolated test joins the projection waiter and controls both sides of real Turn admission."
)]
fn registered_writer_must_settle_before_projection_passes_its_fence() {
    let (_directory, state, first, second) = fixture();
    let writer = register(&state, &first, "turn:existing-writer").unwrap();
    let (acquired, reached) = mpsc::channel();
    let (release, released) = mpsc::channel();
    std::thread::scope(|scope| {
        let state_ref = &state;
        let first_ref = &first;
        let waiter = scope.spawn(move || {
            let _fence = acquire(
                &state_ref.registry,
                &state_ref.sessions,
                &first_ref.project_id,
                first_ref.change_id().unwrap(),
            )
            .unwrap();
            acquired.send(()).unwrap();
            released.recv_timeout(Duration::from_secs(5)).unwrap();
        });
        wait_for_fence(&state, &first);
        assert!(matches!(reached.try_recv(), Err(mpsc::TryRecvError::Empty)));
        assert!(register(&state, &first, "turn:racing-writer").is_err());
        settle(register(&state, &second, "turn:independent-writer").unwrap());
        settle(writer);
        reached.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(!state.sessions.has_active_turn(first.id.as_str()));
        assert!(register(&state, &first, "turn:during-projection").is_err());
        release.send(()).unwrap();
        waiter.join().unwrap();
    });
    assert!(!fenced(&state, &first));
    let snapshot = state.sessions.snapshot(&first.project_id).unwrap();
    assert!(
        snapshot
            .turn(&TurnId::from("turn:racing-writer".to_string()))
            .is_none()
    );
    assert!(
        snapshot
            .turn(&TurnId::from("turn:during-projection".to_string()))
            .is_none()
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "The isolated test joins the waiter while an earlier execution admission creates its Session."
)]
fn admitted_start_drains_and_its_new_session_cannot_enter_projection() {
    let (_directory, state, first, _) = fixture();
    let project = &first.project_id;
    let change = first.change_id().unwrap();
    state
        .registry
        .lock()
        .unwrap()
        .begin_scoped_start(project, Some(change))
        .unwrap();
    let (acquired, reached) = mpsc::channel();
    let (release, released) = mpsc::channel();
    std::thread::scope(|scope| {
        let state_ref = &state;
        let waiter = scope.spawn(move || {
            let _fence =
                acquire(&state_ref.registry, &state_ref.sessions, project, change).unwrap();
            acquired.send(()).unwrap();
            released.recv_timeout(Duration::from_secs(5)).unwrap();
        });
        wait_for_fence(&state, &first);
        assert!(matches!(reached.try_recv(), Err(mpsc::TryRecvError::Empty)));
        let new_session = {
            let mut current = state.sessions.lock(project).unwrap();
            let mut next = current.clone();
            let session = next
                .open_change_session(
                    project,
                    change.clone(),
                    vec![],
                    Stage::Running,
                    None,
                    "codex".into(),
                    "new session".into(),
                )
                .unwrap();
            current.persist(next).unwrap();
            session
        };
        assert!(register(&state, &new_session, "turn:late-session").is_err());
        state
            .registry
            .lock()
            .unwrap()
            .finish_scoped_start(project, Some(change));
        reached.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(
            state
                .sessions
                .snapshot(project)
                .unwrap()
                .turns_for_session(&new_session.id)
                .is_empty()
        );
        release.send(()).unwrap();
        waiter.join().unwrap();
    });
    assert!(!fenced(&state, &first));
}

#[test]
fn unconfirmed_writer_rejects_projection_and_releases_the_scope_for_retry() {
    let (_directory, state, first, _) = fixture();
    let writer = register(&state, &first, "turn:still-writing").unwrap();
    let before = serde_json::to_vec(&state.sessions.snapshot(&first.project_id).unwrap()).unwrap();
    let error = acquire(
        &state.registry,
        &state.sessions,
        &first.project_id,
        first.change_id().unwrap(),
    )
    .err()
    .expect("an active writer cannot authorize projection");
    assert!(error.as_error().to_string().contains("writer quiescence"));
    assert!(!fenced(&state, &first));
    assert!(state.sessions.has_active_turn(first.id.as_str()));
    assert_eq!(
        before,
        serde_json::to_vec(&state.sessions.snapshot(&first.project_id).unwrap()).unwrap()
    );
    settle(writer);
    let retry = acquire(
        &state.registry,
        &state.sessions,
        &first.project_id,
        first.change_id().unwrap(),
    )
    .unwrap();
    assert!(fenced(&state, &first));
    drop(retry);
    settle(register(&state, &first, "turn:after-retry").unwrap());
}

#[test]
fn session_read_failure_and_existing_stop_do_not_leave_projection_reservations() {
    let (_directory, state, first, _) = fixture();
    let missing = ProjectId::from("project:unregistered".to_string());
    let change = first.change_id().unwrap();
    assert!(acquire(&state.registry, &state.sessions, &missing, change).is_err());
    assert!(state.registry.lock().unwrap().revising_changes.is_empty());
    state
        .registry
        .lock()
        .unwrap()
        .begin_change_stop(&first.project_id, change)
        .unwrap();
    assert!(acquire(&state.registry, &state.sessions, &first.project_id, change).is_err());
    assert!(!fenced(&state, &first));
    state
        .registry
        .lock()
        .unwrap()
        .finish_change_stop(&first.project_id, change);
    let retry = acquire(&state.registry, &state.sessions, &first.project_id, change).unwrap();
    drop(retry);
    assert!(!fenced(&state, &first));
}
