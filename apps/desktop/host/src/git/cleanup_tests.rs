#![cfg(test)]
use super::tests::{fixture_output, test_session};
use super::*;

fn repository() -> tempfile::TempDir {
    let directory = tempfile::tempdir().expect("repository directory");
    fixture_output(directory.path(), &["init"]).expect("initialize repository");
    fixture_output(
        directory.path(),
        &[
            "-c",
            "user.name=SDable Test",
            "-c",
            "user.email=sdable@example.test",
            "commit",
            "--allow-empty",
            "-m",
            "initial",
        ],
    )
    .expect("initial commit");
    directory
}

fn allocate(source: &Path, id: &str) -> ManagedWorktree {
    let head = test_session()
        .resolve_ref(source, "HEAD")
        .expect("source HEAD");
    test_session()
        .allocate_worktree_at_commit(source, id, &head, None)
        .expect("allocate workspace")
}

#[test]
fn cleanup_accepts_allocated_identity_and_retries_absence() {
    let source = repository();
    let allocated = allocate(source.path(), "cleanup-allocated");
    let head = allocated.head.as_deref().unwrap();
    test_session()
        .remove_temporary_workspace(source.path(), "cleanup-allocated", head)
        .expect("cleanup");
    test_session()
        .remove_temporary_workspace(source.path(), "cleanup-allocated", head)
        .expect("repeat cleanup");
    fs::remove_dir(source.path().join(".sdable/worktree")).unwrap();
    fs::remove_dir(source.path().join(".sdable")).unwrap();
    test_session()
        .remove_temporary_workspace(source.path(), "cleanup-allocated", head)
        .expect("retry missing ancestry");
}

#[cfg(unix)]
#[test]
fn cleanup_resolves_source_alias_to_the_same_owner() {
    let source = repository();
    let aliases = tempfile::tempdir().unwrap();
    let alias = aliases.path().join("source");
    std::os::unix::fs::symlink(source.path(), &alias).unwrap();
    let allocated = allocate(&alias, "cleanup-alias");
    let head = allocated.head.as_deref().unwrap();
    test_session()
        .remove_temporary_workspace(&alias, "cleanup-alias", head)
        .unwrap();
    test_session()
        .remove_temporary_workspace(source.path(), "cleanup-alias", head)
        .unwrap();
    assert!(!allocated.path.exists());
}

#[test]
fn cleanup_identity_cannot_name_root_external_or_nested_paths() {
    let source = repository();
    let allocated = allocate(source.path(), "cleanup-kept");
    let outside = source.path().join("outside");
    fs::write(&outside, "human material").unwrap();
    for id in ["", ".", "..", "../outside", "/outside", "nested/workspace"] {
        let error = test_session()
            .remove_temporary_workspace(source.path(), id, allocated.head.as_deref().unwrap())
            .unwrap_err();
        assert!(matches!(
            error.root_failure(),
            GitMaterialError::InvalidAttemptId(_)
        ));
    }
    assert_eq!(fs::read_to_string(outside).unwrap(), "human material");
    test_session()
        .verify_workspace(source.path(), "cleanup-kept")
        .unwrap();
}

#[cfg(unix)]
#[test]
fn cleanup_refuses_redirected_management_boundaries_and_target() {
    use std::os::unix::fs::symlink;
    for boundary in [".sdable", ".sdable/worktree", ".sdable/worktree/redirected"] {
        let source = repository();
        let head = test_session().resolve_ref(source.path(), "HEAD").unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("keep.txt"), "human material").unwrap();
        let redirected = source.path().join(boundary);
        fs::create_dir_all(redirected.parent().unwrap()).unwrap();
        symlink(outside.path(), &redirected).unwrap();
        assert!(
            test_session()
                .remove_temporary_workspace(source.path(), "redirected", &head)
                .is_err()
        );
        assert_eq!(
            fs::read_to_string(outside.path().join("keep.txt")).unwrap(),
            "human material"
        );
        assert!(
            fs::symlink_metadata(&redirected)
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }
}

