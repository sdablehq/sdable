#![cfg(test)]
use super::*;

fn requirement() -> RequirementDefinition {
    RequirementDefinition {
        kind: RequirementKind::OpenSpec,
        spec: "change-lifecycle/commands".into(),
        operation: RequirementOperation::Added,
        content: "Change revision tracks effective material".into(),
        scenarios: vec!["A batch".into()],
    }
}

#[test]
fn material_batch_advances_once_and_repeated_saves_keep_the_version() {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change_with_description(
            &project(),
            CommandId::from("create".to_string()),
            "Material".into(),
            "Original description".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();

    let recorded = authority
        .record_definition(
            &project(),
            &draft.id,
            CommandId::from("record".to_string()),
            draft.revision,
            "main".into(),
            "head".into(),
            "fingerprint".into(),
            definition_documents(),
            vec![],
            vec![requirement()],
        )
        .unwrap();
    assert_eq!(recorded.revision, draft.revision + 1);
    assert_eq!(recorded.requirements.len(), 1);
    assert_eq!(recorded.requirement_keys.len(), 1);

    let repeated = authority
        .record_definition(
            &project(),
            &draft.id,
            CommandId::from("record-again".to_string()),
            recorded.revision,
            "main".into(),
            "head".into(),
            "fingerprint".into(),
            definition_documents(),
            vec![],
            vec![requirement()],
        )
        .unwrap();
    assert_eq!(repeated.revision, recorded.revision);
    assert_eq!(repeated.requirements, recorded.requirements);

    let replayed = authority
        .record_definition(
            &project(),
            &draft.id,
            CommandId::from("record".to_string()),
            draft.revision,
            "main".into(),
            "head".into(),
            "fingerprint".into(),
            definition_documents(),
            vec![],
            vec![requirement()],
        )
        .unwrap();
    assert_eq!(replayed, recorded);

    let edited = authority
        .update_change_draft(
            &project(),
            &draft.id,
            CommandId::from("edit".to_string()),
            recorded.revision,
            "Material title".into(),
            "Edited description".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    assert_eq!(edited.revision, recorded.revision + 1);

    let unchanged = authority
        .update_change_draft(
            &project(),
            &draft.id,
            CommandId::from("edit-again".to_string()),
            edited.revision,
            "Material title".into(),
            "Edited description".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    assert_eq!(unchanged.revision, edited.revision);
}

#[test]
fn stage_and_review_facts_keep_the_material_version() {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change_with_description(
            &project(),
            CommandId::from("create".to_string()),
            "Stages".into(),
            "Keep the material version".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    let running = authority
        .begin_running_with_basis(
            &project(),
            &draft.id,
            CommandId::from("run".to_string()),
            draft.revision,
            AttemptId::from("attempt".to_string()),
            draft.workspace.id.clone().unwrap(),
            "main".into(),
            "head".into(),
            "definition-basis".into(),
            vec![],
        )
        .unwrap();
    assert_eq!(running.revision, draft.revision);
    assert_eq!(
        running.frozen_definition.as_ref().unwrap().revision,
        draft.revision
    );

    let ready = authority
        .form_ready_with_review_fixture(
            &project(),
            &draft.id,
            CommandId::from("ready".to_string()),
            draft.revision,
            running.attempt_id.clone().unwrap(),
            "candidate".into(),
        )
        .unwrap();
    assert_eq!(ready.revision, draft.revision);
    assert!(ready.review_revision > running.review_revision);

    let saved = authority
        .save_review_draft(
            &project(),
            &draft.id,
            "candidate",
            ready.review_revision,
            review::ReviewComments {
                overall: "review".into(),
                ..Default::default()
            },
            CommandId::from("review".to_string()),
        )
        .unwrap();
    assert_eq!(authority.changes[&draft.id].revision, draft.revision);
    assert_eq!(saved.revision, ready.review_revision);
    assert_eq!(
        authority
            .review_draft(&project(), &draft.id)
            .unwrap()
            .unwrap()
            .revision,
        ready.review_revision
    );
    assert!(
        authority
            .save_review_draft(
                &project(),
                &draft.id,
                "candidate",
                ready.revision,
                review::ReviewComments::default(),
                CommandId::from("material-revision-is-not-review-identity".to_string()),
            )
            .is_err(),
        "the material revision is not the review identity"
    );

    let reworked = authority
        .transition(
            &project(),
            &draft.id,
            CommandId::from("rework".to_string()),
            draft.revision,
            Stage::Running,
            TransitionOwner::W1,
        )
        .unwrap();
    assert_eq!(reworked.revision, draft.revision);

    let cancelled = authority.delete_change(&project(), &draft.id).unwrap();
    assert_eq!(cancelled.revision, draft.revision);
    assert_eq!(cancelled.stage, Stage::Cancelled);
}

#[test]
fn competing_writes_check_the_material_basis_and_actual_stage() {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change_with_description(
            &project(),
            CommandId::from("create".to_string()),
            "Competition".into(),
            "Original".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    assert!(matches!(
        authority.update_change_draft(
            &project(),
            &draft.id,
            CommandId::from("stale-write".to_string()),
            draft.revision + 1,
            "Competition".into(),
            "Stale".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        ),
        Err(AuthorityError::StaleRevision { .. })
    ));

    let running = authority
        .transition(
            &project(),
            &draft.id,
            CommandId::from("run".to_string()),
            draft.revision,
            Stage::Running,
            TransitionOwner::C1,
        )
        .unwrap();
    assert!(matches!(
        authority.transition(
            &project(),
            &draft.id,
            CommandId::from("competing-run".to_string()),
            draft.revision,
            Stage::Running,
            TransitionOwner::C1,
        ),
        Err(AuthorityError::InvalidTransition { .. })
    ));
    assert_eq!(authority.changes[&draft.id], running);
}

#[test]
fn start_without_admission_facts_keeps_the_draft_and_rejects_a_foreign_project() {
    let mut authority = AuthorityStore::default();
    let empty = authority
        .create_change(
            &project(),
            CommandId::from("empty-create".to_string()),
            "Empty".into(),
        )
        .unwrap();
    assert!(matches!(
        authority.begin_running_with_basis(
            &project(),
            &empty.id,
            CommandId::from("empty-run".to_string()),
            empty.revision,
            AttemptId::from("attempt:empty".to_string()),
            empty.workspace.id.clone().unwrap(),
            "main".into(),
            "head".into(),
            "basis".into(),
            vec![],
        ),
        Err(AuthorityError::EmptyChangeContent)
    ));
    assert_eq!(authority.changes[&empty.id], empty);

    let draft = authority
        .create_change_with_description(
            &project(),
            CommandId::from("create".to_string()),
            "Admission".into(),
            "Saved content".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    assert!(matches!(
        authority.begin_running_with_basis(
            &ProjectId::from("foreign-project".to_string()),
            &draft.id,
            CommandId::from("foreign-run".to_string()),
            draft.revision,
            AttemptId::from("attempt:foreign".to_string()),
            draft.workspace.id.clone().unwrap(),
            "main".into(),
            "head".into(),
            "basis".into(),
            vec![],
        ),
        Err(AuthorityError::ProjectMismatch)
    ));
    assert_eq!(authority.changes[&draft.id], draft);

    let edited = authority
        .update_change_draft(
            &project(),
            &draft.id,
            CommandId::from("edit".to_string()),
            draft.revision,
            "Admission".into(),
            "Changed content".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    assert!(matches!(
        authority.begin_running_with_basis(
            &project(),
            &draft.id,
            CommandId::from("stale-run".to_string()),
            draft.revision,
            AttemptId::from("attempt:stale".to_string()),
            draft.workspace.id.clone().unwrap(),
            "main".into(),
            "head".into(),
            "basis".into(),
            vec![],
        ),
        Err(AuthorityError::StaleRevision { .. })
    ));
    assert_eq!(authority.changes[&draft.id], edited);
    assert_eq!(edited.stage, Stage::Draft);
}

#[test]
fn failed_start_commit_keeps_material_stage_links_and_history() {
    use crate::authority::CreateChangeInput;
    use crate::authority_storage::AuthorityRepository;

    let directory = tempfile::tempdir().unwrap();
    let project = ProjectId::from("project:atomic".to_string());
    let mut repository =
        AuthorityRepository::create_project(&directory.path().join("project.sqlite3"), &project)
            .unwrap();
    let draft = repository
        .create_change(
            &project,
            CommandId::from("create".to_string()),
            CreateChangeInput {
                title: "Atomic".into(),
                description: "Keep everything".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let context = repository
        .create_change(
            &project,
            CommandId::from("context".to_string()),
            CreateChangeInput {
                title: "Context".into(),
                description: "Context material".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let linked = repository
        .set_context_changes(
            &project,
            &draft.id,
            CommandId::from("link".to_string()),
            draft.revision,
            vec![context.id.clone()],
        )
        .unwrap();
    let history_before = repository
        .change_history(&project, &draft.id, &Default::default())
        .unwrap()
        .observed_last_sequence;
    let result: Result<(), crate::error::ErrorInput> =
        repository.update_change(&project, &draft.id, &[], &[], |store| {
            store
                .begin_running_with_basis(
                    &project,
                    &draft.id,
                    CommandId::from("start".to_string()),
                    linked.revision,
                    AttemptId::from("attempt:atomic".to_string()),
                    draft.workspace.id.clone().unwrap(),
                    "main".into(),
                    "head".into(),
                    "basis".into(),
                    vec![],
                )
                .map_err(crate::error::ErrorInput::from)?;
            Err("injected failure after in-memory mutation".into())
        });
    assert!(result.is_err());
    let after = repository.change(&project, &draft.id).unwrap();
    assert_eq!(after, linked);
    assert_eq!(after.stage, Stage::Draft);
    assert_eq!(after.context_change_ids, vec![context.id]);
    assert_eq!(
        repository
            .change_history(&project, &draft.id, &Default::default())
            .unwrap()
            .observed_last_sequence,
        history_before
    );
}
