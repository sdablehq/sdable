use super::{
    ownership::{self, Kind, ProcessActivityGuard},
    tasks,
};
use crate::control_plane::task_supervisor::TaskLifetime;
use sdable_core::error::{ErrorInput, ErrorScope, ScopedError};
use std::{
    process::{Command, Output, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::AsyncWriteExt,
    sync::{Mutex, oneshot},
};

mod capture;
mod observation;
use capture::{CapturedOutput, OutputUse, read_output};
use observation::Observation;

const OUTPUT_DRAIN_TIMEOUT: Duration = Duration::from_secs(5);
type Reader = oneshot::Receiver<Result<CapturedOutput, ErrorInput>>;
type Registration = Option<Box<dyn FnOnce(u32) -> Result<(), ErrorInput> + Send>>;
pub(super) type SharedOutput = Arc<Mutex<OwnedOutput>>;

#[derive(Default)]
pub(super) struct OwnedOutput {
    child: Option<tokio::process::Child>,
    activity: Option<ProcessActivityGuard>,
    stdout: Option<Reader>,
    stderr: Option<Reader>,
    reaped: bool,
    group_pending: bool,
    sensitive: bool,
    lease: Option<Box<dyn Send>>,
}

#[cfg(all(
    target_os = "macos",
    any(test, feature = "native-acceptance-test-support")
))]
pub(crate) async fn credential_output(
    command: Command,
    input: Option<Vec<u8>>,
    timeout: Duration,
) -> Result<Output, ErrorInput> {
    run_output(
        true,
        command,
        input,
        timeout,
        "System credential store",
        None,
        false,
        None,
        None,
        None,
        None,
    )
    .await
}

pub(super) async fn run_output_with_timeout(
    command: Command,
    input: Option<Vec<u8>>,
    timeout: Duration,
    label: &str,
    register: Registration,
    cleanup: bool,
) -> Result<Output, ErrorInput> {
    run_output_leased(command, input, timeout, label, register, cleanup, None).await
}

pub(super) async fn run_output_leased(
    command: Command,
    input: Option<Vec<u8>>,
    timeout: Duration,
    label: &str,
    register: Registration,
    cleanup: bool,
    lease: Option<Box<dyn Send>>,
) -> Result<Output, ErrorInput> {
    run_output(
        false, command, input, timeout, label, register, cleanup, lease, None, None, None,
    )
    .await
}

pub(super) async fn run_output_with_deadline(
    command: Command,
    started: Instant,
    timeout: Duration,
    label: &str,
) -> Result<Output, ErrorInput> {
    run_output(
        false,
        command,
        None,
        timeout,
        label,
        None,
        false,
        None,
        Some(started),
        None,
        None,
    )
    .await
}

#[expect(
    clippy::too_many_arguments,
    reason = "Finite output entry points share one existing resource owner; only model discovery supplies an absolute execution start"
)]
async fn run_output(
    sensitive: bool,
    command: Command,
    input: Option<Vec<u8>>,
    timeout: Duration,
    label: &str,
    register: Registration,
    cleanup: bool,
    lease: Option<Box<dyn Send>>,
    execution_start: Option<Instant>,
    cancellation: Option<(Arc<std::sync::atomic::AtomicBool>, ErrorScope)>,
    observer: Option<(
        Arc<dyn sdable_core::command_execution::CommandObserver>,
        bool,
    )>,
) -> Result<Output, ErrorInput> {
    let label = label.to_owned();
    let owner = Arc::new(Mutex::new(OwnedOutput {
        sensitive,
        lease,
        ..Default::default()
    }));
    let work_owner = Arc::clone(&owner);
    let (sender, receiver) = oneshot::channel();
    let close_group = cancellation.is_some() || observer.is_some();
    let observe_stdout = observer.as_ref().is_some_and(|(_, observe)| *observe);
    let observation = observer.map(|(observer, _)| Observation::new(observer));
    let settlement_observation = observation.clone();
    let work = async move {
        let execution = run_owned(
            work_owner,
            command,
            input,
            timeout,
            &label,
            register,
            cleanup,
            execution_start,
            close_group,
            observation.clone().filter(|_| observe_stdout),
        );
        let result = tokio::select! {
            result = execution => result,
            error = observation::watch(observation.clone()) => Err(error),
            error = observation::watch_cancellation(cancellation, &label) => Err(error),
        };
        let result = result.map_err(|error| {
            observation
                .as_ref()
                .map_or_else(|| error.clone(), |observation| observation.stopped(&error))
        });
        tasks::outcome(result)
    };
    let settle = move |outcome: Result<Result<Output, ErrorInput>, ScopedError>| async move {
        let mut owned = owner.lock().await;
        let reception = owned
            .activity
            .as_ref()
            .map(ProcessActivityGuard::reception_guard);
        let mut result = outcome.map_err(ErrorInput::from).and_then(|result| result);
        if let Err(error) = result {
            let error = owned.fail(error).await;
            let error = settlement_observation
                .as_ref()
                .map_or_else(|| error.clone(), |observation| observation.stopped(&error));
            result = Err(if owned.child.is_none() && !owned.reaped {
                super::rejected_before_start(error)
            } else {
                error
            });
        }
        let complete = owned.complete();
        if complete {
            owned.release();
        }
        drop(owned);
        drop(reception);
        if !complete {
            retry_cleanup(Arc::clone(&owner));
        }
        if let Err(Err(error)) = sender.send(result) {
            tasks::report(ErrorScope::named("processTaskFailed").capture(error));
        }
        Ok(())
    };
    if let Err(rejected) = tasks::try_submit(
        "processOutput",
        if cleanup {
            TaskLifetime::Shutdown
        } else {
            TaskLifetime::Work
        },
        work,
        settle,
    ) {
        return Err(super::rejected_before_start(rejected.error.into()));
    }
    receiver.await.map_err(|_| {
        ErrorInput::from(
            ErrorScope::named("hostTaskSupervisionFailed")
                .message("process output settlement closed"),
        )
    })?
}

