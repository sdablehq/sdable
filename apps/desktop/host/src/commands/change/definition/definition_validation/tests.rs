#![cfg(test)]
use super::*;
use crate::commands::definition_materials::test_git;
use crate::commands::definition_revision::definition_projection_target::tests::{Fixture, git};
use sdable_core::{
    authority::{AuthorityStore, CommandId, CreateChangeInput, DefinitionDocuments, Stage},
    authority_storage::AuthorityRepository,
    session::{
        DefinitionPreparation, DefinitionReviewBundle, DefinitionRevisionBasis,
        DefinitionRevisionInput, SessionStore, TurnId,
    },
};
use std::path::Path;

mod optional;

fn command(value: &str) -> CommandId {
    value.to_owned().into()
}

fn test_validate_revision(
    git: &crate::git::GitSession,
    resources: &Path,
    node: Option<&Path>,
    source: &Path,
    workspace: &Path,
    change: &ChangeRecord,
    locale: &str,
    proposal: sdable_core::authority::definition_revision::DefinitionRevisionProposal,
) -> Result<sdable_core::authority::definition_revision::DefinitionRevisionProposal, ErrorInput> {
    let temp = tempfile::tempdir().unwrap();
    let database = temp.path().join("project.sqlite");
    sdable_core::project_storage::ProjectDatabase::create(&database, &change.project_id).unwrap();
    let context = super::super::definition_materials::temporary::MaterialContext {
        on_started: None,
        project_id: &change.project_id,
        change_id: None,
        database_path: &database,
        owner: change.id.as_str(),
        request_id: "revision-validation:test",
    };
    validate_revision(
        git,
        resources,
        node,
        source,
        Some(workspace),
        change,
        &context,
        locale,
        proposal,
        None,
        None,
    )
}

fn review(description: &str) -> DefinitionReviewBundle {
    DefinitionReviewBundle {
        legacy_scope: None,
        version: 1, locale: "zh-CN".into(), title: None, destination_ref: None,
        description: description.into(),
        documents: DefinitionDocuments {
            references: Vec::new(),
            files: Vec::new(),
            contexts: Vec::new(),
            proposal: "## Why\n\nReview a revised intent.\n\n## What Changes\n\n- Admit a proposed intent.\n\n## Capabilities\n\n### New Capabilities\n- `admission`: review intent.\n\n## Impact\n\nDefinition admission.\n".into(),
            design: "## Context\n\nKeep the approved intent until confirmation.\n".into(),
            tasks: "## Tasks\n\n- [ ] Review intent.\n".into(),
            specs: vec![sdable_core::authority::DefinitionSpecDocument {
                capability: "admission".into(),
                content: "## ADDED Requirements\n\n### Requirement: Proposed intent\nThe system SHALL retain the approved intent until confirmation.\n\n#### Scenario: Review intent\n- **WHEN** a new intent is proposed\n- **THEN** the approved intent is retained\n".into(),
            }],
        },
        schema_binding: None,
    }
}

fn validate_complete_revision(
    resources: &Path,
    node: Option<&Path>,
    source: &Path,
    workspace: &Path,
    change: &ChangeRecord,
    preparation: &DefinitionPreparation,
    review: DefinitionReviewBundle,
) -> Result<sdable_core::authority::definition_revision::DefinitionRevisionProposal, ErrorInput> {
    let input: DefinitionRevisionInput =
        serde_json::from_value(serde_json::to_value(review).map_err(ErrorInput::from)?)
            .map_err(|error| rejection(format!("Invalid Definition revision: {error}")))?;
    let locale = input.locale.clone();
    let proposal = revision_proposal(preparation, input)?;
    test_validate_revision(
        &test_git(),
        resources,
        node,
        source,
        workspace,
        change,
        &locale,
        proposal,
    )
}

