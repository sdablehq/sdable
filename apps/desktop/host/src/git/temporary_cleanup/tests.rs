#![cfg(test)]
use super::super::tests::{fixture_output, test_session};
use super::*;

fn source() -> (tempfile::TempDir, String) {
    let root = tempfile::tempdir().unwrap();
    fixture_output(root.path(), &["init", "-q"]).unwrap();
    fixture_output(
        root.path(),
        &[
            "-c",
            "user.name=Temporary Material Test",
            "-c",
            "user.email=temporary@example.test",
            "commit",
            "--allow-empty",
            "-qm",
            "initial",
        ],
    )
    .unwrap();
    let commit = test_session().resolve_ref(root.path(), "HEAD").unwrap();
    (root, commit)
}

#[test]
fn owned_cleanup_does_not_delete_a_replacement_at_the_original_path() {
    let (root, commit) = source();
    let id = "workspace-cleanup-replacement";
    let workspace = test_session()
        .ensure_workspace_at_commit(root.path(), id, &commit, Some("HEAD"))
        .unwrap();
    let basis = test_session().owned_cleanup_basis(root.path(), id).unwrap();
    let old = root.path().join("original-working-directory");
    fs::rename(&workspace.path, &old).unwrap();
    fs::create_dir(&workspace.path).unwrap();
    fs::copy(old.join(".git"), workspace.path.join(".git")).unwrap();
    fs::write(workspace.path.join("replacement.txt"), "preserve").unwrap();
    let error = test_session()
        .remove_owned_workspace(root.path(), &basis)
        .unwrap_err();
    assert!(
        error.to_string().contains("original cleanup receipt"),
        "{error}"
    );
    assert_eq!(
        fs::read_to_string(workspace.path.join("replacement.txt")).unwrap(),
        "preserve"
    );
    assert!(old.join(".git").is_file());
    assert_eq!(
        test_session()
            .resolve_ref(root.path(), &format!("refs/heads/{}", workspace.branch))
            .unwrap(),
        commit
    );
}

#[test]
fn definition_generation_workspace_is_isolated_and_cleaned_by_exact_basis() {
    let (root, commit) = source();
    let generation = "a".repeat(48);
    let id = definition_workspace_id(&generation).unwrap();
    let other_id = definition_workspace_id(&"b".repeat(48)).unwrap();
    let target = test_session()
        .ensure_workspace_at_commit(root.path(), &id, &commit, Some("HEAD"))
        .unwrap();
    let peer = test_session()
        .ensure_workspace_at_commit(root.path(), &other_id, &commit, Some("HEAD"))
        .unwrap();
    let change = test_session()
        .ensure_workspace_at_commit(root.path(), "ordinary-change", &commit, Some("HEAD"))
        .unwrap();
    let canonical_root = root.path().canonicalize().unwrap();
    assert_eq!(
        target.path,
        canonical_root
            .join(".sdable/runtime/definition")
            .join(&generation)
            .join("workspace")
    );
    assert_eq!(
        change.path,
        canonical_root.join(".sdable/worktree/ordinary-change")
    );
    let mut basis = sdable_core::git_material::WorkspaceCleanupBasis {
        workspace_id: id.clone(),
        common_directory: test_session().git_common_directory(root.path()).unwrap(),
        commit: "1".repeat(40),
    };
    assert!(
        test_session()
            .remove_workspace_with_basis(root.path(), &basis)
            .is_err()
    );
    assert!(target.path.is_dir());
    basis.commit = commit.clone();
    test_session()
        .remove_workspace_with_basis(root.path(), &basis)
        .unwrap();
    test_session()
        .remove_workspace_with_basis(root.path(), &basis)
        .unwrap();
    assert!(!target.path.exists());
    assert!(peer.path.is_dir());
    assert!(change.path.is_dir());
    assert_eq!(
        test_session()
            .verify_workspace(root.path(), &other_id)
            .unwrap()
            .head
            .as_deref(),
        Some(commit.as_str())
    );
}

#[cfg(unix)]
#[test]
fn definition_generation_refuses_invalid_ids_and_redirected_parents() {
    let (root, commit) = source();
    assert!(workspace_path(root.path(), "definition-generation-../outside").is_err());
    assert!(workspace_path(root.path(), "definition-generation-abc").is_err());
    let id = definition_workspace_id(&"c".repeat(48)).unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join(".sdable/runtime")).unwrap();
    std::os::unix::fs::symlink(
        outside.path(),
        root.path().join(".sdable/runtime/definition"),
    )
    .unwrap();
    assert!(
        test_session()
            .ensure_workspace_at_commit(root.path(), &id, &commit, Some("HEAD"))
            .is_err()
    );
    assert!(
        test_session()
            .remove_temporary_workspace(root.path(), &id, &commit)
            .is_err()
    );
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
}

