#![cfg(test)]
use super::tests::test_session;
use super::tests::{committed_repo, exact_head};
use super::*;
use sdable_core::error::{ErrorInput, ErrorScope};
use std::{
    process::{ExitStatus, Output},
    sync::Arc,
};

fn exit_status(code: u8) -> ExitStatus {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        ExitStatus::from_raw(i32::from(code) << 8)
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::ExitStatusExt;
        ExitStatus::from_raw(u32::from(code))
    }
}

type OutputStub =
    Arc<dyn Fn(&mut Command, Option<Vec<u8>>) -> Result<Output, ErrorInput> + Send + Sync>;
struct StubExecutor(OutputStub);
impl sdable_core::command_execution::CommandExecutor for StubExecutor {
    fn output_cleanup(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        _: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        self.output(command, input, timeout, lease)
    }
    fn output_observed(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        crate::control_plane::process::command_executor()
            .output_observed(command, input, timeout, lease, observer)
    }
    fn output(
        &self,
        mut command: Command,
        input: Option<Vec<u8>>,
        _timeout: Duration,
        _lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        (self.0)(&mut command, input)
    }
}
fn with_test_session<T>(stub: OutputStub, observe: impl FnOnce(&GitSession) -> T) -> T {
    let git = test_session().with_executor(Arc::new(StubExecutor(stub)));
    observe(&git)
}

#[test]
fn git_cleanup_commands_use_cleanup_executor() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Routes {
        ordinary: AtomicUsize,
        cleanup: AtomicUsize,
    }
    impl sdable_core::command_execution::CommandExecutor for Routes {
        fn output(
            &self,
            mut command: Command,
            _: Option<Vec<u8>>,
            _: Duration,
            _: Box<dyn Send>,
        ) -> Result<Output, ErrorInput> {
            self.ordinary.fetch_add(1, Ordering::SeqCst);
            command.output().map_err(ErrorInput::from)
        }
        fn output_cleanup(
            &self,
            mut command: Command,
            _: Option<Vec<u8>>,
            _: Duration,
            _: Box<dyn Send>,
            _: Arc<dyn sdable_core::command_execution::CommandObserver>,
        ) -> Result<Output, ErrorInput> {
            self.cleanup.fetch_add(1, Ordering::SeqCst);
            command.output().map_err(ErrorInput::from)
        }
    }
    let repo = committed_repo();
    let routes = Arc::new(Routes {
        ordinary: AtomicUsize::new(0),
        cleanup: AtomicUsize::new(0),
    });
    let session = test_session().with_executor(routes.clone());
    let mut operation = session.read();
    operation
        .git_configuration_output(repo.path(), &["--version"])
        .unwrap();
    assert_eq!(routes.ordinary.load(Ordering::SeqCst), 1);
    let now = Instant::now();
    operation.cleanup_progress =
        Some(CleanupProgress::new(now, now + Duration::from_secs(600), false, None).unwrap());
    operation
        .git_configuration_output(repo.path(), &["--version"])
        .unwrap();
    assert_eq!(routes.cleanup.load(Ordering::SeqCst), 1);
    assert_eq!(routes.ordinary.load(Ordering::SeqCst), 1);
}

