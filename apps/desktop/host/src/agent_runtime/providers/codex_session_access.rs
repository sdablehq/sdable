use crate::agents::{AgentSessionAccessReason, RpcResponseError};
use serde_json::Value;

pub(super) fn response_reason(
    method: &str,
    provider_session_id: &str,
    response: &RpcResponseError,
) -> Option<AgentSessionAccessReason> {
    if !matches!(method, "session/load" | "session/resume") {
        return None;
    }
    let error = &response.error;
    let inner: Value;
    let id = if error.get("code")?.as_i64()? == -32603 {
        let message = error.get("message")?.as_str()?;
        if message == "Internal error" {
            error
                .pointer("/data/details")?
                .as_str()?
                .strip_prefix("thread ")?
                .strip_suffix(" already has an active writer")?
        } else {
            // The ACP adapter can wrap the app-server error as a JSON string.
            inner = serde_json::from_str(message.strip_prefix("Error: ")?).ok()?;
            writer_thread_id(&inner)?
        }
    } else {
        writer_thread_id(error)?
    };
    let parsed = uuid::Uuid::parse_str(id).ok()?;
    (id == provider_session_id && parsed.hyphenated().to_string() == id)
        .then_some(AgentSessionAccessReason::InUse)
}

fn writer_thread_id(error: &Value) -> Option<&str> {
    if error.get("code")?.as_i64()? != -32600
        || error.pointer("/data/reason")?.as_str()? != "thread_active_writer"
    {
        return None;
    }
    error.pointer("/data/threadId")?.as_str()
}
