#![cfg(test)]
use super::*;
use sdable_core::authority::{ChangeRecord, DefinitionDocuments, definition_documents_fingerprint};
use std::{fs, path::PathBuf};

fn draft_with_definition(
    documents: Option<DefinitionDocuments>,
    fingerprint: Option<String>,
) -> ChangeRecord {
    serde_json::from_value(serde_json::json!({
        "id": "change:first-start",
        "projectId": "project:first-start",
        "title": "First start",
        "stage": "Draft",
        "revision": 2,
        "attemptId": null,
        "description": "Saved goal",
        "definitionDocuments": documents,
        "definitionFingerprint": fingerprint,
        "workspace": {"id": "workspace:first-start", "state": "planned", "baseHead": null}
    }))
    .unwrap()
}

fn documents() -> DefinitionDocuments {
    DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: "proposal".into(),
        design: "design".into(),
        specs: Vec::new(),
        tasks: "tasks".into(),
    }
}

#[test]
fn initiative_archive_update_refusal_blocks_only_the_member() {
    let archive_failure = |code| {
        ErrorInput::source(OpenSpecRuntimeError::CommandFailed {
            detail: "Archive rejected".into(),
            issues: vec![
                serde_json::json!({"code": code, "message": "Missing target Requirement"}),
            ],
        })
    };
    let refused = archive_failure("archive_spec_update_failed");
    let check = archive_revision_block(&refused).unwrap();
    assert!(
        matches!(check.state, sdable_core::checks::CheckState::Settled {
        conclusion: CheckConclusion::Blocked { reason },
    } if reason.code == "definitionNeedsRevision")
    );
    assert!(archive_revision_block(&archive_failure("archive_unknown")).is_none());
    let cleanup_failed = ErrorInput::combined(
        "Trial archive cleanup failed",
        vec![refused, ErrorInput::message("cleanup")],
    );
    assert!(archive_revision_block(&cleanup_failed).is_none());
}

#[test]
fn a_draft_without_a_current_definition_is_refused_before_material_preparation() {
    let missing = plan_issue_check(&draft_with_definition(None, None))
        .unwrap()
        .expect("missing Definition must block");
    let sdable_core::checks::CheckState::Settled {
        conclusion: CheckConclusion::Blocked { reason },
    } = missing.state
    else {
        panic!("expected a blocked check: {missing:?}")
    };
    assert_eq!(reason.code, "noApplicableDefinition");
    assert_eq!(
        missing.id,
        sdable_core::action::startup::DRAFT_OPENSPEC_CHECK
    );

    let outdated = plan_issue_check(&draft_with_definition(Some(documents()), None))
        .unwrap()
        .expect("outdated Definition must block");
    let sdable_core::checks::CheckState::Settled {
        conclusion: CheckConclusion::Blocked { reason },
    } = outdated.state
    else {
        panic!("expected a blocked check: {outdated:?}")
    };
    assert_eq!(reason.code, "noApplicableDefinition");
}

#[test]
fn a_current_definition_continues_to_the_exact_commit_check_and_a_mismatch_fails() {
    let documents = documents();
    let fingerprint = definition_documents_fingerprint(&documents);
    assert!(
        plan_issue_check(&draft_with_definition(
            Some(documents.clone()),
            Some(fingerprint)
        ))
        .unwrap()
        .is_none()
    );
    assert!(
        plan_issue_check(&draft_with_definition(
            Some(documents),
            Some("different-definition".into())
        ))
        .is_err()
    );
}

#[test]
fn legacy_cannot_replace_workflow_documents() {
    let workspace = tempfile::tempdir().unwrap();
    let legacy_scope: sdable_core::authority::legacy_scope::LegacyScope =
        serde_json::from_value(serde_json::json!({
            "plan": "Clarify the removal label",
            "requirements": [{"key": "LABEL", "content": "Print Remove from list"}]
        }))
        .unwrap();
    let mut change = draft_with_definition(None, Some(legacy_scope.fingerprint()));
    change.open_spec_change_name = Some("clarify-removal".into());
    change.requirements = legacy_scope.project(&change.id);
    change.legacy_scope = Some(legacy_scope);
    assert!(plan_issue_check(&change).unwrap().is_some());
    assert!(validate_workspace_context(&change, workspace.path()).is_err());
    assert!(!workspace.path().join("openspec").exists());

    change.definition_fingerprint = Some("outdated".into());
    assert!(plan_issue_check(&change).unwrap().is_some());
    let docs = documents();
    change.definition_fingerprint = Some(definition_documents_fingerprint(&docs));
    change.definition_documents = Some(docs);
    assert!(plan_issue_check(&change).unwrap().is_none());
    assert!(validate_workspace_context(&change, workspace.path()).is_err());
}