fn arguments(command: &Command) -> Vec<String> {
    command
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

fn identity_query(args: &[String]) -> bool {
    args.windows(2).any(|pair| pair == ["rev-parse", "HEAD"])
        || args.iter().any(|arg| arg == "--porcelain=v2")
}

fn source_failure() -> sdable_core::error::ScopedError {
    ErrorScope::named("inspect_project_git")
        .source(std::io::Error::from(std::io::ErrorKind::WouldBlock))
}

fn assert_source(error: GitMaterialError, source: &sdable_core::error::ScopedError) {
    let input = ErrorInput::source(error);
    assert!(input.find_source::<std::io::Error>().is_some());
    let consumed = ErrorScope::named("agentToolFailed").capture(input);
    assert_eq!(consumed.code, source.code);
    assert_eq!(consumed.error_id(), source.error_id());
}

#[test]
fn observation_failure_is_not_an_unborn_repository() {
    let repo = committed_repo();
    let source = source_failure();
    let returned = source.clone();
    let executor: OutputStub = Arc::new(move |command, _| {
        if identity_query(&arguments(command)) {
            return Err(returned.clone().into());
        }
        command.output().map_err(ErrorInput::from)
    });
    let result = with_test_session(executor, |git| git.observe(repo.path()));
    assert_source(
        result.expect_err("failed query must not produce a Git observation"),
        &source,
    );
}

#[test]
fn allocation_and_reuse_preserve_the_query_failure_and_material() {
    for reuse in [false, true] {
        let repo = committed_repo();
        let head = exact_head(repo.path());
        let id = "query-failure";
        let path = workspace_path(repo.path(), id).unwrap();
        if reuse {
            test_session()
                .ensure_workspace_at_commit(repo.path(), id, &head, None)
                .unwrap();
        }
        let source = source_failure();
        let returned = source.clone();
        let target = PathBuf::from(".sdable/worktree").join(id);
        let executor: OutputStub = Arc::new(move |command, _| {
            let args = arguments(command);
            if args
                .windows(2)
                .any(|pair| pair[0] == "-C" && Path::new(&pair[1]).ends_with(&target))
                && identity_query(&args)
            {
                return Err(returned.clone().into());
            }
            command.output().map_err(ErrorInput::from)
        });
        let error = with_test_session(executor, |git| {
            git.ensure_workspace_at_commit(repo.path(), id, &head, None)
        })
        .expect_err("query failure");
        assert_source(error, &source);
        assert!(
            path.join("README.md").exists(),
            "failed read must retain owned material"
        );
        assert_eq!(exact_head(repo.path()), head);
    }
}

#[test]
fn symbolic_ref_failure_cannot_authorize_cleanup() {
    let repo = committed_repo();
    let head = exact_head(repo.path());
    let workspace = test_session()
        .ensure_workspace_at_commit(repo.path(), "cleanup-read", &head, None)
        .unwrap();
    let source = source_failure();
    let returned = source.clone();
    let executor: OutputStub = Arc::new(move |command, _| {
        if arguments(command).iter().any(|arg| arg == "symbolic-ref") {
            return Err(returned.clone().into());
        }
        command.output().map_err(ErrorInput::from)
    });
    let error = with_test_session(executor, |git| {
        git.remove_temporary_workspace(repo.path(), "cleanup-read", &head)
    })
    .expect_err("branch read failure must stop cleanup");
    assert_source(error, &source);
    assert!(workspace.path.exists());
}

#[test]
fn unreadable_or_missing_required_identity_is_not_a_successful_fact() {
    for bytes in [Vec::new(), b"not-a-commit\n".to_vec(), vec![0xff]] {
        let repo = committed_repo();
        let executor: OutputStub = Arc::new(move |command, _| {
            if identity_query(&arguments(command)) {
                return Ok(Output {
                    status: exit_status(0),
                    stdout: bytes.clone(),
                    stderr: Vec::new(),
                });
            }
            command.output().map_err(ErrorInput::from)
        });
        assert!(
            with_test_session(executor, |git| git.observe(repo.path())).is_err(),
            "required identity must be parsed"
        );
    }
}

#[test]
fn nonzero_exit_remains_a_command_failure_with_its_diagnostic() {
    let repo = committed_repo();
    let executor: OutputStub = Arc::new(move |command, _| {
        if identity_query(&arguments(command)) {
            return Ok(Output {
                status: exit_status(128),
                stdout: Vec::new(),
                stderr: b"controlled Git execution failure".to_vec(),
            });
        }
        command.output().map_err(ErrorInput::from)
    });
    let error = with_test_session(executor, |git| git.observe(repo.path())).unwrap_err();
    assert!(
        matches!(error.root_failure(), GitMaterialError::CommandFailed(message) if message == "controlled Git execution failure")
    );
}

#[test]
fn orphan_branch_lookup_failure_does_not_allocate_around_the_missing_fact() {
    let repo = committed_repo();
    let head = exact_head(repo.path());
    let id = "orphan-query";
    let branch_ref = format!("refs/heads/{}", workspace_branch(id).unwrap());
    let source = source_failure();
    let returned = source.clone();
    let executor: OutputStub = Arc::new(move |command, _| {
        if arguments(command).iter().any(|arg| arg == &branch_ref) {
            return Err(returned.clone().into());
        }
        command.output().map_err(ErrorInput::from)
    });
    let error = with_test_session(executor, |git| {
        git.ensure_workspace_at_commit(repo.path(), id, &head, None)
    })
    .expect_err("unreadable branch is not an absent branch");
    assert_source(error, &source);
    assert!(!workspace_path(repo.path(), id).unwrap().exists());
}

#[test]
fn temporary_cleanup_retains_a_failed_read_and_can_retry_the_same_owner() {
    let repo = committed_repo();
    let head = exact_head(repo.path());
    let id = "temporary-query";
    let workspace = test_session()
        .ensure_workspace_at_commit(repo.path(), id, &head, None)
        .unwrap();
    let source = source_failure();
    let returned = source.clone();
    let target = workspace.path.to_string_lossy().into_owned();
    let executor: OutputStub = Arc::new(move |command, _| {
        let args = arguments(command);
        if args.iter().any(|arg| arg == &target) && identity_query(&args) {
            return Err(returned.clone().into());
        }
        command.output().map_err(ErrorInput::from)
    });
    let error = with_test_session(executor, |git| {
        git.remove_temporary_workspace(repo.path(), id, &head)
    })
    .unwrap_err();
    assert_source(error, &source);
    assert!(workspace.path.exists());
    test_session()
        .remove_temporary_workspace(repo.path(), id, &head)
        .unwrap();
    test_session()
        .remove_temporary_workspace(repo.path(), id, &head)
        .unwrap();
    assert!(!workspace.path.exists());
}

#[test]
fn real_git_distinguishes_unborn_detached_and_rename_paths() {
    use super::tests::git;
    let unborn = tempfile::tempdir().unwrap();
    git(unborn.path(), &["init", "-b", "main"]);
    let observation = test_session().observe(unborn.path()).unwrap();
    assert!(observation.is_unborn());
    assert_eq!(observation.branch.as_deref(), Some("main"));
    assert_eq!(
        test_session()
            .resolve_ref_or_unborn(unborn.path(), "main")
            .unwrap(),
        UNBORN_HEAD
    );

    let repo = committed_repo();
    let head = exact_head(repo.path());
    git(repo.path(), &["checkout", "--detach", &head]);
    let detached = test_session().observe(repo.path()).unwrap();
    assert_eq!(detached.head.as_deref(), Some(head.as_str()));
    assert_eq!(detached.branch, None);
    assert!(!detached.is_unborn());

    let renamed = "new name\nwith newline.md";
    git(repo.path(), &["mv", "README.md", renamed]);
    fs::write(repo.path().join("untracked file\nnext"), "new").unwrap();
    fs::create_dir_all(repo.path().join(".sdable")).unwrap();
    fs::write(repo.path().join(".sdable/owned"), "excluded").unwrap();
    let observation = test_session().observe(repo.path()).unwrap();
    assert_eq!(observation.tracked_changes, [PathBuf::from(renamed)]);
    assert_eq!(
        observation.untracked,
        [PathBuf::from("untracked file\nnext")]
    );
    assert!(observation.conflicts.is_empty());
}

#[test]
fn copy_and_rename_records_keep_nul_pairs_and_exclude_only_owned_targets() {
    let repo = committed_repo();
    let oid = exact_head(repo.path());
    let status = format!(
        "# branch.oid {oid}\0# branch.head main\0# future.header ignored\0\
         2 R. N... 100644 100644 100644 {oid} {oid} R100 .sdable/owned\0old-owned-path\0\
         2 C. N... 100644 100644 100644 {oid} {oid} C100 copy target\nnext\0original\nname\0\
         u AA N... 100644 100644 100644 100644 {oid} {oid} {oid} conflict\0\
         ? .sdable-other\0? visible after pair\0"
    )
    .into_bytes();
    let executor: OutputStub = Arc::new(move |command, _| {
        if identity_query(&arguments(command)) {
            return Ok(Output {
                status: exit_status(0),
                stdout: status.clone(),
                stderr: Vec::new(),
            });
        }
        command.output().map_err(ErrorInput::from)
    });
    let observation = with_test_session(executor, |git| git.observe(repo.path())).unwrap();
    assert_eq!(
        observation.tracked_changes,
        [
            PathBuf::from("conflict"),
            PathBuf::from("copy target\nnext")
        ]
    );
    assert_eq!(observation.conflicts, [PathBuf::from("conflict")]);
    assert_eq!(
        observation.untracked,
        [
            PathBuf::from(".sdable-other"),
            PathBuf::from("visible after pair")
        ]
    );
}

#[test]
fn malformed_branch_headers_and_truncated_rename_are_read_failures() {
    let repo = committed_repo();
    let oid = exact_head(repo.path());
    let headers = format!("# branch.oid {oid}\0# branch.head main\0");
    for status in [
        format!("# branch.head main\0"),
        format!("# branch.oid (initial)\0# branch.head (detached)\0"),
        format!("{headers}# branch.head other\0"),
        format!("{headers}1 M.\0"),
        format!("{headers}2 R. N... 100644 100644 100644 {oid} {oid} R100 target\0"),
    ] {
        let executor: OutputStub = Arc::new(move |command, _| {
            if identity_query(&arguments(command)) {
                return Ok(Output {
                    status: exit_status(0),
                    stdout: status.as_bytes().to_vec(),
                    stderr: Vec::new(),
                });
            }
            command.output().map_err(ErrorInput::from)
        });
        let error = with_test_session(executor, |git| git.observe(repo.path())).unwrap_err();
        assert!(matches!(
            error.root_failure(),
            GitMaterialError::ReadFailed(_)
        ));
    }
}

#[test]
fn symbolic_ref_distinguishes_detached_from_execution_and_parse_errors() {
    let repo = committed_repo();
    for (code, stdout, detached) in [
        (1, "", true),
        (128, "", false),
        (0, "", false),
        (0, "main\nother", false),
    ] {
        let executor: OutputStub = Arc::new(move |command, _| {
            if arguments(command).iter().any(|arg| arg == "symbolic-ref") {
                return Ok(Output {
                    status: exit_status(code),
                    stdout: stdout.as_bytes().to_vec(),
                    stderr: b"controlled symbolic-ref result".to_vec(),
                });
            }
            command.output().map_err(ErrorInput::from)
        });
        let result = with_test_session(executor, |git| {
            git.read().symbolic_branch(repo.path(), true)
        });
        if detached {
            assert_eq!(result.unwrap(), None);
        } else {
            assert!(result.is_err());
        }
    }
}

#[test]
fn common_directory_read_failure_preserves_existing_work_and_reuse_identity() {
    let repo = committed_repo();
    let head = exact_head(repo.path());
    let id = "common-query";
    let workspace = test_session()
        .ensure_workspace_at_commit(repo.path(), id, &head, None)
        .unwrap();
    let marker = workspace.path.join("unfinished-material");
    fs::write(&marker, "retain this work").unwrap();
    let source = source_failure();
    let returned = source.clone();
    let executor: OutputStub = Arc::new(move |command, _| {
        if arguments(command)
            .iter()
            .any(|arg| arg == "--git-common-dir")
        {
            return Err(returned.clone().into());
        }
        command.output().map_err(ErrorInput::from)
    });
    let error = with_test_session(executor, |git| {
        git.ensure_workspace_at_commit(repo.path(), id, &head, None)
    })
    .unwrap_err();
    assert_source(error, &source);
    assert_eq!(fs::read_to_string(&marker).unwrap(), "retain this work");
    assert_eq!(
        test_session()
            .ensure_workspace_at_commit(repo.path(), id, &head, None)
            .unwrap(),
        workspace
    );
    assert_eq!(fs::read_to_string(marker).unwrap(), "retain this work");
}

#[test]
fn cleanup_branch_read_failure_retains_the_remaining_branch_for_exact_retry() {
    let repo = committed_repo();
    let head = exact_head(repo.path());
    let id = "remaining-branch";
    let workspace = test_session()
        .ensure_workspace_at_commit(repo.path(), id, &head, None)
        .unwrap();
    let reference = format!("refs/heads/{}", workspace.branch);
    let failing_ref = reference.clone();
    let source = source_failure();
    let returned = source.clone();
    let removed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let executor: OutputStub = Arc::new(move |command, _| {
        let args = arguments(command);
        if removed.load(std::sync::atomic::Ordering::SeqCst)
            && args.iter().any(|arg| arg == "for-each-ref")
            && args.iter().any(|arg| arg == &failing_ref)
        {
            return Err(returned.clone().into());
        }
        let output = command.output().map_err(ErrorInput::from)?;
        if args.windows(2).any(|pair| pair == ["worktree", "remove"]) && output.status.success() {
            removed.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        Ok(output)
    });
    let error = with_test_session(executor, |git| {
        git.remove_temporary_workspace(repo.path(), id, &head)
    })
    .unwrap_err();
    assert_source(error, &source);
    assert!(!workspace.path.exists());
    assert_eq!(
        test_session().resolve_ref(repo.path(), &reference).unwrap(),
        head
    );
    test_session()
        .remove_temporary_workspace(repo.path(), id, &head)
        .unwrap();
    assert!(
        test_session()
            .read()
            .branch_head(repo.path(), &reference)
            .unwrap()
            .is_none()
    );
}

#[test]
fn malformed_worktree_listing_is_not_a_registration_mismatch() {
    let repo = committed_repo();
    let head = exact_head(repo.path());
    let id = "listing-query";
    let workspace = test_session()
        .ensure_workspace_at_commit(repo.path(), id, &head, None)
        .unwrap();
    for stdout in [
        Vec::new(),
        b"worktree /unknown\0\0".to_vec(),
        b"worktree /unknown\0HEAD invalid\0\0".to_vec(),
        format!("worktree /unknown\0HEAD {head}\0\0").into_bytes(),
        format!("worktree /unknown\0HEAD {head}\0branch refs/heads/main\0detached\0\0")
            .into_bytes(),
    ] {
        let executor: OutputStub = Arc::new(move |command, _| {
            let args = arguments(command);
            if args.windows(2).any(|pair| pair == ["worktree", "list"]) {
                return Ok(Output {
                    status: exit_status(0),
                    stdout: stdout.clone(),
                    stderr: Vec::new(),
                });
            }
            command.output().map_err(ErrorInput::from)
        });
        let error = with_test_session(Arc::clone(&executor), |git| {
            git.verify_workspace(repo.path(), id)
        })
        .unwrap_err();
        assert!(
            matches!(error.root_failure(), GitMaterialError::ReadFailed(_)),
            "a missing required listing is not proof of missing registration: {error}"
        );
        let cleanup = with_test_session(executor, |git| {
            git.remove_temporary_workspace(repo.path(), id, &head)
        })
        .unwrap_err();
        assert!(matches!(
            cleanup.root_failure(),
            GitMaterialError::ReadFailed(_)
        ));
        assert!(workspace.path.exists());
    }
}

#[test]
fn worktree_listing_preserves_explicit_branch_detached_bare_and_unborn_facts() {
    let source = committed_repo();
    let oid = "a".repeat(40);
    for (fields, branch, head) in [
        (
            format!("HEAD {oid}\0branch refs/heads/main\0"),
            Some("refs/heads/main"),
            Some(oid.as_str()),
        ),
        (format!("HEAD {oid}\0detached\0"), None, Some(oid.as_str())),
        ("bare\0".to_owned(), None, None),
        (
            format!("HEAD {}\0branch refs/heads/new\0", "0".repeat(40)),
            Some("refs/heads/new"),
            None,
        ),
    ] {
        let stdout = format!("worktree /material\0{fields}\0").into_bytes();
        let executor: OutputStub = Arc::new(move |command, _| {
            if arguments(command)
                .windows(2)
                .any(|pair| pair == ["worktree", "list"])
            {
                return Ok(Output {
                    status: exit_status(0),
                    stdout: stdout.clone(),
                    stderr: Vec::new(),
                });
            }
            command.output().map_err(ErrorInput::from)
        });
        let entries = with_test_session(executor, |git| {
            git.read().worktree_registrations(source.path())
        })
        .unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].branch.as_deref(), branch);
        assert_eq!(entries[0].head.as_deref(), head);
    }
}

