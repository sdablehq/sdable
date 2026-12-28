#![cfg(test)]
use super::*;

#[test]
fn duplicate_command_is_idempotent_but_payload_change_is_rejected() {
    let mut authority = AuthorityStore::default();
    let first = authority
        .create_change(
            &project(),
            CommandId::from("cmd-1".to_string()),
            "One".to_string(),
        )
        .expect("create");
    let duplicate = authority
        .create_change(
            &project(),
            CommandId::from("cmd-1".to_string()),
            "One".to_string(),
        )
        .expect("idempotent retry");
    assert_eq!(duplicate, first);
    let mismatch = authority.create_change(
        &project(),
        CommandId::from("cmd-1".to_string()),
        "Different".to_string(),
    );
    assert!(matches!(
        mismatch,
        Err(AuthorityError::CommandPayloadMismatch(_))
    ));
    assert_eq!(authority.changes().count(), 1);
}

#[test]
fn draft_description_persists_selected_semantic_basis_without_copying_content() {
    let mut authority = AuthorityStore::default();
    let change = authority
        .create_change_with_description(
            &project(),
            CommandId::from("description".to_string()),
            "Description".to_string(),
            "Explain the desired outcome".to_string(),
            vec!["specs/payments.md".to_string()],
            Vec::new(),
            vec!["principle:1".to_string()],
            Some("main".to_string()),
        )
        .expect("create");
    assert_eq!(change.stage, Stage::Draft);
    assert_eq!(change.description, "Explain the desired outcome");
    assert_eq!(change.spec_keys, vec!["specs/payments.md"]);
    assert!(change.requirement_keys.is_empty());
    assert!(change.requirements.is_empty());
    assert_eq!(change.principle_keys, vec!["principle:1"]);
    assert_eq!(change.destination_ref.as_deref(), Some("main"));
    assert!(
        change
            .open_spec_change_name
            .as_deref()
            .is_some_and(|name| name.starts_with("description-"))
    );
}

#[test]
fn freeze_rejects_only_empty_change_content() {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change_with_description(
            &project(),
            CommandId::from("empty-freeze-create".to_string()),
            "Named Change".to_string(),
            "   ".to_string(),
            vec!["specs/context-only.md".to_string()],
            Vec::new(),
            Vec::new(),
            Some("main".to_string()),
        )
        .expect("an empty Draft may still be edited");
    assert!(matches!(
        authority.freeze_change(
            &project(),
            &draft.id,
            CommandId::from("empty-freeze".to_string()),
            draft.revision,
            "main".to_string(),
            "head:empty".to_string(),
            "semantic:empty".to_string(),
            Vec::new(),
        ),
        Err(AuthorityError::EmptyChangeContent)
    ));
}

#[test]
fn definition_documents_are_the_durable_observation_material() {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change(
            &project(),
            CommandId::from("documents-create".to_string()),
            "Durable definition".to_string(),
        )
        .expect("create");
    let documents = definition_documents();
    let fingerprint = definition_documents_fingerprint(&documents);
    let defined = authority
        .record_definition(
            &project(),
            &draft.id,
            CommandId::from("documents-record".to_string()),
            draft.revision,
            "feature/example".to_string(),
            "abc123".to_string(),
            fingerprint.clone(),
            documents.clone(),
            Vec::new(),
            Vec::new(),
        )
        .expect("record");

    assert_eq!(defined.workspace.state, WorkspaceState::Planned);
    assert_eq!(defined.workspace.base_head, None);
    assert_eq!(defined.definition_documents, Some(documents));
    assert_eq!(
        defined.definition_fingerprint.as_deref(),
        Some(fingerprint.as_str())
    );
    assert_eq!(
        defined.observation,
        Some(DraftGitObservation {
            restoration: None,
            ref_name: "feature/example".to_string(),
            commit: "abc123".to_string(),
        })
    );
}

