pub use agent_transport::rpc::{JsonRpcEnvelope, json_rpc_envelope};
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
    #[serde(skip)]
    pub(crate) stopped_before_dispatch: bool,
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
    pub(crate) prompt_delivery: Option<sdable_core::session::PromptDelivery>,
}

impl AgentTurnFailure {
    pub fn unknown(error: impl Into<ErrorInput>) -> Self {
        let error = error.into();
        Self {
            message: error.as_error().to_string(),
            error,
            handling_errors: Vec::new(),
            outcome_unknown: true,
            prompt_delivery: None,
        }
    }

    pub(crate) fn with_delivery(mut self, delivery: sdable_core::session::PromptDelivery) -> Self {
        self.prompt_delivery = Some(delivery);
        self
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
            prompt_delivery: None,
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
    agent_transport::rpc::write_rpc(stdin, &value).map_err(ErrorInput::from)
}

#[derive(Debug, Clone)]
pub struct RpcResponseError {
    pub error: Value,
}

impl RpcResponseError {
    pub fn from_value(error: &Value) -> Self {
        let mut error = super::visible_content::redact(error);
        crate::agents::diagnostic_text::redact_error_strings(&mut error);
        Self { error }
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