pub(super) async fn run_controlled<L: Send + 'static>(
    command: Command,
    input: Option<Vec<u8>>,
    started: Instant,
    timeout: Duration,
    cancellation: Arc<std::sync::atomic::AtomicBool>,
    lease: L,
    register: Registration,
) -> Result<Output, ErrorInput> {
    run_controlled_labeled(
        command,
        input,
        started,
        timeout,
        cancellation,
        lease,
        register,
        "acceptance subprocess",
    )
    .await
}

pub(super) async fn run_controlled_effect<L: Send + 'static>(
    command: Command,
    input: Option<Vec<u8>>,
    started: Instant,
    timeout: Duration,
    (cancellation, (label, stop)): (
        Arc<std::sync::atomic::AtomicBool>,
        (&'static str, ErrorScope),
    ),
    lease: L,
    register: Registration,
) -> Result<Output, ErrorInput> {
    run_output(
        false,
        command,
        input,
        timeout,
        label,
        register,
        false,
        Some(Box::new(lease)),
        Some(started),
        Some((cancellation, stop)),
        None,
    )
    .await
}

#[expect(
    clippy::too_many_arguments,
    reason = "The existing process owner receives the originating material label and resource lease."
)]
pub(super) async fn run_controlled_labeled<L: Send + 'static>(
    command: Command,
    input: Option<Vec<u8>>,
    started: Instant,
    timeout: Duration,
    cancellation: Arc<std::sync::atomic::AtomicBool>,
    lease: L,
    register: Registration,
    label: &str,
) -> Result<Output, ErrorInput> {
    run_output(
        false,
        command,
        input,
        timeout,
        label,
        register,
        false,
        Some(Box::new(lease)),
        Some(started),
        Some((cancellation, ErrorScope::named("acceptExecutionStopped"))),
        None,
    )
    .await
}

pub(super) async fn run_observed<L: Send + 'static>(
    command: Command,
    input: Option<Vec<u8>>,
    started: Instant,
    timeout: Duration,
    cancellation: Arc<std::sync::atomic::AtomicBool>,
    lease: L,
    register: Registration,
    observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    label: &str,
    cleanup: bool,
    observe_stdout: bool,
) -> Result<Output, ErrorInput> {
    run_output(
        false,
        command,
        input,
        timeout,
        label,
        register,
        cleanup,
        Some(Box::new(lease)),
        Some(started),
        Some((cancellation, ErrorScope::named("processTaskFailed"))),
        Some((observer, observe_stdout)),
    )
    .await
}