#[test]
fn definition_command_receipt_preserves_exact_revision_and_requirements() {
    let mut authority = AuthorityStore::default();
    let project = project();
    let draft = authority
        .create_change(
            &project,
            CommandId::from("receipt-success-create".to_string()),
            "Receipt success".to_string(),
        )
        .expect("create");
    let documents = definition_documents();
    let requirements = vec![RequirementDefinition {
        kind: RequirementKind::OpenSpec,
        spec: "change-definition".to_string(),
        operation: RequirementOperation::Modified,
        content: "The materialization receipt is exact.\nProof method: screenshot\nExpected observation: fullscreen".to_string(),
        scenarios: vec!["Definition materializes successfully".to_string()],
    }];
    let recorded = authority
        .record_definition(
            &project,
            &draft.id,
            CommandId::from("materialize-definition:receipt-success".to_string()),
            draft.revision,
            "main".to_string(),
            "head-success".to_string(),
            definition_documents_fingerprint(&documents),
            documents,
            Vec::new(),
            requirements,
        )
        .expect("record");

    let (receipt, actionable) = authority
        .definition_execution_receipt("receipt-success", &project, &draft.id)
        .expect("persisted command outcome");
    assert!(actionable);
    assert_eq!(receipt, recorded);
    assert_eq!(receipt.revision, 1);
    assert_eq!(receipt.requirements.len(), 1);
    assert_eq!(receipt.requirements[0].spec, "change-definition");
    assert_eq!(
        receipt.requirements[0].content,
        "The materialization receipt is exact.\nProof method: screenshot\nExpected observation: fullscreen"
    );
    let serialized = serde_json::to_string(&receipt).unwrap();
    let restored: ChangeRecord = serde_json::from_str(&serialized).unwrap();
    assert_eq!(restored.requirements, receipt.requirements);
}

#[test]
fn late_definition_command_receipt_does_not_follow_newer_change_state() {
    let mut authority = AuthorityStore::default();
    let project = project();
    let draft = authority
        .create_change(
            &project,
            CommandId::from("receipt-late-create".to_string()),
            "Receipt late".to_string(),
        )
        .expect("create");
    let old_documents = definition_documents();
    let old_requirements = vec![RequirementDefinition {
        kind: RequirementKind::OpenSpec,
        spec: "old-definition".to_string(),
        operation: RequirementOperation::Added,
        content: "The first Definition is durable.".to_string(),
        scenarios: vec!["The first receipt is replayed".to_string()],
    }];
    let old_fingerprint = definition_documents_fingerprint(&old_documents);
    let old = authority
        .record_definition(
            &project,
            &draft.id,
            CommandId::from("materialize-definition:receipt-old".to_string()),
            draft.revision,
            "main".to_string(),
            "head-old".to_string(),
            old_fingerprint.clone(),
            old_documents.clone(),
            Vec::new(),
            old_requirements.clone(),
        )
        .expect("record old Definition");
    let edited = authority
        .update_change_draft(
            &project,
            &draft.id,
            CommandId::from("receipt-late-edit".to_string()),
            old.revision,
            "Receipt late updated".to_string(),
            "A newer Definition replaces the old one.".to_string(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Some("main".to_string()),
        )
        .expect("edit after old Definition");
    let new_documents = DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: "# New proposal".to_string(),
        specs: Vec::new(),
        design: "# New design".to_string(),
        tasks: "# New tasks".to_string(),
    };
    let newer = authority
        .record_definition(
            &project,
            &draft.id,
            CommandId::from("materialize-definition:receipt-new".to_string()),
            edited.revision,
            "main".to_string(),
            "head-new".to_string(),
            definition_documents_fingerprint(&new_documents),
            new_documents,
            Vec::new(),
            Vec::new(),
        )
        .expect("record newer Definition");

    let duplicate = authority
        .record_definition(
            &project,
            &draft.id,
            CommandId::from("materialize-definition:receipt-old".to_string()),
            draft.revision,
            "main".to_string(),
            "head-old".to_string(),
            old_fingerprint,
            old_documents,
            Vec::new(),
            old_requirements,
        )
        .expect("duplicate replays the old command outcome");
    assert_eq!(duplicate, old);

    let (late, actionable) = authority
        .definition_execution_receipt("receipt-old", &project, &draft.id)
        .expect("late command outcome");
    assert!(!actionable);
    assert_eq!(late, old);
    assert_ne!(late.revision, newer.revision);
    assert_eq!(
        authority
            .changes_for_project(&project)
            .into_iter()
            .find(|change| change.id == draft.id)
            .expect("current Change")
            .requirements,
        newer.requirements
    );
}

