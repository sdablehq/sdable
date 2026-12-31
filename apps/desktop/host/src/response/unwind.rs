use futures_util::FutureExt;
use sdable_core::error::{ErrorScope, ScopedError};
use std::{any::Any, future::Future, panic::UnwindSafe};

pub(crate) fn panic_failure(operation: &str, payload: Box<dyn Any + Send>) -> ScopedError {
    panic_failure_in(ErrorScope::named("hostTaskPanicked"), operation, payload)
}

pub(crate) fn panic_failure_in(
    scope: ErrorScope,
    operation: &str,
    payload: Box<dyn Any + Send>,
) -> ScopedError {
    let detail = payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "non-string panic payload".into());
    let detail = crate::runtime_log::host_diagnostics::panic_description(&detail);
    let mut error = scope.message(format!(
        "{detail}; execution outcome may be unknown; do not replay automatically"
    ));
    error.context = serde_json::json!({"operation":operation,"executionOutcome":"unconfirmed"});
    error
}

pub(crate) fn join_failure(operation: &str, error: tokio::task::JoinError) -> ScopedError {
    let task_id = error.id().to_string();
    let mut failure = if error.is_panic() {
        panic_failure(operation, error.into_panic())
    } else {
        let mut failure = ErrorScope::named("hostTaskCancelled")
            .message("Task cancelled; cancellation does not prove its resources stopped");
        failure.context =
            serde_json::json!({"operation":operation,"executionOutcome":"unconfirmed"});
        failure
    };
    failure.context["runtimeTaskId"] = task_id.into();
    failure
}

pub(crate) fn tauri_join_failure(operation: &str, error: tauri::Error) -> ScopedError {
    match error {
        tauri::Error::JoinError(error) => join_failure(operation, error),
        error => ErrorScope::named("hostTaskSupervisionFailed").source(error),
    }
}

pub(crate) fn sync<T>(
    operation: &str,
    work: impl FnOnce() -> T + UnwindSafe,
) -> Result<T, ScopedError> {
    std::panic::catch_unwind(work).map_err(|payload| panic_failure(operation, payload))
}

pub(crate) async fn future<F: Future + UnwindSafe>(
    operation: &str,
    work: F,
) -> Result<F::Output, ScopedError> {
    work.catch_unwind()
        .await
        .map_err(|payload| panic_failure(operation, payload))
}
