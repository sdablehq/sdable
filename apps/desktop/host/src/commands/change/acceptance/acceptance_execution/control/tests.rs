#![cfg(test)]
use super::*;

pub(in crate::commands) struct StopAtMerge;

impl sdable_core::command_execution::CommandExecutor for StopAtMerge {
    fn output(
        &self,
        command: std::process::Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<std::process::Output, ErrorInput> {
        if command.get_args().any(|arg| arg == "merge") {
            let control = ExecutionControl::new(Instant::now(), timeout);
            control.request_stop()?;
            control.check_process_start()?;
        }
        crate::control_plane::process::command_executor().output(command, input, timeout, lease)
    }
}

#[test]
fn accepted_stop_or_elapsed_budget_prevents_final_commit() {
    for timed_out in [false, true] {
        let started = if timed_out {
            Instant::now() - Duration::from_secs(2)
        } else {
            Instant::now()
        };
        let control = ExecutionControl::new(started, Duration::from_secs(1));
        if !timed_out {
            assert!(control.request_stop().unwrap());
        }
        let committed = AtomicBool::new(false);
        let failure = control
            .finalize(|| committed.store(true, Ordering::Release))
            .unwrap_err();
        assert!(!committed.load(Ordering::Acquire));
        let expected = if timed_out {
            "acceptExecutionTimedOut"
        } else {
            "acceptExecutionStopped"
        };
        assert_eq!(
            ErrorScope::named("acceptFailed").capture(failure).code,
            ErrorScope::named(expected).descriptor().code
        );
    }
}

#[test]
fn stop_after_finalization_admission_preserves_the_actual_commit_result() {
    let control = Arc::new(ExecutionControl::new(
        Instant::now(),
        Duration::from_secs(10),
    ));
    let entered = Arc::new(std::sync::Barrier::new(2));
    let release = Arc::new(std::sync::Barrier::new(2));
    let commit_control = Arc::clone(&control);
    let commit_entered = Arc::clone(&entered);
    let commit_release = Arc::clone(&release);
    let worker = std::thread::spawn(move || {
        commit_control.finalize(|| {
            commit_entered.wait();
            commit_release.wait();
            "durable Done"
        })
    });
    entered.wait();
    assert!(!control.request_stop().unwrap());
    assert!(!control.stop.load(Ordering::Acquire));
    release.wait();
    assert_eq!(worker.join().unwrap().unwrap(), "durable Done");
    assert!(control.check_completion().is_ok());
}

#[test]
fn unconfirmed_process_returns_at_stop_limit_and_late_exit_is_visible() {
    let exited = AtomicBool::new(false);
    let started = Instant::now();
    assert!(!super::super::wait_process_exit(
        &exited,
        Some(started + Duration::from_millis(30))
    ));
    assert!(started.elapsed() < Duration::from_secs(1));
    assert!(!exited.load(Ordering::Acquire));
    exited.store(true, Ordering::Release);
    assert!(super::super::wait_process_exit(
        &exited,
        Some(Instant::now())
    ));
}

#[test]
fn observed_accept_stop_preserves_original_error_and_secondary_cleanup() {
    let primary = ErrorScope::named("acceptExecutionStopped").message("original Human stop");
    let expected = primary.error_id().unwrap().to_owned();
    let result: Result<(), ErrorInput> = super::super::preserve_observed_stop(
        Err(primary.into()),
        Err(ErrorScope::named("processTaskFailed")
            .message("process cleanup reported failure")
            .into()),
    );
    let error = ErrorScope::named("acceptFailed").capture(result.unwrap_err());
    assert_eq!(error.error_id(), Some(expected.as_str()));
    assert_eq!(
        error.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}
