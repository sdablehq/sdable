#![cfg(test)]
use super::super::tests::test_session;
use super::super::tests::{allocate_at_head, committed_repo, exact_head, git};
use super::*;

fn commit(path: &Path, content: &str) {
    fs::write(path.join("README.md"), content).unwrap();
    git(path, &["add", "README.md"]);
    git(
        path,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.test",
            "commit",
            "-m",
            content,
        ],
    );
}

fn conflicted_rebase() -> (tempfile::TempDir, ManagedWorktree, String) {
    let source = committed_repo();
    let workspace = allocate_at_head(source.path(), "operation-rebase");
    commit(&workspace.path, "candidate\n");
    commit(source.path(), "destination\n");
    let destination = exact_head(source.path());
    assert!(matches!(
        test_session()
            .synchronize_managed_worktree(&workspace.path, &destination)
            .unwrap(),
        ManagedWorktreeSynchronization::Precondition(precondition)
            if precondition.data.kind == GitPreconditionKind::WorkspaceConflict
    ));
    (source, workspace, destination)
}

#[test]
fn rebase_conflict_keeps_work_identity_and_protection_but_not_sealing() {
    let (source, workspace, destination) = conflicted_rebase();
    let verified = test_session()
        .verify_workspace_for(source.path(), "operation-rebase", WorkspaceUse::Working)
        .unwrap();
    assert_eq!(verified.path, workspace.path.canonicalize().unwrap());
    assert_eq!(
        verified.branch,
        workspace_branch("operation-rebase").unwrap()
    );
    let protection = test_session()
        .workspace_resources(&workspace.path)
        .unwrap()
        .unwrap();
    assert_eq!(protection.git_dir, verified.git_dir);

    assert!(matches!(
        test_session()
            .verify_workspace(source.path(), "operation-rebase")
            .unwrap_err()
            .root_failure(),
        GitMaterialError::WorkspaceOperationInProgress(_)
    ));

    fs::write(workspace.path.join("README.md"), "resolved\n").unwrap();
    git(&workspace.path, &["add", "README.md"]);
    assert!(
        test_session()
            .observe(&workspace.path)
            .unwrap()
            .conflicts
            .is_empty()
    );
    assert!(matches!(
        test_session()
            .synchronize_managed_worktree(&workspace.path, &destination)
            .unwrap(),
        ManagedWorktreeSynchronization::Precondition(precondition)
            if precondition.data.kind == GitPreconditionKind::WorkspaceOperationInProgress
                && matches!(
                    precondition.data.operation,
                    Some(GitWorktreeOperation::Rebase { .. })
                )
    ));
    assert!(
        test_session()
            .verify_workspace(source.path(), "operation-rebase")
            .is_err()
    );
    git(
        &workspace.path,
        &["-c", "core.editor=true", "rebase", "--continue"],
    );
    test_session()
        .verify_workspace(source.path(), "operation-rebase")
        .unwrap();
    assert!(matches!(
        test_session()
            .synchronize_managed_worktree(&workspace.path, &destination)
            .unwrap(),
        ManagedWorktreeSynchronization::Current
    ));
}

#[test]
fn rebase_abort_restores_the_same_workspace_identity() {
    let (source, workspace, _) = conflicted_rebase();
    let before = test_session()
        .verify_workspace_for(source.path(), "operation-rebase", WorkspaceUse::Working)
        .unwrap();
    git(&workspace.path, &["rebase", "--abort"]);
    let after = test_session()
        .verify_workspace(source.path(), "operation-rebase")
        .unwrap();
    assert_eq!(before.path, after.path);
    assert_eq!(before.branch, after.branch);
    assert_eq!(
        test_session()
            .observe_worktree_operation(&workspace.path)
            .unwrap(),
        GitWorktreeOperation::None
    );
}

