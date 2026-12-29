#![cfg(test)]
use super::*;

#[test]
fn host_commits_use_repository_identity_and_preserve_message() {
    let folder = committed_repo();
    git(folder.path(), &["config", "user.name", "Repository User"]);
    git(
        folder.path(),
        &["config", "user.email", "repository@example.test"],
    );
    let base = exact_head(folder.path());
    let managed = allocate_at_head(folder.path(), "attempt-host-identity");
    fs::write(managed.path.join("README.md"), "changed\n").unwrap();
    let message = "feat(core)!: 完整交付\n\n正文\n\nBREAKING CHANGE: 旧接口移除\n\nSdable-Accept: change:1\n\n\n";
    let session = test_session();
    let basis = session
        .prepare_accept_commit_effect(&managed.path, &base, message)
        .unwrap();
    let commit = session
        .apply_accept_commit_effect(&managed.path, &basis)
        .unwrap();
    assert_eq!(
        session
            .apply_accept_commit_effect(&managed.path, &basis)
            .unwrap(),
        commit
    );
    let tree = String::from_utf8(
        fixture_output(&managed.path, &["show", "-s", "--format=%T", &commit])
            .unwrap()
            .stdout,
    )
    .unwrap();
    let second = session
        .commit_accept_tree(folder.path(), tree.trim(), &base, message)
        .unwrap();
    for id in [&commit, &second] {
        assert_eq!(
            session.read().commit_message(folder.path(), id).unwrap(),
            message
        );
        let identity = String::from_utf8(
            fixture_output(
                folder.path(),
                &["show", "-s", "--format=%an <%ae>|%cn <%ce>", id],
            )
            .unwrap()
            .stdout,
        )
        .unwrap();
        assert_eq!(
            identity.trim(),
            "Repository User <repository@example.test>|Repository User <repository@example.test>"
        );
    }
    let config = String::from_utf8(
        fixture_output(folder.path(), &["config", "user.name"])
            .unwrap()
            .stdout,
    )
    .unwrap();
    assert_eq!(config.trim(), "Repository User");
    let email = String::from_utf8(
        fixture_output(folder.path(), &["config", "user.email"])
            .unwrap()
            .stdout,
    )
    .unwrap();
    assert_eq!(email.trim(), "repository@example.test");
}

#[test]
fn matching_human_commit_is_not_reused_as_host_commit() {
    let folder = committed_repo();
    let base = exact_head(folder.path());
    let managed = allocate_at_head(folder.path(), "attempt-human-identity");
    fs::write(managed.path.join("README.md"), "changed\n").unwrap();
    git(&managed.path, &["add", "README.md"]);
    git(
        &managed.path,
        &[
            "-c",
            "user.name=Human",
            "-c",
            "user.email=human@example.test",
            "commit",
            "-m",
            "feat: same",
        ],
    );
    let human = exact_head(&managed.path);
    let basis = test_session()
        .prepare_accept_commit_effect(&managed.path, &base, "feat: same")
        .unwrap();
    let result = test_session()
        .apply_accept_commit_effect(&managed.path, &basis)
        .unwrap();
    assert_eq!(
        test_session()
            .apply_accept_commit_effect(&managed.path, &basis)
            .unwrap(),
        result
    );
    assert_ne!(result, human);
    assert_eq!(
        test_session()
            .read()
            .commit_message(&managed.path, &result)
            .unwrap(),
        "feat: same\n"
    );
}

