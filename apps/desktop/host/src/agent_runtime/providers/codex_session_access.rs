use crate::agents::{AgentSessionAccessReason, RpcResponseError};
use serde_json::Value;

pub(super) fn response_reason(
    method: &str,
    response: &RpcResponseError,
) -> Option<AgentSessionAccessReason> {
    if !matches!(method, "session/load" | "session/resume")
        || response.error.get("code").and_then(Value::as_i64) != Some(-32603)
        || response.error.get("message").and_then(Value::as_str) != Some("Internal error")
    {
        return None;
    }
    let details = response.error.pointer("/data/details")?.as_str()?;
    let id = details
        .strip_prefix("thread ")?
        .strip_suffix(" already has an active writer")?;
    let parsed = uuid::Uuid::parse_str(id).ok()?;
    (parsed.hyphenated().to_string() == id).then_some(AgentSessionAccessReason::InUse)
}
