use super::*;
use crate::control_plane::{process::tasks, task_supervisor::TaskLifetime};
use sdable_core::error::ErrorScope;
use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll},
};
use tokio::sync::oneshot;

type Completion = Result<(), ErrorInput>;

pub(crate) struct ProcessReader {
    receiver: oneshot::Receiver<Completion>,
    completion: Arc<parking_lot::Mutex<Option<Completion>>>,
}
impl ProcessReader {
    pub(crate) fn is_finished(&self) -> bool {
        self.completion.lock().is_some()
    }
    pub(crate) fn failure(&self) -> Option<ErrorInput> {
        self.completion
            .lock()
            .as_ref()
            .and_then(|result| result.as_ref().err())
            .cloned()
    }
    pub(super) fn try_finish(&mut self) -> Option<Completion> {
        match self.receiver.try_recv() {
            Ok(result) => Some(result),
            Err(oneshot::error::TryRecvError::Empty) => None,
            Err(oneshot::error::TryRecvError::Closed) => Some(self.closed()),
        }
    }
    fn closed(&self) -> Completion {
        self.completion.lock().clone().unwrap_or_else(|| {
            Err(ErrorScope::named("hostTaskSupervisionFailed")
                .message("process reader settlement did not publish its result")
                .into())
        })
    }
}
impl Future for ProcessReader {
    type Output = Completion;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Completion> {
        match Pin::new(&mut self.receiver).poll(cx) {
            Poll::Ready(Ok(result)) => Poll::Ready(result),
            Poll::Ready(Err(_)) => Poll::Ready(self.closed()),
            Poll::Pending => Poll::Pending,
        }
    }
}

pub(crate) fn start_owned_reader(
    activity: &ProcessActivityGuard,
    operation: &'static str,
    work: impl FnOnce() -> Completion + Send + 'static,
) -> Result<ProcessReader, ErrorInput> {
    start_owned_reader_with_settlement(activity, operation, work, |_| Ok(()))
}

pub(crate) fn start_owned_reader_with_settlement(
    activity: &ProcessActivityGuard,
    operation: &'static str,
    work: impl FnOnce() -> Completion + Send + 'static,
    settle: impl FnOnce(Completion) -> Completion + Send + 'static,
) -> Result<ProcessReader, ErrorInput> {
    let record = Arc::clone(&activity.0);
    let completion = Arc::new(parking_lot::Mutex::new(None));
    let received = Arc::clone(&completion);
    let (sender, receiver) = oneshot::channel();
    let callback = move |outcome: Result<Completion, sdable_core::error::ScopedError>| async move {
        let result = outcome
            .map_err(ErrorInput::from)
            .and_then(|result| result)
            .map_err(|error| {
                ErrorInput::from(ErrorScope::named("processTaskFailed").capture(error))
            });
        *received.lock() = Some(result.clone());
        if let Err(error) = &result {
            record.failure(error.clone());
            tasks::report(ErrorScope::named("processTaskFailed").capture(error.clone()));
        }
        let handling = crate::response::unwind::sync(
            operation,
            std::panic::AssertUnwindSafe(|| settle(result.clone())),
        )
        .map_err(ErrorInput::from)
        .and_then(|result| result);
        let result = match handling {
            Ok(()) => result,
            Err(handling) => {
                let mut error = ErrorScope::named("processTaskFailed")
                    .capture(result.err().unwrap_or_else(|| handling.clone()));
                let handling = ErrorScope::named("processTaskFailed").capture(handling);
                if error.error_id() != handling.error_id() {
                    error.handling_failed(handling);
                }
                record.failure(error.clone().into());
                *received.lock() = Some(Err(error.clone().into()));
                let _ = sender.send(Err(error.clone().into()));
                return Err(error);
            }
        };
        let _ = sender.send(result);
        Ok(())
    };
    if let Err(rejected) = tasks::try_submit_blocking(
        operation,
        TaskLifetime::Shutdown,
        move || tasks::outcome(work()),
        callback,
    ) {
        return Err(rejected.error.into());
    }
    Ok(ProcessReader {
        receiver,
        completion,
    })
}
