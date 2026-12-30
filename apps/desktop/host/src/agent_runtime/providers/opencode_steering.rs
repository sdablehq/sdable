use super::super::acp_transport::{self, AcpServer};
use super::super::steering::{
    SteeringBoundary, SteeringDelivery, SteeringResult, SteeringUnavailable,
};
use sdable_core::error::ErrorInput;
use serde_json::{Value, json};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// The Host records the cut only after the native output stream shows that a
/// different assistant message began, so the first B message waits for it.
const OUTPUT_HOLD_TIMEOUT: Duration = Duration::from_secs(10);
const POLL_INTERVAL: Duration = Duration::from_millis(100);

pub(in crate::agent_runtime) fn verify(result: &Value) -> Result<(), SteeringUnavailable> {
    if result.pointer("/_meta/steering/supported") != Some(&Value::Bool(true)) {
        return Err(SteeringUnavailable::NotDeclared);
    }
    Ok(())
}

pub(in crate::agent_runtime) fn deliver(
    server: &Arc<AcpServer>,
    session_id: &str,
    prompt: Value,
    _meta: Value,
    admission: &crate::agent_runtime::supervisor::Admission,
) -> Result<SteeringDelivery, ErrorInput> {
    let watch = server.begin_steering_consumption_watch(session_id)?;
    let response = server.request_steering(
        json!({ "sessionId": session_id, "prompt": prompt }),
        admission,
    );
    let response = match response {
        Ok(response) => response,
        Err(error) => {
            server.release_steering_consumption_watch(session_id, watch.generation);
            return Err(error);
        }
    };
    let receipt = match decode(&response) {
        Ok(receipt) => receipt,
        Err(error) => {
            server.release_steering_consumption_watch(session_id, watch.generation);
            return Err(error);
        }
    };
    match receipt {
        Receipt::NoRunningTurn => {
            server.release_steering_consumption_watch(session_id, watch.generation);
            Ok(SteeringDelivery::without_native(
                SteeringResult::NoRunningTurn,
            ))
        }
        Receipt::Injected => match await_consumption(server, session_id, &watch) {
            Ok(()) => Ok(SteeringDelivery::injected(Box::new(
                OpenCodeSteeringBoundary {
                    server: Arc::clone(server),
                    session_id: session_id.to_owned(),
                    generation: watch.generation,
                    released: false,
                },
            ))),
            Err(error) => {
                server.release_steering_consumption_watch(session_id, watch.generation);
                Err(error)
            }
        },
    }
}

fn await_consumption(
    server: &AcpServer,
    session_id: &str,
    watch: &acp_transport::native_steering::SteeringConsumptionWatch,
) -> Result<(), ErrorInput> {
    loop {
        match watch.receiver.recv_timeout(POLL_INTERVAL) {
            Ok(Ok(_)) => return Ok(()),
            Ok(Err(reason)) => return Err(ErrorInput::message(reason)),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                return Err(turn_ended_before_consumption());
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if !server.steering_consumption_turn_current(session_id, watch.generation) {
                    return Err(turn_ended_before_consumption());
                }
            }
        }
    }
}

fn turn_ended_before_consumption() -> ErrorInput {
    ErrorInput::message(
        "The original Turn ended before OpenCode confirmed that it consumed this input.",
    )
}

enum Receipt {
    Injected,
    NoRunningTurn,
}

fn decode(response: &Value) -> Result<Receipt, ErrorInput> {
    match (
        response.get("outcome").and_then(Value::as_str),
        response.get("reason").and_then(Value::as_str),
    ) {
        (Some("injected"), None) => Ok(Receipt::Injected),
        (Some("promptRequired"), Some("noRunningTurn")) => Ok(Receipt::NoRunningTurn),
        _ => Err(ErrorInput::message(format!(
            "OpenCode Steering result is unknown: {response}"
        ))),
    }
}

/// The assistant identity this update belongs to. OpenCode derives reasoning
/// identities as `<assistantMessageId>:reasoning:<ordinal>`; both parts belong
/// to the same assistant message.
fn assistant_message_identity(update: &Value) -> Option<&str> {
    let message_id = update
        .get("messageId")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())?;
    match update.get("sessionUpdate").and_then(Value::as_str) {
        Some("agent_message_chunk") => Some(message_id),
        Some("agent_thought_chunk") => Some(
            message_id
                .rsplit_once(":reasoning:")
                .filter(|(base, ordinal)| {
                    !base.is_empty()
                        && !ordinal.is_empty()
                        && ordinal.bytes().all(|byte| byte.is_ascii_digit())
                })
                .map_or(message_id, |(base, _)| base),
        ),
        _ => None,
    }
}

fn hold_first_message_of_consumption(release: &Arc<(Mutex<bool>, Condvar)>) {
    let (lock, ready) = &**release;
    let mut released = lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let deadline = Instant::now() + OUTPUT_HOLD_TIMEOUT;
    while !*released {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        let (guard, timeout) = ready
            .wait_timeout(released, remaining)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        released = guard;
        if timeout.timed_out() {
            break;
        }
    }
}

struct OpenCodeSteeringBoundary {
    server: Arc<AcpServer>,
    session_id: String,
    generation: u64,
    released: bool,
}

impl SteeringBoundary for OpenCodeSteeringBoundary {
    fn release(mut self: Box<Self>, _accepted: bool) -> Result<(), ErrorInput> {
        self.released = true;
        self.server
            .release_steering_consumption_watch(&self.session_id, self.generation);
        Ok(())
    }
}

impl Drop for OpenCodeSteeringBoundary {
    fn drop(&mut self) {
        if !self.released {
            self.server
                .release_steering_consumption_watch(&self.session_id, self.generation);
        }
    }
}

pub(in crate::agent_runtime) fn intercept(
    server: &AcpServer,
    value: &Value,
) -> Result<bool, ErrorInput> {
    let Some(update) = value.pointer("/params/update") else {
        return Ok(false);
    };
    let Some(session_id) = value.pointer("/params/sessionId").and_then(Value::as_str) else {
        return Ok(false);
    };
    let Some(identity) = assistant_message_identity(update) else {
        return Ok(false);
    };
    if let Some(release) = server.observe_steering_output_message(session_id, identity) {
        hold_first_message_of_consumption(&release);
    }
    Ok(false)
}

#[cfg(test)]
mod tests;
