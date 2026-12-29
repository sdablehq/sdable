#![cfg(test)]
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

// Both deadlines expire at the same instant. If the polling observer
// wins the select, there is no separate child timeout to preserve. For
// these two diagnostics tests let the real process timer deliver the stop.
// The real observer still records the deadline and handles the child error.
struct ProcessDeadlineFirst(Arc<dyn sdable_core::command_execution::CommandObserver>);

impl sdable_core::command_execution::CommandObserver for ProcessDeadlineFirst {
    fn observe(&self, bytes: &[u8]) -> Result<(), ErrorInput> {
        self.0.observe(bytes)
    }
    fn check(&self) -> Result<(), ErrorInput> {
        self.0.check().or_else(|error| {
            let diagnostic =
                sdable_core::error::ErrorScope::named("gitOperationFailed").capture(error.clone());
            if diagnostic.context["cleanupReason"] == "callerDeadline" {
                Ok(())
            } else {
                Err(error)
            }
        })
    }
    fn finish(&self) -> Result<(), ErrorInput> {
        self.0.finish()
    }
    fn stopped(&self, error: &ErrorInput) -> ErrorInput {
        self.0.stopped(error)
    }
}

struct StoppingExecutor {
    inner: Arc<dyn CommandExecutor>,
    deadline: std::sync::Mutex<Option<Instant>>,
    marker: PathBuf,
    release: PathBuf,
    ordinary: AtomicBool,
}
impl CommandExecutor for StoppingExecutor {
    fn output_cleanup(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        if self.ordinary.load(Ordering::Acquire) {
            let mut command = Command::new("/bin/sh");
            command
                .args([
                    "-c",
                    "echo ready > \"$1\"; while [ ! -f \"$2\" ]; do sleep 0.05; done",
                    "git-qualification",
                ])
                .arg(&self.marker)
                .arg(&self.release);
            self.inner.output_cleanup(
                command,
                input,
                timeout,
                lease,
                Arc::new(ProcessDeadlineFirst(observer)),
            )
        } else {
            self.inner
                .output_cleanup(command, input, timeout, lease, observer)
        }
    }
    fn deadline(&self) -> Option<Instant> {
        *self.deadline.lock().unwrap()
    }
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        self.inner.output(command, input, timeout, lease)
    }
    fn output_observed(
        &self,
        _: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        let mut command = Command::new("/bin/sh");
        command
            .args([
                "-c",
                "echo ready > \"$1\"; while [ ! -f \"$2\" ]; do sleep 0.05; done",
                "cleanup-stop",
            ])
            .arg(&self.marker)
            .arg(&self.release);
        self.inner.output_observed(
            command,
            input,
            timeout,
            lease,
            Arc::new(ProcessDeadlineFirst(observer)),
        )
    }
}

#[test]
fn actual_git_cleanup_keeps_observer_and_process_owner_diagnostics() {
    if crate::control_plane::process::isolated_process_test(
        "git::cleanup_integration_tests::actual_git_cleanup_keeps_observer_and_process_owner_diagnostics",
    ) {
        return;
    }
    let root = super::tests::committed_repo();
    let temp = tempfile::tempdir().unwrap();
    let marker = temp.path().join("started");
    let release = temp.path().join("release");
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::write(&self.0, "release");
            crate::control_plane::process::resume_admission();
        }
    }
    let _cleanup = Cleanup(release.clone());
    let executor = Arc::new(StoppingExecutor {
        inner: crate::control_plane::process::command_executor(),
        deadline: std::sync::Mutex::new(None),
        marker: marker.clone(),
        release: release.clone(),
        ordinary: AtomicBool::new(false),
    });
    let slot = Arc::new(std::sync::Mutex::new(None));
    let session = Git::new(executor.clone())
        .session()
        .with_cleanup_progress(slot.clone(), None);
    let commit = session.resolve_ref(root.path(), "HEAD").unwrap();
    session
        .ensure_workspace_at_commit(root.path(), "stop-probe", &commit, Some("HEAD"))
        .unwrap();
    *executor.deadline.lock().unwrap() = Some(Instant::now() + Duration::from_secs(3));
    let controller = std::thread::spawn(move || {
        let limit = Instant::now() + Duration::from_secs(2);
        while !marker.exists() {
            assert!(Instant::now() < limit);
            std::thread::sleep(Duration::from_millis(10));
        }
        crate::control_plane::process::begin_exit().unwrap();
    });
    let error = session
        .remove_temporary_workspace(root.path(), "stop-probe", &commit)
        .unwrap_err();
    controller.join().unwrap();
    let returned = sdable_core::error::ErrorScope::named("gitOperationFailed")
        .capture(ErrorInput::source(error));
    let snapshot = slot
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .snapshot()
        .unwrap()
        .failure
        .unwrap();
    assert_eq!(returned.error_id(), snapshot.error_id());
    assert_eq!(returned.context["cleanupReason"], "callerDeadline");
    assert_eq!(returned.context["cleanupStage"], "Deleting");
    assert!(
        !returned.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        returned.diagnostic_data()["handlingErrors"],
        snapshot.diagnostic_data()["handlingErrors"]
    );
    fs::write(&release, "release").unwrap();
    assert!(tauri::async_runtime::block_on(
        crate::control_plane::process::wait_for_idle(Duration::from_secs(5))
    ));
    crate::control_plane::process::resume_admission();
}