#[test]
fn cleanup_preserves_the_native_io_cause_when_path_resolution_fails() {
    let source = repository();
    let head = test_session().resolve_ref(source.path(), "HEAD").unwrap();
    fs::create_dir(source.path().join(".sdable")).unwrap();
    let blocker = source.path().join(".sdable/worktree");
    fs::write(&blocker, "file boundary").unwrap();
    let error = test_session()
        .remove_temporary_workspace(source.path(), "workspace", &head)
        .unwrap_err();
    assert!(matches!(
        error.root_failure(),
        GitMaterialError::ReadFailed(_)
    ));
    assert!(
        ErrorInput::source(error)
            .find_source::<std::io::Error>()
            .is_some()
    );
    assert_eq!(fs::read_to_string(blocker).unwrap(), "file boundary");
}

struct CallerDeadline {
    inner: Arc<dyn CommandExecutor>,
    deadline: Instant,
}
impl CommandExecutor for CallerDeadline {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        self.inner.output(command, input, timeout, lease)
    }
    fn output_cleanup(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        self.inner
            .output_cleanup(command, input, timeout, lease, observer)
    }
    fn deadline(&self) -> Option<Instant> {
        Some(self.deadline)
    }
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Finite competing writers are released and joined within this test."
)]
fn queued_cleanup_preserves_holder_when_caller_or_total_deadline_expires() {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    };
    for caller in [true, false] {
        let source = repository();
        let host = Git::new(crate::control_plane::process::command_executor());
        let git = host.session();
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let holder_git = git.with_business_scope(
            "holder-project".to_owned().into(),
            Some("holder-change".to_owned().into()),
        );
        let path = source.path().to_owned();
        let holder = std::thread::spawn(move || {
            holder_git.with_workspace_write(
                &path,
                ReceiptOwner {
                    project_id: "holder-project".to_owned().into(),
                    command_id: "held-cleanup-deadline".into(),
                },
                |_| {
                    entered_tx.send(()).unwrap();
                    release_rx.recv_timeout(Duration::from_secs(15)).unwrap();
                    Ok(())
                },
            )
        });
        entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let (notice_tx, notice_rx) = mpsc::channel();
        host.observe_write_waits(Arc::new(move |notice| {
            let _ = notice_tx.send(notice);
        }))
        .unwrap();
        let now = Instant::now();
        let waiter = if caller {
            git.with_executor(Arc::new(CallerDeadline {
                inner: git.executor.clone(),
                deadline: now + Duration::from_millis(700),
            }))
        } else {
            git.with_cleanup_started(now - Duration::from_millis(599_300))
        };
        let effect = AtomicBool::new(false);
        let result = waiter.with_workspace_cleanup(source.path(), |_| {
            effect.store(true, Ordering::SeqCst);
            Ok(())
        });
        let error = sdable_core::error::ErrorScope::named("gitOperationFailed")
            .capture(result.unwrap_err());
        assert_eq!(
            error.context["cleanupReason"],
            if caller {
                "callerDeadline"
            } else {
                "cleanupDeadline"
            }
        );
        let wait = &error.context["gitWriteWait"];
        let notice = notice_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(wait["owner"], notice["gitWriteWait"]["owner"]);
        assert_eq!(wait["projectId"], "holder-project");
        assert_eq!(wait["changeId"], "holder-change");
        assert_eq!(wait["operation"], "workspaceWrite");
        assert_eq!(wait["scope"], notice["gitWriteWait"]["scope"]);
        assert_eq!(wait["queuePosition"], 1);
        assert_eq!(wait["reason"], "deadline");
        assert_eq!(wait["deadlineMs"], 0);
        assert!(wait["heldForMs"].as_u64().unwrap() > 0);
        assert!(wait["deadlineAtUnixMs"].as_u64().is_some());
        assert!(!effect.load(Ordering::SeqCst));
        assert!(
            !holder.is_finished(),
            "timeout must not release the actual holder"
        );
        release_tx.send(()).unwrap();
        holder.join().unwrap().unwrap();
        git.with_workspace_cleanup(source.path(), |_| Ok(()))
            .unwrap();
        println!(
            "caller={caller}: retained deadline and actual holder, no cleanup effect, subsequent cleanup admitted; context={}",
            error.context
        );
    }
}
