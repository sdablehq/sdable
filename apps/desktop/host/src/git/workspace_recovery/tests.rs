#![cfg(test)]
use super::*;
use crate::git::tests::{committed_repo, exact_head, git, test_session};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

const ID: &str = "recovery-workspace";

fn fixture() -> (tempfile::TempDir, String, VerifiedWorkspace) {
    let repo = committed_repo();
    let head = exact_head(repo.path());
    let workspace = test_session()
        .ensure_workspace_at_commit(repo.path(), ID, &head, None)
        .unwrap();
    (repo, head, workspace)
}

fn commit(path: &Path, name: &str) -> String {
    fs::write(path.join(name), name).unwrap();
    git(path, &["add", name]);
    git(
        path,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.test",
            "commit",
            "-m",
            name,
        ],
    );
    exact_head(path)
}

fn listing(source: &Path) -> Vec<u8> {
    test_session()
        .read()
        .run_git(source, &["worktree", "list", "--porcelain", "-z"])
        .unwrap()
        .stdout
}

#[test]
fn recovers_retained_progress_without_touching_other_missing_registration() {
    let (repo, original, workspace) = fixture();
    let advanced = commit(&workspace.path, "progress.txt");
    fs::write(workspace.path.join("untracked.txt"), "lost").unwrap();
    fs::write(workspace.path.join("README.md"), "lost modification").unwrap();
    let other = test_session()
        .ensure_workspace_at_commit(repo.path(), "other", &original, None)
        .unwrap();
    fs::remove_dir_all(&other.path).unwrap();
    let other_admin = fs::read(other.git_dir.join("gitdir")).unwrap();
    fs::remove_dir_all(&workspace.path).unwrap();
    let before = listing(repo.path());
    let config = fs::read(workspace.common_dir.join("config")).unwrap();
    let basis = test_session()
        .prepare_workspace_recovery(repo.path(), ID, &original)
        .unwrap();
    assert_eq!(listing(repo.path()), before, "proposal must be read only");
    assert!(!workspace.path.exists());
    assert_eq!(basis.source, WorkspaceRecoverySource::ManagedBranch);
    assert_eq!(basis.commit, advanced);
    let serialized = serde_json::to_string(&basis).unwrap();
    let approved: WorkspaceRecoveryBasis = serde_json::from_str(&serialized).unwrap();
    let restored = test_session()
        .recover_workspace(repo.path(), &approved)
        .unwrap();
    assert_eq!(restored.path, workspace.path);
    assert_eq!(restored.head.as_deref(), Some(advanced.as_str()));
    assert_eq!(
        fs::read_to_string(restored.path.join("README.md")).unwrap(),
        "clean\n"
    );
    assert!(restored.path.join("progress.txt").exists());
    assert!(!restored.path.join("untracked.txt").exists());
    assert_eq!(fs::read(other.git_dir.join("gitdir")).unwrap(), other_admin);
    assert!(
        test_session()
            .read()
            .worktree_registrations(repo.path())
            .unwrap()
            .iter()
            .any(|entry| entry.path == other.path)
    );
    assert_eq!(
        fs::read(workspace.common_dir.join("config")).unwrap(),
        config
    );
    assert_eq!(exact_head(repo.path()), original);
    assert_eq!(
        test_session()
            .verify_recovered_workspace(repo.path(), &approved)
            .unwrap(),
        restored
    );
}

#[test]
fn recovers_without_residue_and_falls_back_only_when_branch_absent() {
    for (remove_branch, keep_residue) in [(false, false), (true, false), (true, true)] {
        let (repo, original, workspace) = fixture();
        if keep_residue {
            fs::remove_dir_all(&workspace.path).unwrap();
        } else {
            git(
                repo.path(),
                &["worktree", "remove", workspace.path.to_str().unwrap()],
            );
        }
        if remove_branch {
            git(
                repo.path(),
                &[
                    "update-ref",
                    "-d",
                    &format!("refs/heads/{}", workspace.branch),
                ],
            );
        }
        let basis = test_session()
            .prepare_workspace_recovery(repo.path(), ID, &original)
            .unwrap();
        assert_eq!(
            basis.source,
            if remove_branch {
                WorkspaceRecoverySource::ApprovedExecutionCommit
            } else {
                WorkspaceRecoverySource::ManagedBranch
            }
        );
        commit(repo.path(), "destination-advanced.txt");
        let recovered = test_session()
            .recover_workspace(repo.path(), &basis)
            .unwrap();
        assert_eq!(recovered.head.as_deref(), Some(original.as_str()));
        assert!(!recovered.path.join("destination-advanced.txt").exists());
    }
}

#[test]
fn unavailable_material_never_guesses_a_commit() {
    let (repo, _, workspace) = fixture();
    git(
        repo.path(),
        &["worktree", "remove", workspace.path.to_str().unwrap()],
    );
    git(repo.path(), &["branch", "-D", &workspace.branch]);
    for missing in [
        UNBORN_HEAD,
        "HEAD",
        "1111111111111111111111111111111111111111",
    ] {
        assert!(
            test_session()
                .prepare_workspace_recovery(repo.path(), ID, missing)
                .is_err()
        );
        assert!(!workspace.path.exists());
        assert!(
            test_session()
                .read()
                .branch_head(repo.path(), &format!("refs/heads/{}", workspace.branch))
                .unwrap()
                .is_none()
        );
    }
}