#[test]
fn external_git_commit_in_a_managed_worktree_is_observed_accepted_and_cleaned_up() {
    let folder = committed_repo();
    let base = exact_head(folder.path());
    let id = "attempt-external-commit";
    let managed = allocate_at_head(folder.path(), id);
    let branch = workspace_branch(id).unwrap();
    let reference = format!("refs/heads/{branch}");

    fs::write(managed.path.join("external.txt"), "external\n").unwrap();
    git(&managed.path, &["add", "external.txt"]);
    git(
        &managed.path,
        &[
            "-c",
            "user.name=External Git",
            "-c",
            "user.email=external@example.test",
            "commit",
            "-m",
            "external change",
        ],
    );
    let external = exact_head(&managed.path);
    assert_ne!(external, base);

    let session = test_session();
    assert_eq!(
        session.resolve_ref(folder.path(), &reference).unwrap(),
        external,
        "Host must observe the commit external Git created"
    );
    let listed = String::from_utf8(
        fixture_output(folder.path(), &["worktree", "list", "--porcelain"])
            .unwrap()
            .stdout,
    )
    .unwrap();
    assert!(
        listed.contains(&managed.path.canonicalize().unwrap().display().to_string()),
        "external Git must see the Host-created worktree: {listed}"
    );

    assert!(
        session
            .remove_temporary_workspace(folder.path(), id, &base)
            .is_err(),
        "cleanup must reject the stale pre-external head"
    );
    assert_eq!(
        fixture_output(folder.path(), &["rev-parse", &reference])
            .unwrap()
            .stdout,
        format!("{external}\n").into_bytes()
    );

    let message = "feat(external): accept\n\nSdable-Accept: change:external\n";
    let basis = session
        .prepare_accept_commit_effect(&managed.path, &base, message)
        .unwrap();
    let accepted = session
        .apply_accept_commit_effect(&managed.path, &basis)
        .unwrap();
    assert_eq!(
        session.resolve_ref(folder.path(), &reference).unwrap(),
        accepted
    );

    session
        .remove_temporary_workspace(folder.path(), id, &accepted)
        .unwrap();
    assert!(!managed.path.exists());
    assert!(session.resolve_ref(folder.path(), &reference).is_err());
    let listed = String::from_utf8(
        fixture_output(folder.path(), &["worktree", "list", "--porcelain"])
            .unwrap()
            .stdout,
    )
    .unwrap();
    assert!(!listed.contains(&managed.path.display().to_string()));
}

#[test]
fn managed_worktree_squash_can_be_fast_forwarded_without_touching_dirty_source() {
    let folder = committed_repo();
    let base = test_session()
        .resolve_ref(folder.path(), "HEAD")
        .expect("base");
    let managed = allocate_at_head(folder.path(), "attempt-accept");
    fs::write(managed.path.join("README.md"), "accepted\n").expect("edit worktree");
    git(&managed.path, &["add", "README.md"]);
    git(
        &managed.path,
        &[
            "-c",
            "user.name=Agent",
            "-c",
            "user.email=agent@example.test",
            "commit",
            "-m",
            "fix(core): intermediate implementation",
        ],
    );
    fs::write(managed.path.join("openspec-archive.md"), "archived\n").expect("archive material");
    let branch = managed.branch.clone().expect("managed branch");
    let message = "fix(core): accept\n\nSDable-Accept: accepted-change";
    let basis = test_session()
        .prepare_accept_commit_effect(&managed.path, &base, message)
        .unwrap();
    let commit = test_session()
        .apply_accept_commit_effect(&managed.path, &basis)
        .expect("commit");
    assert_eq!(
        test_session()
            .read()
            .git_value(&managed.path, &["show", "-s", "--format=%P", &commit])
            .expect("Git query succeeds")
            .as_deref(),
        Some(base.as_str())
    );
    assert_eq!(
        test_session()
            .read()
            .git_value(
                &managed.path,
                &["rev-list", "--count", &format!("{base}..{commit}")]
            )
            .expect("Git query succeeds")
            .as_deref(),
        Some("1")
    );
    assert_eq!(
        test_session()
            .read()
            .git_value(&managed.path, &["show", "-s", "--format=%B", &commit])
            .expect("Git query succeeds")
            .as_deref(),
        Some(message)
    );
    assert_eq!(
        test_session()
            .apply_accept_commit_effect(&managed.path, &basis)
            .expect("idempotent retry"),
        commit
    );
    assert_eq!(
        test_session()
            .resolve_ref(&managed.path, "HEAD")
            .expect("worktree head"),
        commit
    );
    assert_eq!(
        fs::read_to_string(folder.path().join("README.md")).expect("source remains clean"),
        "clean\n"
    );
    let merged = test_session()
        .fast_forward_managed_branch(folder.path(), &branch, "HEAD", &base, &commit)
        .expect("fast forward");
    assert_eq!(merged, commit);
    assert_eq!(
        fs::read_to_string(folder.path().join("README.md")).expect("merged source"),
        "accepted\n"
    );
    test_session()
        .remove_temporary_workspace(folder.path(), "attempt-accept", &commit)
        .expect("cleanup");
}

