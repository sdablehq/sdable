use crate::{agents, response};
use serde::{Deserialize, Serialize};

pub const DISPLAY_PAGE_MAX_PARTS: usize = 128;
pub const DISPLAY_PAGE_MAX_BYTES: usize = 128 * 1024;
pub const DISPLAY_FIELD_INLINE_BYTES: usize = 32 * 1024;
pub const DISPLAY_IMAGE_INLINE_BYTES: usize = 32 * 1024;
pub const DISPLAY_RANGE_MAX_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentPartWindow {
    pub event_id: String,
    pub start: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentContentField {
    Text,
    Arguments,
    Result,
    Content,
    Image,
    ToolData,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentContentRangeRef {
    pub event_id: String,
    pub part_id: Option<String>,
    pub field: AgentContentField,
    pub index: Option<usize>,
    pub inline_bytes: usize,
    pub total_bytes: usize,
    pub upstream_truncated: bool,
    pub history_snapshot_generation: u64,
    pub revision: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentPartPage {
    pub session_id: String,
    pub event_id: String,
    pub history_snapshot_generation: u64,
    pub revision: u64,
    pub start: usize,
    pub total: usize,
    pub has_more_before: bool,
    pub parts: Vec<sdable_core::session::SessionMessagePart>,
    pub content_ranges: Vec<AgentContentRangeRef>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentContentRange {
    pub session_id: String,
    pub event_id: String,
    pub part_id: Option<String>,
    pub field: AgentContentField,
    pub index: Option<usize>,
    pub offset: usize,
    pub next_offset: Option<usize>,
    pub total_bytes: usize,
    pub value: String,
    pub upstream_truncated: bool,
    pub history_snapshot_generation: u64,
    pub revision: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AgentHistoryStatus {
    Loaded,
    NotStarted,
    Establishing,
    ResumeOnly,
    Unavailable { reason: String, retryable: bool },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentEventPage {
    pub context_preparation: Option<AgentMessageContextPreparation>,
    pub internal_retry: Option<AgentMessageInternalRetry>,
    pub messages: Vec<sdable_core::session::SessionEvent>,
    #[serde(default)]
    pub part_windows: Vec<AgentPartWindow>,
    #[serde(default)]
    pub content_ranges: Vec<AgentContentRangeRef>,
    pub steering_boundaries: Vec<AgentSteeringBoundary>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unverified_input_position_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matched_input_turn_ids: Vec<String>,
    pub message_revisions: std::collections::BTreeMap<String, u64>,
    pub before_cursor: Option<String>,
    pub has_more: bool,
    pub history_snapshot_generation: u64,
    pub history: AgentHistoryStatus,
    pub history_error: Option<response::AppResponse>,
    pub governance_events: Vec<sdable_core::session::SessionEvent>,
    pub governance_read_through_sequence: Option<u64>,
    pub definition_save_commands: Vec<sdable_core::session::DefinitionSaveCommand>,
    pub definition_save_results: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSteeringBoundary {
    pub user_event_id: String,
    pub assistant_event_id: String,
    pub parts: Vec<AgentSteeringPartBoundary>,
}

impl AgentSteeringBoundary {
    pub(crate) fn at_output(
        user_event_id: &str,
        assistant_event_id: &str,
        parts: &[sdable_core::session::SessionMessagePart],
    ) -> Self {
        Self {
            user_event_id: user_event_id.to_owned(),
            assistant_event_id: assistant_event_id.to_owned(),
            parts: parts
                .iter()
                .map(|part| AgentSteeringPartBoundary {
                    part_id: part.id.clone(),
                    text_offset_utf16: part.text.encode_utf16().count(),
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSteeringPartBoundary {
    pub part_id: String,
    pub text_offset_utf16: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMessageContextPreparation {
    pub event_id: String,
    pub kind: agents::ContextPreparation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMessageInternalRetry {
    pub event_id: String,
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attempt: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_attempts: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_retry_at: Option<String>,
}

impl AgentMessageInternalRetry {
    pub fn new(event_id: &str, retry: &agents::InternalRetry) -> Self {
        Self {
            event_id: event_id.to_owned(),
            reason: retry.reason.clone(),
            attempt: retry.attempt,
            max_attempts: retry.max_attempts,
            next_retry_at: retry.next_retry_at.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMessagePartUpdate {
    pub index: usize,
    pub part: sdable_core::session::SessionMessagePart,
    pub append_text: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMessageUpdatePayload {
    pub provider_duration_ms: Option<u64>,
    pub provider_turns: Vec<sdable_core::session::SessionProviderTurn>,
    pub context_preparation: Option<agents::ContextPreparation>,
    pub internal_retry: Option<agents::InternalRetry>,
    pub stream_session_id: String,
    pub session_id: String,
    pub event_id: String,
    pub history_snapshot_generation: u64,
    pub revision: u64,
    pub sequence: u64,
    pub part_count: usize,
    pub parts: Vec<AgentMessagePartUpdate>,
    #[serde(default)]
    pub content_ranges: Vec<AgentContentRangeRef>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentTurnEventPage {
    pub session_id: String,
    pub turn_id: String,
    pub page: AgentEventPage,
}
