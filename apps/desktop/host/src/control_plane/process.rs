use sdable_core::error::ErrorInput;
use std::{
    process::{Command, Output},
    time::{Duration, Instant},
};

pub(crate) fn rejected_before_start(error: ErrorInput) -> ErrorInput {
    let mut failure = sdable_core::error::ErrorScope::named("processTaskFailed").capture(error);
    failure.context["processStarted"] = false.into();
    failure.into()
}

/// Project preparation commands use the same POSIX dialect as service scripts.
/// Never resolve a shell relative to the project or its configured Node path.
pub(crate) fn project_script(script: &str) -> Result<Command, ErrorInput> {
    #[cfg(windows)]
    let mut command = {
        let bash = ["ProgramW6432", "ProgramFiles"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(std::path::PathBuf::from)
            .filter(|root| root.is_absolute())
            .map(|root| root.join("Git/bin/bash.exe"))
            .find(|file| file.is_file())
            .ok_or_else(|| {
                rejected_before_start("Workspace preparation requires Git Bash for Windows".into())
            })?;
        let mut command = Command::new(bash);
        command
            .args(["--noprofile", "--norc"])
            .env_remove("BASH_ENV");
        command
    };
    #[cfg(not(windows))]
    let mut command = Command::new("/bin/sh");
    command.args(["-c", script]);
    Ok(command)
}

pub(crate) fn confirms_no_start(error: &ErrorInput) -> bool {
    error
        .find_source::<sdable_core::error::ScopedError>()
        .and_then(|error| error.context.get("processStarted"))
        .and_then(|value| value.as_bool())
        == Some(false)
}

#[expect(
    clippy::disallowed_methods,
    reason = "Only admitted synchronous process-policy owners enter the existing Host runtime here"
)]
pub(crate) fn wait_for_owned_output(
    output: impl std::future::Future<Output = Result<Output, ErrorInput>>,
) -> Result<Output, ErrorInput> {
    tauri::async_runtime::handle().inner().block_on(output)
}

pub(crate) fn execution_timed_out(
    label: &str,
    timeout: Duration,
    elapsed: Duration,
    source: Option<tokio::time::error::Elapsed>,
) -> ErrorInput {
    let scope = sdable_core::error::ErrorScope::named("processExecutionTimedOut");
    let timing = sdable_core::command_execution::Timeout::new(label, timeout, elapsed);
    let detail = timing.to_string();
    let mut error = match source {
        Some(source) => {
            let mut error = scope.source(source);
            error.technical_detail = detail;
            error
        }
        None => scope.message(detail),
    };
    error.context = serde_json::json!(timing);
    error.into()
}

mod command_execution;
mod launch;
#[cfg(windows)]
pub(crate) use launch::{pending_service, watch_requested};
pub(crate) use launch::{rollback_launch, spawn_service};

#[cfg(test)]
pub(crate) fn isolated_process_test(case: &str) -> bool {
    if std::env::var("SDABLE_PROCESS_TEST_CASE").as_deref() == Ok(case) {
        return false;
    }
    let result = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", case, "--nocapture"])
        .env("SDABLE_PROCESS_TEST_CASE", case)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(
        result.status.success() && stdout.contains("1 passed"),
        "{}{}",
        stdout,
        String::from_utf8_lossy(&result.stderr)
    );
    true
}

pub(crate) fn observed_cancellation_signal(result: &Result<Output, ErrorInput>) -> bool {
    result.as_ref().err().is_some_and(|error| {
        sdable_core::error::ErrorScope::named("processTaskFailed")
            .capture(error.clone())
            .context["observedCancellationSignal"]
            == true
    })
}
pub(crate) mod effect;
mod output;
pub(crate) use command_execution::{
    command_executor, command_executor_for_cleanup, command_executor_for_request,
};
mod tasks;
pub(crate) use tasks::{report as report_failure, wait_settled as wait_tasks_settled};
mod ownership;
#[cfg(all(target_os = "macos", feature = "native-acceptance-test-support"))]
pub(crate) use output::credential_output;
use output::run_output_with_timeout;
pub(crate) use ownership::{
    ProcessActivityGuard, ProcessReader, active_process_count, active_process_ids, begin_exit,
    force_owned_child, request_stop, resume_admission, retire_owned_child,
    retire_owned_child_with_readers, spawn_owned, spawn_owned_for_cleanup, spawn_protocol_owned,
    start_owned_reader, start_owned_reader_with_settlement, wait_for_idle, wait_owned_child,
};
#[cfg(windows)]
pub(crate) use ownership::{owned_job_receipt, spawn_protocol_suspended};

