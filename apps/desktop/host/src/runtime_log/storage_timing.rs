use sdable_core::project_storage::observation::{WriteObservation, WriteOutcome};
use serde_json::{Value, json};
use std::time::Duration;

fn project_write_observation(observation: &WriteObservation) -> Option<Value> {
    (observation.queue_wait >= Duration::from_millis(250)
        || observation.lease_hold >= Duration::from_millis(250)
        || observation.attempts > 1
        || observation.outcome != WriteOutcome::Committed)
        .then(|| {
            json!({
                "projectId": observation.project_id,
                "operation": observation.operation,
                "queueMs": observation.queue_wait.as_millis(),
                "holdMs": observation.lease_hold.as_millis(),
                "attempts": observation.attempts,
                "outcome": observation.outcome.as_str(),
            })
        })
}

pub(crate) fn project_write(observation: &WriteObservation) {
    super::operation_trace::event(
        "storage",
        observation.operation,
        "queue",
        "observed",
        observation.queue_wait.as_micros() as u64,
    );
    super::operation_trace::event(
        "storage",
        observation.operation,
        "lease",
        observation.outcome.as_str(),
        observation.lease_hold.as_micros() as u64,
    );
    if let Some(data) = project_write_observation(observation) {
        super::host_diagnostics::record_observation("projectStorageWrite", data);
    }
}

fn session_observation(
    project: &str,
    elapsed: Duration,
    outcome: &str,
    busy: bool,
) -> Option<Value> {
    (busy || elapsed >= Duration::from_millis(250)).then(|| {
        json!({
            "projectId": project, "durationMs": elapsed.as_millis(),
            "outcome": outcome, "busy": busy,
        })
    })
}

pub(crate) fn session_write(project: &str, elapsed: Duration, outcome: &str, busy: bool) {
    super::operation_trace::event(
        "storage",
        "session",
        "write",
        outcome,
        elapsed.as_micros() as u64,
    );
    if let Some(data) = session_observation(project, elapsed, outcome, busy) {
        super::host_diagnostics::record_observation("sessionWrite", data);
    }
}

fn guard_observation(project: &str, role: &str, elapsed: Duration) -> Option<Value> {
    (elapsed >= Duration::from_secs(1)).then(|| {
        json!({
            "projectId": project, "role": role, "durationMs": elapsed.as_millis(),
        })
    })
}

pub(crate) fn project_guard(project: &str, role: &str, elapsed: Duration) {
    if let Some(data) = guard_observation(project, role, elapsed) {
        super::host_diagnostics::record_observation("projectStorageGuard", data);
    }
}

#[cfg(test)]
mod tests;
