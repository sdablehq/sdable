#![cfg(test)]
use super::*;

fn draft(description: &str) -> (AuthorityStore, ProjectId, ChangeRecord) {
    let mut store = AuthorityStore::default();
    let project = ProjectId::from("project:running-admission".to_string());
    let change = store
        .create_change_with_description(
            &project,
            CommandId::from("create".to_string()),
            "Running admission".into(),
            description.into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    (store, project, change)
}

fn assert_unprepared_draft(
    store: &AuthorityStore,
    project: &ProjectId,
    expected: &ChangeRecord,
    rejected_attempt: &AttemptId,
) {
    let current = store
        .changes_for_project(project)
        .into_iter()
        .find(|change| change.id == expected.id)
        .unwrap();
    assert_eq!(current.stage, Stage::Draft);
    assert_eq!(current.revision, expected.revision);
    assert_eq!(current.description, expected.description);
    assert!(current.frozen_definition.is_none());
    assert!(current.attempt_id.is_none());
    assert_eq!(current.workspace.state, WorkspaceState::Planned);
    assert!(current.workspace.base_head.is_none());
    assert!(store.attempt(rejected_attempt).is_none());
}

#[test]
fn empty_draft_is_rejected_without_freezing_or_creating_attempt() {
    for description in ["", " \t\n "] {
        let (mut store, project, change) = draft(description);
        let attempt = AttemptId::from("attempt:empty".to_string());
        let error = store
            .begin_running_with_basis(
                &project,
                &change.id,
                CommandId::from("run-empty".to_string()),
                change.revision,
                attempt.clone(),
                change.workspace.id.clone().unwrap(),
                "main".into(),
                "confirmed-commit".into(),
                "semantic-basis".into(),
                vec![],
            )
            .unwrap_err();
        assert_eq!(error, AuthorityError::EmptyChangeContent);
        assert_unprepared_draft(&store, &project, &change, &attempt);
    }
}

#[test]
fn stale_revision_is_rejected_without_freezing_or_creating_attempt() {
    let (mut store, project, confirmed) = draft("Confirmed description");
    let edited = store
        .update_change_draft(
            &project,
            &confirmed.id,
            CommandId::from("edit-after-confirmation".to_string()),
            confirmed.revision,
            confirmed.title.clone(),
            "Edited after confirmation".into(),
            vec![],
            vec![],
            vec![],
            confirmed.destination_ref.clone(),
        )
        .unwrap();
    let attempt = AttemptId::from("attempt:stale".to_string());
    let error = store
        .begin_running_with_basis(
            &project,
            &confirmed.id,
            CommandId::from("run-stale".to_string()),
            confirmed.revision,
            attempt.clone(),
            confirmed.workspace.id.clone().unwrap(),
            "main".into(),
            "confirmed-commit".into(),
            "semantic-basis".into(),
            vec![],
        )
        .unwrap_err();
    assert_eq!(
        error,
        AuthorityError::StaleRevision {
            expected: confirmed.revision,
            actual: edited.revision,
        }
    );
    assert_unprepared_draft(&store, &project, &edited, &attempt);
}

#[test]
fn stop_and_resume_follow_execution_facts_not_the_material_revision() {
    let (mut store, project, change) = draft("Runnable description");
    let running = store
        .begin_running_with_basis(
            &project,
            &change.id,
            CommandId::from("run".to_string()),
            change.revision,
            AttemptId::from("attempt:control".to_string()),
            change.workspace.id.clone().unwrap(),
            "main".into(),
            "confirmed-commit".into(),
            "semantic-basis".into(),
            vec![],
        )
        .unwrap();
    assert_eq!(running.execution_state, ExecutionState::Active);
    let stopped = store
        .stop_change(
            &project,
            &running.id,
            CommandId::from("stop".to_string()),
            running.revision + 1,
        )
        .unwrap();
    assert_eq!(stopped.stage, Stage::Running);
    assert_eq!(stopped.execution_state, ExecutionState::Idle);
    let resumed = store
        .resume_change(
            &project,
            &running.id,
            CommandId::from("resume".to_string()),
            running.revision + 2,
        )
        .unwrap();
    assert_eq!(resumed.execution_state, ExecutionState::Active);
}
