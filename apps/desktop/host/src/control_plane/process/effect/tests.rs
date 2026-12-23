#![cfg(test)]
use super::*;
use crate::agents;
use sdable_core::error::ErrorScope;
use std::time::Instant;

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "The fixture starts and joins its exact Effect command owner."
)]
fn observed_effect_cancellation_keeps_owner_error_identity() {
    struct Owner {
        cancellation: agents::ToolRequestCancellation,
        error: ErrorInput,
    }
    impl EffectOwner for Owner {
        fn check(&self) -> Result<(), ErrorInput> {
            if self.cancellation.check().is_err() {
                Err(self.error.clone())
            } else {
                Ok(())
            }
        }
        fn process(
            &self,
            _: Option<crate::resource_owner::ProcessIdentity>,
        ) -> Result<bool, ErrorInput> {
            Ok(true)
        }
        fn policy(&self) -> (&'static str, ErrorScope) {
            ("fixture", ErrorScope::named("gitOperationCancelled"))
        }
        fn unsettled(&self) -> ErrorInput {
            ErrorInput::message("unsettled fixture")
        }
        fn cancellation(&self) -> Option<sdable_core::command_execution::Cancellation<ErrorInput>> {
            Some(self.cancellation.clone().into_control())
        }
    }
    struct Observer;
    impl sdable_core::command_execution::CommandObserver for Observer {
        fn observe(&self, _: &[u8]) -> Result<(), ErrorInput> {
            Ok(())
        }
        fn check(&self) -> Result<(), ErrorInput> {
            Ok(())
        }
    }
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("started");
    let cancellation = agents::ToolRequestCancellation::default();
    let primary =
        ErrorScope::named("gitOperationCancelled").message("original effect cancellation");
    let expected = primary.error_id().unwrap().to_owned();
    let command_executor = executor(Arc::new(Owner {
        cancellation: cancellation.clone(),
        error: primary.into(),
    }));
    let worker_marker = marker.clone();
    let worker = std::thread::spawn(move || {
        let mut command = Command::new("/bin/sh");
        command
            .args(["-c", "touch \"$1\"; sleep 10", "effect-cancel"])
            .arg(worker_marker);
        command_executor.output_observed(
            command,
            None,
            Duration::from_secs(5),
            Box::new(()),
            Arc::new(Observer),
        )
    });
    let limit = Instant::now() + Duration::from_secs(3);
    while !marker.exists() {
        assert!(Instant::now() < limit);
        std::thread::sleep(Duration::from_millis(5));
    }
    cancellation.cancel();
    let error = ErrorScope::named("processTaskFailed").capture(worker.join().unwrap().unwrap_err());
    assert_eq!(error.error_id(), Some(expected.as_str()));
    assert!(
        !error.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}
