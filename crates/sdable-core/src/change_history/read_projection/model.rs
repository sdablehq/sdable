use super::*;
use crate::{
    action::{ActionActor, ActionDomain, ActionKey, ActionStatus, ActionStepStatus},
    authority::{AttemptId, ReceiptId},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HistoryDisplay {
    Main,
    Detail,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HistoryTimeKind {
    Instant,
    LongRunning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HistoryLane {
    System,
    Human,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HistoryResult {
    None,
    Succeeded,
    Failed,
    Cancelled,
    NeedsInput,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryLocalizedText {
    #[serde(rename = "zhCN")]
    pub zh_cn: String,
    #[serde(rename = "enUS")]
    pub en_us: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum HistoryGroup {
    Attempt { attempt_id: AttemptId },
    Effect { receipt_id: ReceiptId },
    Accept { command_id: String },
    Cleanup { request_key: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum HistoryNodeContent {
    Action {
        execution_id: crate::action::ActionExecutionId,
        key: ActionKey,
        domain: ActionDomain,
        status: Option<ActionStatus>,
        supersedes_execution_id: Option<crate::action::ActionExecutionId>,
    },
    Event {
        event_kind: String,
    },
    Process {
        group: HistoryGroup,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryStepLine {
    pub id: String,
    pub key: String,
    pub status: ActionStepStatus,
    pub time_kind: HistoryTimeKind,
    pub end_recorded: bool,
    pub end_at_ms: Option<u64>,
    pub duration_ms: Option<u64>,
    pub anchor_event_id: String,
    pub first_sequence: u64,
    pub fragment: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryTimelineNode {
    pub id: String,
    pub anchor_event_id: String,
    pub first_sequence: u64,
    pub order_sequence: u64,
    pub order_slot: u8,
    pub display: HistoryDisplay,
    pub lane: HistoryLane,
    pub actor: Option<ActionActor>,
    pub time_kind: HistoryTimeKind,
    pub end_recorded: bool,
    pub end_at_ms: Option<u64>,
    pub duration_ms: Option<u64>,
    pub result: HistoryResult,
    pub fragment: bool,
    pub member_count: u64,
    pub step_count: u64,
    pub summaries_truncated: bool,
    pub title: HistoryLocalizedText,
    pub summaries: Vec<HistoryLocalizedText>,

    pub content: HistoryNodeContent,
}

#[derive(Clone)]
pub(in crate::change_history) struct ReadEvent {
    pub summary: HistorySummary,
    pub data: HistoryData,
}