#[test]
fn ordinary_cleanup_git_command_preserves_deadline_diagnostics() {
    if crate::control_plane::process::isolated_process_test(
        "git::cleanup_integration_tests::ordinary_cleanup_git_command_preserves_deadline_diagnostics",
    ) {
        return;
    }
    let root = super::tests::committed_repo();
    let temp = tempfile::tempdir().unwrap();
    let marker = temp.path().join("started");
    let release = temp.path().join("release");
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::write(&self.0, "release");
            crate::control_plane::process::resume_admission();
        }
    }
    let _guard = Cleanup(release.clone());
    let executor = Arc::new(StoppingExecutor {
        inner: crate::control_plane::process::command_executor(),
        deadline: std::sync::Mutex::new(None),
        marker: marker.clone(),
        release: release.clone(),
        ordinary: AtomicBool::new(false),
    });
    let slot = Arc::new(std::sync::Mutex::new(None));
    let session = Git::new(executor.clone())
        .session()
        .with_cleanup_progress(slot.clone(), None);
    let commit = session.resolve_ref(root.path(), "HEAD").unwrap();
    session
        .ensure_workspace_at_commit(root.path(), "ordinary-stop", &commit, Some("HEAD"))
        .unwrap();
    executor.ordinary.store(true, Ordering::Release);
    *executor.deadline.lock().unwrap() = Some(Instant::now() + Duration::from_secs(3));
    let controller = std::thread::spawn(move || {
        let limit = Instant::now() + Duration::from_secs(2);
        while !marker.exists() {
            assert!(Instant::now() < limit);
            std::thread::sleep(Duration::from_millis(10));
        }
        crate::control_plane::process::begin_exit().unwrap();
    });
    let error = session
        .remove_temporary_workspace(root.path(), "ordinary-stop", &commit)
        .unwrap_err();
    controller.join().unwrap();
    let returned = sdable_core::error::ErrorScope::named("gitOperationFailed")
        .capture(ErrorInput::source(error));
    let snapshot = slot
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .snapshot()
        .unwrap()
        .failure
        .unwrap();
    assert_eq!(returned.error_id(), snapshot.error_id());
    assert_eq!(
        returned.diagnostic_data()["handlingErrors"],
        snapshot.diagnostic_data()["handlingErrors"]
    );
    assert!(
        !returned.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(returned.context["cleanupReason"], "callerDeadline");
    assert_eq!(returned.context["cleanupStage"], "Qualification");
    fs::write(&release, "release").unwrap();
    assert!(tauri::async_runtime::block_on(
        crate::control_plane::process::wait_for_idle(Duration::from_secs(5))
    ));
    crate::control_plane::process::resume_admission();
}

struct WorkerExecutor {
    inner: Arc<dyn CommandExecutor>,
    binary: PathBuf,
    lose_result: AtomicBool,
    inject_content: AtomicBool,
    worker_returned: AtomicBool,
    slot: Arc<std::sync::Mutex<Option<Arc<CleanupProgress>>>>,
}
impl CommandExecutor for WorkerExecutor {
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
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        if self.worker_returned.load(Ordering::Acquire) {
            let snapshot = self.slot.lock().unwrap().as_ref().unwrap().snapshot()?;
            if snapshot.stage == CleanupStage::Deleting {
                return Err(ErrorInput::message(
                    "Git validation ran while deletion phase was still active",
                ));
            }
        }
        self.inner.output(command, input, timeout, lease)
    }
    fn output_observed(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        let mut actual = Command::new(&self.binary);
        let workspace = command
            .get_envs()
            .find_map(|(key, value)| {
                (key == "SDABLE_TEST_CLEANUP_PATH")
                    .then(|| value.map(PathBuf::from))
                    .flatten()
            })
            .unwrap_or_else(|| PathBuf::from(command.get_args().nth(1).unwrap()));
        actual.args(command.get_args());
        for (key, value) in command.get_envs() {
            if let Some(value) = value {
                actual.env(key, value);
            } else {
                actual.env_remove(key);
            }
        }
        let output = self
            .inner
            .output_observed(actual, input, timeout, lease, observer)?;
        if self.inject_content.swap(false, Ordering::SeqCst) {
            fs::write(workspace.join("new-content"), "preserve").map_err(ErrorInput::source)?;
        }
        if self.lose_result.swap(false, Ordering::SeqCst) {
            return Err(ErrorInput::message("fixture lost worker result after exit"));
        }
        self.worker_returned.store(true, Ordering::Release);
        Ok(output)
    }
}