#[test]
fn managed_worktree_squash_rejects_a_non_ancestor_destination() {
    let folder = committed_repo();
    let managed = allocate_at_head(folder.path(), "attempt-stale-base");
    fs::write(folder.path().join("README.md"), "destination advanced\n")
        .expect("advance destination");
    git(folder.path(), &["add", "README.md"]);
    git(
        folder.path(),
        &[
            "-c",
            "user.name=Other Writer",
            "-c",
            "user.email=other@example.test",
            "commit",
            "-m",
            "fix: advance destination",
        ],
    );
    let advanced = test_session()
        .resolve_ref(folder.path(), "HEAD")
        .expect("advanced head");
    fs::write(managed.path.join("README.md"), "change material\n").expect("change material");

    let error = test_session()
        .prepare_accept_commit_effect(
            &managed.path,
            &advanced,
            "fix: change\n\nSDable-Accept: stale-change",
        )
        .expect_err("non-ancestor destination must fail");
    assert!(matches!(
        error.root_failure(),
        GitMaterialError::ReadFailed(_)
    ));
    fs::write(managed.path.join("README.md"), "clean\n").expect("restore worktree");
    test_session()
        .remove_temporary_workspace(
            folder.path(),
            "attempt-stale-base",
            managed.head.as_deref().unwrap(),
        )
        .expect("cleanup");
}

#[test]
fn managed_worktree_synchronizes_clean_destination_progress() {
    let folder = committed_repo();
    let managed = allocate_at_head(folder.path(), "attempt-auto-sync");
    fs::write(managed.path.join("change.txt"), "candidate\n").expect("candidate");
    git(&managed.path, &["add", "change.txt"]);
    git(
        &managed.path,
        &[
            "-c",
            "user.name=Agent",
            "-c",
            "user.email=agent@example.test",
            "commit",
            "-m",
            "feat: candidate",
        ],
    );
    fs::write(folder.path().join("destination.txt"), "advanced\n").expect("destination");
    git(folder.path(), &["add", "destination.txt"]);
    git(
        folder.path(),
        &[
            "-c",
            "user.name=Other Writer",
            "-c",
            "user.email=other@example.test",
            "commit",
            "-m",
            "fix: advance destination",
        ],
    );
    let destination = test_session()
        .resolve_ref(folder.path(), "HEAD")
        .expect("destination head");

    assert!(matches!(
        test_session()
            .synchronize_managed_worktree(&managed.path, &destination)
            .expect("sync"),
        ManagedWorktreeSynchronization::Synchronized
    ));
    let candidate = test_session()
        .resolve_ref(&managed.path, "HEAD")
        .expect("candidate head");
    assert!(
        test_session()
            .is_ancestor(&managed.path, &destination, &candidate)
            .expect("ancestry")
    );
    assert!(
        test_session()
            .candidate_contains_destination(&managed.path, &destination, Some(&candidate))
            .expect("candidate includes destination")
    );
    assert!(matches!(
        test_session()
            .synchronize_managed_worktree(&managed.path, &destination)
            .expect("idempotent"),
        ManagedWorktreeSynchronization::Current
    ));
    test_session()
        .remove_temporary_workspace(folder.path(), "attempt-auto-sync", &candidate)
        .expect("cleanup");
}

