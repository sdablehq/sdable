use serde_json::{Value, json};
use std::sync::OnceLock;

fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("SDABLE_AGENT_TIMING").is_some_and(|v| v == "1"))
}

fn record(event: &str, session_id: &str, value: Value) {
    if !enabled() {
        return;
    }
    let mut data = match value {
        Value::Object(object) => Value::Object(object),
        _ => json!({}),
    };
    if let Some(object) = data.as_object_mut() {
        object.insert("event".into(), json!(event));
        object.insert("sessionId".into(), json!(session_id));
    }
    crate::runtime_log::host_diagnostics::record_observation("agentTiming", data);
}

pub(crate) fn phase(phase: &str, session_id: &str, turn_id: Option<&str>, detail: Value) {
    let mut data = match detail {
        Value::Object(object) => Value::Object(object),
        _ => json!({}),
    };
    if let Some(object) = data.as_object_mut() {
        object.insert("phase".into(), json!(phase));
        if let Some(turn_id) = turn_id {
            object.insert("turnId".into(), json!(turn_id));
        }
    }
    record("phase", session_id, data);
}

pub(crate) fn process_startup(
    session_id: &str,
    discovery: bool,
    spawn_ms: u64,
    initialize_ms: u64,
) {
    super::operation_trace::event(
        "agent",
        "startup",
        "spawn",
        "returned",
        spawn_ms.saturating_mul(1000),
    );
    super::operation_trace::event(
        "agent",
        "startup",
        "initialize",
        "returned",
        initialize_ms.saturating_mul(1000),
    );
    record(
        "processStartup",
        session_id,
        json!({
            "discovery": discovery,
            "spawnMs": spawn_ms,
            "initializeMs": initialize_ms,
        }),
    );
}

pub(crate) fn session_open(session_id: &str, method: &str, purpose: &str, duration_ms: u64) {
    super::operation_trace::event(
        "agent",
        "session",
        "open",
        "returned",
        duration_ms.saturating_mul(1000),
    );
    record(
        "sessionOpen",
        session_id,
        json!({
            "method": method,
            "purpose": purpose,
            "durationMs": duration_ms,
        }),
    );
}

pub(crate) fn acp_cancel(
    phase: &str,
    session_id: &str,
    request_id: i64,
    provider_session_id: Option<&str>,
    response: Option<&Value>,
) {
    if !enabled() {
        return;
    }
    let status = response
        .and_then(|value| value.pointer("/result/stopReason"))
        .and_then(Value::as_str)
        .filter(|value| {
            matches!(
                *value,
                "cancelled" | "end_turn" | "max_tokens" | "max_turn_requests" | "refusal"
            )
        });
    let error_code = response
        .and_then(|value| value.pointer("/error/code"))
        .and_then(Value::as_i64);
    record(
        "acpCancel",
        session_id,
        json!({
            "phase": phase, "requestId": request_id, "providerSessionId": provider_session_id,
            "status": status, "errorCode": error_code,
        }),
    );
}

pub(crate) fn acp_sidecar_line(session_id: &str, line: &str) {
    if !enabled() {
        return;
    }
    let Some(payload) = line
        .strip_prefix("SDABLE_ACP_CANCEL ")
        .filter(|value| value.len() <= 1024)
    else {
        return;
    };
    let Ok(value) = serde_json::from_str::<Value>(payload) else {
        return;
    };
    let Some(
        phase @ ("nativeTerminalObserved"
        | "connectorNativeTerminalRead"
        | "connectorPromptSent"
        | "connectorResponseRead"
        | "bridgeResponseWritten"
        | "connectorRequestCancelSent"
        | "connectorSessionCancelSent"),
    ) = value["phase"].as_str()
    else {
        return;
    };
    let status = value["status"].as_str().filter(|value| {
        matches!(
            *value,
            "interrupted"
                | "completed"
                | "failed"
                | "cancelled"
                | "end_turn"
                | "max_tokens"
                | "max_turn_requests"
                | "refusal"
        )
    });
    record(
        "acpCancel",
        session_id,
        json!({
            "phase": phase, "sourceTimestampUnixMs": value["timestampUnixMs"].as_u64(),
            "sourceProcessId": value["processId"].as_u64(), "requestId": acp_wire_id(&value["requestId"]),
            "hostRequestId": value["hostRequestId"].as_i64(), "providerSessionId": acp_wire_id(&value["providerSessionId"]),
            "providerTurnId": acp_wire_id(&value["providerTurnId"]), "status": status,
            "errorCode": value["errorCode"].as_i64(),
        }),
    );
}

fn acp_wire_id(value: &Value) -> Value {
    if let Some(id) = value.as_i64() {
        return json!(id);
    }
    let Some(id) = value.as_str() else {
        return Value::Null;
    };
    if uuid::Uuid::parse_str(id).is_ok()
        || id
            .strip_prefix("sdable:")
            .is_some_and(|id| id.parse::<u64>().is_ok())
    {
        json!(id)
    } else {
        Value::Null
    }
}

pub(crate) fn first_delta(session_id: &str, ttft_ms: Option<u64>, outcome: &str) {
    record(
        "firstDelta",
        session_id,
        json!({
            "ttftMs": ttft_ms,
            "outcome": outcome,
        }),
    );
}