#[test]
fn observed_cleanup_recovers_after_worker_result_is_lost() {
    use std::os::unix::fs::symlink;
    let binary = std::env::var_os("SDABLE_CLEANUP_WORKER_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_exe().unwrap());
    let root = super::tests::committed_repo();
    let external = tempfile::tempdir().unwrap();
    fs::write(external.path().join("keep"), "outside").unwrap();
    let slot = Arc::new(std::sync::Mutex::new(None));
    let session = Git::new(Arc::new(WorkerExecutor {
        inner: crate::control_plane::process::command_executor(),
        binary,
        lose_result: AtomicBool::new(true),
        inject_content: AtomicBool::new(false),
        worker_returned: AtomicBool::new(false),
        slot: slot.clone(),
    }))
    .session();
    let commit = session.resolve_ref(root.path(), "HEAD").unwrap();
    let workspace = session
        .ensure_workspace_at_commit(root.path(), "cleanup-observed", &commit, Some("HEAD"))
        .unwrap();
    fs::write(workspace.path.join("additional"), "content").unwrap();
    symlink(external.path(), workspace.path.join("external-link")).unwrap();
    let basis = sdable_core::git_material::WorkspaceCleanupBasis {
        workspace_id: "cleanup-observed".into(),
        common_directory: session.git_common_directory(root.path()).unwrap(),
        commit,
    };
    let session = session.with_cleanup_progress(slot.clone(), None);
    assert!(
        session
            .remove_workspace_with_basis(root.path(), &basis)
            .is_err()
    );
    assert!(workspace.path.join(".git").is_file());
    assert_eq!(
        fs::read_to_string(external.path().join("keep")).unwrap(),
        "outside"
    );
    let first = slot.lock().unwrap().as_ref().unwrap().snapshot().unwrap();
    assert!(first.count >= 3);
    session
        .remove_workspace_with_basis(root.path(), &basis)
        .unwrap();
    assert!(!workspace.path.exists());
    session
        .verify_workspace_removed_with_basis(root.path(), &basis)
        .unwrap();
    let second = slot.lock().unwrap().as_ref().unwrap().snapshot().unwrap();
    assert_eq!(second.count, 0);
    assert_eq!(second.stage, CleanupStage::Complete);
    assert_eq!(
        fs::read_to_string(external.path().join("keep")).unwrap(),
        "outside"
    );
}

#[test]
fn new_content_after_worker_blocks_git_finalization() {
    let binary = std::env::var_os("SDABLE_CLEANUP_WORKER_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_exe().unwrap());
    let root = super::tests::committed_repo();
    let slot = Arc::new(std::sync::Mutex::new(None));
    let session = Git::new(Arc::new(WorkerExecutor {
        inner: crate::control_plane::process::command_executor(),
        binary,
        lose_result: AtomicBool::new(false),
        inject_content: AtomicBool::new(true),
        worker_returned: AtomicBool::new(false),
        slot: slot.clone(),
    }))
    .session()
    .with_cleanup_progress(slot, None);
    let commit = session.resolve_ref(root.path(), "HEAD").unwrap();
    let workspace = session
        .ensure_workspace_at_commit(root.path(), "cleanup-new-content", &commit, Some("HEAD"))
        .unwrap();
    assert!(
        session
            .remove_temporary_workspace(root.path(), "cleanup-new-content", &commit)
            .is_err()
    );
    assert_eq!(
        fs::read_to_string(workspace.path.join("new-content")).unwrap(),
        "preserve"
    );
    assert!(workspace.path.join(".git").is_file());
    assert!(
        session
            .verify_workspace_for(
                root.path(),
                "cleanup-new-content",
                WorkspaceUse::SettledMaterial
            )
            .is_ok()
    );
}
