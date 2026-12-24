use super::*;
use crate::{control_plane::process as host_process, resource_owner};
use sdable_core::command_execution::CommandExecutor;
use std::{
    fs::{File, OpenOptions},
    io::Write,
    process::{Command, Output},
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

const SETTLEMENT_BUDGET: Duration = Duration::from_secs(2);
#[cfg(unix)]
const GATE: &str = r#"IFS= read -r decision && [ "$decision" = GO ] || exit 125
cd -- "$1" || exit 126
shift
sdable_input=$1
sdable_stdout=$2
sdable_stderr=$3
shift 3
exec "$@" < "$sdable_input" > "$sdable_stdout" 2> "$sdable_stderr""#;

#[cfg(unix)]
const OBSERVED_GATE: &str = r#"IFS= read -r decision && [ "$decision" = GO ] || exit 125
cd -- "$1" || exit 126
shift
sdable_input=$1
sdable_stderr=$3
shift 3
exec "$@" < "$sdable_input" 2> "$sdable_stderr""#;

struct DefinitionCommandExecutor {
    execution: Arc<Execution>,
    cleanup: bool,
}

pub(super) fn executor(execution: Arc<Execution>) -> Arc<dyn CommandExecutor> {
    Arc::new(DefinitionCommandExecutor {
        execution,
        cleanup: false,
    })
}

pub(super) fn cleanup_executor(execution: Arc<Execution>) -> Arc<dyn CommandExecutor> {
    Arc::new(DefinitionCommandExecutor {
        execution,
        cleanup: true,
    })
}

impl CommandExecutor for DefinitionCommandExecutor {
    fn output_observed(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        let result = execute(
            &self.execution,
            command,
            input,
            timeout,
            lease,
            self.cleanup,
            Some(observer),
            true,
        );
        if let Err(error) = &result {
            self.execution.retain_command_failure(error.clone());
        }
        result
    }
    fn output_cleanup(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        let result = execute(
            &self.execution,
            command,
            input,
            timeout,
            lease,
            self.cleanup,
            Some(observer),
            false,
        );
        if let Err(error) = &result {
            self.execution.retain_command_failure(error.clone());
        }
        result
    }
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        let result = execute(
            &self.execution,
            command,
            input,
            timeout,
            lease,
            self.cleanup,
            None,
            false,
        );
        if let Err(error) = &result {
            self.execution.retain_command_failure(error.clone());
        }
        result
    }
}

struct CommandLease {
    use_lease: Option<use_lease::UseLease>,
    execution: Arc<Execution>,
    _caller: Box<dyn Send>,
    purpose: &'static str,
}

impl Drop for CommandLease {
    fn drop(&mut self) {
        if let Some(lease) = self.use_lease.take() {
            if let Err(error) = lease.release() {
                self.execution
                    .retain_command_failure(self.execution.resource_failure(
                        error,
                        "hostReferenceClose",
                        self.purpose,
                    ));
            }
        }
    }
}

#[cfg(unix)]
fn capture(path: &Path) -> Result<File, ErrorInput> {
    if fs::symlink_metadata(path)
        .is_ok_and(|metadata| !metadata.is_file() || metadata.file_type().is_symlink())
    {
        return Err(failure(format!(
            "Definition command capture is not a regular file: {}",
            path.display()
        )));
    }
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW).mode(0o600);
    }
    options.open(path).map_err(ErrorInput::from)
}

