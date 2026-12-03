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
    tauri::async_runtime::spawn_blocking(operation)
        .await
        .map_err(|error| {
            ErrorInput::from(ErrorScope::named("hostBlockingTaskFailed").source(error))
                .context(format!("{label} worker failed"))
        })?
}

#[cfg(test)]
mod tests;