#[test]
fn detached_and_wrong_rebase_origin_never_grant_managed_work() {
    let (source, workspace, _) = conflicted_rebase();
    let state = test_session()
        .read()
        .required_git_path(&workspace.path, &["rev-parse", "--absolute-git-dir"])
        .unwrap()
        .join("rebase-merge");
    let original = fs::read_to_string(state.join("orig-head")).unwrap();
    let onto = fs::read_to_string(state.join("onto")).unwrap();
    fs::write(state.join("orig-head"), onto).unwrap();
    assert!(
        test_session()
            .verify_workspace_for(source.path(), "operation-rebase", WorkspaceUse::Working)
            .is_err()
    );
    fs::write(state.join("orig-head"), original).unwrap();
    let branch = fs::read_to_string(state.join("head-name")).unwrap();
    fs::write(state.join("head-name"), "refs/heads/not-this-workspace\n").unwrap();
    assert!(
        test_session()
            .verify_workspace_for(source.path(), "operation-rebase", WorkspaceUse::Working)
            .is_err()
    );
    fs::write(state.join("head-name"), branch).unwrap();
    git(&workspace.path, &["rebase", "--abort"]);
    git(&workspace.path, &["checkout", "--detach"]);
    assert!(
        test_session()
            .verify_workspace_for(source.path(), "operation-rebase", WorkspaceUse::Working)
            .is_err()
    );
}

#[test]
fn metadata_read_failure_keeps_its_native_cause_and_does_not_reallocate() {
    let (source, workspace, _) = conflicted_rebase();
    let state = test_session()
        .read()
        .required_git_path(&workspace.path, &["rev-parse", "--absolute-git-dir"])
        .unwrap()
        .join("rebase-merge");
    let original = fs::read_to_string(state.join("orig-head")).unwrap();
    fs::remove_file(state.join("onto")).unwrap();
    let failure = test_session()
        .verify_workspace_for(source.path(), "operation-rebase", WorkspaceUse::Working)
        .unwrap_err();
    assert!(
        sdable_core::error::ErrorInput::source(failure)
            .find_source::<std::io::Error>()
            .is_some()
    );
    assert!(
        test_session()
            .ensure_workspace_at_commit(source.path(), "operation-rebase", original.trim(), None)
            .is_err()
    );
    assert!(state.exists());
    assert!(workspace.path.join("README.md").exists());
}

#[test]
fn existing_rebase_is_not_failed_allocation_residue() {
    let (source, workspace, _) = conflicted_rebase();
    let GitWorktreeOperation::Rebase { original_head, .. } = test_session()
        .observe_worktree_operation(&workspace.path)
        .unwrap()
    else {
        panic!("expected rebase");
    };
    assert!(
        test_session()
            .ensure_workspace_at_commit(source.path(), "operation-rebase", &original_head, None)
            .is_err()
    );
    assert!(matches!(
        test_session()
            .observe_worktree_operation(&workspace.path)
            .unwrap(),
        GitWorktreeOperation::Rebase { .. }
    ));
    assert!(
        !test_session()
            .observe(&workspace.path)
            .unwrap()
            .conflicts
            .is_empty()
    );
}

#[test]
fn branch_operations_are_observed_and_never_treated_as_settled_material() {
    let source = committed_repo();
    let workspace = allocate_at_head(source.path(), "operation-merge");
    commit(&workspace.path, "candidate\n");
    commit(source.path(), "destination\n");
    let destination = exact_head(source.path());
    let output = Command::new("git")
        .arg("-C")
        .arg(&workspace.path)
        .args(["merge", &destination])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(
        test_session()
            .observe_worktree_operation(&workspace.path)
            .unwrap(),
        GitWorktreeOperation::Merge
    );
    test_session()
        .verify_workspace_for(source.path(), "operation-merge", WorkspaceUse::Working)
        .unwrap();
    assert!(matches!(
        test_session()
            .verify_workspace(source.path(), "operation-merge")
            .unwrap_err()
            .root_failure(),
        GitMaterialError::WorkspaceOperationInProgress(GitWorktreeOperation::Merge)
    ));
    assert!(matches!(
        test_session()
            .synchronize_managed_worktree(&workspace.path, &destination)
            .unwrap(),
        ManagedWorktreeSynchronization::Precondition(precondition)
            if precondition.data.kind == GitPreconditionKind::WorkspaceConflict
                && !precondition.data.conflicts.is_empty()
    ));
    assert!(
        test_session()
            .ensure_workspace_at_commit(
                source.path(),
                "operation-merge",
                &exact_head(&workspace.path),
                None
            )
            .is_err()
    );
    assert_eq!(
        test_session()
            .observe_worktree_operation(&workspace.path)
            .unwrap(),
        GitWorktreeOperation::Merge
    );
    git(&workspace.path, &["merge", "--abort"]);
    test_session()
        .verify_workspace(source.path(), "operation-merge")
        .unwrap();
}