impl OwnedOutput {
    fn complete(&self) -> bool {
        (self.child.is_none() || self.reaped)
            && !self.group_pending
            && self.stdout.is_none()
            && self.stderr.is_none()
    }
    fn release(&mut self) {
        if let Some(activity) = self.activity.as_ref() {
            activity.release_output();
        }
        self.child.take();
        self.activity.take();
        drop(self.lease.take());
    }
    fn try_wait(&mut self) -> Result<Option<std::process::ExitStatus>, ErrorInput> {
        let Some(child) = self.child.as_mut() else {
            return Ok(None);
        };
        let status = match self.activity.as_ref() {
            Some(activity) if self.group_pending => activity.try_wait_settling_group(child)?,
            Some(activity) => activity.try_wait_async(child)?,
            None => child.try_wait().map_err(ErrorInput::from)?,
        };
        self.reaped |= status.is_some();
        Ok(status)
    }
    async fn wait_child(&mut self) -> Result<std::process::ExitStatus, ErrorInput> {
        loop {
            if let Some(status) = self.try_wait()? {
                return Ok(status);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
    async fn fail(&mut self, primary: ErrorInput) -> ErrorInput {
        let mut result = ErrorInput::from(ErrorScope::named("processTaskFailed").capture(primary));
        if let Some(child) = self.child.as_mut() {
            child.stdin.take();
        }
        if let Some(activity) = self.activity.as_ref() {
            if let Err(error) = activity.implicit_cleanup() {
                result = process_observation_failure(Some(result), error);
            }
        } else if let Some(child) = self.child.as_mut() {
            if let Err(error) = child.start_kill() {
                result = process_observation_failure(Some(result), error.into());
            }
            if let Err(error) = self.finish_cleanup().await {
                result = process_observation_failure(Some(result), error);
            }
        }
        let closing = self
            .activity
            .as_ref()
            .is_some_and(ProcessActivityGuard::is_closing);
        if !closing && !self.complete() {
            match tokio::time::timeout(Duration::from_secs(2), self.settle()).await {
                Ok(Ok(suffix)) => {
                    if !suffix.is_empty() {
                        let detail = format!("{result}{suffix}", result = result.as_error());
                        result = result.context(detail);
                    }
                }
                Ok(Err(error)) => result = process_observation_failure(Some(result), error),
                Err(error) => {
                    result = process_observation_failure(
                        Some(result),
                        ErrorInput::source(error).context("Failed command is still being reaped"),
                    )
                }
            }
        }
        if let Some(activity) = self.activity.as_ref() {
            activity.record_failure(result.clone());
        }
        result
    }
    async fn settle_group(&mut self) -> Result<(), ErrorInput> {
        if !self.group_pending {
            return Ok(());
        }
        if let Some(activity) = self.activity.as_ref() {
            while activity.owned_group_exists()? {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }
        self.group_pending = false;
        Ok(())
    }
    async fn settle(&mut self) -> Result<String, ErrorInput> {
        if self.child.is_some() {
            self.wait_child().await?;
        }
        self.settle_group().await?;
        let stdout = if self.stdout.is_some() {
            read_stream(
                &mut self.stdout,
                "failed command",
                "stdout",
                None,
                OutputUse::Diagnostic,
            )
            .await?
        } else {
            Vec::new()
        };
        let stderr = if self.stderr.is_some() {
            read_stream(
                &mut self.stderr,
                "failed command",
                "stderr",
                None,
                OutputUse::Diagnostic,
            )
            .await?
        } else {
            Vec::new()
        };
        Ok(if self.sensitive {
            String::new()
        } else {
            output_suffix(&stdout, &stderr)
        })
    }
    async fn finish_cleanup(&mut self) -> Result<(), ErrorInput> {
        if self.child.is_some() {
            self.wait_child().await?;
        }
        self.settle_group().await?;
        let mut failure = None;
        for reader in [&mut self.stdout, &mut self.stderr] {
            if let Some(waiting) = reader.as_mut() {
                let result = waiting
                    .await
                    .map_err(|_| {
                        ErrorInput::from(
                            ErrorScope::named("hostTaskSupervisionFailed")
                                .message("process output reader settlement closed"),
                        )
                    })
                    .and_then(|result| result);
                reader.take();
                if let Err(error) = result {
                    failure = Some(process_observation_failure(failure, error));
                }
            }
        }
        failure.map_or(Ok(()), Err)
    }
}

pub(super) fn retry_cleanup(owner: SharedOutput) {
    let Ok(owned) = owner.try_lock() else { return };
    let Some(activity) = owned.activity.as_ref() else {
        return;
    };
    if !activity.begin_output_reception() {
        return;
    }
    let reception = activity.reception_guard();
    drop(owned);
    let work_owner = Arc::clone(&owner);
    let work = async move { tasks::outcome(work_owner.lock().await.finish_cleanup().await) };
    let settle = move |outcome: Result<Result<(), ErrorInput>, ScopedError>| async move {
        let _reception = reception;
        let result = outcome.map_err(ErrorInput::from).and_then(|result| result);
        let mut owned = owner.lock().await;
        if let Err(error) = result {
            if let Some(activity) = owned.activity.as_ref() {
                activity.record_failure(error.clone());
            }
            tasks::report(ErrorScope::named("processTaskFailed").capture(error));
        }
        if owned.complete() {
            owned.release();
        }
        Ok(())
    };
    if let Err(rejected) =
        tasks::try_submit("processOutputCleanup", TaskLifetime::Shutdown, work, settle)
    {
        tasks::report(rejected.error);
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Existing finite execution ownership plus optional absolute model discovery deadline"
)]
async fn run_owned(
    owner: SharedOutput,
    mut command: Command,
    input: Option<Vec<u8>>,
    timeout: Duration,
    label: &str,
    register: Registration,
    cleanup: bool,
    execution_start: Option<Instant>,
    close_group: bool,
    observation: Option<Arc<Observation>>,
) -> Result<Output, ErrorInput> {
    let started = execution_start.unwrap_or_else(Instant::now);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    process_supervisor::suspend(&mut command);
    let mut command = tokio::process::Command::from(command);
    command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(false);
    let mut owned = owner.lock().await;
    let pid = ownership::with_admission(cleanup, |closing| {
        owned.child = Some(command.spawn().map_err(|error| {
            ErrorInput::from(error).context(format!("could not start {label}"))
        })?);
        let pid = owned
            .child
            .as_ref()
            .and_then(|child| child.id())
            .ok_or("Started command has no owned process identity")?;
        #[cfg(windows)]
        let (group, activation) = {
            let handle = owned
                .child
                .as_ref()
                .and_then(|child| child.raw_handle())
                .ok_or("Missing child process handle")?;
            process_supervisor::bind_suspended(unsafe {
                std::os::windows::io::BorrowedHandle::borrow_raw(handle)
            })?
        };
        let activity = ProcessActivityGuard::register(
            pid,
            if cleanup { Kind::Cleanup } else { Kind::Finite },
            closing,
            #[cfg(windows)]
            group,
        )?;
        activity.retain_output(Arc::clone(&owner));
        owned.activity = Some(activity);
        owned.group_pending = cfg!(windows) || close_group;
        #[cfg(windows)]
        return Ok((pid, activation));
        #[cfg(unix)]
        Ok(pid)
    })?;
    #[cfg(windows)]
    let (pid, activation) = pid;
    if let Some(register) = register {
        register(pid)?;
    }
    #[cfg(windows)]
    activation.resume()?;
    let stdout = owned.child.as_mut().and_then(|child| child.stdout.take());
    let stderr = owned.child.as_mut().and_then(|child| child.stderr.take());
    let activity = owned.activity.as_ref().expect("registered output owner");
    let stdout = stdout
        .map(|pipe| start_reader(pipe, activity, observation))
        .transpose()?;
    owned.stdout = stdout;
    let activity = owned.activity.as_ref().expect("registered output owner");
    let stderr = stderr
        .map(|pipe| start_reader(pipe, activity, None))
        .transpose()?;
    owned.stderr = stderr;
    if owned.stdout.is_none() || owned.stderr.is_none() {
        return Err(sdable_core::error::ErrorInput::message(format!(
            "{label} output pipe is unavailable"
        )));
    }
    if let Some(input) = input {
        let mut stdin = owned
            .child
            .as_mut()
            .and_then(|child| child.stdin.take())
            .ok_or_else(|| ErrorInput::message(format!("{label} stdin is unavailable")))?;
        tokio::time::timeout(
            execution_start.map_or(timeout, |started| timeout.saturating_sub(started.elapsed())),
            async {
                stdin.write_all(&input).await?;
                // Windows pipe writes may still be queued when write_all returns.
                stdin.shutdown().await
            },
        )
        .await
        .map_err(|error| {
            super::execution_timed_out(
                &format!("{label} stdin write"),
                timeout,
                started.elapsed(),
                Some(error),
            )
        })?
        .map_err(|error| {
            ErrorInput::from(error).context(format!("could not write {label} stdin"))
        })?;
    }
    let status = tokio::time::timeout(
        execution_start.map_or(timeout, |started| timeout.saturating_sub(started.elapsed())),
        owned.wait_child(),
    )
    .await
    .map_err(|error| {
        super::execution_timed_out(label, timeout, started.elapsed(), Some(error))
    })??;
    tokio::time::timeout(
        timeout.saturating_sub(started.elapsed()),
        owned.settle_group(),
    )
    .await
    .map_err(|error| {
        super::execution_timed_out(label, timeout, started.elapsed(), Some(error))
    })??;
    let stdout = read_stream(
        &mut owned.stdout,
        label,
        "stdout",
        execution_start.map(|started| (started, timeout)),
        OutputUse::Result,
    )
    .await?;
    let stderr = read_stream(
        &mut owned.stderr,
        label,
        "stderr",
        execution_start.map(|started| (started, timeout)),
        OutputUse::Result,
    )
    .await?;
    if owned
        .activity
        .as_ref()
        .is_some_and(|activity| activity.stopped_by_close(status))
    {
        return Err(
            crate::control_plane::resource_closing::ResourceClosing::interrupted(
                "Finite process owner",
            ),
        );
    }
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

fn start_reader(
    pipe: impl tokio::io::AsyncRead + Unpin + Send + 'static,
    activity: &ProcessActivityGuard,
    observation: Option<Arc<Observation>>,
) -> Result<Reader, ErrorInput> {
    let (sender, receiver) = oneshot::channel();
    let record = activity.failure_recorder();
    let settle = move |outcome: Result<Result<CapturedOutput, ErrorInput>, ScopedError>| async move {
        let result = outcome
            .map_err(ErrorInput::from)
            .and_then(|result| result)
            .map_err(|error| {
                ErrorInput::from(ErrorScope::named("processTaskFailed").capture(error))
            });
        if let Err(error) = &result {
            let error = ErrorScope::named("processTaskFailed").capture(error.clone());
            record(error.clone().into());
            tasks::report(error);
        }
        let _ = sender.send(result);
        Ok(())
    };
    if let Err(rejected) = tasks::try_submit(
        "processOutputReader",
        TaskLifetime::Shutdown,
        async move {
            tasks::outcome(match observation {
                Some(observation) => observation::read(pipe, observation).await,
                None => read_output(pipe).await,
            })
        },
        settle,
    ) {
        return Err(rejected.error.into());
    }
    Ok(receiver)
}

async fn read_stream(
    reader: &mut Option<Reader>,
    label: &str,
    name: &str,
    execution: Option<(Instant, Duration)>,
    purpose: OutputUse,
) -> Result<Vec<u8>, ErrorInput> {
    let remaining = execution.map_or(OUTPUT_DRAIN_TIMEOUT, |(started, timeout)| {
        timeout.saturating_sub(started.elapsed())
    });
    let reception = async {
        let received = reader.as_mut().expect("owned output reader").await;
        reader.take();
        let captured = received.map_err(|_| {
            ErrorInput::from(
                ErrorScope::named("hostTaskSupervisionFailed")
                    .message(format!("{label} {name} reader settlement closed")),
            )
        })??;
        captured.receive(purpose).await
    };
    let result = tokio::time::timeout(remaining, reception).await;
    match result {
        Ok(result) => result,
        Err(error) => Err(match execution {
            Some((started, timeout)) => super::execution_timed_out(
                &format!("{label} {name}"),
                timeout,
                started.elapsed(),
                Some(error),
            ),
            None => ErrorInput::source(error).context(format!(
                "{label} {name} reader did not close before cleanup timeout"
            )),
        }),
    }
}
fn process_observation_failure(primary: Option<ErrorInput>, observation: ErrorInput) -> ErrorInput {
    match primary {
        Some(primary) => {
            let mut primary = ErrorScope::named("processTaskFailed").capture(primary);
            let handling = ErrorScope::named("processTaskFailed").capture(observation);
            if primary.error_id() != handling.error_id() {
                primary.handling_failed(handling);
            }
            primary.into()
        }
        None => observation,
    }
}
pub(super) fn output_suffix(stdout: &[u8], stderr: &[u8]) -> String {
    let stdout = String::from_utf8_lossy(stdout);
    let stderr = String::from_utf8_lossy(stderr);
    let mut details = Vec::new();
    if !stdout.trim().is_empty() {
        details.push(format!("stdout: {}", stdout.trim()));
    }
    if !stderr.trim().is_empty() {
        details.push(format!("stderr: {}", stderr.trim()));
    }
    if details.is_empty() {
        String::new()
    } else {
        format!("; {}", details.join("; "))
    }
}
#[cfg(test)]
fn isolated(name: &str) -> bool {
    if std::env::var_os("SDABLE_ISOLATED_OUTPUT_RECEPTION_TEST").is_some() {
        return false;
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([name, "--test-threads=1", "--nocapture"])
        .env("SDABLE_ISOLATED_OUTPUT_RECEPTION_TEST", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    true
}

#[cfg(test)]
#[path = "output/material_tests.rs"]
mod material_tests;
#[cfg(test)]
#[path = "output/tests.rs"]
mod tests;