#[test]
fn files_invalid_directories_and_dangling_links_are_not_missing() {
    let (repo, _, workspace) = fixture();
    assert!(matches!(
        test_session()
            .observe_workspace_availability(repo.path(), ID)
            .unwrap(),
        WorkspaceAvailability::Available(_)
    ));
    fs::remove_dir_all(&workspace.path).unwrap();
    assert!(matches!(
        test_session()
            .observe_workspace_availability(repo.path(), ID)
            .unwrap(),
        WorkspaceAvailability::Missing { .. }
    ));
    fs::write(&workspace.path, "foreign file").unwrap();
    assert!(
        test_session()
            .observe_workspace_availability(repo.path(), ID)
            .is_err()
    );
    assert_eq!(fs::read(&workspace.path).unwrap(), b"foreign file");
    fs::remove_file(&workspace.path).unwrap();
    fs::create_dir(&workspace.path).unwrap();
    assert!(
        test_session()
            .observe_workspace_availability(repo.path(), ID)
            .is_err()
    );
    fs::remove_dir(&workspace.path).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(repo.path().join("does-not-exist"), &workspace.path).unwrap();
        assert!(
            test_session()
                .observe_workspace_availability(repo.path(), ID)
                .is_err()
        );
        assert!(
            fs::symlink_metadata(&workspace.path)
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }
}

#[test]
fn stale_approval_rejects_branch_registration_or_path_changes() {
    for change in ["branch", "registration", "path"] {
        let (repo, original, workspace) = fixture();
        let next = commit(repo.path(), "new-source.txt");
        fs::remove_dir_all(&workspace.path).unwrap();
        let basis = test_session()
            .prepare_workspace_recovery(repo.path(), ID, &original)
            .unwrap();
        match change {
            "branch" => git(
                repo.path(),
                &[
                    "update-ref",
                    &format!("refs/heads/{}", workspace.branch),
                    &next,
                ],
            ),
            "registration" => fs::write(
                workspace.git_dir.join("HEAD"),
                format!("ref: refs/heads/{}\n\n", workspace.branch),
            )
            .unwrap(),
            "path" => fs::create_dir(&workspace.path).unwrap(),
            _ => unreachable!(),
        }
        let state = listing(repo.path());
        assert!(
            test_session()
                .recover_workspace(repo.path(), &basis)
                .is_err(),
            "{change}"
        );
        assert_eq!(listing(repo.path()), state);
        if change != "path" {
            assert!(!workspace.path.exists());
        }
    }
}

#[test]
fn locks_operations_and_other_branch_occupancy_preserve_the_scene() {
    for marker in [
        "locked",
        "index.lock",
        "HEAD.lock",
        "MERGE_HEAD",
        "other-worktree",
    ] {
        let (repo, original, workspace) = fixture();
        fs::remove_dir_all(&workspace.path).unwrap();
        let basis = test_session()
            .prepare_workspace_recovery(repo.path(), ID, &original)
            .unwrap();
        if marker == "other-worktree" {
            git(
                repo.path(),
                &[
                    "worktree",
                    "add",
                    "--force",
                    repo.path().join("other").to_str().unwrap(),
                    &workspace.branch,
                ],
            );
        } else {
            fs::write(workspace.git_dir.join(marker), &original).unwrap();
        }
        let state = listing(repo.path());
        assert!(
            test_session()
                .prepare_workspace_recovery(repo.path(), ID, &original)
                .is_err(),
            "{marker}"
        );
        assert!(
            test_session()
                .recover_workspace(repo.path(), &basis)
                .is_err(),
            "{marker}"
        );
        assert_eq!(listing(repo.path()), state);
        assert!(!workspace.path.exists());
        assert_eq!(
            test_session()
                .read()
                .branch_head(repo.path(), &format!("refs/heads/{}", workspace.branch))
                .unwrap()
                .as_deref(),
            Some(original.as_str())
        );
    }
}