#[test]
fn exact_cleanup_retries_a_remaining_branch_and_preserves_a_peer_worktree() {
    let (root, commit) = source();
    let workspace = test_session()
        .ensure_workspace_at_commit(root.path(), "temporary", &commit, Some("HEAD"))
        .unwrap();
    let peer = test_session()
        .ensure_workspace_at_commit(root.path(), "another-change", &commit, Some("HEAD"))
        .unwrap();
    test_session()
        .remove_temporary_workspace(root.path(), "temporary", &commit)
        .unwrap();
    fixture_output(root.path(), &["branch", &workspace.branch, &commit]).unwrap();
    test_session()
        .remove_temporary_workspace(root.path(), "temporary", &commit)
        .unwrap();
    test_session()
        .remove_temporary_workspace(root.path(), "temporary", &commit)
        .unwrap();
    assert!(!workspace.path.exists());
    assert!(
        test_session()
            .read()
            .branch_head(root.path(), &format!("refs/heads/{}", workspace.branch))
            .unwrap()
            .is_none()
    );
    assert!(peer.path.exists());
    assert_eq!(
        test_session()
            .verify_workspace(root.path(), "another-change")
            .unwrap()
            .head
            .as_deref(),
        Some(commit.as_str())
    );
}

#[test]
fn missing_directory_cleanup_removes_its_exact_stale_registration() {
    let (root, commit) = source();
    let workspace = test_session()
        .ensure_workspace_at_commit(root.path(), "missing-directory", &commit, Some("HEAD"))
        .unwrap();
    let peer = test_session()
        .ensure_workspace_at_commit(root.path(), "unrelated-missing", &commit, Some("HEAD"))
        .unwrap();
    fs::remove_dir_all(&peer.path).unwrap();
    let peer_registration = test_session()
        .read()
        .registration(root.path(), &peer.path)
        .unwrap();
    fs::remove_dir_all(&workspace.path).unwrap();
    assert!(
        test_session()
            .read()
            .registration(root.path(), &workspace.path)
            .unwrap()
            .is_some()
    );
    let basis = sdable_core::git_material::WorkspaceCleanupBasis {
        workspace_id: "missing-directory".into(),
        common_directory: test_session().git_common_directory(root.path()).unwrap(),
        commit: commit.clone(),
    };
    test_session()
        .verify_workspace_cleanup_eligible(root.path(), &basis)
        .unwrap();
    let mut wrong = basis.clone();
    wrong.commit = "1".repeat(commit.len());
    assert!(
        test_session()
            .verify_workspace_cleanup_eligible(root.path(), &wrong)
            .is_err()
    );
    assert!(
        test_session()
            .read()
            .registration(root.path(), &workspace.path)
            .unwrap()
            .is_some()
    );
    test_session()
        .remove_temporary_workspace(root.path(), "missing-directory", &commit)
        .unwrap();
    assert!(
        test_session()
            .read()
            .registration(root.path(), &workspace.path)
            .unwrap()
            .is_none()
    );
    assert!(
        test_session()
            .read()
            .branch_head(root.path(), &format!("refs/heads/{}", workspace.branch))
            .unwrap()
            .is_none()
    );
    assert_eq!(
        test_session()
            .read()
            .registration(root.path(), &peer.path)
            .unwrap(),
        peer_registration
    );
    assert!(peer.git_dir.is_dir());
    assert_eq!(
        test_session()
            .resolve_ref(root.path(), &format!("refs/heads/{}", peer.branch))
            .unwrap(),
        commit
    );
}

#[cfg(unix)]
#[test]
fn changed_commit_or_redirected_directory_is_retained() {
    let (root, commit) = source();
    let workspace = test_session()
        .ensure_workspace_at_commit(root.path(), "changed", &commit, Some("HEAD"))
        .unwrap();
    fixture_output(
        root.path(),
        &[
            "-c",
            "user.name=Temporary Material Test",
            "-c",
            "user.email=temporary@example.test",
            "commit",
            "--allow-empty",
            "-qm",
            "next",
        ],
    )
    .unwrap();
    let next = test_session().resolve_ref(root.path(), "HEAD").unwrap();
    fixture_output(
        root.path(),
        &[
            "update-ref",
            &format!("refs/heads/{}", workspace.branch),
            &next,
        ],
    )
    .unwrap();
    assert!(
        test_session()
            .remove_temporary_workspace(root.path(), "changed", &commit)
            .is_err()
    );
    assert!(workspace.path.exists());
    assert_eq!(
        test_session()
            .resolve_ref(root.path(), &format!("refs/heads/{}", workspace.branch))
            .unwrap(),
        next
    );
    fixture_output(
        &workspace.path,
        &["checkout", "-b", "sdable/retain-other-binding"],
    )
    .unwrap();
    assert!(
        test_session()
            .remove_temporary_workspace(root.path(), "changed", &next)
            .is_err()
    );
    assert!(workspace.path.is_dir());
    assert_eq!(
        test_session()
            .resolve_ref(root.path(), "refs/heads/sdable/retain-other-binding")
            .unwrap(),
        next
    );
    let (foreign, _) = source();
    let wrong_repository = sdable_core::git_material::WorkspaceCleanupBasis {
        workspace_id: "changed".into(),
        common_directory: test_session().git_common_directory(foreign.path()).unwrap(),
        commit: next.clone(),
    };
    assert!(
        test_session()
            .remove_workspace_with_basis(root.path(), &wrong_repository)
            .is_err()
    );
    assert!(workspace.path.is_dir());
    let unknown = workspace_path(root.path(), "redirected").unwrap();
    let original = tempfile::tempdir().unwrap();
    fs::write(original.path().join("keep"), "original").unwrap();
    std::os::unix::fs::symlink(original.path(), &unknown).unwrap();
    assert!(
        test_session()
            .remove_temporary_workspace(root.path(), "redirected", &commit)
            .is_err()
    );
    assert_eq!(
        fs::read_to_string(original.path().join("keep")).unwrap(),
        "original"
    );
}

