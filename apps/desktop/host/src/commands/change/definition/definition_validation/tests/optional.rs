#![cfg(test)]
use super::*;
use crate::commands::definition_materials::test_git;
use sdable_core::{
    ProjectId,
    authority::{AuthorityStore, CommandId, DefinitionDocuments, DefinitionFileDocument},
    session::{DefinitionPreparation, DefinitionReviewBundle, DefinitionRevisionInput},
};
use std::path::Path;

fn preparation() -> DefinitionPreparation {
    DefinitionPreparation {
        turn_id: "prepared-turn".to_owned().into(),
        request_id: Some("prepared-request".into()),
        source_ref: Some("target".into()),
        material_commit: "fixed-prepared-commit".into(),
        revision_basis: None,
    }
}

fn change() -> ChangeRecord {
    let mut change = AuthorityStore::default()
        .create_change(
            &ProjectId::from("project".to_owned()),
            CommandId::from("create".to_owned()),
            "Confirmed title".into(),
        )
        .unwrap();
    change.description = "Confirmed Description".into();
    change
}

#[test]
fn metadata_revision_skips_plan_io_and_retains_explicit_fields() {
    let directory = tempfile::tempdir().unwrap();
    let inaccessible = directory.path().join("not-a-workspace");
    std::fs::write(&inaccessible, "Keep these exact bytes").unwrap();
    for title in [None, Some("New title")] {
        for description in [None, Some("Explicit new Description")] {
            if title.is_none() && description.is_none() {
                continue;
            }
            let change = change();
            let input = DefinitionRevisionInput {
                version: 1,
                locale: "zh-CN".into(),
                title: title.map(str::to_owned),
                description: description.map(str::to_owned),
                documents: None,
            };
            let proposal = revision_proposal(&preparation(), input).unwrap();
            let validated = test_validate_revision(
                &test_git(),
                &inaccessible,
                None,
                &inaccessible,
                &inaccessible,
                &change,
                "zh-CN",
                proposal,
            )
            .unwrap();
            assert_eq!(validated.title.as_deref(), title);
            assert_eq!(validated.description.as_deref(), description);
            assert!(validated.documents.is_none());
            assert!(validated.source_document_files.is_none());
            assert!(validated.source_directory_exists.is_none());
            assert!(validated.projection_metadata.is_none());
            assert!(validated.requirements.is_empty());
            assert!(validated.spec_impacts.is_empty());
            assert!(validated.source_documents_fingerprint.is_empty());
            assert!(!validated.requires_projection(&change));
            assert!(validated.review.is_none(), "Only Core captures review");
        }
    }
    assert_eq!(
        std::fs::read_to_string(inaccessible).unwrap(),
        "Keep these exact bytes"
    );
}

#[test]
fn unchanged_documents_do_not_create_validation_or_projection_work() {
    let mut change = change();
    let documents =
        super::super::super::definition_revision::definition_projection_target::tests::documents();
    change.definition_documents = Some(documents.clone());
    let input = DefinitionRevisionInput {
        version: 1,
        locale: "en-US".into(),
        title: Some("New title".into()),
        description: Some(change.description.clone()),
        documents: Some(documents.clone()),
    };
    let proposal = revision_proposal(&preparation(), input).unwrap();
    let absent = Path::new("/not-a-real-definition-workspace");
    let proposal = test_validate_revision(
        &test_git(),
        absent,
        None,
        absent,
        absent,
        &change,
        "en-US",
        proposal,
    )
    .unwrap();
    let impact = proposal.impact(&change);
    assert!(impact.title_changed);
    assert!(!impact.definition_changed());
    assert_eq!(proposal.documents, Some(documents));
    assert!(proposal.projection_metadata.is_none());
    assert!(proposal.source_document_files.is_none());
    assert!(proposal.source_directory_exists.is_none());
    assert!(!proposal.requires_projection(&change));
}

#[test]
fn core_field_issues_survive_the_host_rejection_adapter() {
    let invalid = DefinitionRevisionInput {
        version: 1,
        locale: "en-US".into(),
        title: Some(" ".into()),
        description: None,
        documents: None,
    };
    let error = revision_proposal(&preparation(), invalid).unwrap_err();
    let outcome = agents::tool_handler(move |_| Err::<serde_json::Value, _>(error.clone()))(
        serde_json::json!({}),
    )
    .unwrap();
    assert!(outcome.is_error);
    assert_eq!(outcome.data.unwrap()["issues"][0]["path"], "title");
}