fn execute(
    execution: &Arc<Execution>,
    command: Command,
    input: Option<Vec<u8>>,
    budget: Duration,
    caller: Box<dyn Send>,
    cleanup_command: bool,
    observer: Option<Arc<dyn sdable_core::command_execution::CommandObserver>>,
    observe_stdout: bool,
) -> Result<Output, ErrorInput> {
    let deadline = Instant::now() + budget;
    let purpose = command_purpose(&command);
    let acquire = || {
        use_lease::UseLease::acquire_until(
            &execution.scope,
            false,
            deadline.min(Instant::now() + SETTLEMENT_BUDGET),
        )
        .map_err(|error| execution.resource_failure(error, "commandAcquire", purpose))
    };
    let lease = if cleanup_command {
        acquire()?
    } else {
        let mut repo = sdable_core::session::DefinitionPlanRepository::open(
            &execution.database_path,
            &execution.project_id,
        )
        .map_err(ErrorInput::source)?;
        let record = execution.snapshot()?;
        repo.with_active_material_generation(&record.owner, &record.generation, |_| acquire())?
    };
    if execution.closing.load(Ordering::SeqCst) && !cleanup_command {
        return Err(execution.resource_failure(
            failure("Definition generation is closing"),
            "commandAdmission",
            purpose,
        ));
    }
    let result = cleanup::settle_released(execution)
        .and_then(|()| {
            execute_leased(
                execution,
                command,
                input,
                deadline,
                lease,
                caller,
                observer,
                observe_stdout,
                cleanup_command,
            )
        })
        .map_err(|error| execution.resource_failure(error, "commandExecution", purpose));
    let direct_exit = result.as_ref().ok().map(|output| output.status.to_string());
    let settlement = (|| {
        let proof = use_lease::UseLease::acquire_until(
            &execution.scope,
            true,
            deadline.min(Instant::now() + SETTLEMENT_BUDGET),
        )
        .map_err(|error| {
            let mut error = ErrorScope::named("defineChangeFailed")
                .capture(execution.resource_failure(error, "verifyUseRelease", purpose));
            error.context["directChildExit"] = serde_json::json!(direct_exit);
            error.context["useReleaseProven"] = serde_json::json!(false);
            ErrorInput::from(error)
        })?;
        let observed = cleanup::settle_released(execution)
            .map_err(|error| execution.resource_failure(error, "settleReleasedOwner", purpose));
        let release = proof
            .release()
            .map_err(|error| execution.resource_failure(error, "releaseProofClose", purpose));
        match (observed, release) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(error), Ok(())) | (Ok(()), Err(error)) => Err(error),
            (Err(primary), Err(error)) => Err(with_cleanup(primary, error)),
        }
    })();
    match (result, settlement) {
        #[cfg(windows)]
        (Ok(status), Ok(())) => Ok(status),
        #[cfg(unix)]
        (Ok(status), Ok(())) => {
            let read = |name| {
                fs::read(execution.scope.io.join(name)).map_err(|error| {
                    execution.resource_failure(error.into(), "captureRead", purpose)
                })
            };
            Ok(Output {
                status: status.status,
                stdout: read("stdout")?,
                stderr: read("stderr")?,
            })
        }
        (Err(error), Ok(())) | (Ok(_), Err(error)) => Err(error),
        (Err(primary), Err(error)) => Err(with_cleanup(primary, error)),
    }
}
fn command_purpose(command: &Command) -> &'static str {
    let program = Path::new(command.get_program());
    if program.file_name().is_some_and(|name| name == "git") {
        for argument in command.get_args() {
            match argument.to_str() {
                Some("status") => return "gitStatus",
                Some("rev-parse" | "symbolic-ref" | "show-ref" | "for-each-ref") => {
                    return "gitIdentity";
                }
                Some("worktree" | "branch" | "update-ref") => return "gitWorkspace",
                _ => {}
            }
        }
        "gitMaterial"
    } else {
        "materialCommand"
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "The synchronous Definition executor delegates child lifetime and result settlement to the existing Host runtime; its durable lease remains with that owner."
)]
fn execute_leased(
    execution: &Arc<Execution>,
    command: Command,
    input: Option<Vec<u8>>,
    deadline: Instant,
    lease: use_lease::UseLease,
    caller: Box<dyn Send>,
    observer: Option<Arc<dyn sdable_core::command_execution::CommandObserver>>,
    observe_stdout: bool,
    cleanup_command: bool,
) -> Result<Output, ErrorInput> {
    let mut record = execution.snapshot()?;
    if record.launch_pending || record.process.is_some() {
        return Err(failure(
            "Definition command resources are unsettled; retry their existing owner",
        ));
    }
    record::directory(&execution.scope.io)?;
    #[cfg(unix)]
    let (mut gated, payload) = {
        let stdout_path = execution.scope.io.join("stdout");
        let stderr_path = execution.scope.io.join("stderr");
        let input_path = execution.scope.io.join("stdin");
        drop(capture(&stdout_path)?);
        drop(capture(&stderr_path)?);
        let mut input_file = capture(&input_path)?;
        if let Some(input) = input {
            input_file.write_all(&input).map_err(ErrorInput::from)?;
        }
        drop(input_file);
        let cwd = command
            .get_current_dir()
            .map(Path::to_path_buf)
            .unwrap_or(std::env::current_dir().map_err(ErrorInput::from)?);
        let mut gated = Command::new("/bin/sh");
        gated
            .args([
                "-c",
                if observe_stdout { OBSERVED_GATE } else { GATE },
                "sdable-definition-gate",
            ])
            .arg(cwd)
            .arg(&input_path)
            .arg(&stdout_path)
            .arg(&stderr_path)
            .arg(command.get_program());
        gated
            .args(command.get_args())
            .current_dir(&execution.scope.source);
        for (key, value) in command.get_envs() {
            match value {
                Some(value) => {
                    gated.env(key, value);
                }
                None => {
                    gated.env_remove(key);
                }
            }
        }
        (gated, Some(b"GO\n".to_vec()))
    };
    // The Windows owner captures both pipes. It binds the suspended command to
    // a Job and commits the durable receipt before resuming its first thread.
    #[cfg(windows)]
    let (mut gated, payload) = {
        let mut direct = Command::new(command.get_program());
        direct.args(command.get_args());
        if let Some(cwd) = command.get_current_dir() {
            direct.current_dir(cwd);
        }
        for (key, value) in command.get_envs() {
            if let Some(value) = value {
                direct.env(key, value);
            } else {
                direct.env_remove(key);
            }
        }
        (direct, input)
    };
    let xdg = execution.scope.io.join("xdg");
    record::directory(&xdg)?;
    gated
        .env("XDG_DATA_HOME", &xdg)
        .env("XDG_CONFIG_HOME", &xdg);
    gated.env("OPENSPEC_TELEMETRY", "0");
    #[cfg(unix)]
    lease.inherit(&mut gated);
    record.cleanup_complete = false;
    record.launch_pending = true;
    execution.replace(record)?;
    let cancelled = if cleanup_command {
        Arc::new(AtomicBool::new(false))
    } else {
        Arc::clone(&execution.cancelled)
    };
    let execution = Arc::clone(execution);
    let registration = Arc::clone(&execution);
    let pending_probe = cfg!(test)
        && command.get_program() == "/bin/sleep"
        && std::env::var("SDABLE_DEFINITION_MATERIAL_PROBE_MODE").as_deref() == Ok("pending");
    let held = CommandLease {
        use_lease: Some(lease),
        execution,
        _caller: caller,
        purpose: command_purpose(&command),
    };
    let register = Box::new(move |pid: u32| {
        #[cfg(test)]
        if pending_probe {
            fs::write(
                registration.scope.source.join("pending-pid"),
                pid.to_string(),
            )
            .map_err(ErrorInput::from)?;
            std::thread::sleep(Duration::from_secs(30));
        }
        #[cfg(not(test))]
        let _ = pending_probe;
        let identity = resource_owner::process_identity(pid)?;
        let mut record = registration.snapshot()?;
        record.launch_pending = false;
        record.process = Some(identity.clone());
        registration.replace(record)?;
        if registration.snapshot()?.process.as_ref() != Some(&identity) {
            return Err(failure(
                "Definition command registration changed before launch",
            ));
        }
        Ok(())
    });
    let timeout = deadline.saturating_duration_since(Instant::now());
    host_process::wait_for_owned_output(async move {
        if let Some(observer) = observer {
            host_process::output_cleanup_controlled(
                gated,
                payload,
                Instant::now(),
                timeout,
                cancelled,
                held,
                Some(register),
                observer,
                cleanup_command,
                observe_stdout,
            )
            .await
        } else {
            host_process::output_for_acceptance(
                gated,
                payload,
                Instant::now(),
                timeout,
                cancelled,
                held,
                register,
            )
            .await
        }
    })
}