#[test]
fn managed_worktree_retries_a_transient_index_lock_during_destination_sync() {
    let folder = committed_repo();
    let managed = allocate_at_head(folder.path(), "attempt-sync-lock");
    fs::write(managed.path.join("candidate.txt"), "candidate\n").expect("candidate");
    git(&managed.path, &["add", "candidate.txt"]);
    git(
        &managed.path,
        &[
            "-c",
            "user.name=Agent",
            "-c",
            "user.email=agent@example.test",
            "commit",
            "-m",
            "feat: candidate",
        ],
    );
    fs::write(folder.path().join("destination.txt"), "advanced\n").expect("destination");
    git(folder.path(), &["add", "destination.txt"]);
    git(
        folder.path(),
        &[
            "-c",
            "user.name=Other Writer",
            "-c",
            "user.email=other@example.test",
            "commit",
            "-m",
            "fix: advance destination",
        ],
    );
    let destination = test_session()
        .resolve_ref(folder.path(), "HEAD")
        .expect("destination head");
    let git_dir = test_session()
        .read()
        .required_git_path(&managed.path, &["rev-parse", "--git-dir"])
        .expect("managed git dir");
    let rebase_git_dir = git_dir.clone();
    let lock = git_dir.join("index.lock");
    fs::write(&lock, "transient writer\n").expect("index lock");
    #[expect(
        clippy::disallowed_methods,
        reason = "This transient-lock fixture owns the finite release thread and joins its result after the synchronization attempt."
    )]
    let release = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(150));
        fs::remove_file(lock).expect("release index lock");
    });

    let result = test_session()
        .synchronize_managed_worktree(&managed.path, &destination)
        .expect("sync after lock");

    release.join().expect("lock release");
    assert!(matches!(
        result,
        ManagedWorktreeSynchronization::Synchronized
    ));
    let candidate = test_session()
        .resolve_ref(&managed.path, "HEAD")
        .expect("candidate head");
    assert!(
        test_session()
            .is_ancestor(&managed.path, &destination, &candidate)
            .expect("ancestry")
    );
    assert!(!rebase_git_dir.join("rebase-merge").exists());
    assert!(!rebase_git_dir.join("rebase-apply").exists());
    test_session()
        .remove_temporary_workspace(folder.path(), "attempt-sync-lock", &candidate)
        .expect("cleanup");
}

