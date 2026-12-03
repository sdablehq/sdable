#![cfg(test)]
use crate::agent_runtime::SessionController;

fn has_human_blocker(sessions: &SessionStore, change: &ChangeId) -> bool {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("project.sqlite3");
    let project = ProjectId::from("human-blocker-project".to_owned());
    SessionStore::create_project_database(&database, &project, sessions).unwrap();
    let controller = SessionController::new();
    controller.register(&project, database).unwrap();
    let waiting = controller.has_committed_human_gate(&project, change);
    controller.remove(&project).unwrap();
    assert!(!controller.has_committed_human_gate(&project, change));
    waiting
}
use sdable_core::{
    ProjectId,
    authority::{ChangeId, Stage},
    session::{InteractionKind, InteractionResult, SessionId, SessionStore},
};
use serde_json::json;

fn fixture(kind: InteractionKind, deferred: bool) -> (SessionStore, ChangeId, SessionId) {
    let mut sessions = SessionStore::default();
    let change = ChangeId::from("human-blocker-change".to_owned());
    let source = sessions
        .open_change_session(
            &ProjectId::from("human-blocker-project".to_owned()),
            change.clone(),
            vec![],
            Stage::Running,
            None,
            "codex".into(),
            "source".into(),
        )
        .unwrap()
        .id;
    sessions
        .submit_interaction("question", &source, None, kind, json!({}), deferred)
        .unwrap();
    (sessions, change, source)
}

#[test]
fn ordinary_questions_do_not_block_automatic_work() {
    let (sessions, change, _) = fixture(InteractionKind::Questions, false);
    assert!(!has_human_blocker(&sessions, &change));
}

#[test]
fn unanswered_formal_and_deferred_requests_block_only_their_change() {
    for (kind, deferred) in [
        (InteractionKind::Questions, true),
    ] {
        let (sessions, change, _) = fixture(kind, deferred);
        assert!(has_human_blocker(&sessions, &change));
        assert!(!has_human_blocker(
            &sessions,
            &ChangeId::from("another-change".to_owned())
        ));
    }
}

#[test]
fn ignored_or_withdrawn_blockers_still_need_a_human_decision() {
    for (kind, deferred) in [
        (InteractionKind::Questions, true),
    ] {
        let (mut sessions, change, _) = fixture(kind, deferred);
        sessions
            .process_interaction("question", 0, InteractionResult::Ignored)
            .unwrap();
        assert!(has_human_blocker(&sessions, &change));

        let (mut sessions, change, source) = fixture(kind, deferred);
        sessions
            .withdraw_interaction("question", &source, 0)
            .unwrap();
        assert!(has_human_blocker(&sessions, &change));
    }
}

#[test]
fn answered_formal_and_deferred_requests_clear_the_blocker() {
    for (kind, deferred) in [
        (InteractionKind::Questions, true),
    ] {
        let (mut sessions, change, _) = fixture(kind, deferred);
        sessions
            .process_interaction(
                "question",
                0,
                InteractionResult::Answered {
                    response: json!({"answer":"resolved"}),
                },
            )
            .unwrap();
        assert!(!has_human_blocker(&sessions, &change));
    }
}