#[test]
fn cleanup_compare_and_delete_preserves_an_external_ref_update() {
    let repo = committed_repo();
    let original = exact_head(repo.path());
    let id = "cleanup-cas";
    let workspace = test_session()
        .ensure_workspace_at_commit(repo.path(), id, &original, None)
        .unwrap();
    super::tests::fixture_output(
        repo.path(),
        &[
            "-c",
            "user.name=Cleanup Test",
            "-c",
            "user.email=cleanup@example.test",
            "commit",
            "--allow-empty",
            "-m",
            "external commit",
        ],
    )
    .unwrap();
    let changed = exact_head(repo.path());
    let reference = format!("refs/heads/{}", workspace.branch);
    let mutation_source = repo.path().to_path_buf();
    let mutation_ref = reference.clone();
    let mutation_oid = changed.clone();
    let old_oid = original.clone();
    let changed_once = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let fired = Arc::clone(&changed_once);
    let executor: OutputStub = Arc::new(move |command, _| {
        let args = arguments(command);
        if args.iter().any(|arg| arg == "update-ref")
            && args.iter().any(|arg| arg == "-d")
            && !fired.swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            super::tests::fixture_output(
                &mutation_source,
                &["update-ref", &mutation_ref, &mutation_oid, &old_oid],
            )?;
        }
        command.output().map_err(ErrorInput::from)
    });
    let error = with_test_session(executor, |git| {
        git.remove_temporary_workspace(repo.path(), id, &original)
    })
    .unwrap_err();
    assert!(changed_once.load(std::sync::atomic::Ordering::SeqCst));
    assert!(matches!(
        error.root_failure(),
        GitMaterialError::CommandFailed(_)
    ));
    assert!(!workspace.path.exists());
    assert!(
        test_session()
            .read()
            .registration(repo.path(), &workspace.path)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        test_session().resolve_ref(repo.path(), &reference).unwrap(),
        changed
    );
    assert!(
        test_session()
            .remove_temporary_workspace(repo.path(), id, &original)
            .is_err()
    );
    assert_eq!(
        test_session().resolve_ref(repo.path(), &reference).unwrap(),
        changed
    );
}
