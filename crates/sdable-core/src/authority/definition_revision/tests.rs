#![cfg(test)]
use super::*;

fn command(value: &str) -> CommandId {
    value.to_owned().into()
}

fn running(stage: Stage) -> (AuthorityStore, ChangeRecord) {
    let mut store = AuthorityStore::default();
    let project = ProjectId::from("revision-admission".to_owned());
    let draft = store
        .create_change_with_description(
            &project,
            command("create"),
            "Revision".into(),
            "Original intent".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    let mut change = store
        .begin_running_with_basis(
            &project,
            &draft.id,
            command("run"),
            draft.revision,
            "attempt".to_owned().into(),
            draft.workspace.id.clone().unwrap(),
            "main".into(),
            "head".into(),
            "catalog".into(),
            vec![],
        )
        .unwrap();
    if stage == Stage::Ready {
        change = store
            .form_ready_with_review_fixture(
                &project,
                &change.id,
                command("ready"),
                change.revision,
                change.attempt_id.clone().unwrap(),
                "candidate".into(),
            )
            .unwrap();
    }
    (store, change)
}

fn proposal(change: &ChangeRecord, description: &str) -> DefinitionRevisionProposal {
    DefinitionRevisionProposal {
        source_context_files: None,
        title: None,
        review: None,
        source_directory_exists: None,
        preparation: Some(crate::session::DefinitionPreparation::revision_fixture(
            change,
        )),
        source_document_files: Some(Default::default()),
        projection_metadata: Some("schema: spec-driven\n".into()),
        source_documents_fingerprint: "observed-target".into(),
        description: Some(description.into()),
        documents: Some(DefinitionDocuments {
            references: Vec::new(),
            files: Vec::new(),
            contexts: Vec::new(),
            proposal: "Revised proposal".into(),
            design: "Revised design".into(),
            tasks: "Revised tasks".into(),
            specs: vec![],
        }),
        spec_impacts: vec![],
        requirements: vec![RequirementDefinition {
            kind: RequirementKind::OpenSpec,
            spec: "admission".into(),
            operation: RequirementOperation::Added,
            content: "The system SHALL retain the current intent until approval.".into(),
            scenarios: vec![
                "- **WHEN** a revision is proposed\n- **THEN** current intent is retained".into(),
            ],
        }],
    }
}

fn submit(
    store: &mut AuthorityStore,
    change: &ChangeRecord,
    input: DefinitionRevisionProposal,
    key: &str,
) -> Result<ChangeRecord, ErrorInput> {
    let basis = input
        .preparation
        .as_ref()
        .unwrap()
        .revision_basis
        .as_ref()
        .unwrap();
    store.propose_definition_revision(
        &change.project_id,
        &change.id,
        basis.frozen_revision,
        input.clone(),
        command(key),
    )
}

#[test]
fn draft_revision_uses_real_draft_basis_and_applies_atomically() {
    let mut store = AuthorityStore::default();
    let project = ProjectId::from("draft-revision".to_owned());
    let draft = store
        .create_change_with_description(
            &project,
            command("draft-create"),
            "Draft".into(),
            "Original".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    assert!(draft.frozen_definition.is_none());
    let input = proposal(&draft, "Revised");
    let proposed = submit(&mut store, &draft, input.clone(), "draft-propose").unwrap();
    assert_eq!(proposed.description, "Original");
    let revision = proposed.definition_revision.as_ref().unwrap().revision;
    let approved = store
        .approve_definition_revision(&project, &draft.id, revision, command("draft-approve"))
        .unwrap();
    assert_eq!(approved.stage, Stage::Draft);
    assert_eq!(approved.description, "Revised");
    assert_eq!(approved.definition_documents, input.documents);
    assert!(approved.frozen_definition.is_none());
    assert!(approved.attempt_id.is_none());
    assert_eq!(
        approved.observation.as_ref().unwrap().commit,
        "prepared-commit"
    );
    assert!(approved.definition_revision.is_none());
}

#[test]
fn draft_revision_rejects_a_changed_preparation_basis() {
    let mut store = AuthorityStore::default();
    let project = ProjectId::from("draft-stale".to_owned());
    let draft = store
        .create_change_with_description(
            &project,
            command("stale-create"),
            "Draft".into(),
            "Original".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    let input = proposal(&draft, "Revised");
    let mut changed = draft.clone();
    changed.revision += 1;
    store.changes.insert(draft.id.clone(), changed);
    assert!(submit(&mut store, &draft, input, "stale-propose").is_err());
    assert_eq!(store.changes[&draft.id].description, "Original");
}

#[test]
fn draft_field_combinations_preserve_omissions_and_reject_stale_confirmation() {
    for mask in 1..8 {
        let mut store = AuthorityStore::default();
        let project = ProjectId::from(format!("draft-fields-{mask}"));
        let draft = store
            .create_change_with_description(
                &project,
                command("create-fields"),
                "Original title".into(),
                "Original".into(),
                vec![],
                vec![],
                vec![],
                Some("main".into()),
            )
            .unwrap();
        let mut input = proposal(&draft, "Revised");
        input.title = (mask & 1 != 0).then(|| "Revised title".into());
        if mask & 2 == 0 {
            input.description = None;
        }
        if mask & 4 == 0 {
            input.documents = None;
            input.requirements.clear();
        }
        let proposed = submit(&mut store, &draft, input, "propose-fields").unwrap();
        let pending = proposed.definition_revision.as_ref().unwrap().revision;
        let mut stale = proposed.clone();
        stale.revision += 1;
        assert!(
            stale
                .check_definition_revision_confirmation(pending)
                .is_err()
        );
        let applied = store
            .approve_definition_revision(&project, &draft.id, pending, command("approve-fields"))
            .unwrap();
        assert_eq!(
            applied.title,
            if mask & 1 != 0 {
                "Revised title"
            } else {
                "Original title"
            }
        );
        assert_eq!(
            applied.description,
            if mask & 2 != 0 { "Revised" } else { "Original" }
        );
        assert_eq!(applied.definition_documents.is_some(), mask & 4 != 0);
        assert!(applied.frozen_definition.is_none());
        assert_eq!(applied.stage, Stage::Draft);
    }
}

#[test]
fn draft_competing_proposal_and_start_cannot_rebind_old_basis() {
    let mut store = AuthorityStore::default();
    let project = ProjectId::from("draft-race".to_owned());
    let draft = store
        .create_change_with_description(
            &project,
            command("race-create"),
            "Draft".into(),
            "Original".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    let first = proposal(&draft, "First");
    let second = proposal(&draft, "Second");
    let pending = submit(&mut store, &draft, first, "race-first").unwrap();
    let superseded = submit(&mut store, &draft, second, "race-second").unwrap();
    let revision = pending.definition_revision.as_ref().unwrap().revision;
    assert_ne!(
        superseded.definition_revision.as_ref().unwrap().revision,
        revision,
        "a newer proposal replaces the pending revision identity"
    );
    let running = store
        .begin_running_with_basis(
            &project,
            &draft.id,
            command("race-run"),
            pending.revision,
            "attempt-race".to_owned().into(),
            draft.workspace.id.clone().unwrap(),
            "main".into(),
            "head".into(),
            "fingerprint".into(),
            vec![],
        )
        .unwrap();
    assert_eq!(running.stage, Stage::Running);
    assert!(
        store
            .approve_definition_revision(&project, &draft.id, revision, command("race-approve"))
            .is_err()
    );
    assert_eq!(store.changes[&draft.id].description, "Original");
}

#[test]
fn running_and_ready_proposals_keep_all_authority_until_exact_approval() {
    for stage in [Stage::Running, Stage::Ready] {
        for description in ["Proposed intent", "Original intent"] {
            let (mut store, original) = running(stage);
            let input = proposal(&original, description);
            let proposed = submit(&mut store, &original, input.clone(), "propose").unwrap();
            assert_eq!(proposed.description, original.description);
            assert_eq!(proposed.definition_documents, original.definition_documents);
            assert_eq!(proposed.requirement_keys, original.requirement_keys);
            assert_eq!(proposed.frozen_definition, original.frozen_definition);
            assert_eq!(proposed.candidate_basis, original.candidate_basis);
            assert_eq!(proposed.stage, stage);
            let revision = proposed.definition_revision.as_ref().unwrap();
            let mut recorded_fields = revision.proposal.clone().unwrap();
            assert!(recorded_fields.review.take().is_some());
            assert_eq!(recorded_fields, input);
            assert!(!revision.approved);
            assert_eq!(
                submit(&mut store, &original, input.clone(), "propose").unwrap(),
                proposed
            );
            let approved = store
                .approve_definition_revision(
                    &original.project_id,
                    &original.id,
                    revision.revision,
                    command("approve"),
                )
                .unwrap();
            assert_eq!(approved.description, description);
            assert_eq!(approved.definition_documents, input.documents);
            assert_eq!(approved.requirement_keys.len(), 1);
            assert_eq!(
                approved
                    .frozen_definition
                    .as_ref()
                    .unwrap()
                    .requirement_keys,
                approved.requirement_keys
            );
            assert_ne!(approved.frozen_definition, original.frozen_definition);
            assert_eq!(approved.stage, Stage::Running);
            assert!(approved.candidate_basis.is_none());
            assert_eq!(
                store
                    .approve_definition_revision(
                        &original.project_id,
                        &original.id,
                        revision.revision,
                        command("approve"),
                    )
                    .unwrap(),
                approved
            );
        }
    }
}

#[test]
fn new_description_does_not_bypass_prepared_basis_or_complete_content() {
    let (mut store, original) = running(Stage::Running);
    let valid = proposal(&original, "New proposed intent");
    for (index, invalid) in (0..4).map(|index| {
        let mut input = valid.clone();
        match index {
            0 => input.description = Some(" ".into()),
            1 => input.documents.as_mut().unwrap().design.clear(),
            2 => input.preparation = None,
            _ => input.projection_metadata = None,
        }
        (index, input)
    }) {
        let basis = valid
            .preparation
            .as_ref()
            .unwrap()
            .revision_basis
            .as_ref()
            .unwrap();
        assert!(
            store
                .propose_definition_revision(
                    &original.project_id,
                    &original.id,
                    basis.frozen_revision,
                    invalid,
                    command(&format!("invalid-{index}")),
                )
                .is_err()
        );
        assert_eq!(store.changes[&original.id], original);
    }
    let edited = store
        .save_definition_description(
            &original.project_id,
            &original.id,
            original.revision,
            "Human edit after preparation".into(),
            command("intent"),
        )
        .unwrap();
    assert_eq!(edited.description, "Human edit after preparation");
    assert_eq!(edited.revision, original.revision + 1);
    assert!(submit(&mut store, &edited, valid, "stale").is_err());
    assert_eq!(store.changes[&original.id], edited);
    let corrected = proposal(&edited, "Different proposed intent");
    assert!(submit(&mut store, &edited, corrected, "corrected").is_ok());
}

#[test]
fn running_description_save_applies_once_and_replays_its_receipt() {
    let (mut store, original) = running(Stage::Running);
    let first = store
        .save_definition_description(
            &original.project_id,
            &original.id,
            original.revision,
            "Saved description".into(),
            command("save-first"),
        )
        .unwrap();
    assert_eq!(first.description, "Saved description");
    assert_eq!(first.revision, original.revision + 1);
    assert_eq!(
        first.frozen_definition.as_ref().unwrap().revision,
        first.revision
    );

    let same = store
        .save_definition_description(
            &original.project_id,
            &original.id,
            first.revision,
            "Saved description".into(),
            command("save-same"),
        )
        .unwrap();
    assert_eq!(same.revision, first.revision);
    assert_eq!(same.description, "Saved description");

    let replay = store
        .save_definition_description(
            &original.project_id,
            &original.id,
            original.revision,
            "Saved description".into(),
            command("save-first"),
        )
        .unwrap();
    assert_eq!(replay, first);

    assert!(
        store
            .save_definition_description(
                &original.project_id,
                &original.id,
                original.revision,
                "Stale overwrite".into(),
                command("save-stale"),
            )
            .is_err()
    );
    assert_eq!(store.changes[&original.id].description, "Saved description");
    assert_eq!(store.changes[&original.id].revision, first.revision);
}

#[test]
fn historical_requested_description_is_read_and_discarded() {
    let revision: DefinitionRevision = serde_json::from_value(serde_json::json!({
        "revision": 3,
        "baseFrozenRevision": 2,
        "requestedDescription": "Old pending edit",
        "proposal": null,
        "approved": false
    }))
    .unwrap();
    assert_eq!(revision.revision, 3);
    assert!(revision.proposal.is_none());
    assert!(
        serde_json::to_value(&revision)
            .unwrap()
            .get("requestedDescription")
            .is_none()
    );
}
