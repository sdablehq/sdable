use super::{ErrorInput, ErrorScope, capture::CapturedOutput};
use sdable_core::command_execution::CommandObserver;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};

pub(super) struct Observation {
    observer: Arc<dyn CommandObserver>,
    failure: Mutex<Option<ErrorInput>>,
}
impl Observation {
    pub(super) fn new(observer: Arc<dyn CommandObserver>) -> Arc<Self> {
        Arc::new(Self {
            observer,
            failure: Mutex::new(None),
        })
    }
    pub(super) fn stopped(&self, error: &ErrorInput) -> ErrorInput {
        self.observer.stopped(error)
    }
    fn record(&self, error: ErrorInput) -> ErrorInput {
        if let Ok(mut failure) = self.failure.lock() {
            return failure.get_or_insert(error).clone();
        }
        error
    }
}
pub(super) async fn read(
    mut pipe: impl AsyncRead + Unpin,
    observation: Arc<Observation>,
) -> Result<CapturedOutput, ErrorInput> {
    let mut buffer = [0u8; 4096];
    loop {
        let n = match pipe.read(&mut buffer).await {
            Ok(n) => n,
            Err(error) => {
                let error = ErrorInput::from(error);
                return Err(observation.record(error));
            }
        };
        if n == 0 {
            break;
        }
        if let Err(error) = observation.observer.observe(&buffer[..n]) {
            return Err(observation.record(error));
        }
    }
    if let Err(error) = observation.observer.finish() {
        return Err(observation.record(error));
    }
    Ok(CapturedOutput::empty())
}
pub(super) async fn watch(observation: Option<Arc<Observation>>) -> ErrorInput {
    let Some(observation) = observation else {
        return std::future::pending().await;
    };
    loop {
        let error = observation
            .failure
            .lock()
            .ok()
            .and_then(|failure| failure.clone());
        if let Some(error) = error {
            return error;
        }
        if let Err(error) = observation.observer.check() {
            return observation.record(error);
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}
pub(super) async fn watch_cancellation(
    cancellation: Option<(Arc<AtomicBool>, ErrorScope)>,
    label: &str,
) -> ErrorInput {
    let Some((cancelled, scope)) = cancellation else {
        return std::future::pending().await;
    };
    while !cancelled.load(Ordering::Acquire) {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let mut error = scope.message(format!("{label} stopped by Human"));
    if label == "observed material command" {
        error.context["observedCancellationSignal"] = serde_json::json!(true);
    }
    error.into()
}
