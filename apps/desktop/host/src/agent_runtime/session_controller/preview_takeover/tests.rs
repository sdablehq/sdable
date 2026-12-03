#![cfg(test)]
use super::*;
use sdable_core::session::{AgentTurnStatus, SessionSpace, TurnId};
use std::sync::mpsc;

struct Fixture {
    _directory: tempfile::TempDir,
    controller: Arc<SessionController>,
    project: ProjectId,
    parent: SessionId,
    child: SessionId,
    sibling: SessionId,
}

fn fixture() -> Fixture {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    let project = ProjectId::from("project:preview-takeover".to_string());
    let mut store = SessionStore::default();
    let parent = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "open-parent".into(),
        )
        .unwrap()
        .id;
    let sibling = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "open-sibling".into(),
        )
        .unwrap()
        .id;
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, path).unwrap();

    let (parent_cancel, _) = mpsc::channel();
    let mut parent_guard = controller
        .register_turn(
            "stream:parent".into(),
            project.clone(),
            parent.clone(),
            "model".into(),
            None,
            None,
            None,
            TurnId::from("turn:parent".to_string()),
            "input:setup-parent".into(),
            "event:setup-parent".into(),
            parent_cancel,
        )
        .unwrap();
    parent_guard.mark_running().unwrap();

    let mut child_id = None;
    controller
        .mutate_durable_turn(&project, |store| {
            let child = store
                .admit_delegated_session(
                    &parent,
                    parent_guard.turn_id(),
                    "create:child",
                    "Child task",
                    "codex",
                    "model",
                    None,
                    None,
                )?
                .session
                .id;
            store.bind_delegated_workspace(
                &child,
                directory
                    .path()
                    .canonicalize()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
            )?;
            child_id = Some(child);
            Ok(())
        })
        .unwrap();
    controller
        .mutate_durable_turn(&project, |store| {
            store
                .finish_turn(
                    parent_guard.turn_id(),
                    AgentTurnStatus::Completed,
                    None,
                    None,
                    now_ms(),
                )
                .map(|_| ())
        })
        .unwrap();
    parent_guard.mark_terminal_persisted_for_test();
    drop(parent_guard);

    Fixture {
        _directory: directory,
        controller,
        project,
        parent,
        child: child_id.unwrap(),
        sibling,
    }
}

fn start_turn(
    fixture: &Fixture,
    session_id: &SessionId,
    key: &str,
    turn_id: &str,
) -> (SessionTurnGuard, mpsc::Receiver<()>) {
    let (cancel, cancelled) = mpsc::channel();
    let guard = fixture
        .controller
        .register_turn(
            format!("stream:{key}"),
            fixture.project.clone(),
            session_id.clone(),
            "model".into(),
            None,
            None,
            None,
            TurnId::from(turn_id.to_string()),
            format!("input:{key}"),
            format!("event:{key}"),
            cancel,
        )
        .unwrap();
    guard.mark_running().unwrap();
    (guard, cancelled)
}

fn finish(fixture: &Fixture, guard: &mut SessionTurnGuard, status: AgentTurnStatus) {
    fixture
        .controller
        .mutate_durable_turn(&fixture.project, |store| {
            store
                .finish_turn(guard.turn_id(), status, None, None, now_ms())
                .map(|_| ())
        })
        .unwrap();
    guard.mark_terminal_persisted_for_test();
}

#[test]
fn takeover_cancels_only_the_exact_turn_without_cancelling_children_or_siblings() {
    let fixture = fixture();
    let (mut parent_guard, parent_cancelled) =
        start_turn(&fixture, &fixture.parent, "parent", "turn:preview-parent");
    let (_child_guard, child_cancelled) =
        start_turn(&fixture, &fixture.child, "child", "turn:preview-child");
    let (_sibling_guard, sibling_cancelled) = start_turn(
        &fixture,
        &fixture.sibling,
        "sibling",
        "turn:preview-sibling",
    );

    fixture
        .controller
        .cancel_preview_turn(&fixture.project, &fixture.parent, parent_guard.turn_id())
        .unwrap();

    parent_cancelled
        .recv_timeout(Duration::from_secs(1))
        .unwrap();
    assert!(child_cancelled.try_recv().is_err());
    assert!(sibling_cancelled.try_recv().is_err());
    let snapshot = fixture.controller.snapshot(&fixture.project).unwrap();
    assert_eq!(
        snapshot.turn(parent_guard.turn_id()).unwrap().status,
        AgentTurnStatus::Cancelling
    );
    assert_eq!(
        snapshot
            .turn(&TurnId::from("turn:preview-child".to_string()))
            .unwrap()
            .status,
        AgentTurnStatus::Running
    );
    assert_eq!(
        snapshot
            .turn(&TurnId::from("turn:preview-sibling".to_string()))
            .unwrap()
            .status,
        AgentTurnStatus::Running
    );
    assert!(
        !fixture
            .controller
            .preview_turn_settled(&fixture.project, &fixture.parent, parent_guard.turn_id())
            .unwrap()
    );

    finish(&fixture, &mut parent_guard, AgentTurnStatus::Interrupted);
}