#[test]
fn managed_worktree_preserves_a_clean_paused_rebase_until_explicit_continuation() {
    let folder = committed_repo();
    let managed = allocate_at_head(folder.path(), "attempt-incomplete-rebase");
    fs::write(managed.path.join("candidate.txt"), "candidate\n").expect("candidate");
    git(&managed.path, &["add", "candidate.txt"]);
    git(
        &managed.path,
        &[
            "-c",
            "user.name=Agent",
            "-c",
            "user.email=agent@example.test",
            "commit",
            "-m",
            "feat: candidate",
        ],
    );
    fs::write(folder.path().join("destination.txt"), "advanced\n").expect("destination");
    git(folder.path(), &["add", "destination.txt"]);
    git(
        folder.path(),
        &[
            "-c",
            "user.name=Other Writer",
            "-c",
            "user.email=other@example.test",
            "commit",
            "-m",
            "fix: advance destination",
        ],
    );
    let destination = test_session()
        .resolve_ref(folder.path(), "HEAD")
        .expect("destination head");
    let paused = Command::new("git")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .arg("-C")
        .arg(&managed.path)
        .args(["rebase", "--exec", "false", &destination])
        .output()
        .expect("start paused rebase");
    assert!(!paused.status.success());
    let git_dir = test_session()
        .read()
        .required_git_path(&managed.path, &["rev-parse", "--git-dir"])
        .expect("managed git dir");
    assert!(git_dir.join("rebase-merge").is_dir());
    let paused_head = test_session()
        .resolve_ref(&managed.path, "HEAD")
        .expect("paused head");
    assert!(
        test_session()
            .is_ancestor(&managed.path, &destination, &paused_head)
            .expect("temporary ancestry")
    );

    let result = test_session()
        .synchronize_managed_worktree(&managed.path, &destination)
        .expect("observe sync");

    assert!(matches!(
        result,
        ManagedWorktreeSynchronization::Precondition(precondition)
            if precondition.data.kind == GitPreconditionKind::WorkspaceOperationInProgress
                && matches!(
                    precondition.data.operation,
                    Some(GitWorktreeOperation::Rebase { .. })
                )
    ));
    assert!(git_dir.join("rebase-merge").exists());
    assert_eq!(exact_head(&managed.path), paused_head);
    git(&managed.path, &["rebase", "--continue"]);
    let candidate = test_session()
        .resolve_ref(&managed.path, "HEAD")
        .expect("candidate head");
    assert!(
        test_session()
            .is_ancestor(&managed.path, &destination, &candidate)
            .expect("final ancestry")
    );
    test_session()
        .remove_temporary_workspace(folder.path(), "attempt-incomplete-rebase", &candidate)
        .expect("cleanup");
}

#[test]
fn candidate_does_not_contain_destination_that_advanced_after_ready() {
    let folder = committed_repo();
    let managed = allocate_at_head(folder.path(), "attempt-ready-drift");
    fs::write(managed.path.join("change.txt"), "candidate\n").expect("candidate");
    git(&managed.path, &["add", "change.txt"]);
    git(
        &managed.path,
        &[
            "-c",
            "user.name=Agent",
            "-c",
            "user.email=agent@example.test",
            "commit",
            "-m",
            "feat: ready candidate",
        ],
    );
    let candidate = test_session()
        .resolve_ref(&managed.path, "HEAD")
        .expect("candidate head");
    fs::write(folder.path().join("destination.txt"), "after ready\n").expect("destination");
    git(folder.path(), &["add", "destination.txt"]);
    git(
        folder.path(),
        &[
            "-c",
            "user.name=Other Writer",
            "-c",
            "user.email=other@example.test",
            "commit",
            "-m",
            "fix: advance after ready",
        ],
    );
    let destination = test_session()
        .resolve_ref(folder.path(), "HEAD")
        .expect("destination head");

    assert!(
        !test_session()
            .candidate_contains_destination(&managed.path, &destination, Some(&candidate))
            .expect("candidate excludes later destination")
    );
    test_session()
        .remove_temporary_workspace(folder.path(), "attempt-ready-drift", &candidate)
        .expect("cleanup");
}