#[test]
fn draft_edit_is_revision_checked_and_frozen_drafts_are_immutable() {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change_with_description(
            &project(),
            CommandId::from("edit-create".to_string()),
            "Initial title".to_string(),
            "Initial description".to_string(),
            vec!["specs/initial.md".to_string()],
            Vec::new(),
            vec!["principle:1".to_string()],
            Some("main".to_string()),
        )
        .expect("create");
    let edited = authority
        .update_change_draft(
            &project(),
            &draft.id,
            CommandId::from("edit-save".to_string()),
            draft.revision,
            "Updated title".to_string(),
            "Updated description".to_string(),
            vec!["specs/updated.md".to_string()],
            Vec::new(),
            Vec::new(),
            Some("develop".to_string()),
        )
        .expect("edit");
    assert_eq!(edited.revision, draft.revision + 1);
    assert_eq!(edited.title, "Updated title");
    assert_eq!(edited.description, "Updated description");
    assert_eq!(edited.destination_ref.as_deref(), Some("develop"));
    assert_eq!(edited.spec_keys, vec!["specs/updated.md"]);
    assert!(
        edited
            .open_spec_change_name
            .as_deref()
            .is_some_and(|name| name.starts_with("updated-title-"))
    );
    assert!(matches!(
        authority.update_change_draft(
            &project(),
            &draft.id,
            CommandId::from("edit-stale".to_string()),
            draft.revision,
            "Stale".to_string(),
            String::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            None,
        ),
        Err(AuthorityError::StaleRevision { .. })
    ));
    let frozen = authority
        .freeze_change(
            &project(),
            &draft.id,
            CommandId::from("edit-freeze".to_string()),
            edited.revision,
            "develop".to_string(),
            "head:updated".to_string(),
            "semantic:updated".to_string(),
            vec!["principle:base".to_string()],
        )
        .expect("freeze");
    assert!(frozen.frozen_definition.is_some());
    assert!(matches!(
        authority.update_change_draft(
            &project(),
            &draft.id,
            CommandId::from("edit-frozen".to_string()),
            frozen.revision,
            "Cannot edit".to_string(),
            String::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            None,
        ),
        Err(AuthorityError::FrozenChange(_))
    ));
}

