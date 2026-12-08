#![cfg(test)]
use super::*;
use crate::commands::definition_materials::test_git;
use crate::commands::definition_revision::definition_projection_target::tests::{
    FIXED_METADATA, Fixture, commit, git, git_scene, proposal,
};
use std::io::Read;

#[test]
fn pending_control_blocks_actual_projection_until_original_owner_releases_workspace() {
    let fixture = Fixture::new();
    let workspace = &fixture.workspace.path;
    let original = target::source_document_files(workspace, &fixture.change).unwrap();
    let proposal = proposal(Some(original.clone()), Some(FIXED_METADATA));
    let coordinator = crate::git::Git::new(crate::control_plane::process::command_executor());
    let session = coordinator.session();
    let common = fixture.source.join(".git").canonicalize().unwrap();
    let owner = crate::git::ReceiptOwner {
        project_id: sdable_core::ProjectId::from("project".to_owned()),
        command_id: "original-control".into(),
    };
    coordinator
        .reserve_workspace(&common, workspace, owner.clone())
        .unwrap();
    let failure =
        project_fixed_documents(&session, workspace, &fixture.change, &proposal).unwrap_err();
    assert!(
        failure
            .find_source::<crate::git::GitMaterialError>()
            .is_some()
    );
    let producer = failure
        .find_source::<sdable_core::error::ScopedError>()
        .expect("the Git owner supplies the classified refusal");
    let error_id = producer.error_id().unwrap().to_owned();
    let diagnostic = producer.technical_detail.clone();
    assert_eq!(producer.context["owners"][0]["commandId"], owner.command_id);
    assert_eq!(
        producer.code,
        sdable_core::error::ErrorScope::named("gitOperationPending")
            .message("pending")
            .code
    );
    let code = producer.code;
    let consumed =
        sdable_core::error::ErrorScope::named("revise_running_definition").capture(failure);
    assert_eq!(consumed.code, code);
    assert_eq!(consumed.error_id(), Some(error_id.as_str()));
    assert_eq!(consumed.technical_detail, diagnostic);
    assert_eq!(
        target::source_document_files(workspace, &fixture.change).unwrap(),
        original
    );
    assert!(
        target::admit_projection(
            &session.with_receipt_owner(owner.clone()),
            workspace,
            &fixture.change,
            true,
            std::iter::empty(),
        )
        .is_err()
    );
    target::admit_projection(
        &session,
        &fixture.source,
        &fixture.change,
        false,
        std::iter::empty(),
    )
    .unwrap();
    coordinator.release(&common, &owner).unwrap();
    project_fixed_documents(&session, workspace, &fixture.change, &proposal).unwrap();
    assert_eq!(
        target::source_document_files(workspace, &fixture.change).unwrap(),
        target::expected_document_files(proposal.documents.as_ref().unwrap(), FIXED_METADATA)
            .unwrap()
    );
}

#[test]
fn atomic_prefix_failure_recovers_same_commit_and_preserves_rebase_and_open_original_file() {
    struct FailAfterMetadata;
    impl definition_materials::DefinitionSteps for FailAfterMetadata {
        fn run<T>(
            &self,
            key: &str,
            work: impl FnOnce() -> Result<T, ErrorInput>,
        ) -> Result<T, ErrorInput> {
            let result = work()?;
            if key == ".openspec.yaml" {
                return Err("interrupted after atomic metadata rename".into());
            }
            Ok(result)
        }
    }
    let fixture = Fixture::new();
    fixture.conflict("code.rs");
    let workspace = fixture.working().unwrap();
    let scene = git_scene(&workspace);
    let original = target::source_document_files(&workspace.path, &fixture.change).unwrap();
    let proposal = proposal(Some(original.clone()), Some(FIXED_METADATA));
    let proposal_path = workspace
        .path
        .join("openspec/changes/projection/proposal.md");
    let original_bytes = fs::read(&proposal_path).unwrap();
    let mut original_open_file = fs::File::open(&proposal_path).unwrap();
    commit(&fixture.source, "code.rs", "later source head\n");
    let worktrees = git(&fixture.source, &["worktree", "list", "--porcelain"]);
    let failed = project_with_steps(
        &test_git(),
        &workspace.path,
        &fixture.change,
        &proposal,
        &FailAfterMetadata,
        None,
    );
    assert!(
        failed
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("atomic metadata rename")
    );
    let mixed = target::source_document_files(&workspace.path, &fixture.change).unwrap();
    assert_ne!(mixed, original);
    assert_eq!(fs::read(&proposal_path).unwrap(), original_bytes);
    target::check_recovery(&workspace.path, &fixture.change, &proposal).unwrap();
    let metadata = workspace
        .path
        .join("openspec/changes/projection/.openspec.yaml");
    let original_metadata = fs::File::open(&metadata).unwrap();
    let pending_proposal = proposal.documents.as_ref().unwrap().proposal.as_str();
    let interrupted_stage = staged_path(&proposal_path, &target::digest(pending_proposal)).unwrap();
    fs::write(&interrupted_stage, "incomplete staged bytes").unwrap();
    project_fixed_documents(&test_git(), &workspace.path, &fixture.change, &proposal).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_eq!(
            original_metadata.metadata().unwrap().ino(),
            fs::metadata(metadata).unwrap().ino()
        );
    }
    assert_eq!(
        git(&fixture.source, &["worktree", "list", "--porcelain"]),
        worktrees
    );
    assert!(!interrupted_stage.exists());
    let mut old_descriptor_bytes = Vec::new();
    original_open_file
        .read_to_end(&mut old_descriptor_bytes)
        .unwrap();
    assert_eq!(old_descriptor_bytes, original_bytes);
    assert_eq!(
        fs::read_to_string(&proposal_path).unwrap(),
        proposal.documents.as_ref().unwrap().proposal
    );
    assert!(
        !workspace
            .path
            .join("openspec/changes/projection/specs/old")
            .exists()
    );
    assert_eq!(git_scene(&workspace), scene);
}