#[test]
fn managed_worktree_preserves_conflicting_destination_sync_for_agent_resolution() {
    let folder = committed_repo();
    let managed = allocate_at_head(folder.path(), "attempt-sync-conflict");
    fs::write(managed.path.join("README.md"), "candidate\n").expect("candidate");
    git(&managed.path, &["add", "README.md"]);
    git(
        &managed.path,
        &[
            "-c",
            "user.name=Agent",
            "-c",
            "user.email=agent@example.test",
            "commit",
            "-m",
            "fix: candidate",
        ],
    );
    fs::write(folder.path().join("README.md"), "destination\n").expect("destination");
    git(folder.path(), &["add", "README.md"]);
    git(
        folder.path(),
        &[
            "-c",
            "user.name=Other Writer",
            "-c",
            "user.email=other@example.test",
            "commit",
            "-m",
            "fix: conflicting destination",
        ],
    );
    let destination = test_session()
        .resolve_ref(folder.path(), "HEAD")
        .expect("destination head");

    assert!(matches!(
        test_session()
            .synchronize_managed_worktree(&managed.path, &destination)
            .expect("conflicting sync"),
        ManagedWorktreeSynchronization::Precondition(precondition)
            if precondition.data.kind == GitPreconditionKind::WorkspaceConflict
                && precondition.data.conflicts == vec![PathBuf::from("README.md")]
    ));
    assert!(
        !test_session()
            .observe(&managed.path)
            .expect("conflict preserved")
            .conflicts
            .is_empty()
    );
    assert!(matches!(
        test_session()
            .synchronize_managed_worktree(&managed.path, &destination)
            .expect("repeat conflict"),
        ManagedWorktreeSynchronization::Precondition(precondition)
            if precondition.data.kind == GitPreconditionKind::WorkspaceConflict
                && precondition.data.conflicts == vec![PathBuf::from("README.md")]
    ));
    fs::write(
        managed.path.join("README.md"),
        "resolved from description\n",
    )
    .expect("resolve");
    git(&managed.path, &["add", "README.md"]);
    git(
        &managed.path,
        &["-c", "core.editor=true", "rebase", "--continue"],
    );
    let candidate = test_session()
        .resolve_ref(&managed.path, "HEAD")
        .expect("resolved candidate");
    assert!(
        test_session()
            .is_ancestor(&managed.path, &destination, &candidate)
            .expect("ancestry")
    );
    assert!(matches!(
        test_session()
            .synchronize_managed_worktree(&managed.path, &destination)
            .expect("current after resolve"),
        ManagedWorktreeSynchronization::Current
    ));
    test_session()
        .remove_temporary_workspace(folder.path(), "attempt-sync-conflict", &candidate)
        .expect("cleanup");
}

#[test]
fn lost_commit_creation_response_reuses_original_oid() {
    use std::sync::atomic::{AtomicBool, Ordering};
    struct LoseCreatedCommit {
        native: Arc<dyn CommandExecutor>,
        first: AtomicBool,
        oid: std::sync::Mutex<Option<String>>,
    }
    impl CommandExecutor for LoseCreatedCommit {
        fn output(
            &self,
            command: Command,
            input: Option<Vec<u8>>,
            timeout: Duration,
            lease: Box<dyn Send>,
        ) -> Result<Output, ErrorInput> {
            let target = command.get_args().any(|arg| arg == "--allow-empty");
            let work = command
                .get_args()
                .skip_while(|arg| *arg != "-C")
                .nth(1)
                .map(PathBuf::from);
            let output = self.native.output(command, input, timeout, lease)?;
            if target && output.status.success() && self.first.swap(false, Ordering::SeqCst) {
                *self.oid.lock().unwrap() = Some(exact_head(&work.unwrap()));
                return Err(ErrorInput::message("injected lost commit response"));
            }
            Ok(output)
        }
    }
    let folder = committed_repo();
    let base = exact_head(folder.path());
    let managed = allocate_at_head(folder.path(), "lost-commit-response");
    fs::write(managed.path.join("README.md"), "changed\n").unwrap();
    let injected = Arc::new(LoseCreatedCommit {
        native: crate::control_plane::process::command_executor(),
        first: AtomicBool::new(true),
        oid: std::sync::Mutex::new(None),
    });
    assert!(
        test_session()
            .with_executor(injected.clone())
            .prepare_accept_commit_effect(&managed.path, &base, "fix: preserve original\n")
            .is_err()
    );
    let basis = test_session()
        .prepare_accept_commit_effect(&managed.path, &base, "fix: preserve original\n")
        .unwrap();
    let original = injected.oid.lock().unwrap().clone().unwrap();
    std::thread::sleep(Duration::from_millis(1200));
    let recovered = test_session()
        .apply_accept_commit_effect(&managed.path, &basis)
        .unwrap();
    assert_eq!(
        recovered, original,
        "recovery must reuse the original object"
    );
}

