use sdable_core::{
    command_execution::CommandExecutor,
    error::{ErrorInput, ErrorScope},
};
use std::{
    process::{Command, Output},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

type Check = Arc<dyn Fn() -> Result<(), ErrorInput> + Send + Sync>;
struct HostCommandExecutor {
    cleanup: bool,
    cancellation: Option<sdable_core::command_execution::Cancellation<ErrorInput>>,
    check: Option<Check>,
}
impl HostCommandExecutor {
    fn check(&self) -> Result<(), ErrorInput> {
        if let Some(cancellation) = &self.cancellation {
            cancellation.check()?;
        }
        if let Some(check) = &self.check {
            check()?;
        }
        Ok(())
    }
}
impl HostCommandExecutor {
    #[expect(
        clippy::disallowed_methods,
        reason = "An admitted blocking material worker awaits the existing owned observed process executor."
    )]
    fn observed(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
        observe_stdout: bool,
    ) -> Result<Output, ErrorInput> {
        self.check()?;
        let cancelled = Arc::new(AtomicBool::new(false));
        let signal = cancelled.clone();
        let _registration = self
            .cancellation
            .as_ref()
            .map(|request| request.on_cancel(move || signal.store(true, Ordering::Release)));
        super::wait_for_owned_output(async {
            let work = super::output::run_observed(
                command,
                input,
                Instant::now(),
                timeout,
                cancelled.clone(),
                lease,
                None,
                observer,
                "observed material command",
                self.cleanup,
                observe_stdout,
            );
            tokio::pin!(work);
            let mut primary = None;
            let result = loop {
                tokio::select! {
                    result = &mut work => break result,
                    _ = tokio::time::sleep(Duration::from_millis(25)), if primary.is_none() => {
                        if let Err(error) = self.check() { primary = Some(error); cancelled.store(true, Ordering::Release); }
                    }
                }
            };
            let primary = primary.or_else(|| {
                (cancelled.load(Ordering::Acquire) && super::observed_cancellation_signal(&result))
                    .then(|| self.check().err())
                    .flatten()
            });
            match (primary, result) {
                (None, result) => result,
                (Some(primary), Ok(_)) => Err(primary),
                (Some(primary), Err(handling)) => {
                    let mut original = ErrorScope::named("processTaskFailed").capture(primary);
                    original
                        .handling_failed(ErrorScope::named("processTaskFailed").capture(handling));
                    Err(original.into())
                }
            }
        })
    }
}

impl CommandExecutor for HostCommandExecutor {
    fn output_observed(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        self.observed(command, input, timeout, lease, observer, true)
    }
    fn output_cleanup(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        self.observed(command, input, timeout, lease, observer, false)
    }
    #[expect(
        clippy::disallowed_methods,
        reason = "An admitted blocking material worker awaits the existing owned process executor."
    )]
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        self.check()?;
        if self.cleanup || (self.cancellation.is_none() && self.check.is_none()) {
            return super::wait_for_owned_output(super::output::run_output_leased(
                command,
                input,
                timeout,
                "material command",
                None,
                self.cleanup,
                Some(lease),
            ));
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        let signal = cancelled.clone();
        let _registration = self
            .cancellation
            .as_ref()
            .map(|request| request.on_cancel(move || signal.store(true, Ordering::Release)));
        super::wait_for_owned_output(async {
            let work = super::output::run_controlled_labeled(
                command,
                input,
                Instant::now(),
                timeout,
                cancelled.clone(),
                lease,
                None,
                "material command",
            );
            tokio::pin!(work);
            let mut primary = None;
            let result = loop {
                tokio::select! {
                    result = &mut work => break result,
                    _ = tokio::time::sleep(Duration::from_millis(25)), if primary.is_none() => {
                        if let Err(error) = self.check() {
                            primary = Some(error);
                            cancelled.store(true, Ordering::Release);
                        }
                    }
                }
            };
            let primary = primary.or_else(|| self.check().err());
            match (primary, result) {
                (None, result) => result,
                (Some(primary), Ok(_)) => Err(primary),
                (Some(primary), Err(handling)) => {
                    let mut original = ErrorScope::named("processTaskFailed").capture(primary);
                    original
                        .handling_failed(ErrorScope::named("processTaskFailed").capture(handling));
                    Err(original.into())
                }
            }
        })
    }
}

pub(crate) fn command_executor() -> Arc<dyn CommandExecutor> {
    executor(false)
}
pub(crate) fn command_executor_for_cleanup() -> Arc<dyn CommandExecutor> {
    executor(true)
}
pub(crate) fn command_executor_for_request(
    cancellation: Option<sdable_core::command_execution::Cancellation<ErrorInput>>,
    check: Check,
) -> Arc<dyn CommandExecutor> {
    Arc::new(HostCommandExecutor {
        cleanup: false,
        cancellation,
        check: Some(check),
    })
}
fn executor(cleanup: bool) -> Arc<dyn CommandExecutor> {
    Arc::new(HostCommandExecutor {
        cleanup,
        cancellation: None,
        check: None,
    })
}
#[cfg(test)]
mod tests;