#[test]
fn git_operation_markers_have_explicit_admission_including_residual_sequencers() {
    let source = committed_repo();
    let workspace = allocate_at_head(source.path(), "operation-markers");
    let git_dir = test_session()
        .read()
        .required_git_path(&workspace.path, &["rev-parse", "--absolute-git-dir"])
        .unwrap();
    for (marker, expected) in [
        ("CHERRY_PICK_HEAD", GitWorktreeOperation::CherryPick),
        ("REVERT_HEAD", GitWorktreeOperation::Revert),
        ("BISECT_START", GitWorktreeOperation::Bisect),
        ("sequencer", GitWorktreeOperation::Sequencer),
    ] {
        fs::write(git_dir.join(marker), exact_head(&workspace.path)).unwrap();
        assert_eq!(
            test_session()
                .observe_worktree_operation(&workspace.path)
                .unwrap(),
            expected
        );
        assert!(matches!(
            test_session()
                .verify_workspace(source.path(), "operation-markers")
                .unwrap_err()
                .root_failure(),
            GitMaterialError::WorkspaceOperationInProgress(_)
        ));
        fs::remove_file(git_dir.join(marker)).unwrap();
    }
    fs::create_dir(git_dir.join("rebase-apply")).unwrap();
    fs::write(git_dir.join("rebase-apply/applying"), "").unwrap();
    assert_eq!(
        test_session()
            .observe_worktree_operation(&workspace.path)
            .unwrap(),
        GitWorktreeOperation::ApplyPatch
    );
    assert!(
        test_session()
            .verify_workspace(source.path(), "operation-markers")
            .is_err()
    );
}

#[test]
fn synchronization_readback_rejects_same_oid_branch_alias_and_unowned_detached_head() {
    let folder = committed_repo();
    let workspace = allocate_at_head(folder.path(), "sync-recovery-identity");
    let head = exact_head(folder.path());
    let verified = test_session()
        .verify_workspace(folder.path(), "sync-recovery-identity")
        .unwrap();
    let basis = test_session()
        .synchronization_basis(&verified, &head)
        .unwrap();
    git(&workspace.path, &["checkout", "-b", "same-oid-alias"]);
    assert!(test_session().observe_synchronization(&basis).is_err());
    assert_eq!(exact_head(&workspace.path), head);
    git(&workspace.path, &["checkout", "--detach", &head]);
    assert!(test_session().observe_synchronization(&basis).is_err());
    assert_eq!(exact_head(&workspace.path), head);
    git(&workspace.path, &["checkout", &basis.branch]);
    assert!(test_session().observe_synchronization(&basis).is_ok());
}

#[test]
fn original_verified_workspace_rejects_same_oid_alias_before_basis_and_under_permit() {
    let source = committed_repo();
    let workspace = allocate_at_head(source.path(), "sync-admission-identity");
    let session = test_session();
    let verified = session
        .verify_workspace_for(
            source.path(),
            "sync-admission-identity",
            WorkspaceUse::Working,
        )
        .unwrap();
    let head = exact_head(&workspace.path);
    git(&workspace.path, &["checkout", "-b", "before-basis-alias"]);
    assert_eq!(exact_head(&workspace.path), head);
    assert!(session.synchronization_basis(&verified, &head).is_err());
    git(&workspace.path, &["checkout", &verified.branch]);
    let basis = session.synchronization_basis(&verified, &head).unwrap();
    git(&workspace.path, &["checkout", "before-basis-alias"]);
    assert!(matches!(
        session
            .with_operation("synchronize_workspace")
            .with_write(&basis.workspace, |operation| operation.synchronize_workspace(&basis))
            .unwrap(),
        ManagedWorktreeSynchronization::Precondition(precondition)
            if precondition.data.kind == GitPreconditionKind::BasisChanged
    ));
    assert_eq!(exact_head(&workspace.path), head);
    assert_eq!(
        session
            .read_material(&workspace.path)
            .unwrap()
            .branch
            .as_deref(),
        Some("before-basis-alias")
    );
}