#[test]
fn atomic_first_projection_retries_without_original_directory_or_runtime() {
    struct FailAfterMetadata;
    impl definition_materials::DefinitionSteps for FailAfterMetadata {
        fn run<T>(
            &self,
            key: &str,
            work: impl FnOnce() -> Result<T, ErrorInput>,
        ) -> Result<T, ErrorInput> {
            let result = work()?;
            if key == ".openspec.yaml" {
                return Err("first atomic publish interrupted".into());
            }
            Ok(result)
        }
    }
    let fixture = Fixture::new();
    let mut change = fixture.change.clone();
    change.open_spec_change_name = Some("contract-only".into());
    let workspace = &fixture.workspace.path;
    let root = workspace.join("openspec/changes/contract-only");
    let original = target::source_document_files(workspace, &change).unwrap();
    assert!(original.is_empty());
    let proposal = proposal(Some(original), Some(FIXED_METADATA));
    let failed = project_with_steps(
        &test_git(),
        workspace,
        &change,
        &proposal,
        &FailAfterMetadata,
        None,
    );
    assert!(failed.is_err());
    assert_eq!(
        fs::read_to_string(root.join(".openspec.yaml")).unwrap(),
        FIXED_METADATA
    );
    assert!(!root.join("proposal.md").exists());
    fs::write(root.join("README.md"), "bystander\n").unwrap();
    project_fixed_documents(&test_git(), workspace, &change, &proposal).unwrap();
    assert_eq!(
        target::source_document_files(workspace, &change).unwrap(),
        target::expected_document_files(proposal.documents.as_ref().unwrap(), FIXED_METADATA)
            .unwrap()
    );
    assert_eq!(
        fs::read_to_string(root.join("README.md")).unwrap(),
        "bystander\n"
    );
}

#[test]
fn external_target_overwrite_is_rejected_before_any_publication() {
    let fixture = Fixture::new();
    let workspace = &fixture.workspace.path;
    let root = workspace.join("openspec/changes/projection");
    let original = target::source_document_files(workspace, &fixture.change).unwrap();
    let proposal = proposal(Some(original), Some(FIXED_METADATA));
    let original_metadata = fs::read(root.join(".openspec.yaml")).unwrap();
    fs::write(root.join("design.md"), "external target overwrite\n").unwrap();
    let failed = project_fixed_documents(&test_git(), workspace, &fixture.change, &proposal);
    assert!(
        failed
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("design.md")
    );
    assert_eq!(
        fs::read(root.join(".openspec.yaml")).unwrap(),
        original_metadata
    );
    assert_eq!(
        fs::read_to_string(root.join("design.md")).unwrap(),
        "external target overwrite\n"
    );
}

#[test]
fn governance_pin_is_observed_preserved_and_conflict_checked() {
    let fixture = Fixture::new();
    let workspace = &fixture.workspace.path;
    let root = workspace.join("openspec/changes/projection");
    let governance = root.join(sdable_core::openspec::CHANGE_GOVERNANCE_FILE);
    fs::write(&governance, "governance sidecar\n").unwrap();
    let original = target::source_document_files(workspace, &fixture.change).unwrap();
    assert!(original.contains_key(sdable_core::openspec::CHANGE_GOVERNANCE_FILE));
    let proposal = proposal(Some(original), Some(FIXED_METADATA));

    fs::write(&governance, "changed outside projection\n").unwrap();
    let failure =
        project_fixed_documents(&test_git(), workspace, &fixture.change, &proposal).unwrap_err();
    assert!(
        failure
            .as_error()
            .to_string()
            .contains(sdable_core::openspec::CHANGE_GOVERNANCE_FILE)
    );
    fs::write(&governance, "governance sidecar\n").unwrap();
    project_fixed_documents(&test_git(), workspace, &fixture.change, &proposal).unwrap();
    assert_eq!(
        fs::read_to_string(governance).unwrap(),
        "governance sidecar\n"
    );
}
