#![cfg(test)]
use super::*;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
    process::{Child, Stdio},
    thread,
};

pub(crate) struct TestCommandExecutor;
impl crate::command_execution::CommandExecutor for TestCommandExecutor {
    fn output(
        &self,
        mut command: Command,
        _input: Option<Vec<u8>>,
        timeout: Duration,
        _lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        let mut diagnostic =
            ProbeDiagnostic::new(&command, timeout, crate::node_runtime::probe_scope());
        command_output_in(&mut command, &mut diagnostic, &std::env::temp_dir())
    }
}

fn command_output_in(
    command: &mut Command,
    diagnostic: &mut ProbeDiagnostic,
    directory: &Path,
) -> Result<Output, ErrorInput> {
    let prepare = |error| {
        diagnostic.failure(
            "prepare_output",
            "Preparing probe output failed",
            Some(error),
        )
    };
    let mut stdout = tempfile::tempfile_in(directory).map_err(|error| prepare(error.into()))?;
    let mut stderr = tempfile::tempfile_in(directory).map_err(|error| prepare(error.into()))?;
    let child_stdout = stdout.try_clone().map_err(|error| prepare(error.into()))?;
    let child_stderr = stderr.try_clone().map_err(|error| prepare(error.into()))?;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(child_stdout)
        .stderr(child_stderr)
        .spawn()
        .map_err(|error| {
            diagnostic.failure("spawn", "Starting probe failed", Some(error.into()))
        })?;
    let deadline = Instant::now() + diagnostic.timeout;
    let mut failure = loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                diagnostic.status = Some(status);
                break None;
            }
            Ok(None) if Instant::now() >= deadline => {
                break Some(diagnostic.failure(
                    "timeout",
                    "Runtime version probe deadline exceeded",
                    None,
                ));
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(error) => {
                break Some(diagnostic.failure(
                    "wait",
                    "Waiting for probe failed",
                    Some(error.into()),
                ));
            }
        }
    };
    if let Some(error) = &mut failure {
        stop_child(&mut child, diagnostic, error);
    }
    read_capture(&mut stdout, "stdout", diagnostic, &mut failure);
    read_capture(&mut stderr, "stderr", diagnostic, &mut failure);
    if let Some(mut error) = failure {
        let context = diagnostic.context("");
        let probe = &mut error.context["runtimeProbe"];
        for key in [
            "elapsedMs",
            "exitStatus",
            "exitCode",
            "stdout",
            "stderr",
            "stdoutTruncated",
            "stderrTruncated",
        ] {
            probe[key] = context[key].clone();
        }
        return Err(error.into());
    }
    Ok(Output {
        status: diagnostic.status.expect("completed probe status"),
        stdout: diagnostic.stdout.clone().expect("stdout was read"),
        stderr: diagnostic.stderr.clone().expect("stderr was read"),
    })
}

fn stop_child(child: &mut Child, diagnostic: &mut ProbeDiagnostic, primary: &mut ScopedError) {
    if let Err(error) = child.kill() {
        primary.handling_failed(diagnostic.failure(
            "kill",
            "Stopping failed probe failed",
            Some(error.into()),
        ));
    }
    match child.wait() {
        Ok(status) => diagnostic.status = Some(status),
        Err(error) => primary.handling_failed(diagnostic.failure(
            "reap",
            "Reaping failed probe failed",
            Some(error.into()),
        )),
    }
}

fn read_capture(
    file: &mut File,
    stream: &str,
    diagnostic: &mut ProbeDiagnostic,
    primary: &mut Option<ScopedError>,
) {
    let mut bytes = Vec::new();
    let result = file
        .seek(SeekFrom::Start(0))
        .and_then(|_| file.take(CAPTURE_LIMIT + 1).read_to_end(&mut bytes));
    let captured = (result.is_ok() || !bytes.is_empty()).then_some(bytes);
    if stream == "stdout" {
        diagnostic.stdout = captured;
    } else {
        diagnostic.stderr = captured;
    }
    if let Err(error) = result {
        let mut failure =
            diagnostic.failure("read", "Reading probe output failed", Some(error.into()));
        failure.context["runtimeProbe"]["stream"] = json!(stream);
        if primary.is_none() && diagnostic.status.is_some_and(|status| !status.success()) {
            *primary = Some(diagnostic.failure(
                "exit",
                "Runtime version probe exited unsuccessfully",
                None,
            ));
        }
        if let Some(primary) = primary {
            primary.handling_failed(failure);
        } else {
            *primary = Some(failure);
        }
    }
}
