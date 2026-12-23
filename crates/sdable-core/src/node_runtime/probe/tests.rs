#![cfg(test)]
use super::*;
use crate::command_execution::CommandExecutor;
use crate::error_catalog::ErrorScope;
use std::sync::{Arc, Mutex};

struct Failed(crate::error::ScopedError);
impl CommandExecutor for Failed {
    fn output(
        &self,
        _: Command,
        _: Option<Vec<u8>>,
        _: Duration,
        _: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        Err(self.0.clone().into())
    }
}

#[test]
fn delegated_failure_keeps_the_original_identity_and_native_cause() {
    let source = ErrorScope::named("processTaskFailed")
        .source(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
    let id = source.error_id().unwrap().to_owned();
    let command = Command::new("owned-node");
    let mut diagnostic = ProbeDiagnostic::new(
        &command,
        Duration::from_secs(2),
        crate::node_runtime::probe_scope(),
    );
    let failure = command_output_checked(&Failed(source), command, &mut diagnostic).unwrap_err();
    let error = failure.find_source::<ScopedError>().unwrap();
    assert_eq!(error.error_id(), Some(id.as_str()));
    assert_eq!(
        failure.find_source::<std::io::Error>().unwrap().kind(),
        std::io::ErrorKind::PermissionDenied
    );
    assert_eq!(error.context["runtimeProbe"]["stage"], "execute");
}

#[cfg(unix)]
#[test]
fn executor_is_explicit_across_probe_threads_and_receives_the_probe_budget() {
    use std::os::unix::process::ExitStatusExt;
    struct Observed(Arc<Mutex<Vec<(std::thread::ThreadId, Duration)>>>);
    impl CommandExecutor for Observed {
        fn output(
            &self,
            _: Command,
            _: Option<Vec<u8>>,
            timeout: Duration,
            _: Box<dyn Send>,
        ) -> Result<Output, ErrorInput> {
            self.0
                .lock()
                .unwrap()
                .push((std::thread::current().id(), timeout));
            Ok(Output {
                status: std::process::ExitStatus::from_raw(0),
                stdout: b"v24.0.0".to_vec(),
                stderr: Vec::new(),
            })
        }
    }
    let calls = Arc::new(Mutex::new(Vec::new()));
    let executor = Observed(Arc::clone(&calls));
    let origin = std::thread::current().id();
    std::thread::scope(|scope| {
        for _ in 0..2 {
            let executor = &executor;
            scope.spawn(move || {
                let command = Command::new("owned-node");
                let mut diagnostic = ProbeDiagnostic::new(
                    &command,
                    Duration::from_secs(2),
                    crate::node_runtime::probe_scope(),
                );
                assert_eq!(
                    command_output_checked(executor, command, &mut diagnostic)
                        .unwrap()
                        .stdout,
                    b"v24.0.0"
                );
            });
        }
    });
    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 2);
    assert!(
        calls
            .iter()
            .all(|(thread, timeout)| *thread != origin && *timeout == Duration::from_secs(2))
    );
}

#[test]
fn diagnostic_projection_is_bounded_without_truncating_the_result() {
    let mut diagnostic = ProbeDiagnostic::new(
        &Command::new("node"),
        Duration::from_secs(2),
        crate::node_runtime::probe_scope(),
    );
    diagnostic.stdout = Some(vec![b'x'; CAPTURE_LIMIT as usize + 1]);
    let data = diagnostic
        .failure("parse", "invalid", None)
        .diagnostic_data();
    assert_eq!(data["context"]["runtimeProbe"]["stdoutTruncated"], true);
    assert_eq!(
        data["context"]["runtimeProbe"]["stdout"]
            .as_str()
            .unwrap()
            .len(),
        CAPTURE_LIMIT as usize
    );
}
