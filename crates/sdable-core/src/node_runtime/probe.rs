use crate::diagnostics::{ErrorDescriptor, ErrorInput, ScopedError};
use serde_json::json;
use std::{
    process::{Command, ExitStatus, Output},
    time::{Duration, Instant},
};

const CAPTURE_LIMIT: u64 = 64 * 1024;

pub(super) struct ProbeDiagnostic {
    scope: &'static ErrorDescriptor,
    command: String,
    arguments: Vec<String>,
    started: Instant,
    timeout: Duration,
    status: Option<ExitStatus>,
    stdout: Option<Vec<u8>>,
    stderr: Option<Vec<u8>>,
}

impl ProbeDiagnostic {
    pub(super) fn new(
        command: &Command,
        timeout: Duration,
        scope: &'static ErrorDescriptor,
    ) -> Self {
        Self {
            scope,
            command: command.get_program().to_string_lossy().into_owned(),
            arguments: command
                .get_args()
                .map(|value| value.to_string_lossy().into_owned())
                .collect(),
            started: Instant::now(),
            timeout,
            status: None,
            stdout: None,
            stderr: None,
        }
    }

    pub(super) fn failure(
        &self,
        stage: &str,
        detail: &str,
        source: Option<ErrorInput>,
    ) -> ScopedError {
        let mut error = match source {
            Some(source) => self.scope.capture(source),
            None => self.scope.message(detail),
        };
        let probe = self.context(stage);
        if let Some(context) = error.context.as_object_mut() {
            context.entry("runtimeProbe").or_insert(probe);
        }
        error
    }

    fn context(&self, stage: &str) -> serde_json::Value {
        json!({
            "stage": stage,
            "command": self.command,
            "arguments": self.arguments,
            "elapsedMs": self.started.elapsed().as_millis(),
            "timeoutMs": self.timeout.as_millis(),
            "exitStatus": self.status.map(|status| status.to_string()),
            "exitCode": self.status.and_then(|status| status.code()),
            "stdout": self.stdout.as_ref().map(|bytes| String::from_utf8_lossy(&bytes[..bytes.len().min(CAPTURE_LIMIT as usize)]).into_owned()),
            "stderr": self.stderr.as_ref().map(|bytes| String::from_utf8_lossy(&bytes[..bytes.len().min(CAPTURE_LIMIT as usize)]).into_owned()),
            "stdoutTruncated": self.stdout.as_ref().map(|bytes| bytes.len() > CAPTURE_LIMIT as usize),
            "stderrTruncated": self.stderr.as_ref().map(|bytes| bytes.len() > CAPTURE_LIMIT as usize),
        })
    }

    fn record(&mut self, output: &Output) {
        self.status = Some(output.status);
        self.stdout = Some(
            output
                .stdout
                .iter()
                .take(CAPTURE_LIMIT as usize + 1)
                .copied()
                .collect(),
        );
        self.stderr = Some(
            output
                .stderr
                .iter()
                .take(CAPTURE_LIMIT as usize + 1)
                .copied()
                .collect(),
        );
    }
}

pub(super) fn command_output_checked(
    executor: &dyn crate::command_execution::CommandExecutor,
    command: Command,
    diagnostic: &mut ProbeDiagnostic,
) -> Result<Output, ErrorInput> {
    executor
        .output(command, None, diagnostic.timeout, Box::new(()))
        .map(|output| {
            diagnostic.record(&output);
            output
        })
        .map_err(|error| {
            diagnostic
                .failure("execute", "Owned probe execution failed", Some(error))
                .into()
        })
}

#[cfg(test)]
pub(crate) mod test_executor;
#[cfg(test)]
mod tests;