#[test]
fn fixed_commit_effect_rejects_changed_material_before_ref_write() {
    let folder = committed_repo();
    let base = exact_head(folder.path());
    let managed = allocate_at_head(folder.path(), "changed-fixed-commit");
    fs::write(managed.path.join("README.md"), "accepted\n").unwrap();
    let basis = test_session()
        .prepare_accept_commit_effect(&managed.path, &base, "fix: accepted\n")
        .unwrap();
    let restored: AcceptCommitEffect =
        serde_json::from_str(&serde_json::to_string(&basis).unwrap()).unwrap();
    assert_eq!(basis, restored);
    fs::write(
        managed.path.join("README.md"),
        "changed after preparation\n",
    )
    .unwrap();
    assert!(
        test_session()
            .apply_accept_commit_effect(&managed.path, &restored)
            .is_err()
    );
    assert_eq!(exact_head(&managed.path), base);
    assert_eq!(
        fs::read_to_string(managed.path.join("README.md")).unwrap(),
        "changed after preparation\n"
    );
}

#[test]
fn fixed_commit_effect_accepts_staged_rename_without_changing_material() {
    let folder = committed_repo();
    let base = exact_head(folder.path());
    let managed = allocate_at_head(folder.path(), "fixed-commit-rename");
    git(&managed.path, &["mv", "-f", "README.md", "Readme.md"]);
    let session = test_session();
    let basis = session
        .prepare_accept_commit_effect(&managed.path, &base, "refactor: rename\n")
        .unwrap();
    let commit = session
        .apply_accept_commit_effect(&managed.path, &basis)
        .unwrap();
    assert_eq!(commit, basis.commit);
    assert_eq!(exact_head(&managed.path), commit);
    let names = fixture_output(&managed.path, &["ls-tree", "-r", "--name-only", &commit])
        .unwrap()
        .stdout;
    assert_eq!(String::from_utf8(names).unwrap(), "Readme.md\n");
    assert_eq!(
        fs::read_to_string(managed.path.join("Readme.md")).unwrap(),
        "clean\n"
    );
    assert!(!session.observe(&managed.path).unwrap().dirty());
}

#[test]
fn fixed_commit_effect_recovers_after_ref_update_response_is_lost() {
    use std::sync::atomic::{AtomicBool, Ordering};
    struct LoseRefResponse {
        native: Arc<dyn CommandExecutor>,
        once: AtomicBool,
    }
    impl CommandExecutor for LoseRefResponse {
        fn output(
            &self,
            command: Command,
            input: Option<Vec<u8>>,
            timeout: Duration,
            lease: Box<dyn Send>,
        ) -> Result<Output, ErrorInput> {
            let update = command.get_args().any(|arg| arg == "update-ref");
            let output = self.native.output(command, input, timeout, lease)?;
            if update && output.status.success() && self.once.swap(false, Ordering::SeqCst) {
                return Err(ErrorInput::message("injected lost ref update response"));
            }
            Ok(output)
        }
    }
    let folder = committed_repo();
    let base = exact_head(folder.path());
    let managed = allocate_at_head(folder.path(), "lost-ref-response");
    fs::write(managed.path.join("README.md"), "accepted\n").unwrap();
    let session = test_session();
    let basis = session
        .prepare_accept_commit_effect(&managed.path, &base, "feat: complete\n\nbody\n")
        .unwrap();
    let injected = Arc::new(LoseRefResponse {
        native: crate::control_plane::process::command_executor(),
        once: AtomicBool::new(true),
    });
    assert!(
        session
            .with_executor(injected)
            .apply_accept_commit_effect(&managed.path, &basis)
            .is_err()
    );
    assert_eq!(exact_head(&managed.path), basis.commit);
    assert_eq!(
        session
            .apply_accept_commit_effect(&managed.path, &basis)
            .unwrap(),
        basis.commit
    );
    assert!(!session.observe(&managed.path).unwrap().dirty());
}
