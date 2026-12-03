use sdable_core::error::ErrorInput;
use sdable_core::session::{SessionMessagePart, SessionMessagePartKind, SessionMessagePartStatus};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Write;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentNativeToolBinding {
    pub provider_session_id: String,
    pub provider_turn_id: String,
    pub provider_item_id: String,
    pub invocation_id: String,
    pub tool_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentToolInvocationBinding {
    pub invocation_id: String,
    pub part_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentTurnOutput {
    #[serde(default)]
    pub provider_duration_ms: Option<u64>,
    #[serde(default)]
    pub native_tool_bindings: Vec<AgentNativeToolBinding>,
    #[serde(default)]
    pub tool_invocation_bindings: Vec<AgentToolInvocationBinding>,
    pub provider_session_id: Option<String>,
    pub provider_turn_id: Option<String>,
    #[serde(default)]
    pub provider_turns: Vec<sdable_core::session::SessionProviderTurn>,
    pub interrupted: bool,
    pub assistant_message: String,
    pub parts: Vec<SessionMessagePart>,
}

#[derive(Debug, Clone)]
pub struct AgentTurnFailure {
    pub message: String,
    pub error: ErrorInput,
    pub handling_errors: Vec<ErrorInput>,
    pub outcome_unknown: bool,
}

impl AgentTurnFailure {
    pub fn unknown(error: impl Into<ErrorInput>) -> Self {
        let error = error.into();
        Self {
            message: error.as_error().to_string(),
            error,
            handling_errors: Vec::new(),
            outcome_unknown: true,
        }
    }

    pub fn with_handling_error(mut self, error: impl Into<ErrorInput>) -> Self {
        self.handling_errors.push(error.into());
        self
    }

    pub fn into_error(self) -> ErrorInput {
        if self.handling_errors.is_empty() {
            return self.error;
        }
        ErrorInput::combined(
            self.message,
            std::iter::once(self.error)
                .chain(self.handling_errors)
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::AgentTurnFailure;
    use sdable_core::error::{ErrorInput, ErrorScope};

    #[test]
    fn failure_conversion_keeps_primary_identity_and_cleanup_diagnostics() {
        let scope = ErrorScope::named("get_agent_catalog");
        let primary = scope.message("provider request failed");
        let expected_code = primary.code;
        let failure = AgentTurnFailure::from(ErrorInput::from(primary))
            .with_handling_error("provider cleanup failed");

        let converted = scope.capture(failure.into_error());
        let data = converted.diagnostic_data();

        assert_eq!(converted.code, expected_code);
        assert_eq!(converted.technical_detail, "provider request failed");
        assert_eq!(data["handlingErrors"].as_array().unwrap().len(), 1);
        assert_eq!(
            data["handlingErrors"][0]["message"],
            "provider cleanup failed"
        );
    }

    #[test]
    fn rpc_failure_keeps_native_object_and_io_cause_through_response() {
        let response = serde_json::json!({"jsonrpc":"2.0","id":7,"error":{"code":-32603,"message":"failed","data":{"token":"secret","details":{"cause":"routing"}},"extra":[1,2]}});
        let failure = super::rpc_response(&response, 7).unwrap().unwrap_err();
        let rpc = failure.find_source::<super::RpcResponseError>().unwrap();
        assert_eq!(rpc.error["extra"], serde_json::json!([1, 2]));
        assert_eq!(rpc.error["data"]["token"], "[redacted by Sdable]");
        assert!(!failure.as_error().to_string().contains("secret"));

        struct BrokenPipe;
        impl std::io::Write for BrokenPipe {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::Error::new(
                    std::io::ErrorKind::BrokenPipe,
                    "peer closed input",
                ))
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let failure = super::write_rpc(&mut BrokenPipe, serde_json::json!({"id":7})).unwrap_err();
        assert_eq!(
            failure.find_source::<std::io::Error>().unwrap().kind(),
            std::io::ErrorKind::BrokenPipe
        );
        let error = ErrorScope::named("agentTurnFailed").capture(failure);
        let response = serde_json::to_value(crate::response::AppResponse::failure(
            sdable_core::session_context::OutputLocale::ZhCn,
            error.clone(),
        ))
        .unwrap();
        let restored = crate::response::error_from_response(&response).unwrap();
        assert_eq!(restored.error_id(), error.error_id());
        assert!(
            restored.diagnostic_data()["sources"]
                .as_array()
                .unwrap()
                .iter()
                .any(|cause| cause["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("peer closed input")))
        );
    }
}

impl From<&'static str> for AgentTurnFailure {
    fn from(message: &'static str) -> Self {
        Self::from(ErrorInput::from(message))
    }
}

impl From<ErrorInput> for AgentTurnFailure {
    fn from(error: ErrorInput) -> Self {
        Self {
            message: error.as_error().to_string(),
            error,
            handling_errors: Vec::new(),
            outcome_unknown: false,
        }
    }
}

impl std::fmt::Display for AgentTurnFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for AgentTurnFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.error.as_error())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ContextPreparation {
    ContextCompaction,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InternalRetry {
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_attempts: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_retry_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentTurnSnapshot {
    #[serde(skip)]
    pub acp_message_parts: std::collections::BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub native_tool_bindings: Vec<AgentNativeToolBinding>,
    #[serde(default)]
    pub tool_invocation_bindings: Vec<AgentToolInvocationBinding>,
    #[serde(default)]
    pub provider_turns: Vec<sdable_core::session::SessionProviderTurn>,
    #[serde(default)]
    pub provider_duration_ms: Option<u64>,
    pub parts: Vec<SessionMessagePart>,
    #[serde(default)]
    pub context_preparation: Option<ContextPreparation>,
    #[serde(default)]
    pub internal_retry: Option<InternalRetry>,
}

impl AgentTurnSnapshot {
    pub fn assistant_text(&self) -> String {
        self.parts
            .iter()
            .filter(|part| part.kind == SessionMessagePartKind::Text)
            .map(|part| part.text.as_str())
            .collect::<Vec<_>>()
            .join("")
    }

    pub fn part_mut(&mut self, id: &str, kind: SessionMessagePartKind) -> &mut SessionMessagePart {
        let index = self.part_index(id, kind);
        &mut self.parts[index]
    }

    pub fn part_index(&mut self, id: &str, kind: SessionMessagePartKind) -> usize {
        if let Some(index) = self.parts.iter().position(|part| part.id == id) {
            return index;
        }
        self.parts.push(SessionMessagePart {
            provider_turn_id: None,
            provider_item_id: None,
            activity_kind: None,
            message_phase: None,
            id: id.to_string(),
            kind,
            text: String::new(),
            content: None,
            tool_name: None,
            tool_data: None,
            arguments: None,
            arguments_truncated: false,
            result: None,
            result_truncated: false,
            action_execution_id: None,
            status: SessionMessagePartStatus::Running,
        });
        self.parts.len() - 1
    }

    pub fn mark_running_incomplete(&mut self) {
        for part in &mut self.parts {
            if part.status == SessionMessagePartStatus::Running {
                part.status = SessionMessagePartStatus::Incomplete;
            }
        }
    }
}

pub fn write_rpc(stdin: &mut impl Write, value: Value) -> Result<(), ErrorInput> {
    let bytes = serde_json::to_vec(&value).map_err(ErrorInput::from)?;
    stdin.write_all(&bytes).map_err(ErrorInput::from)?;
    stdin.write_all(b"\n").map_err(ErrorInput::from)?;
    stdin.flush().map_err(ErrorInput::from)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonRpcEnvelope<'a> {
    Request {
        id: &'a Value,
        method: &'a str,
        params: Option<&'a Value>,
    },
    Notification {
        method: &'a str,
        params: Option<&'a Value>,
    },
    Response {
        id: &'a Value,
        result: Option<&'a Value>,
        error: Option<&'a Value>,
    },
    Invalid,
}

pub fn json_rpc_envelope(value: &Value) -> JsonRpcEnvelope<'_> {
    let Some(object) = value.as_object() else {
        return JsonRpcEnvelope::Invalid;
    };
    let method = object.get("method").and_then(Value::as_str);
    let id = object.get("id");
    let params = object.get("params");
    match (method, id) {
        (Some(method), Some(id)) => JsonRpcEnvelope::Request { id, method, params },
        (Some(method), None) => JsonRpcEnvelope::Notification { method, params },
        (None, Some(id)) if object.contains_key("result") || object.contains_key("error") => {
            JsonRpcEnvelope::Response {
                id,
                result: object.get("result"),
                error: object.get("error"),
            }
        }
        _ => JsonRpcEnvelope::Invalid,
    }
}

#[derive(Debug, Clone)]
pub struct RpcResponseError {
    pub error: Value,
}

impl RpcResponseError {
    pub fn from_value(error: &Value) -> Self {
        Self {
            error: super::visible_content::redact(error),
        }
    }
}

impl std::fmt::Display for RpcResponseError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.error.fmt(formatter)
    }
}

impl std::error::Error for RpcResponseError {}

pub fn rpc_response<'a>(value: &'a Value, id: i64) -> Option<Result<&'a Value, ErrorInput>> {
    let JsonRpcEnvelope::Response {
        id: response_id,
        result,
        error,
    } = json_rpc_envelope(value)
    else {
        return None;
    };
    if response_id.as_i64() != Some(id) {
        return None;
    }
    match (result, error) {
        (_, Some(error)) => Some(Err(ErrorInput::source(RpcResponseError::from_value(error)))),
        (Some(result), None) => Some(Ok(result)),
        (None, None) => Some(Err(sdable_core::error::ErrorInput::message(format!(
            "Agent JSON-RPC response {id} did not contain a result or error"
        )))),
    }
}

#[cfg(test)]
pub fn terminate_child(child: &mut std::process::Child) {
    if child.try_wait().ok().flatten().is_some() {
        return;
    }
    #[cfg(unix)]
    {
        unsafe {
            let _ = libc::kill(child.id() as libc::pid_t, libc::SIGTERM);
        }
    }
    #[cfg(not(unix))]
    {
        let _ = child.kill();
    }
}