#[test]
fn revision_accepts_a_new_title_and_rejects_a_new_destination() {
    let mut store = AuthorityStore::default();
    let draft = store
        .create_change_with_description(
            &"project".to_owned().into(),
            command("draft"),
            "Draft".into(),
            "Current intent".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    let input = review("Proposed intent");
    let preparation = DefinitionPreparation {
        turn_id: "turn".to_owned().into(),
        request_id: Some("prepare".into()),
        source_ref: Some("main".into()),
        material_commit: "commit".into(),
        revision_basis: None,
    };
    let title = revision_proposal(
        &preparation,
        DefinitionRevisionInput {
            version: 1,
            locale: "zh-CN".into(),
            title: Some("Other title".into()),
            description: None,
            documents: None,
        },
    )
    .unwrap();
    assert_eq!(title.title.as_deref(), Some("Other title"));
    let mut changed_identity = input;
    changed_identity.destination_ref = Some("other".into());
    let error = validate_complete_revision(
        Path::new("unused"),
        None,
        Path::new("unused"),
        Path::new("unused"),
        &draft,
        &preparation,
        changed_identity,
    )
    .unwrap_err();
    assert!(error.is_rejection());
    assert!(error.as_error().to_string().contains("destinationRef"));
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn strict_revision_validation_registers_proposal() {
    let resources =
        PathBuf::from(std::env::var("SDABLE_TEST_RESOURCES").expect("SDABLE_TEST_RESOURCES"));
    let node = PathBuf::from(std::env::var("SDABLE_TEST_NODE").expect("SDABLE_TEST_NODE"));
    let fixture = Fixture::new();
    let commit = String::from_utf8(git(&fixture.source, &["rev-parse", "HEAD"]))
        .unwrap()
        .trim()
        .to_owned();
    for index in 0..3 {
        let database = fixture._temp.path().join(format!("project-{index}.sqlite"));
        let project = "project".to_owned().into();
        let mut repo = AuthorityRepository::create_project(&database, &project).unwrap();
        let draft = repo
            .create_change(
                &project,
                command("create"),
                CreateChangeInput {
                    title: "Review".into(),
                    description: "Current intent".into(),
                    destination_ref: Some("main".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        let change = repo
            .update_change(&project, &draft.id, &[command("run")], &[], |store| {
                store
                    .begin_running_with_basis(
                        &project,
                        &draft.id,
                        command("run"),
                        draft.revision,
                        "attempt".to_owned().into(),
                        draft.workspace.id.clone().unwrap(),
                        "main".into(),
                        commit.clone(),
                        "catalog".into(),
                        vec![],
                    )
                    .map_err(ErrorInput::from)
            })
            .unwrap();
        let mut sessions = SessionStore::default();
        let session = sessions
            .open_change_session(
                &project,
                change.id.clone(),
                vec![],
                Stage::Running,
                change.attempt_id.clone(),
                "agent".into(),
                "source".into(),
            )
            .unwrap();
        let turn = TurnId::from("turn".to_owned());
        sessions
            .begin_turn(
                turn.clone(),
                &session.id,
                "model".into(),
                None,
                None,
                None,
                "input".into(),
                "event".into(),
                1,
            )
            .unwrap();
        let preparation = DefinitionPreparation {
            turn_id: turn.clone(),
            request_id: Some("prepare".into()),
            source_ref: Some("main".into()),
            material_commit: commit.clone(),
            revision_basis: Some(DefinitionRevisionBasis::from_change(&change).unwrap()),
        };
        sessions
            .reserve_definition_revision_preparation(&session.id, &turn, preparation.clone(), None)
            .unwrap();
        sessions
            .persist_project_delta(&database, &project, &SessionStore::default())
            .unwrap();
        let before = sessions.clone();
        sessions
            .record_definition_revision_preparation(&session.id, &turn, preparation.clone(), None)
            .unwrap();
        sessions
            .persist_project_delta(&database, &project, &before)
            .unwrap();
        let input = review(if index == 2 {
            "Current intent"
        } else {
            "Different proposed intent"
        });
        if index == 0 {
            let mut invalid = input.clone();
            invalid.documents.specs[0].content = "## ADDED Requirements\n\n### Requirement: Proposed intent\nThe system SHALL retain intent.\n".into();
            let error = validate_complete_revision(
                &resources,
                Some(&node),
                &fixture.source,
                &fixture.workspace.path,
                &change,
                &preparation,
                invalid,
            )
            .unwrap_err();
            assert!(error.is_rejection(), "{error:?}");
            assert!(
                error
                    .find_source::<sdable_core::error::OperationRejection>()
                    .unwrap()
                    .data
                    .as_ref()
                    .unwrap()["issues"]
                    .as_array()
                    .is_some_and(|issues| !issues.is_empty())
            );
            let mut unsupported = input.clone();
            unsupported.version = 2;
            assert!(
                validate_complete_revision(
                    &resources,
                    Some(&node),
                    &fixture.source,
                    &fixture.workspace.path,
                    &change,
                    &preparation,
                    unsupported
                )
                .unwrap_err()
                .is_rejection()
            );
            let error = validate_complete_revision(
                Path::new("missing-runtime"),
                Some(&node),
                &fixture.source,
                &fixture.workspace.path,
                &change,
                &preparation,
                input.clone(),
            )
            .unwrap_err();
            assert!(!error.is_rejection());
            assert_eq!(repo.change(&project, &change.id).unwrap(), change);
            assert!(
                SessionStore::read_project_snapshot(&database, &project)
                    .unwrap()
                    .interaction("proposal")
                    .is_none()
            );
        }
        let proposal = validate_complete_revision(
            &resources,
            Some(&node),
            &fixture.source,
            &fixture.workspace.path,
            &change,
            &preparation,
            input.clone(),
        )
        .unwrap();
        assert_eq!(proposal.preparation.as_ref(), Some(&preparation));
        assert_eq!(proposal.requirements.len(), 1);
        assert_eq!(proposal.source_directory_exists, Some(false));
        let basis = preparation.revision_basis.as_ref().unwrap();
        let proposed = repo
            .update_change(&project, &change.id, &[command("propose")], &[], |store| {
                store.propose_definition_revision(
                    &project,
                    &change.id,
                    basis.frozen_revision,
                    proposal.clone(),
                    command("propose"),
                )
            })
            .unwrap();
        assert_eq!(proposed.description, change.description);
        assert_eq!(proposed.definition_documents, change.definition_documents);
        assert_eq!(proposed.frozen_definition, change.frozen_definition);
        assert_eq!(proposed.requirement_keys, change.requirement_keys);
        assert!(
            proposed
                .definition_revision
                .as_ref()
                .unwrap()
                .proposal
                .is_some()
        );
        drop(repo);
        let reopened = AuthorityRepository::open(&database).unwrap();
        assert_eq!(reopened.change(&project, &change.id).unwrap(), proposed);
    }
}