pub(crate) async fn output_with_timeout_async(
    command: Command,
    timeout: Duration,
    label: &str,
) -> Result<Output, ErrorInput> {
    run_output_with_timeout(command, None, timeout, label, None, false).await
}

pub(crate) async fn output_with_deadline_async(
    command: Command,
    started: Instant,
    timeout: Duration,
    label: &str,
) -> Result<Output, ErrorInput> {
    output::run_output_with_deadline(command, started, timeout, label).await
}

pub(crate) async fn output_with_timeout_cleanup_async(
    command: Command,
    timeout: Duration,
    label: &str,
) -> Result<Output, ErrorInput> {
    run_output_with_timeout(command, None, timeout, label, None, true).await
}

pub(crate) async fn output_with_lease_async<L: Send + 'static>(
    command: Command,
    input: Option<Vec<u8>>,
    timeout: Duration,
    label: &str,
    lease: L,
    cleanup: bool,
) -> Result<Output, ErrorInput> {
    output::run_output_leased(
        command,
        input,
        timeout,
        label,
        None,
        cleanup,
        Some(Box::new(lease)),
    )
    .await
}

#[cfg(any(test, feature = "native-acceptance-test-support"))]
pub(crate) const REGISTERED_START_GATE: &str =
    "read -r sdable_launch || exit 1\n[ \"$sdable_launch\" = start ] || exit 1\nexec \"$@\"";

#[cfg(any(test, feature = "native-acceptance-test-support"))]
pub(crate) async fn output_with_registered_start_async(
    command: Command,
    register: impl FnOnce(u32) -> Result<(), ErrorInput> + Send + 'static,
    timeout: Duration,
    label: &str,
) -> Result<Output, ErrorInput> {
    run_output_with_timeout(
        command,
        Some(b"start\n".to_vec()),
        timeout,
        label,
        Some(Box::new(register)),
        false,
    )
    .await
}

#[cfg(test)]
use output::output_suffix;
#[cfg(test)]
use std::{collections::BTreeSet, sync::Mutex};
#[cfg(test)]
fn process_ids_from(registry: &Mutex<BTreeSet<u32>>) -> Result<Vec<u32>, ErrorInput> {
    registry
        .lock()
        .map(|pids| pids.iter().copied().collect())
        .map_err(|_| ErrorInput::from("active process PID lock poisoned"))
}
#[cfg(test)]
#[path = "process/closing_tests.rs"]
mod closing_tests;
#[cfg(test)]
#[path = "../../../../../quality/cases/rust/desktop/control_plane/process/tests.rs"]
mod tests;

pub(crate) async fn output_for_acceptance<L: Send + 'static>(
    command: Command,
    input: Option<Vec<u8>>,
    started: Instant,
    timeout: Duration,
    cancellation: std::sync::Arc<std::sync::atomic::AtomicBool>,
    lease: L,
    register: Box<dyn FnOnce(u32) -> Result<(), ErrorInput> + Send>,
) -> Result<Output, ErrorInput> {
    output::run_controlled(
        command,
        input,
        started,
        timeout,
        cancellation,
        lease,
        Some(register),
    )
    .await
}

#[cfg(test)]
pub(crate) async fn output_for_git<L: Send + 'static>(
    command: Command,
    input: Option<Vec<u8>>,
    started: Instant,
    timeout: Duration,
    cancellation: std::sync::Arc<std::sync::atomic::AtomicBool>,
    lease: L,
    register: Box<dyn FnOnce(u32) -> Result<(), ErrorInput> + Send>,
) -> Result<Output, ErrorInput> {
    output::run_controlled_effect(
        command,
        input,
        started,
        timeout,
        (
            cancellation,
            (
                "Git operation",
                sdable_core::error::ErrorScope::named("gitOperationCancelled"),
            ),
        ),
        lease,
        Some(register),
    )
    .await
}

pub(crate) async fn output_cleanup_controlled<L: Send + 'static>(
    command: Command,
    input: Option<Vec<u8>>,
    started: Instant,
    timeout: Duration,
    cancellation: std::sync::Arc<std::sync::atomic::AtomicBool>,
    lease: L,
    register: Option<Box<dyn FnOnce(u32) -> Result<(), ErrorInput> + Send>>,
    observer: std::sync::Arc<dyn sdable_core::command_execution::CommandObserver>,
    cleanup: bool,
    observe_stdout: bool,
) -> Result<Output, ErrorInput> {
    output::run_observed(
        command,
        input,
        started,
        timeout,
        cancellation,
        lease,
        register,
        observer,
        "observed material command",
        cleanup,
        observe_stdout,
    )
    .await
}

#[cfg(test)]
pub(crate) use ownership::{force_close, request_close};

#[cfg(test)]
pub(crate) use tasks::finish as finish_tasks;
