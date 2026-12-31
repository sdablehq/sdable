#![deny(unused_must_use)]

use sdable_core::error::{ErrorInput, ErrorScope};

#[expect(
    clippy::disallowed_methods,
    reason = "The admitted owner awaits this finite worker; existing domain and resource owners retain required settlement."
)]
pub(crate) async fn run<T: Send + 'static>(
    label: &'static str,
    operation: impl FnOnce() -> Result<T, ErrorInput> + Send + 'static,
) -> Result<T, ErrorInput> {
    let operation = crate::runtime_log::operation_trace::blocking(operation);
    tauri::async_runtime::spawn_blocking(move || {
        let _activity =
            crate::runtime_log::host_diagnostics::crashes::activity("background", label);
        operation()
    })
    .await
    .map_err(|error| {
        let scope = ErrorScope::named("hostBlockingTaskFailed");
        let failure = match error {
            tauri::Error::JoinError(join) if join.is_panic() => {
                // Display for a JoinError includes the original panic text.
                let task = join.id().to_string();
                let mut failure =
                    crate::response::unwind::panic_failure_in(scope, label, join.into_panic());
                failure.context["runtimeTaskId"] = task.into();
                failure
            }
            error => scope.source(error),
        };
        ErrorInput::from(failure).context(format!("{label} worker failed"))
    })?
}

#[cfg(test)]
mod tests;
