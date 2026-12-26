#![cfg(test)]
use super::*;

#[test]
fn definition_recovery_accepts_only_original_revision_or_its_partial_description_receipt() {
    let (dir, mut repository, draft) = repo();
    let action = "definition:original";
    assert!(
        repository
            .definition_recovery_basis_matches(action, &p(), &draft.id, draft.revision)
            .unwrap()
    );
    let command = c("confirm-description:definition:original");
    let partial = repository
        .update_change(&p(), &draft.id, &[command.clone()], &[], |store| {
            store
                .update_change_draft(
                    &p(),
                    &draft.id,
                    command.clone(),
                    draft.revision,
                    draft.title.clone(),
                    "Confirmed exact target".into(),
                    vec![],
                    vec![],
                    vec![],
                    draft.destination_ref.clone(),
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    drop(repository);
    let mut reopened = AuthorityRepository::open(&dir.path().join("authority.sqlite3")).unwrap();
    assert!(
        reopened
            .definition_recovery_basis_matches(action, &p(), &draft.id, draft.revision)
            .unwrap()
    );
    assert!(
        !reopened
            .definition_recovery_basis_matches("different-action", &p(), &draft.id, draft.revision)
            .unwrap()
    );
    let other = c("independent-edit");
    reopened
        .update_change(&p(), &draft.id, &[other.clone()], &[], |store| {
            store
                .update_change_draft(
                    &p(),
                    &draft.id,
                    other.clone(),
                    partial.revision,
                    draft.title.clone(),
                    "Later different intent".into(),
                    vec![],
                    vec![],
                    vec![],
                    draft.destination_ref.clone(),
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    assert!(
        !reopened
            .definition_recovery_basis_matches(action, &p(), &draft.id, draft.revision)
            .unwrap()
    );
    assert!(
        reopened
            .definition_recovery_basis_matches(
                action,
                &ProjectId::from("foreign".to_string()),
                &draft.id,
                draft.revision
            )
            .is_err()
    );
}

#[test]
fn edit_after_recovery_preflight_is_rejected_inside_description_transaction() {
    let (_dir, mut repository, draft) = repo();
    let action = "definition:interleaved";
    assert!(
        repository
            .definition_recovery_basis_matches(action, &p(), &draft.id, draft.revision)
            .unwrap()
    );
    let edit = c("concurrent-edit");
    let edited = repository
        .update_change(&p(), &draft.id, &[edit.clone()], &[], |store| {
            store
                .update_change_draft(
                    &p(),
                    &draft.id,
                    edit.clone(),
                    draft.revision,
                    draft.title.clone(),
                    "New Human intent".into(),
                    vec![],
                    vec![],
                    vec![],
                    draft.destination_ref.clone(),
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    let description = c("confirm-description:definition:interleaved");
    let rejected =
        repository.update_change(&p(), &draft.id, &[description.clone()], &[], |store| {
            let revision =
                store.confirmed_definition_revision(action, &p(), &draft.id, draft.revision)?;
            store
                .update_change_draft(
                    &p(),
                    &draft.id,
                    description.clone(),
                    revision,
                    draft.title.clone(),
                    "Old confirmed intent".into(),
                    vec![],
                    vec![],
                    vec![],
                    draft.destination_ref.clone(),
                )
                .map_err(crate::error::ErrorInput::from)
        });
    assert!(rejected.is_err());
    assert_eq!(repository.change(&p(), &draft.id).unwrap(), edited);
}

#[test]
fn edit_after_partial_description_cannot_be_absorbed_by_final_definition_transaction() {
    let (_dir, mut repository, draft) = repo();
    let action = "definition:partial-interleaved";
    let description = c("confirm-description:definition:partial-interleaved");
    let partial = repository
        .update_change(&p(), &draft.id, &[description.clone()], &[], |store| {
            let revision =
                store.confirmed_definition_revision(action, &p(), &draft.id, draft.revision)?;
            store
                .update_change_draft(
                    &p(),
                    &draft.id,
                    description.clone(),
                    revision,
                    draft.title.clone(),
                    "Old confirmed intent".into(),
                    vec![],
                    vec![],
                    vec![],
                    draft.destination_ref.clone(),
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    assert!(
        repository
            .definition_recovery_basis_matches(action, &p(), &draft.id, draft.revision)
            .unwrap()
    );
    let edit = c("edit-during-validation");
    let edited = repository
        .update_change(&p(), &draft.id, &[edit.clone()], &[], |store| {
            store
                .update_change_draft(
                    &p(),
                    &draft.id,
                    edit.clone(),
                    partial.revision,
                    draft.title.clone(),
                    "New intent during validation".into(),
                    vec![],
                    vec![],
                    vec![],
                    draft.destination_ref.clone(),
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    let materialize = c("materialize-definition:definition:partial-interleaved");
    let rejected = repository.update_change(
        &p(),
        &draft.id,
        &[materialize.clone(), description],
        &[],
        |store| {
            let revision =
                store.confirmed_definition_revision(action, &p(), &draft.id, draft.revision)?;
            store
                .record_definition(
                    &p(),
                    &draft.id,
                    materialize.clone(),
                    revision,
                    "main".into(),
                    "original-head".into(),
                    "original-fingerprint".into(),
                    DefinitionDocuments {
                        references: Vec::new(),
                        files: Vec::new(),
                        contexts: Vec::new(),
                        proposal: "Old proposal".into(),
                        design: "Old design".into(),
                        tasks: "Old tasks".into(),
                        specs: vec![],
                    },
                    vec![],
                    vec![],
                )
                .map_err(crate::error::ErrorInput::from)
        },
    );
    assert!(rejected.is_err());
    let current = repository.change(&p(), &draft.id).unwrap();
    assert_eq!(current, edited);
    assert!(current.definition_fingerprint.is_none());
    assert!(
        repository
            .definition_execution_receipt(action, &p(), &draft.id)
            .unwrap()
            .is_none()
    );
}

#[test]
fn outdated_definition_documents_survive_sql_commit_and_reopen() {
    let (dir, mut repository, draft) = repo();
    let documents = DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: "Previous proposal".into(),
        design: "Previous design".into(),
        specs: vec![],
        tasks: "Previous tasks".into(),
    };
    let defined = repository
        .update_change(&p(), &draft.id, &[c("record-old")], &[], |store| {
            store
                .record_definition(
                    &p(),
                    &draft.id,
                    c("record-old"),
                    draft.revision,
                    "main".into(),
                    "head".into(),
                    definition_documents_fingerprint(&documents),
                    documents.clone(),
                    vec![],
                    vec![],
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    let edited = repository
        .update_change(&p(), &draft.id, &[c("edit-input")], &[], |store| {
            store
                .update_change_draft(
                    &p(),
                    &draft.id,
                    c("edit-input"),
                    defined.revision,
                    defined.title.clone(),
                    "New intent".into(),
                    vec![],
                    vec![],
                    vec![],
                    Some("main".into()),
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    assert!(edited.definition_fingerprint.is_none());
    drop(repository);
    let reopened = AuthorityRepository::open(&dir.path().join("authority.sqlite3")).unwrap();
    let restored = reopened.change(&p(), &draft.id).unwrap();
    assert_eq!(restored.definition_documents, Some(documents));
    assert!(restored.definition_fingerprint.is_none());
}
