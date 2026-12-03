#![cfg(test)]
use super::*;
fn target() -> SessionTarget {
    SessionTarget {
        project_id: ProjectId::from("project:controller".to_string()),
        session_space: SessionSpace::Changes,
        subject: Some(SessionSubject::Change {
            change_id: ChangeId::from("change:controller".to_string()),
        }),
        context_change_ids: Vec::new(),
        created_stage: Some(Stage::Running),
        attempt_id: None,
        adapter: "codex".into(),
    }
}

#[test]
fn each_new_command_creates_an_independent_session() {
    let mut store = SessionStore::default();
    let first = SessionController::new(&mut store)
        .ensure_session(target(), "first-entry".into())
        .expect("first ensure");
    let second = SessionController::new(&mut store)
        .ensure_session(target(), "second-entry".into())
        .expect("second ensure");

    assert!(first.created);
    assert!(second.created);
    assert_ne!(first.session.id, second.session.id);
    assert_eq!(store.sessions_for_project(&target().project_id).len(), 2);
}

#[test]
fn repeated_dispatch_is_idempotent_and_new_dispatch_ignores_busy_session() {
    let mut store = SessionStore::default();
    let first = SessionController::new(&mut store)
        .ensure_session(target(), "run:1".into())
        .unwrap();
    store
        .begin_turn(
            crate::session::TurnId::from("turn:busy".to_string()),
            &first.session.id,
            "model".into(),
            None,
            None,
            None,
            "fingerprint".into(),
            "event".into(),
            1,
        )
        .unwrap();
    let replay = SessionController::new(&mut store)
        .ensure_session(target(), "run:1".into())
        .unwrap();
    assert_eq!(first.session.id, replay.session.id);
    let resumed = SessionController::new(&mut store)
        .ensure_session(target(), "run:2".into())
        .unwrap();
    assert_ne!(first.session.id, resumed.session.id);
    assert_eq!(store.sessions_for_project(&target().project_id).len(), 2);
}

#[test]
fn archived_session_does_not_occupy_the_target() {
    let mut store = SessionStore::default();
    let first = SessionController::new(&mut store)
        .ensure_session(target(), "first".into())
        .expect("first");
    store
        .archive_session(&first.session.id, "archive".into(), first.session.revision)
        .expect("archive");

    let successor = SessionController::new(&mut store)
        .ensure_session(target(), "successor".into())
        .expect("successor");

    assert!(successor.created);
    assert_ne!(successor.session.id, first.session.id);
}