#[test]
fn unreadable_cleanup_path_keeps_the_native_error_and_original_material() {
    let (root, commit) = source();
    fs::create_dir(root.path().join(".sdable")).unwrap();
    let original = root.path().join(".sdable/worktree");
    fs::write(&original, "not a directory; retain original").unwrap();
    let error = test_session()
        .remove_temporary_workspace(root.path(), "unreadable", &commit)
        .unwrap_err();
    let error = sdable_core::error::ErrorInput::source(error);
    assert!(error.find_source::<std::io::Error>().is_some());
    assert_eq!(
        fs::read_to_string(original).unwrap(),
        "not a directory; retain original"
    );
}

#[test]
fn symbolic_temporary_branch_cannot_delete_another_changes_branch() {
    let (root, commit) = source();
    let workspace = test_session()
        .ensure_workspace_at_commit(root.path(), "symbolic", &commit, Some("HEAD"))
        .unwrap();
    let peer = test_session()
        .ensure_workspace_at_commit(root.path(), "peer", &commit, Some("HEAD"))
        .unwrap();
    test_session()
        .remove_temporary_workspace(root.path(), "symbolic", &commit)
        .unwrap();
    let reference = format!("refs/heads/{}", workspace.branch);
    let target = format!("refs/heads/{}", peer.branch);
    fixture_output(root.path(), &["symbolic-ref", &reference, &target]).unwrap();
    assert!(
        test_session()
            .remove_temporary_workspace(root.path(), "symbolic", &commit)
            .is_err()
    );
    assert_eq!(
        test_session().resolve_ref(root.path(), &target).unwrap(),
        commit
    );
    assert_eq!(
        test_session().resolve_ref(root.path(), &reference).unwrap(),
        commit
    );
    assert!(peer.path.exists());
}

#[test]
fn allocation_reclaims_only_its_exact_missing_registration() {
    let (root, commit) = source();
    let target = test_session()
        .ensure_workspace_at_commit(root.path(), "allocation-retry", &commit, None)
        .unwrap();
    let peer = test_session()
        .ensure_workspace_at_commit(root.path(), "allocation-peer", &commit, None)
        .unwrap();
    fs::remove_dir_all(&target.path).unwrap();
    fs::remove_dir_all(&peer.path).unwrap();
    let peer_registration = test_session()
        .read()
        .registration(root.path(), &peer.path)
        .unwrap();
    let replacement = test_session()
        .ensure_workspace_at_commit(root.path(), "allocation-retry", &commit, None)
        .unwrap();
    assert_eq!(replacement.head.as_deref(), Some(commit.as_str()));
    assert_eq!(
        test_session()
            .read()
            .registration(root.path(), &peer.path)
            .unwrap(),
        peer_registration
    );
    assert!(peer.git_dir.is_dir());
    assert_eq!(
        test_session()
            .resolve_ref(root.path(), &format!("refs/heads/{}", peer.branch))
            .unwrap(),
        commit
    );
}

#[test]
fn cleanup_keeps_a_branch_registered_at_another_path() {
    let (root, commit) = source();
    let target = test_session()
        .ensure_workspace_at_commit(root.path(), "relocated", &commit, None)
        .unwrap();
    let elsewhere = root.path().join("retained-worktree");
    fixture_output(
        root.path(),
        &[
            "worktree",
            "move",
            target.path.to_str().unwrap(),
            elsewhere.to_str().unwrap(),
        ],
    )
    .unwrap();
    let basis = sdable_core::git_material::WorkspaceCleanupBasis {
        workspace_id: "relocated".into(),
        common_directory: test_session().git_common_directory(root.path()).unwrap(),
        commit: commit.clone(),
    };
    assert!(
        test_session()
            .verify_workspace_cleanup_eligible(root.path(), &basis)
            .is_err()
    );
    assert!(
        test_session()
            .remove_temporary_workspace(root.path(), "relocated", &commit)
            .is_err()
    );
    assert!(elsewhere.is_dir());
    assert!(target.git_dir.is_dir());
    assert_eq!(
        test_session()
            .resolve_ref(root.path(), &format!("refs/heads/{}", target.branch))
            .unwrap(),
        commit
    );
}
