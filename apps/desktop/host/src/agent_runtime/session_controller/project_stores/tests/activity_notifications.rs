#![cfg(test)]
use super::*;
use crate::control_plane::session_realtime::{SessionStateChange, SessionStateChangeKind};

fn activity_rows(changes: &[SessionStateChange]) -> Vec<Vec<(String, bool)>> {
    changes
        .iter()
        .filter_map(|change| match &change.kind {
            SessionStateChangeKind::Activity { sessions } => Some(
                sessions
                    .iter()
                    .map(|row| (row.session_id.as_str().to_owned(), row.active))
                    .collect(),
            ),
            _ => None,
        })
        .collect()
}

#[test]
fn committed_turn_start_and_end_publish_activity_once() {
    let root = tempfile::tempdir().unwrap();
    let controller = Arc::new(SessionController::new());
    let (project, session, _) = register(&controller, root.path(), "activity-events");
    let changes = Arc::new(std::sync::Mutex::new(Vec::<SessionStateChange>::new()));
    let sink = Arc::clone(&changes);
    controller.observe_state_changes(move |change| {
        sink.lock().unwrap().push(change.clone());
    });

    let (cancel, _) = mpsc::channel();
    let mut guard = controller
        .register_turn(
            "stream:activity".into(),
            project.clone(),
            session.clone(),
            "model".into(),
            None,
            None,
            None,
            sdable_core::session::TurnId::from("turn:activity".to_owned()),
            "input".into(),
            "assistant:activity".into(),
            cancel,
        )
        .unwrap();
    guard.mark_running().unwrap();
    guard.mark_unknown("worker stopped".into()).unwrap();

    let rows = activity_rows(&changes.lock().unwrap());
    assert_eq!(
        rows,
        vec![
            vec![(session.as_str().to_owned(), true)],
            vec![(session.as_str().to_owned(), false)],
        ]
    );
}