#[test]
fn unknown_git_effect_is_reconciled_by_readback_without_replay() {
    let (repo, original, workspace) = fixture();
    fs::remove_dir_all(&workspace.path).unwrap();
    let basis = test_session()
        .prepare_workspace_recovery(repo.path(), ID, &original)
        .unwrap();
    let adds = Arc::new(AtomicUsize::new(0));
    let source = sdable_core::error::ErrorScope::named("inspect_project_git")
        .source(std::io::Error::from(std::io::ErrorKind::ConnectionReset));
    let executor: Arc<dyn CommandExecutor> = Arc::new(RecoveryProbe {
        failure: source.clone().into(),
        adds: Some(adds.clone()),
    });
    let error = test_session()
        .with_executor(executor)
        .recover_workspace(repo.path(), &basis)
        .unwrap_err();
    let propagated = sdable_core::error::ErrorScope::named("agentToolFailed")
        .capture(sdable_core::error::ErrorInput::source(error));
    assert_eq!(propagated.error_id(), source.error_id());
    assert_eq!(adds.load(Ordering::SeqCst), 1);
    assert_eq!(
        test_session()
            .verify_recovered_workspace(repo.path(), &basis)
            .unwrap()
            .head
            .as_deref(),
        Some(original.as_str())
    );
    assert!(
        test_session()
            .recover_workspace(repo.path(), &basis)
            .is_err(),
        "directory presence cannot authorize replay"
    );
    commit(&workspace.path, "later.txt");
    assert!(
        test_session()
            .verify_recovered_workspace(repo.path(), &basis)
            .is_err(),
        "readback is exact"
    );
}

#[cfg(unix)]
#[test]
fn lost_result_with_post_checkout_never_certifies_initialization_or_replays() {
    use std::os::unix::fs::PermissionsExt;
    let (repo, original, workspace) = fixture();
    fs::remove_dir_all(&workspace.path).unwrap();
    let hook = workspace.common_dir.join("hooks/post-checkout");
    let calls = repo.path().join("calls");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(
        &hook,
        format!("#!/bin/sh\necho called >> '{}'\n", calls.display()),
    )
    .unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let basis = test_session()
        .prepare_workspace_recovery(repo.path(), ID, &original)
        .unwrap();
    let executor = Arc::new(RecoveryProbe {
        failure: ErrorInput::source(std::io::Error::from(std::io::ErrorKind::ConnectionReset)),
        adds: Some(Arc::new(AtomicUsize::new(0))),
    });
    assert!(
        test_session()
            .with_executor(executor)
            .recover_workspace(repo.path(), &basis)
            .is_err()
    );
    assert!(
        test_session()
            .verify_recovered_workspace(repo.path(), &basis)
            .is_err()
    );
    assert!(
        test_session()
            .recover_workspace(repo.path(), &basis)
            .is_err()
    );
    assert_eq!(fs::read_to_string(calls).unwrap(), "called\n");
}

#[test]
fn incomplete_checkout_is_not_a_successful_unknown_effect() {
    let (repo, original, workspace) = fixture();
    fs::remove_dir_all(&workspace.path).unwrap();
    let basis = test_session()
        .prepare_workspace_recovery(repo.path(), ID, &original)
        .unwrap();
    git(
        repo.path(),
        &[
            "worktree",
            "add",
            "--force",
            "--no-checkout",
            workspace.path.to_str().unwrap(),
            &workspace.branch,
        ],
    );
    assert_eq!(exact_head(&workspace.path), original);
    assert!(
        test_session()
            .verify_recovered_workspace(repo.path(), &basis)
            .is_err()
    );
    assert!(
        workspace.path.exists(),
        "incomplete material is retained for diagnosis"
    );
    assert!(
        test_session()
            .recover_workspace(repo.path(), &basis)
            .is_err(),
        "no blind replay over partial effect"
    );
}

#[test]
fn repository_identity_drift_and_read_failure_do_not_mutate_material() {
    let (repo, original, workspace) = fixture();
    fs::remove_dir_all(&workspace.path).unwrap();
    let basis = test_session()
        .prepare_workspace_recovery(repo.path(), ID, &original)
        .unwrap();
    let foreign = committed_repo();
    assert!(
        test_session()
            .recover_workspace(foreign.path(), &basis)
            .is_err()
    );
    assert!(!workspace_path(foreign.path(), ID).unwrap().exists());
    let source = sdable_core::error::ErrorScope::named("inspect_project_git")
        .source(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
    let executor: Arc<dyn CommandExecutor> = Arc::new(RecoveryProbe {
        failure: source.clone().into(),
        adds: None,
    });
    let error = test_session()
        .with_executor(executor)
        .prepare_workspace_recovery(repo.path(), ID, &original)
        .unwrap_err();
    let propagated = sdable_core::error::ErrorScope::named("agentToolFailed")
        .capture(sdable_core::error::ErrorInput::source(error));
    assert_eq!(propagated.error_id(), source.error_id());
    assert!(!workspace.path.exists());
}

struct RecoveryProbe {
    failure: ErrorInput,
    adds: Option<Arc<AtomicUsize>>,
}

impl CommandExecutor for RecoveryProbe {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        let args = command.get_args().collect::<Vec<_>>();
        let adding = args
            .windows(2)
            .any(|pair| pair[0] == "worktree" && pair[1] == "add");
        if self.adds.is_none() && args.iter().any(|arg| *arg == "for-each-ref") {
            return Err(self.failure.clone());
        }
        let output = crate::control_plane::process::command_executor()
            .output(command, input, timeout, lease)?;
        if adding {
            if let Some(count) = &self.adds {
                assert!(output.status.success());
                count.fetch_add(1, Ordering::SeqCst);
                return Err(self.failure.clone());
            }
        }
        Ok(output)
    }
}
