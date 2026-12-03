use crate::error::ErrorInput;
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

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProcessFact {
    pub supervisor_pid: u32,
    pub supervisor_started_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Unsupported;
    impl CommandExecutor for Unsupported {
        fn output(
            &self,
            _: Command,
            _: Option<Vec<u8>>,
            _: Duration,
            _: Box<dyn Send>,
        ) -> Result<Output, ErrorInput> {
            panic!("observed output must not fall back")
        }
    }
    struct Observer;
    impl CommandObserver for Observer {
        fn observe(&self, _: &[u8]) -> Result<(), ErrorInput> {
            Ok(())
        }
        fn check(&self) -> Result<(), ErrorInput> {
            Ok(())
        }
    }
    #[test]
    fn unsupported_observation_rejects_without_running_output() {
        assert!(
            Unsupported
                .output_observed(
                    Command::new("not-executed"),
                    None,
                    Duration::from_secs(1),
                    Box::new(()),
                    Arc::new(Observer)
                )
                .is_err()
        );
    }
}
