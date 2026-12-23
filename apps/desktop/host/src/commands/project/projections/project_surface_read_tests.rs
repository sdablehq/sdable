#![cfg(test)]
use super::super::candidate_gate::read_tests::Fixture;
use super::*;

#[test]
fn direct_session_read_is_independent_of_list_membership() {
    use sdable_core::session::{
        AgentIntent, AgentTrigger, IntentPromptSnapshot, QueuedMessageInput, SessionSpace,
        SessionStore, TurnId,
    };

    let fixture = Fixture::new();
    let project = &fixture.project;
    let path = fixture.directory.path().join("project.sqlite3");
    let mut store = SessionStore::default();
    let source = store
        .open_global_session(
            project,
            SessionSpace::Changes,
            "codex".into(),
            "source".into(),
        )
        .unwrap();
    store
        .bind_intent(&source.id, AgentTrigger::ChangesNewSession)
        .unwrap();
    store
        .persist_project_delta(&path, project, &SessionStore::default())
        .unwrap();
    let read = |id| read_session_navigation(&fixture.controller.authority, project, id);
    let target = source.id;
    let projection = read(&target).unwrap();
    assert_eq!(projection.session_id(), &target);
    let row = serde_json::to_value(projection).unwrap();
    assert_eq!(row["session"]["adapter"], "codex");
    assert_eq!(row["eventCount"], 0);
    assert_eq!(row["activeTurn"], false);
    let page = fixture
        .sessions
        .project_session_list(project, None)
        .unwrap();
    assert!(page.sessions.iter().all(|entry| entry.session.id != target));

    let before = store.clone();
    store
        .enqueue_message(
            &target,
            TurnId::from("annotation-turn".to_owned()),
            QueuedMessageInput {
                intent_snapshot: Some(IntentPromptSnapshot {
                    intent: AgentIntent::Discuss,
                    configuration_revision: 1,
                    prompt: "Discuss".into(),
                    subagent_model_preference: None,
                }),
                model: "model".into(),
                reasoning_effort: None,
                service_tier: None,
                content: "Resize the button".into(),
                images: vec![],
                image_offsets: vec![],
                output_locale: "en-US".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
    store
        .persist_project_delta(&path, project, &before)
        .unwrap();
    let page = fixture
        .sessions
        .project_session_list(project, None)
        .unwrap();
    assert!(page.sessions.iter().any(|entry| entry.session.id == target));
    assert_eq!(
        serde_json::to_value(read(&target).unwrap()).unwrap()["eventCount"],
        1
    );
}

#[test]
fn direct_change_session_read_does_not_require_a_first_message() {
    use sdable_core::session::{AgentTrigger, SessionStore};
    let fixture = Fixture::new();
    let project = &fixture.project;
    let path = fixture.directory.path().join("project.sqlite3");
    let mut store = SessionStore::default();
    let target = store
        .open_change_session(
            project,
            fixture.change.clone(),
            vec![],
            sdable_core::authority::Stage::Draft,
            None,
            "codex".into(),
            "empty".into(),
        )
        .unwrap();
    store
        .bind_intent(&target.id, AgentTrigger::ChangeNewSession)
        .unwrap();
    store
        .persist_project_delta(&path, project, &SessionStore::default())
        .unwrap();
    let row = read_session_navigation(&fixture.controller.authority, project, &target.id).unwrap();
    assert_eq!(row.session_id(), &target.id);
    assert_eq!(serde_json::to_value(row).unwrap()["eventCount"], 0);
}

#[test]
fn navigation_consumer_reads_old_complete_facts_before_writers_release() {
    let fixture = Fixture::new();
    let before = serde_json::to_value(
        read_session_navigation(
            &fixture.controller.authority,
            &fixture.project,
            &fixture.session,
        )
        .unwrap(),
    )
    .unwrap();
    let controller = fixture.controller.clone();
    let project = fixture.project.clone();
    let session = fixture.session.clone();
    let observed = fixture.while_writers_wait(move || {
        serde_json::to_value(
            read_session_navigation(&controller.authority, &project, &session).unwrap(),
        )
        .unwrap()
    });
    assert_eq!(observed, before);
    let after = serde_json::to_value(
        read_session_navigation(
            &fixture.controller.authority,
            &fixture.project,
            &fixture.session,
        )
        .unwrap(),
    )
    .unwrap();
    assert_ne!(
        after, before,
        "committed archive must be visible on the next read"
    );
}

#[test]
fn navigation_consumer_rejects_a_session_outside_the_project() {
    let fixture = Fixture::new();
    let error = read_session_navigation(
        &fixture.controller.authority,
        &fixture.project,
        &sdable_core::session::SessionId::from("missing".to_owned()),
    )
    .err()
    .unwrap();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("Session not found in Project")
    );
}