#[test]
fn settled_requires_durable_terminal_and_removal_of_the_exact_live_turn() {
    let fixture = fixture();
    let (mut guard, cancelled) = start_turn(&fixture, &fixture.parent, "terminal", "turn:terminal");
    finish(&fixture, &mut guard, AgentTurnStatus::Completed);

    fixture
        .controller
        .cancel_preview_turn(&fixture.project, &fixture.parent, guard.turn_id())
        .unwrap();
    assert!(cancelled.try_recv().is_err());
    assert!(
        !fixture
            .controller
            .preview_turn_settled(&fixture.project, &fixture.parent, guard.turn_id())
            .unwrap()
    );

    let turn_id = guard.turn_id().clone();
    drop(guard);
    assert!(
        fixture
            .controller
            .preview_turn_settled(&fixture.project, &fixture.parent, &turn_id)
            .unwrap()
    );
    fixture
        .controller
        .cancel_preview_turn(&fixture.project, &fixture.parent, &turn_id)
        .unwrap();
    assert!(cancelled.try_recv().is_err());
}

#[test]
fn unknown_or_mismatched_identity_is_rejected_before_any_cancellation() {
    let fixture = fixture();
    let (_parent_guard, parent_cancelled) =
        start_turn(&fixture, &fixture.parent, "parent", "turn:identity-parent");
    let (_sibling_guard, sibling_cancelled) = start_turn(
        &fixture,
        &fixture.sibling,
        "sibling",
        "turn:identity-sibling",
    );

    let unknown_turn = TurnId::from("turn:missing".to_string());
    assert!(
        fixture
            .controller
            .cancel_preview_turn(&fixture.project, &fixture.parent, &unknown_turn)
            .is_err()
    );
    assert!(
        fixture
            .controller
            .cancel_preview_turn(
                &fixture.project,
                &fixture.sibling,
                &TurnId::from("turn:identity-parent".to_string()),
            )
            .is_err()
    );
    assert!(
        fixture
            .controller
            .cancel_preview_turn(
                &ProjectId::from("project:wrong".to_string()),
                &fixture.parent,
                &TurnId::from("turn:identity-parent".to_string()),
            )
            .is_err()
    );
    assert!(
        fixture
            .controller
            .preview_turn_settled(&fixture.project, &fixture.parent, &unknown_turn)
            .is_err()
    );
    assert!(
        fixture
            .controller
            .preview_turn_settled(
                &fixture.project,
                &fixture.sibling,
                &TurnId::from("turn:identity-parent".to_string()),
            )
            .is_err()
    );
    assert!(
        fixture
            .controller
            .preview_turn_settled(
                &ProjectId::from("project:wrong".to_string()),
                &fixture.parent,
                &TurnId::from("turn:identity-parent".to_string()),
            )
            .is_err()
    );

    assert!(parent_cancelled.try_recv().is_err());
    assert!(sibling_cancelled.try_recv().is_err());
    let snapshot = fixture.controller.snapshot(&fixture.project).unwrap();
    assert_eq!(
        snapshot
            .turn(&TurnId::from("turn:identity-parent".to_string()))
            .unwrap()
            .status,
        AgentTurnStatus::Running
    );
    assert_eq!(
        snapshot
            .turn(&TurnId::from("turn:identity-sibling".to_string()))
            .unwrap()
            .status,
        AgentTurnStatus::Running
    );
}

#[test]
fn delayed_cancellation_for_a_terminal_turn_does_not_signal_a_later_turn() {
    let fixture = fixture();
    let (mut old_guard, old_cancelled) = start_turn(&fixture, &fixture.parent, "old", "turn:old");
    fixture
        .controller
        .cancel_preview_turn(&fixture.project, &fixture.parent, old_guard.turn_id())
        .unwrap();
    old_cancelled.recv_timeout(Duration::from_secs(1)).unwrap();
    finish(&fixture, &mut old_guard, AgentTurnStatus::Interrupted);
    let old_turn_id = old_guard.turn_id().clone();
    drop(old_guard);

    let (_later_guard, later_cancelled) =
        start_turn(&fixture, &fixture.parent, "later", "turn:later");
    fixture
        .controller
        .cancel_preview_turn(&fixture.project, &fixture.parent, &old_turn_id)
        .unwrap();

    assert!(later_cancelled.try_recv().is_err());
    let snapshot = fixture.controller.snapshot(&fixture.project).unwrap();
    assert_eq!(
        snapshot.turn(&old_turn_id).unwrap().status,
        AgentTurnStatus::Interrupted
    );
    assert_eq!(
        snapshot
            .turn(&TurnId::from("turn:later".to_string()))
            .unwrap()
            .status,
        AgentTurnStatus::Running
    );
    assert!(
        fixture
            .controller
            .preview_turn_settled(&fixture.project, &fixture.parent, &old_turn_id)
            .unwrap()
    );
}
