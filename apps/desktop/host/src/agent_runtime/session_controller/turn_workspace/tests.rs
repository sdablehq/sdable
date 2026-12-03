#![cfg(test)]
use super::*;
#[test]
fn workspace_is_bound_to_exact_live_turn_and_cannot_be_rebound() {
    let directory = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let project = ProjectId::from("project:workspace".to_owned());
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "agent".into(),
            "open".into(),
        )
        .unwrap()
        .id;
    let path = directory.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, path).unwrap();
    let turn_id = sdable_core::session::TurnId::from("source-turn".to_owned());
    let (cancel, _) = mpsc::channel();
    let guard = controller
        .register_turn(
            "stream".into(),
            project,
            session.clone(),
            "model".into(),
            None,
            None,
            None,
            turn_id.clone(),
            "input".into(),
            "event".into(),
            cancel,
        )
        .unwrap();
    assert!(
        controller
            .active_turn_workspace(&session, &turn_id)
            .is_err()
    );
    guard.bind_workspace(directory.path()).unwrap();
    assert_eq!(
        controller
            .active_turn_workspace(&session, &turn_id)
            .unwrap(),
        directory.path().canonicalize().unwrap()
    );
    assert!(guard.bind_workspace(other.path()).is_err());
    assert!(
        controller
            .active_turn_workspace(
                &session,
                &sdable_core::session::TurnId::from("other-turn".to_owned())
            )
            .is_err()
    );
    drop(guard);
    assert!(
        controller
            .active_turn_workspace(&session, &turn_id)
            .is_err()
    );
}