#[test]
fn changed_documents_preserve_a_material_read_failure_as_a_fault() {
    let directory = tempfile::tempdir().unwrap();
    let broken_source = directory.path().join("source-is-a-file");
    std::fs::write(&broken_source, "Original source").unwrap();
    let mut change = change();
    change.open_spec_change_name = Some("revision".into());
    let input = DefinitionRevisionInput {
        version: 1,
        locale: "en-US".into(),
        title: None,
        description: None,
        documents: Some(
            super::super::super::definition_revision::definition_projection_target::tests::documents(),
        ),
    };
    let proposal = revision_proposal(&preparation(), input).unwrap();
    let error = test_validate_revision(
        &test_git(),
        directory.path(),
        None,
        &broken_source,
        directory.path(),
        &change,
        "en-US",
        proposal,
    )
    .unwrap_err();
    assert!(!error.is_rejection());
    let propagated = agents::tool_handler(move |_| Err::<serde_json::Value, _>(error.clone()))(
        serde_json::json!({}),
    )
    .unwrap_err();
    assert!(!propagated.is_rejection());
    assert_eq!(
        std::fs::read_to_string(broken_source).unwrap(),
        "Original source"
    );
}

#[test]
fn existing_documents_without_their_directory_are_rejected_before_material_validation() {
    let directory = tempfile::tempdir().unwrap();
    let mut change = change();
    change.open_spec_change_name = Some("missing-existing-plan".into());
    let documents =
        super::super::super::definition_revision::definition_projection_target::tests::documents();
    change.definition_documents = Some(documents.clone());
    let mut proposed = documents;
    proposed.design = "Changed design".into();
    let input = DefinitionRevisionInput {
        version: 1,
        locale: "en-US".into(),
        title: None,
        description: None,
        documents: Some(proposed),
    };
    let proposal = revision_proposal(&preparation(), input).unwrap();
    let error = test_validate_revision(
        &test_git(),
        Path::new("missing-runtime"),
        None,
        Path::new("missing-source"),
        directory.path(),
        &change,
        "en-US",
        proposal,
    )
    .unwrap_err();
    assert!(error.is_rejection());
    assert!(error.as_error().to_string().contains("no target directory"));
    assert!(!directory.path().join("openspec").exists());
}