#[test]
fn deleting_a_change_retains_frozen_plan_and_clears_execution_history() {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change_with_description(
            &project(),
            CommandId::from("delete-create".to_string()),
            "Discard me".to_string(),
            "Remove the obsolete behavior".to_string(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            None,
        )
        .expect("create");
    let frozen = authority
        .freeze_change(
            &project(),
            &draft.id,
            CommandId::from("delete-freeze".to_string()),
            draft.revision,
            "main".to_string(),
            "head:delete".to_string(),
            "semantic:delete".to_string(),
            Vec::new(),
        )
        .expect("freeze");
    let attempt_id = AttemptId::from("attempt:delete".to_string());
    authority
        .reserve_attempt(
            &project(),
            &draft.id,
            CommandId::from("delete-reserve".to_string()),
            frozen.revision,
            attempt_id.clone(),
            "main".to_string(),
            frozen.workspace.id.clone().expect("workspace"),
        )
        .expect("reserve");
    let running = authority
        .begin_running(
            &project(),
            &draft.id,
            CommandId::from("delete-running".to_string()),
            frozen.revision,
        )
        .expect("running");
    let (ready, presented_basis) = authority
        .form_ready_with_review_fixture_and_basis(
            &project(),
            &draft.id,
            CommandId::from("delete-ready".to_string()),
            running.revision,
            attempt_id,
            "candidate:delete".to_string(),
        )
        .expect("reviewed Ready");
    let lease = authority
        .acquire_writer_lease(&project(), "delete-accept")
        .expect("lease");
    let receipt = authority
        .prepare_change_effect(
            CommandId::from("delete-effect".to_string()),
            &lease,
            &draft.id,
            "opaque effect description".to_string(),
        )
        .expect("receipt");
    let mut progress = crate::acceptance::AcceptProgress::new(
        project(),
        draft.id.clone(),
        ready.revision,
        "delete-accept".to_string(),
    );
    progress.presented_basis = Some(presented_basis);
    progress.steps[0].receipt_id = Some(receipt.id.clone());
    authority.set_accept_progress(progress).unwrap();
    let deleted = authority
        .delete_change(&project(), &draft.id)
        .expect("delete");
    assert_eq!(deleted.id, draft.id);
    assert_eq!(
        authority.changes_for_project(&project())[0].stage,
        Stage::Cancelled
    );
    assert_eq!(deleted.frozen_definition, frozen.frozen_definition);
    assert_eq!(deleted.requirements, frozen.requirements);
    assert!(authority.attempts_for_project(&project()).is_empty());
    assert!(authority.accept_progress(&draft.id).is_none());
    assert!(authority.effect_receipt(&receipt.id).is_none());
    assert!(
        authority
            .command_outcomes
            .values()
            .all(|outcome| match outcome {
                CommandOutcome::Change(change) => change.id != draft.id,
                CommandOutcome::AttentionResolution(commit) => commit.change.id != draft.id,
                CommandOutcome::Changes(changes) =>
                    changes.iter().all(|change| change.id != draft.id),
                CommandOutcome::Attempt(attempt) => attempt.change_id != draft.id,
                CommandOutcome::Receipt(_) => true,
            })
    );
}

#[test]
fn repeated_change_deletion_does_not_accumulate_hidden_authority_records() {
    let mut authority = AuthorityStore::default();
    for index in 0..100 {
        let change = authority
            .create_change(
                &project(),
                CommandId::from(format!("bulk-create-{index}")),
                format!("Discard {index}"),
            )
            .expect("create");
        let _cleared = authority
            .delete_change(&project(), &change.id)
            .expect("delete");
        authority
            .remove_change(&project(), &change.id)
            .expect("remove");
    }

    assert!(authority.changes_for_project(&project()).is_empty());
    assert!(authority.attempts_for_project(&project()).is_empty());
    assert!(authority.accept_progress.is_empty());
    assert!(authority.receipts.is_empty());
    assert!(authority.command_payloads.is_empty());
    assert!(authority.command_outcomes.is_empty());
}

#[test]
fn generated_definition_is_revisioned_and_draft_edits_require_regeneration() {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change(
            &project(),
            CommandId::from("definition-create".to_string()),
            "Definition title".to_string(),
        )
        .expect("create");
    let original_name = draft.open_spec_change_name.clone();
    let defined = authority
        .record_definition(
            &project(),
            &draft.id,
            CommandId::from("definition-record".to_string()),
            draft.revision,
            "main".to_string(),
            "head-1".to_string(),
            "material:v1".to_string(),
            definition_documents(),
            vec![SpecImpact {
                key: "auth/spec".to_string(),
                title: "Auth".to_string(),
                kind: SpecImpactKind::Modified,
            }],
            Vec::new(),
        )
        .expect("record definition");
    assert_eq!(
        defined.definition_fingerprint.as_deref(),
        Some("material:v1")
    );
    assert_eq!(defined.spec_impacts.len(), 1);
    let edited = authority
        .update_change_draft(
            &project(),
            &draft.id,
            CommandId::from("definition-edit".to_string()),
            defined.revision,
            "Renamed after generation".to_string(),
            "Revised description".to_string(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Some("main".to_string()),
        )
        .expect("edit generated draft");
    assert_eq!(edited.open_spec_change_name, original_name);
    assert!(edited.definition_fingerprint.is_none());
    assert!(edited.spec_impacts.is_empty());
    assert_eq!(edited.workspace.state, WorkspaceState::Planned);
}

#[test]
fn editing_a_legacy_active_draft_invalidates_its_workspace_without_reclassifying_the_command() {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change_with_description(
            &project(),
            CommandId::from("legacy-active-create".to_string()),
            "Legacy active Draft".to_string(),
            "Original plan".to_string(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Some("init".to_string()),
        )
        .expect("create");
    let mut persisted = serde_json::to_value(&authority).expect("serialize authority");
    let workspace = &mut persisted["changes"][draft.id.as_str()]["workspace"];
    workspace["state"] = serde_json::json!("active");
    workspace["baseRef"] = serde_json::json!("HEAD");
    workspace["baseHead"] = serde_json::json!("head:legacy");
    let mut authority: AuthorityStore =
        serde_json::from_value(persisted).expect("restore legacy active Draft");

    let edited = authority
        .update_change_draft(
            &project(),
            &draft.id,
            CommandId::from("legacy-active-spec-edit".to_string()),
            draft.revision,
            draft.title,
            draft.description,
            vec!["change-definition/spec".to_string()],
            Vec::new(),
            Vec::new(),
            Some("init".to_string()),
        )
        .expect("edit invalidates the stale workspace basis");

    assert_eq!(edited.spec_keys, vec!["change-definition/spec"]);
    assert_eq!(edited.destination_ref.as_deref(), Some("init"));
    assert_eq!(edited.workspace.state, WorkspaceState::Planned);
    assert!(edited.workspace.base_ref.is_none());
    assert!(edited.workspace.base_head.is_none());
    assert_eq!(edited.workspace.revision, 1);
}

#[test]
fn validated_multi_spec_requirements_are_distinct_change_owned_instances() {
    let mut authority = AuthorityStore::default();
    let first = authority
        .create_change(
            &project(),
            CommandId::from("requirements-first-create".to_string()),
            "First context".to_string(),
        )
        .expect("first draft");
    let second = authority
        .create_change(
            &project(),
            CommandId::from("requirements-second-create".to_string()),
            "Second context".to_string(),
        )
        .expect("second draft");
    let definitions = vec![
        RequirementDefinition {
            kind: RequirementKind::OpenSpec,
            spec: "board-layout".to_string(),
            operation: RequirementOperation::Added,
            content: "Stages have a fixed desktop width.".to_string(),
            scenarios: vec!["The board scrolls when narrow.".to_string()],
        },
        RequirementDefinition {
            kind: RequirementKind::OpenSpec,
            spec: "mobile-layout".to_string(),
            operation: RequirementOperation::Modified,
            content: "Mobile remains a single column.".to_string(),
            scenarios: vec!["Stages fill the mobile column.".to_string()],
        },
    ];
    let first = authority
        .record_definition(
            &project(),
            &first.id,
            CommandId::from("requirements-first-record".to_string()),
            first.revision,
            "main".to_string(),
            "head-1".to_string(),
            "material:first".to_string(),
            definition_documents(),
            Vec::new(),
            definitions.clone(),
        )
        .expect("first definition");
    let second = authority
        .record_definition(
            &project(),
            &second.id,
            CommandId::from("requirements-second-record".to_string()),
            second.revision,
            "main".to_string(),
            "head-1".to_string(),
            "material:second".to_string(),
            definition_documents(),
            Vec::new(),
            definitions,
        )
        .expect("second definition");

    assert_eq!(first.requirements.len(), 2);
    assert_eq!(first.requirements[0].spec, "board-layout");
    assert_eq!(first.requirements[1].spec, "mobile-layout");
    assert!(
        first
            .requirements
            .iter()
            .all(|requirement| requirement.change_id == first.id)
    );
    assert_eq!(
        first.requirement_keys,
        first
            .requirements
            .iter()
            .map(|requirement| requirement.id.as_str().to_string())
            .collect::<Vec<_>>()
    );
    assert_ne!(first.requirements[0].id, second.requirements[0].id);
    assert_eq!(
        first.requirements[0].content_fingerprint,
        second.requirements[0].content_fingerprint
    );
}

#[test]
fn visual_result_requirement_survives_plan_edits_and_definition_projection() {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change_with_description(
            &project(),
            CommandId::from("visual-create".to_string()),
            "Fix blank screen".to_string(),
            "Fix Settings on first open.".to_string(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Some("main".to_string()),
        )
        .expect("draft");
    let with_requirement = authority
        .add_draft_requirement(
            &project(),
            &draft.id,
            CommandId::from("visual-add".to_string()),
            draft.revision,
            RequirementDefinition {
                kind: RequirementKind::VisualResult,
                spec: String::new(),
                operation: RequirementOperation::Added,
                content: "Result screen screenshot".to_string(),
                scenarios: Vec::new(),
            },
        )
        .expect("visual requirement");
    let requirement_id = with_requirement.requirements[0].id.clone();
    let edited = authority
        .update_change_draft(
            &project(),
            &draft.id,
            CommandId::from("visual-edit".to_string()),
            with_requirement.revision,
            with_requirement.title.clone(),
            "Fix Settings without a blank frame.".to_string(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Some("main".to_string()),
        )
        .expect("edit Plan");
    assert_eq!(edited.requirement_keys, vec![requirement_id.as_str()]);
    let recorded = authority
        .record_definition(
            &project(),
            &draft.id,
            CommandId::from("visual-record".to_string()),
            edited.revision,
            "main".to_string(),
            "head".to_string(),
            "material:visual".to_string(),
            definition_documents(),
            Vec::new(),
            Vec::new(),
        )
        .expect("record direct definition");
    assert_eq!(recorded.requirements.len(), 1);
    assert_eq!(recorded.requirements[0].kind, RequirementKind::VisualResult);
    let removed = authority
        .remove_draft_requirement(
            &project(),
            &draft.id,
            CommandId::from("visual-remove".to_string()),
            recorded.revision,
            &requirement_id,
        )
        .expect("remove visual requirement");
    assert!(removed.requirements.is_empty());
    assert!(removed.definition_fingerprint.is_none());
}

#[test]
fn proof_style_lines_remain_plain_requirement_text() {
    let mut authority = AuthorityStore::default();
    let project = project();
    let draft = authority
        .create_change(
            &project,
            CommandId::from("proof-create".to_string()),
            "Proof".into(),
        )
        .unwrap();
    let content = "App SHALL open.\nProof method: screenshot\nExpected observation: fullscreen";
    let recorded = authority
        .record_definition(
            &project,
            &draft.id,
            CommandId::from("materialize-definition:proof-plain".to_string()),
            draft.revision,
            "main".into(),
            "head".into(),
            "fingerprint".into(),
            definition_documents(),
            vec![],
            vec![RequirementDefinition {
                kind: RequirementKind::OpenSpec,
                spec: "window".into(),
                operation: RequirementOperation::Added,
                content: content.into(),
                scenarios: vec![],
            }],
        )
        .expect("proof-style lines are ordinary requirement text");
    assert_eq!(recorded.requirements.len(), 1);
    assert_eq!(recorded.requirements[0].content, content);
}
