#![cfg(test)]
use super::*;
use crate::commands::definition_materials::test_git;
use sdable_core::{
    ProjectId,
    authority::{AuthorityStore, DefinitionDocuments, DefinitionSpecDocument},
};
use target::tests::{commit, git};

fn fixture() -> (tempfile::TempDir, PathBuf, ChangeRecord, String) {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    fs::create_dir(&source).unwrap();
    git(&source, &["init", "-b", "main"]);
    commit(&source, "code.rs", "approved code\n");
    let head = test_git().resolve_ref(&source, "HEAD").unwrap();
    let mut change = AuthorityStore::default()
        .create_change(
            &ProjectId::from("p".to_owned()),
            "create".to_owned().into(),
            "Recover".into(),
        )
        .unwrap();
    change.open_spec_change_name = Some("recovered".into());
    let documents = DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: "confirmed proposal\n".into(),
        design: "confirmed design\n".into(),
        tasks: "confirmed tasks\n".into(),
        specs: vec![DefinitionSpecDocument {
            capability: "execution".into(),
            content: "confirmed requirement\n".into(),
        }],
    };
    change.definition_fingerprint = Some(sdable_core::authority::definition_documents_fingerprint(
        &documents,
    ));
    change.definition_documents = Some(documents);
    (temp, source, change, head)
}

#[test]
fn git_rebuild_restores_exact_confirmed_originals_and_partial_projection_can_resume() {
    let (_temp, source, change, head) = fixture();
    let workspace_id = change.workspace.id.as_ref().unwrap().as_str();
    let original = test_git()
        .ensure_workspace_at_commit(&source, workspace_id, &head, None)
        .unwrap();
    fs::remove_dir_all(&original.path).unwrap();
    let basis = test_git()
        .prepare_workspace_recovery(&source, workspace_id, &head)
        .unwrap();
    inspect_commit(&test_git(), &source, &basis.commit, &change).unwrap();
    let rebuilt = test_git().recover_workspace(&source, &basis).unwrap();
    let root = rebuilt
        .path
        .join(target::relative_change_root(&change).unwrap());
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("proposal.md"), "confirmed proposal\n").unwrap();
    restore(&test_git(), &rebuilt.path, &change).unwrap();
    restore(&test_git(), &rebuilt.path, &change).unwrap();
    for (file, bytes) in confirmed_files(&change).unwrap() {
        assert_eq!(fs::read(root.join(file)).unwrap(), bytes.as_bytes());
    }
    assert_eq!(test_git().resolve_ref(&rebuilt.path, "HEAD").unwrap(), head);
    assert_eq!(
        fs::read_to_string(rebuilt.path.join("code.rs")).unwrap(),
        "approved code\n"
    );
}

#[test]
fn context_declarations_are_restored_idempotently_and_conflicts_are_preserved() {
    let (temp, _source, mut change, _head) = fixture();
    let declaration = "name: Reviews\nowns: review cycles\nboundary: restored\n";
    change.definition_documents.as_mut().unwrap().contexts.push(
        sdable_core::authority::DefinitionContextDocument {
            context: "reviews".into(),
            content: declaration.into(),
        },
    );
    let workspace = temp.path().join("workspace");
    fs::create_dir(&workspace).unwrap();
    restore_contexts(&workspace, &change).unwrap();
    let path = workspace.join("openspec/specs/reviews/context.yaml");
    assert_eq!(fs::read_to_string(&path).unwrap(), declaration);
    restore_contexts(&workspace, &change).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), declaration);
    fs::write(&path, "name: Reviews\nowns: edited\nboundary: conflict\n").unwrap();
    let error = restore_contexts(&workspace, &change).unwrap_err();
    assert!(
        error.as_error().to_string().contains("context.yaml"),
        "{}",
        error.as_error()
    );
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "name: Reviews\nowns: edited\nboundary: conflict\n"
    );
}