#[test]
fn formal_v1_projects_confirmed_documents_and_checks_the_pinned_context() {
    use crate::commands::definition_revision::definition_projection_target::tests::{
        Fixture, documents,
    };

    let fixture = Fixture::new();
    let workspace = &fixture.workspace.path;
    fs::write(
        workspace.join("openspec/config.yaml"),
        "schema: sdable-schema-v1\n",
    )
    .unwrap();
    let mut change = fixture.change;
    change.open_spec_change_name = Some("confirmed-draft".into());
    let resources = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.runtime");
    let node = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|dir| dir.join("node"))
        .find(|path| path.is_file())
        .unwrap();
    let executor = crate::control_plane::process::command_executor();
    let documents = documents();
    let creation_pin = sdable_core::openspec::formal_package_pin(&resources).unwrap();
    let prior_resources = tempfile::tempdir().unwrap();
    let relative = PathBuf::from("openspec/package/schemas/sdable-schema-v1");
    let prior = prior_resources.path().join(&relative);
    fs::create_dir_all(prior.join("templates")).unwrap();
    for file in ["schema.yaml", "governance-model.yaml"] {
        fs::copy(resources.join(&relative).join(file), prior.join(file)).unwrap();
    }
    fs::write(
        prior.join("templates/tasks.md"),
        "previous package template",
    )
    .unwrap();
    let prior_pin = sdable_core::openspec::formal_package_pin(prior_resources.path()).unwrap();
    let root = workspace.join("openspec/changes/confirmed-draft");
    let error = write_definition_documents(
        executor.as_ref(),
        workspace,
        &resources,
        Some(&node),
        &change,
        &documents,
        Some(prior_pin.as_bytes()),
    )
    .unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("Draft creation binding")
    );
    assert!(!root.exists());
    write_definition_documents(
        executor.as_ref(),
        workspace,
        &resources,
        Some(&node),
        &change,
        &documents,
        Some(creation_pin.as_bytes()),
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(root.join("proposal.md")).unwrap(),
        documents.proposal
    );
    let identity = sdable_core::openspec::verify_change_governance(
        executor.as_ref(),
        workspace,
        &resources,
        Some(&node),
        "confirmed-draft",
    )
    .unwrap()
    .identity()
    .clone();
    assert_eq!(identity.version, 1);
    assert_eq!(identity.model.unwrap().version, 1);
    let declaration = workspace.join("openspec/specs/tools/context.yaml");
    fs::create_dir_all(declaration.parent().unwrap()).unwrap();
    fs::write(
        declaration,
        "name: Tools\nowns: deliver CLI\nboundary: reads results\noutgoing: [{to: missing, contract: CLI}]\n",
    )
    .unwrap();
    let error =
        crate::commands::context_governance::validate_change_local_context(workspace, &root)
            .unwrap_err();
    assert!(error.as_error().to_string().contains("tools -> missing"));

    let pin = root.join(sdable_core::openspec::CHANGE_GOVERNANCE_FILE);
    let retired = fs::read_to_string(&pin).unwrap().replace(
        &identity.digest,
        "sha256:ca1186489e99ab5f039a4970cff0a39802d463399a8a3b95b86f474b6cbe70f7",
    );
    fs::write(&pin, &retired).unwrap();
    let replacement = DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: "replacement proposal".into(),
        ..documents.clone()
    };
    let error = write_definition_documents(
        executor.as_ref(),
        workspace,
        &resources,
        Some(&node),
        &change,
        &replacement,
        Some(creation_pin.as_bytes()),
    )
    .unwrap_err();
    assert!(error.as_error().to_string().contains("identity"));
    assert_eq!(fs::read_to_string(pin).unwrap(), retired);
    assert_eq!(
        fs::read_to_string(root.join("proposal.md")).unwrap(),
        documents.proposal
    );
}

#[test]
fn legacy_scope_is_readable_but_does_not_qualify_a_draft() {
    let mut change = draft_with_definition(None, None);
    let d:sdable_core::authority::legacy_scope::LegacyScope=serde_json::from_value(
        serde_json::json!({"plan":"Search","requirements":[{"key":"archived","content":"Can find archived projects"}]})
    ).unwrap();
    change.requirements = d.project(&change.id);
    change.requirement_keys = change
        .requirements
        .iter()
        .map(|r| r.id.as_str().to_owned())
        .collect();
    change.definition_fingerprint = Some(d.fingerprint());
    change.legacy_scope = Some(d);
    assert!(matches!(plan_issue_check(&change), Ok(Some(_))));
    assert!(
        crate::commands::definition_documents::recovery::confirmed_files(&change)
            .unwrap()
            .is_empty()
    );
    change.requirements[0].content = "Changed without approval".into();
    assert!(crate::commands::definition_documents::recovery::confirmed_files(&change).is_err());
    assert!(matches!(plan_issue_check(&change), Ok(Some(_))));
}