fn bound_fixture() -> (Fixture, PathBuf, PathBuf) {
    use crate::commands::definition_revision::definition_projection_target::tests::commit;
    use sdable_core::openspec::{CHANGE_GOVERNANCE_FILE, governance_pin_yaml, resolve_schema};
    let fixture = Fixture::new();
    let resources = PathBuf::from(std::env::var("SDABLE_TEST_RESOURCES").unwrap());
    let node = PathBuf::from(std::env::var("SDABLE_TEST_NODE").unwrap());
    let schema = resolve_schema(
        crate::control_plane::process::command_executor().as_ref(),
        &fixture.source,
        &resources,
        Some(&node),
        "spec-driven",
    )
    .unwrap();
    commit(
        &fixture.source,
        &format!("openspec/changes/projection/{CHANGE_GOVERNANCE_FILE}"),
        &governance_pin_yaml(schema.identity()).unwrap(),
    );
    (fixture, resources, node)
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn partial_revision_validates_changed_documents_without_adopting_description() {
    use super::super::super::definition_revision::definition_projection_target::source_document_files;
    let (fixture, resources, node) = bound_fixture();
    let mut change = fixture.change.clone();
    change.description = "Confirmed Description".into();
    let original = source_document_files(&fixture.workspace.path, &change).unwrap();
    let index = std::fs::read(fixture.workspace.git_dir.join("index")).unwrap();
    let mut prepared = preparation();
    prepared.source_ref = Some("main".into());
    prepared.material_commit = test_git().resolve_ref(&fixture.source, "HEAD").unwrap();
    let documents = DefinitionDocuments {
            references: Vec::new(),
            files: Vec::new(),
        contexts: Vec::new(),
        proposal: "## Why\n\nRefine the plan.\n\n## What Changes\n\n- Update the plan.\n\n## Capabilities\n\n### New Capabilities\n\nNone.\n\n### Modified Capabilities\n\nNone.\n\n## Impact\n\nPlan only.\n".into(),
        design: "## Context\n\nPlan refinement.\n".into(),
        tasks: "## Work\n\n- [ ] Verify the plan.\n".into(),
        specs: vec![],
    };
    for description in [None, Some("Explicit replacement Description")] {
        let input = DefinitionRevisionInput {
            version: 1,
            locale: "en-US".into(),
            title: None,
            description: description.map(str::to_owned),
            documents: Some(documents.clone()),
        };
        let proposal = revision_proposal(&prepared, input).unwrap();
        let proposal = test_validate_revision(
            &test_git(),
            &resources,
            Some(&node),
            &fixture.source,
            &fixture.workspace.path,
            &change,
            "en-US",
            proposal,
        )
        .unwrap();
        assert_eq!(proposal.description.as_deref(), description);
        assert_eq!(proposal.documents, Some(documents.clone()));
        assert!(proposal.projection_metadata.is_some());
        assert!(proposal.source_document_files.is_some());
        assert_eq!(proposal.source_directory_exists, Some(true));
        assert!(
            proposal.requirements.is_empty(),
            "Empty specs keep zero Requirements"
        );
        assert!(proposal.requires_projection(&change));
        assert!(
            proposal.review.is_none(),
            "Validation cannot create a Core review"
        );
    }
    assert_eq!(
        source_document_files(&fixture.workspace.path, &change).unwrap(),
        original
    );
    assert_eq!(
        std::fs::read(fixture.workspace.git_dir.join("index")).unwrap(),
        index
    );
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn draft_document_validation_uses_prepared_material_without_execution_workspace() {
    let (fixture, resources, node) = bound_fixture();
    let mut change = fixture.change.clone();
    change.description = "Saved intent".into();
    assert_eq!(change.stage, Stage::Draft);
    assert!(change.frozen_definition.is_none());
    let mut prepared = preparation();
    prepared.source_ref = Some("main".into());
    prepared.material_commit = test_git().resolve_ref(&fixture.source, "HEAD").unwrap();
    let documents = DefinitionDocuments {
            references: Vec::new(),
            files: Vec::new(),
        contexts: Vec::new(),
        proposal: "## Why\n\nRefine the plan.\n\n## What Changes\n\n- Update the plan.\n\n## Capabilities\n\n### New Capabilities\n\nNone.\n\n### Modified Capabilities\n\nNone.\n\n## Impact\n\nPlan only.\n".into(),
        design: "## Context\n\nPlan refinement.\n".into(),
        tasks: "## Work\n\n- [ ] Verify the plan.\n".into(),
        specs: vec![],
    };
    let proposal = revision_proposal(
        &prepared,
        DefinitionRevisionInput {
            version: 1,
            locale: "en-US".into(),
            title: None,
            description: Some("Proposed intent".into()),
            documents: Some(documents.clone()),
        },
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("project.sqlite");
    sdable_core::project_storage::ProjectDatabase::create(&database, &change.project_id).unwrap();
    let context = super::super::super::definition_materials::temporary::MaterialContext {
        on_started: None,
        project_id: &change.project_id,
        change_id: None,
        database_path: &database,
        owner: change.id.as_str(),
        request_id: "draft-validation",
    };
    let before = git(&fixture.source, &["status", "--porcelain"]);
    let validated = validate_revision(
        &test_git(),
        &resources,
        Some(&node),
        &fixture.source,
        None,
        &change,
        &context,
        "en-US",
        proposal,
        None,
        None,
    )
    .unwrap();
    assert_eq!(validated.description.as_deref(), Some("Proposed intent"));
    assert_eq!(validated.documents, Some(documents));
    assert!(validated.source_document_files.is_none());
    assert_eq!(git(&fixture.source, &["status", "--porcelain"]), before);
}

fn write_external_workflow_project(root: &Path) {
    use std::fs;
    fs::create_dir_all(root.join("openspec/schemas/workflow-a/templates")).unwrap();
    fs::create_dir_all(root.join("openspec/specs")).unwrap();
    fs::create_dir_all(root.join("openspec/changes")).unwrap();
    fs::write(root.join("openspec/config.yaml"), "schema: workflow-a\n").unwrap();
    fs::write(
        root.join("openspec/schemas/workflow-a/schema.yaml"),
        "name: workflow-a\nversion: 1\ndescription: External review workflow\nartifacts:\n  - id: review\n    generates: review.md\n    description: Human review notes\n    template: review.md\n    instruction: Write the review.\n    requires: []\n  - id: specs\n    generates: \"specs/**/spec.md\"\n    description: Native behavior deltas\n    template: spec.md\n    instruction: Write native deltas.\n    requires: [review]\napply:\n  requires: [review]\n",
    )
    .unwrap();
    fs::write(
        root.join("openspec/schemas/workflow-a/templates/review.md"),
        "# Review\n",
    )
    .unwrap();
    fs::write(
        root.join("openspec/schemas/workflow-a/templates/spec.md"),
        "## ADDED Requirements\n\n### Requirement: Example\nThe system SHALL work.\n\n#### Scenario: Works\n- **WHEN** used\n- **THEN** works\n",
    )
    .unwrap();
}

fn external_review(files: Vec<DefinitionFileDocument>) -> DefinitionReviewBundle {
    DefinitionReviewBundle {
        version: 1,
        locale: "en-US".into(),
        title: None,
        destination_ref: None,
        description: "External review target".into(),
        documents: DefinitionDocuments {
            references: Vec::new(),
            files,
            contexts: Vec::new(),
            proposal: String::new(),
            design: String::new(),
            tasks: String::new(),
            specs: Vec::new(),
        },
        schema_binding: None,
    }
}

fn file(path: &str, content: &str) -> DefinitionFileDocument {
    DefinitionFileDocument {
        path: path.into(),
        content: content.into(),
    }
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn external_workflow_accepts_review_and_reports_invalid_files_and_deltas() {
    use std::fs;
    let resources = std::path::PathBuf::from(std::env::var("SDABLE_TEST_RESOURCES").unwrap());
    let node = std::path::PathBuf::from(std::env::var("SDABLE_TEST_NODE").unwrap());
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    write_external_workflow_project(root);
    let executor = crate::control_plane::process::command_executor();
    let validate = |name: &str, files: Vec<DefinitionFileDocument>| {
        super::super::super::definition_materials::validate(
            executor.as_ref(),
            root,
            &resources,
            Some(&node),
            name,
            "External review",
            &external_review(files),
        )
    };
    let review = file("review.md", "# Review\n");
    let valid_spec = file(
        "specs/custom/spec.md",
        "## ADDED Requirements\n\n### Requirement: Works\nThe system SHALL work.\n\n#### Scenario: Works\n- **WHEN** used\n- **THEN** works\n",
    );

    let validated = validate("external-valid", vec![review.clone(), valid_spec.clone()]).unwrap();
    assert_eq!(validated.requirements.len(), 1);
    assert_eq!(validated.spec_impacts.len(), 1);
    assert_eq!(
        fs::read_to_string(root.join("openspec/changes/external-valid/review.md")).unwrap(),
        "# Review\n"
    );
    assert!(
        !root
            .join("openspec/changes/external-valid/design.md")
            .exists()
    );

    let validated = validate("external-review-only", vec![review.clone()]).unwrap();
    assert!(validated.requirements.is_empty());
    assert!(validated.spec_impacts.is_empty());
    assert!(validated.projection_metadata.contains("skip_specs: true"));

    let invalid_delta = file(
        "specs/custom/spec.md",
        "### Requirement: Broken\nThe system SHALL.\n",
    );
    let error = validate(
        "external-invalid-delta",
        vec![review.clone(), invalid_delta],
    )
    .unwrap_err();
    let message = error.as_error().to_string();
    assert!(
        message.contains("No delta sections") || message.contains("at least one delta"),
        "{message}"
    );

    let error = validate("external-missing-review", vec![valid_spec.clone()]).unwrap_err();
    assert!(error.as_error().to_string().contains("review.md"));

    let error = validate(
        "external-undeclared",
        vec![review.clone(), file("notes.md", "notes\n")],
    )
    .unwrap_err();
    let rejection = error
        .find_source::<sdable_core::error::OperationRejection>()
        .unwrap();
    assert_eq!(
        rejection.data.as_ref().unwrap()["issues"][0]["path"],
        "notes.md"
    );

    let error = validate(
        "external-invalid-capability",
        vec![
            review,
            file("specs/my reviews/spec.md", "## ADDED Requirements\n"),
        ],
    )
    .unwrap_err();
    let rejection = error
        .find_source::<sdable_core::error::OperationRejection>()
        .unwrap();
    assert_eq!(
        rejection.data.as_ref().unwrap()["issues"][0]["path"],
        "specs/my reviews/spec.md"
    );
}