#[test]
fn conflicting_committed_or_working_plan_is_preserved_and_bad_originals_are_rejected() {
    let (_temp, source, mut change, _head) = fixture();
    let root = source.join(target::relative_change_root(&change).unwrap());
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("proposal.md"), "different committed proposal\n").unwrap();
    git(&source, &["add", "openspec"]);
    git(
        &source,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.test",
            "commit",
            "-m",
            "plan",
        ],
    );
    let head = test_git().resolve_ref(&source, "HEAD").unwrap();
    assert!(inspect_commit(&test_git(), &source, &head, &change).is_err());
    assert!(restore(&test_git(), &source, &change).is_err());
    assert_eq!(
        fs::read_to_string(root.join("proposal.md")).unwrap(),
        "different committed proposal\n"
    );
    assert!(!root.join("design.md").exists());
    change.definition_fingerprint = Some("corrupted original".into());
    assert!(confirmed_files(&change).is_err());
}

#[test]
fn pending_git_writer_blocks_confirmed_original_restoration_until_owner_settles() {
    let (_temp, source, change, head) = fixture();
    let coordinator = crate::git::Git::new(crate::control_plane::process::command_executor());
    let session = coordinator.session();
    let workspace = session
        .ensure_workspace_at_commit(
            &source,
            change.workspace.id.as_ref().unwrap().as_str(),
            &head,
            None,
        )
        .unwrap();
    let common = workspace.common_dir.clone();
    let owner = crate::git::ReceiptOwner {
        project_id: change.project_id.clone(),
        command_id: "original-file-writing-git-effect".into(),
    };
    coordinator
        .reserve_workspace(&common, &workspace.path, owner.clone())
        .unwrap();
    let before = target::source_document_files(&workspace.path, &change).unwrap();
    let failure = restore(&session, &workspace.path, &change).unwrap_err();
    let producer = failure
        .find_source::<sdable_core::error::ScopedError>()
        .expect("Git supplies the classified pending-effect error");
    let identity = producer.error_id().unwrap().to_owned();
    let diagnostic = producer.technical_detail.clone();
    let code = producer.code;
    assert_eq!(
        code,
        sdable_core::error::ErrorScope::named("gitOperationPending")
            .message("pending")
            .code
    );
    let consumed =
        sdable_core::error::ErrorScope::named("recover_change_execution").capture(failure);
    assert_eq!(consumed.code, code);
    assert_eq!(consumed.error_id(), Some(identity.as_str()));
    assert_eq!(consumed.technical_detail, diagnostic);
    assert_eq!(
        target::source_document_files(&workspace.path, &change).unwrap(),
        before
    );
    assert!(
        restore(
            &session.with_receipt_owner(owner.clone()),
            &workspace.path,
            &change
        )
        .is_err()
    );
    coordinator.release(&common, &owner).unwrap();
    restore(&session, &workspace.path, &change).unwrap();
    let root = workspace
        .path
        .join(target::relative_change_root(&change).unwrap());
    for (file, content) in confirmed_files(&change).unwrap() {
        assert_eq!(fs::read(root.join(file)).unwrap(), content.as_bytes());
    }
    assert_eq!(session.resolve_ref(&workspace.path, "HEAD").unwrap(), head);
}

#[test]
fn recovery_preserves_the_governance_pin_as_protected_material() {
    let (_temp, source, change, _head) = fixture();
    let root = source.join(target::relative_change_root(&change).unwrap());
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join(sdable_core::openspec::CHANGE_GOVERNANCE_FILE),
        "schema:\n  source: package\n",
    )
    .unwrap();
    git(&source, &["add", "openspec/changes/recovered"]);
    git(
        &source,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.test",
            "commit",
            "-m",
            "governance pin",
        ],
    );
    let head = test_git().resolve_ref(&source, "HEAD").unwrap();
    inspect_commit(&test_git(), &source, &head, &change).unwrap();
    let workspace = test_git()
        .ensure_workspace_at_commit(
            &source,
            change.workspace.id.as_ref().unwrap().as_str(),
            &head,
            None,
        )
        .unwrap();
    restore(&test_git(), &workspace.path, &change).unwrap();
    assert_eq!(
        fs::read_to_string(
            workspace
                .path
                .join(target::relative_change_root(&change).unwrap())
                .join(sdable_core::openspec::CHANGE_GOVERNANCE_FILE)
        )
        .unwrap(),
        "schema:\n  source: package\n"
    );
}
