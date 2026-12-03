use sdable_core::error::ErrorInput;
use std::time::Duration;

pub(crate) fn call_budget(action: &str, request: &serde_json::Value) -> Duration {
    let operation = if action == "start" {
        request
            .get("timeoutSeconds")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0)
    } else {
        0
    };
    Duration::from_secs(operation.saturating_add(90))
}

pub(crate) fn cleanup_failure(primary: Option<ErrorInput>, cleanup: ErrorInput) -> ErrorInput {
    match primary {
        Some(primary) => {
            ErrorInput::combined("Startup test and cleanup failed", vec![primary, cleanup])
        }
        None => cleanup.context("Cleanup failed"),
    }
}

pub(crate) fn cleanup_workspace(
    path: &std::path::Path,
    stop: impl FnOnce() -> Result<(), ErrorInput>,
    remove: impl FnOnce() -> Result<(), ErrorInput>,
) -> Result<(), ErrorInput> {
    stop().map_err(|error| {
        let detail = format!("Workspace retained at {}", path.display());
        error.context(detail)
    })?;
    remove()
}

#[cfg(test)]
mod tests;
