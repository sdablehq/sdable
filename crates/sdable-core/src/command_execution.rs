use crate::diagnostics::ErrorInput;
use std::{
    process::{Command, Output},
    sync::Arc,
    time::{Duration, Instant},
};

pub trait CommandObserver: Send + Sync {
    fn observe(&self, bytes: &[u8]) -> Result<(), ErrorInput>;
    fn check(&self) -> Result<(), ErrorInput>;
    fn finish(&self) -> Result<(), ErrorInput> {
        Ok(())
    }
    fn stopped(&self, error: &ErrorInput) -> ErrorInput {
        error.clone()
    }
}

pub trait CommandExecutor: Send + Sync {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput>;

    fn output_cleanup(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        _observer: Arc<dyn CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        let _ = (command, input, timeout, lease);
        Err(ErrorInput::message(
            "cleanup command observation is unavailable",
        ))
    }

    fn output_observed(
        &self,
        _command: Command,
        _input: Option<Vec<u8>>,
        _timeout: Duration,
        _lease: Box<dyn Send>,
        _observer: Arc<dyn CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        Err(ErrorInput::message(
            "command output observation is unavailable",
        ))
    }

    fn deadline(&self) -> Option<Instant> {
        None
    }
}

pub use process_control::{Cancellation, ProcessFact, Timeout, WaitRegistration};
