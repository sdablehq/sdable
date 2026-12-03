use super::*;

struct ProcessLease {
    _owner: Arc<Execution>,
    exited: Arc<AtomicBool>,
    git_lease: Option<Box<dyn Send>>,
}
impl Drop for ProcessLease {
    fn drop(&mut self) {
        drop(self.git_lease.take());
        let last = self._owner.processes.fetch_sub(1, Ordering::AcqRel) == 1;
        self.exited.store(true, Ordering::Release);
        if last
            && self._owner.worker_done.load(Ordering::Acquire)
            && let Err(error) = self._owner.try_finish()
        {
            control_plane::task_supervisor::report(
                &self._owner.app,
                ErrorScope::named("acceptFailed").capture(error),
            );
        }
    }
}
pub(super) struct AcceptCommandExecutor {
    pub(super) owner: Arc<Execution>,
}

pub(super) fn executor(owner: Arc<Execution>) -> Arc<dyn CommandExecutor> {
    Arc::new(AcceptCommandExecutor { owner })
}

impl CommandExecutor for AcceptCommandExecutor {
    fn output(
        &self,
        command: std::process::Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<std::process::Output, ErrorInput> {
        self.execute(command, input, timeout, lease, None, false, false)
    }
    fn output_cleanup(
        &self,
        command: std::process::Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<std::process::Output, ErrorInput> {
        self.execute(command, input, timeout, lease, Some(observer), true, false)
    }
    fn output_observed(
        &self,
        command: std::process::Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<std::process::Output, ErrorInput> {
        self.execute(command, input, timeout, lease, Some(observer), true, true)
    }
    fn deadline(&self) -> Option<Instant> {
        self.owner.control.started.checked_add(EXECUTION_BUDGET)
    }
}
impl AcceptCommandExecutor {
    #[expect(
        clippy::disallowed_methods,
        reason = "The admitted blocking Accept worker awaits the existing owner of Child, group, readers and leases."
    )]
    fn execute(
        &self,
        command: std::process::Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        git_lease: Box<dyn Send>,
        observer: Option<Arc<dyn sdable_core::command_execution::CommandObserver>>,
        cleanup: bool,
        observe_stdout: bool,
    ) -> Result<std::process::Output, ErrorInput> {
        let owner = &self.owner;
        owner
            .control
            .check_process_start()
            .map_err(|error| owner.decorate(error))?;
        let exited = Arc::new(AtomicBool::new(false));
        owner.processes.fetch_add(1, Ordering::AcqRel);
        let lease = ProcessLease {
            _owner: Arc::clone(owner),
            exited: Arc::clone(&exited),
            git_lease: Some(git_lease),
        };
        let details = serde_json::json!({ "command": command.get_program().to_string_lossy(),
            "args": command.get_args().map(|arg| arg.to_string_lossy().into_owned()).collect::<Vec<_>>(),
            "cwd": command.get_current_dir().map(|path| path.to_string_lossy().into_owned()) });
        *owner.process.lock().map_err(|_| {
            control_plane::process::rejected_before_start(
                "acceptance process diagnostic lock poisoned".into(),
            )
        })? = Some(details);
        let registration_owner = Arc::clone(owner);
        let register = Box::new(move |pid| {
            let mut details = registration_owner
                .process
                .lock()
                .map_err(|_| "acceptance process diagnostic lock poisoned")?;
            if let Some(details) = details.as_mut() {
                details["pid"] = serde_json::json!(pid);
            }
            Ok(())
        });
        let remaining =
            timeout.min(EXECUTION_BUDGET.saturating_sub(owner.control.started.elapsed()));
        let observing = observer.is_some();
        let result = control_plane::process::wait_for_owned_output(async {
            if let Some(observer) = observer {
                control_plane::process::output_cleanup_controlled(
                    command,
                    input,
                    Instant::now(),
                    remaining,
                    Arc::clone(&owner.control.stop),
                    lease,
                    Some(register),
                    observer,
                    false,
                    observe_stdout,
                )
                .await
            } else {
                control_plane::process::output_for_acceptance(
                    command,
                    input,
                    Instant::now(),
                    remaining,
                    Arc::clone(&owner.control.stop),
                    lease,
                    register,
                )
                .await
            }
        });
        let result = if observing
            && owner.control.stop.load(Ordering::Acquire)
            && control_plane::process::observed_cancellation_signal(&result)
        {
            preserve_observed_stop(owner.check(), result)
        } else {
            result
        };
        if let Err(error) = &result {
            owner.retain_primary(error);
            if owner.control.started.elapsed() >= EXECUTION_BUDGET {
                owner.request_stop()?;
            }
        }
        let wait_limit = if cleanup && result.is_err() {
            Some(Instant::now() + STOP_BUDGET)
        } else {
            None
        };
        if !wait_process_exit(&exited, wait_limit) {
            return Err(owner.retain_stop_failure(owner.diagnostic(
                "acceptStopUnconfirmed",
                "工作区清理停止后仍未确认进程退出；原执行继续保有写入占用",
            )));
        }
        result.map_err(|error| owner.decorate(error))
    }
}

pub(super) fn preserve_observed_stop<T>(
    check: Result<(), ErrorInput>,
    result: Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    match (check, result) {
        (Err(primary), Err(secondary)) => {
            let mut error = ErrorScope::named("acceptFailed").capture(primary);
            error.handling_failed(ErrorScope::named("errorHandlingFailed").capture(secondary));
            Err(error.into())
        }
        (Err(primary), Ok(_)) => Err(primary),
        (Ok(()), result) => result,
    }
}

pub(super) fn wait_process_exit(exited: &AtomicBool, deadline: Option<Instant>) -> bool {
    while !exited.load(Ordering::Acquire) {
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}
