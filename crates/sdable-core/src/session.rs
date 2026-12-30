mod definition_plan;
pub use definition_plan::{
    DefinitionMaterialBasis, DefinitionMaterialGeneration, DefinitionMaterialPhase,
    DefinitionPlanRepository, InitiativePlanAnchorSummary, ProjectPlanAnchorSummary,
    ProjectPlanConfirmation, ProjectPlanConfirmationRoute, ProjectPlanEntry,
    ProjectPlanInitiativeRequest, ProjectPlanReaderEntry, ProjectPlanReceipt,
    ProjectPlanReplayInput, ProjectPlanSubmission, ProjectPlanVersion, RevisionIntent,
    RevisionPlanContent, RevisionPlanSubmission, RevisionPlanVersion,
};
mod definition_preparation;
pub use definition_preparation::{
    DefinitionPreparation, DefinitionPreparationReservation, DefinitionRevisionBasis,
};
mod definition_review_facts;
pub use definition_review_facts::{DefinitionCandidateOutcome, DefinitionReviewFact};
mod definition_save;
pub use definition_save::DefinitionSaveCommand;
mod predefined;
pub use predefined::predefined_message_parts;
mod permission;
pub use permission::AgentPermissionMode;
mod intent;
pub use intent::{
    AgentIntent, AgentTrigger, IntentPromptSnapshot, SESSION_ROLE_REVISION_PREFIX,
    review_prompt_is_bound, session_role_revision, strip_session_role_revision,
    with_session_role_revision,
};
mod subagent_preference;
pub use subagent_preference::SubagentModelPreference;

use crate::{
    ProjectId,
    authority::{AttemptId, ChangeId, Stage},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SessionId(String);

impl SessionId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for SessionId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TurnId(String);

impl TurnId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for TurnId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentTurnStatus {
    Starting,
    Running,
    Cancelling,
    Completed,
    Failed,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentTurnPhase {
    Accepted,
    Dispatching,
    Dispatched,
    Streaming,
    Settling,
    Terminal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentTurnOutcome {
    Completed,
    Failed,
    Interrupted,
    Unknown,
}

impl AgentTurnStatus {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Interrupted)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionConfirmationBasis {
    pub change_revision: u64,
    pub workspace_head: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentTurn {
    #[serde(default)]
    pub provider_duration_ms: Option<u64>,
    #[serde(deserialize_with = "required_option")]
    pub provider_session_id: Option<String>,
    pub provider_turns: Vec<SessionProviderTurn>,
    #[serde(default)]
    pub definition_draft_basis: Option<DefinitionDraftBasis>,
    pub id: TurnId,
    #[serde(default)]
    pub intent_snapshot: Option<IntentPromptSnapshot>,
    pub session_id: SessionId,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    #[serde(default)]
    pub service_tier: Option<String>,
    #[serde(default)]
    pub action_execution_id: Option<String>,
    #[serde(default)]
    pub permission_mode: Option<String>,
    #[serde(default)]
    pub input_fingerprint: Option<String>,
    #[serde(default)]
    pub confirmed_definition_event_id: Option<String>,
    #[serde(default)]
    pub definition_confirmation_basis: Option<DefinitionConfirmationBasis>,
    pub event_id: String,
    pub status: AgentTurnStatus,
    #[serde(default = "default_turn_phase")]
    pub phase: AgentTurnPhase,
    #[serde(default)]
    pub outcome: Option<AgentTurnOutcome>,
    #[serde(default)]
    pub provider_turn_id: Option<String>,
    pub started_at_ms: u64,
    #[serde(default)]
    pub finished_at_ms: Option<u64>,
    #[serde(default)]
    pub error: Option<String>,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionDraftBasis {
    pub proposal_event_id: Option<String>,
}

fn default_turn_phase() -> AgentTurnPhase {
    AgentTurnPhase::Accepted
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionSpace {
    Changes,
    Specs,
    Principles,
    Guide,
    Settings,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SessionSubject {
    Change {
        #[serde(rename = "changeId")]
        change_id: ChangeId,
    },
    Spec {
        key: String,
    },
    Principle {
        key: String,
    },
}

impl SessionSubject {
    pub fn change_id(&self) -> Option<&ChangeId> {
        match self {
            Self::Change { change_id } => Some(change_id),
            Self::Spec { .. } | Self::Principle { .. } => None,
        }
    }

    pub fn key(&self) -> Option<&str> {
        match self {
            Self::Spec { key } | Self::Principle { key } => Some(key.as_str()),
            Self::Change { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionStatus {
    Disconnected,
    Connecting,
    Connected,
    #[serde(alias = "stopped")]
    Archived,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionEventKind {
    UserMessage,
    HumanCommand,
    AssistantMessage,
    ToolCall,
    ToolResult,
    SystemNotice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionMessagePartKind {
    Text,
    Reasoning,
    Plan,
    ToolCall,
    ActionExecution,
    Content,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionMessagePartStatus {
    Running,
    #[default]
    Complete,
    Incomplete,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionProviderTurn {
    pub provider_turn_id: String,
    #[serde(deserialize_with = "required_option")]
    pub started_at_ms: Option<u64>,
    #[serde(deserialize_with = "required_option")]
    pub completed_at_ms: Option<u64>,
    #[serde(deserialize_with = "required_option")]
    pub duration_ms: Option<u64>,
}

fn required_option<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

mod content_block;
mod native_source;
mod part_categories;
pub use content_block::SessionContentBlock;
pub use native_source::{SessionInteractionSource, SessionSourceAnchor};
pub use part_categories::SessionPartCategory;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionMessagePhase {
    Commentary,
    FinalAnswer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionActivityKind {
    Thinking,
    ReasoningSummary,
    ApprovalReview,
    ContextCompaction,
}

mod tool_data;
pub use tool_data::{SessionToolContent, SessionToolData, SessionToolKind, SessionToolLocation};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMessagePart {
    pub provider_turn_id: Option<String>,
    pub provider_item_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity_kind: Option<SessionActivityKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_phase: Option<SessionMessagePhase>,
    pub id: String,
    pub kind: SessionMessagePartKind,
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<SessionContentBlock>,
    #[serde(default)]
    pub tool_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_data: Option<SessionToolData>,
    #[serde(default)]
    pub arguments: Option<String>,
    #[serde(default)]
    pub arguments_truncated: bool,
    #[serde(default)]
    pub result: Option<String>,
    #[serde(default)]
    pub result_truncated: bool,
    #[serde(default)]
    pub action_execution_id: Option<String>,
    #[serde(default)]
    pub status: SessionMessagePartStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionMessageSource {
    Composer,
    Sdable,
    Delegated,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionEvent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_duration_ms: Option<u64>,
    pub provider_turns: Vec<SessionProviderTurn>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub image_offsets: Vec<usize>,
    #[serde(default)]
    pub source: Option<SessionMessageSource>,
    pub event_id: String,
    pub sequence: u64,
    pub kind: SessionEventKind,
    pub content: String,
    #[serde(default)]
    pub parts: Vec<SessionMessagePart>,
    #[serde(default)]
    pub provider_turn_id: Option<String>,
    #[serde(default)]
    pub interrupted: bool,
    #[serde(default)]
    pub replaces_event_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionCorrectionTarget {
    pub user_event: SessionAnchor,
    pub assistant_event: SessionAnchor,
    pub provider_turn_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSession {
    pub id: SessionId,
    #[serde(default)]
    pub parent_session_id: Option<SessionId>,
    #[serde(default)]
    pub delegated_from_turn_id: Option<TurnId>,
    #[serde(default)]
    pub delegated_task: Option<String>,
    #[serde(default)]
    pub delegated_order: Option<u64>,
    #[serde(default)]
    pub delegated_workspace: Option<String>,
    #[serde(default)]
    pub trigger: Option<AgentTrigger>,
    pub project_id: ProjectId,
    #[serde(default)]
    pub session_space: Option<SessionSpace>,
    #[serde(default)]
    pub subject: Option<SessionSubject>,
    #[serde(default)]
    pub context_change_ids: Vec<ChangeId>,
    #[serde(default)]
    pub created_stage: Option<Stage>,
    #[serde(default)]
    pub attempt_id: Option<AttemptId>,
    pub adapter: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    #[serde(default)]
    pub service_tier: Option<String>,
    pub status: SessionStatus,
    pub revision: u64,
    pub last_error: Option<String>,
    #[serde(default)]
    pub provider_session_id: Option<String>,
    #[serde(default)]
    pub provider_workspace: Option<String>,
    #[serde(default)]
    pub last_read_sequence: Option<u64>,
}

impl AgentSession {
    pub fn change_id(&self) -> Option<&ChangeId> {
        self.subject.as_ref().and_then(SessionSubject::change_id)
    }

    pub fn is_legacy(&self) -> bool {
        self.session_space.is_none()
    }

    pub fn provider_binding(&self) -> Option<(&str, &str)> {
        let provider_session_id = self
            .provider_session_id
            .as_deref()
            .filter(|value| !value.trim().is_empty())?;
        let workspace = self
            .provider_workspace
            .as_deref()
            .filter(|value| !value.trim().is_empty())?;
        Some((provider_session_id, workspace))
    }
}

#[derive(Debug, Clone)]
pub enum SessionError {
    DuplicateCommand(String),
    CommandPayloadMismatch(String),
    SessionNotFound(SessionId),
    TurnNotFound(TurnId),
    TurnAlreadyExists(TurnId),
    TurnInputMismatch(TurnId),
    ActiveTurnExists(SessionId),
    StaleRevision {
        expected: u64,
        actual: u64,
    },
    InvalidSessionTransition,
    TurnWriterMismatch,
    EventPayloadMismatch(String),
    EventOutOfOrder {
        expected: u64,
        actual: u64,
    },
    ReadBeyondTranscript {
        requested: u64,
        latest: u64,
    },
    LegacyOperationContent,
    Persistence(String),
    Caused {
        failure: Box<Self>,
        cause: crate::error::ErrorInput,
    },
}

impl SessionError {
    pub fn with_cause(self, cause: impl Into<crate::error::ErrorInput>) -> Self {
        Self::Caused {
            failure: Box::new(self),
            cause: cause.into(),
        }
    }

    pub fn root_failure(&self) -> &Self {
        match self {
            Self::Caused { failure, .. } => failure.root_failure(),
            other => other,
        }
    }
}

impl PartialEq for SessionError {
    fn eq(&self, other: &Self) -> bool {
        use SessionError::*;
        match (self.root_failure(), other.root_failure()) {
            (DuplicateCommand(a), DuplicateCommand(b))
            | (CommandPayloadMismatch(a), CommandPayloadMismatch(b))
            | (EventPayloadMismatch(a), EventPayloadMismatch(b))
            | (Persistence(a), Persistence(b)) => a == b,
            (SessionNotFound(a), SessionNotFound(b))
            | (ActiveTurnExists(a), ActiveTurnExists(b)) => a == b,
            (TurnNotFound(a), TurnNotFound(b))
            | (TurnAlreadyExists(a), TurnAlreadyExists(b))
            | (TurnInputMismatch(a), TurnInputMismatch(b)) => a == b,
            (
                StaleRevision {
                    expected: a,
                    actual: b,
                },
                StaleRevision {
                    expected: c,
                    actual: d,
                },
            )
            | (
                EventOutOfOrder {
                    expected: a,
                    actual: b,
                },
                EventOutOfOrder {
                    expected: c,
                    actual: d,
                },
            ) => a == c && b == d,
            (
                ReadBeyondTranscript {
                    requested: a,
                    latest: b,
                },
                ReadBeyondTranscript {
                    requested: c,
                    latest: d,
                },
            ) => a == c && b == d,
            (TurnWriterMismatch, TurnWriterMismatch)
            | (InvalidSessionTransition, InvalidSessionTransition)
            | (LegacyOperationContent, LegacyOperationContent) => true,
            (Caused { .. }, _) | (_, Caused { .. }) => {
                unreachable!("root failure has no cause wrapper")
            }
            _ => false,
        }
    }
}
impl Eq for SessionError {}

impl std::fmt::Display for SessionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateCommand(id) => write!(f, "session command already applied: {id}"),
            Self::CommandPayloadMismatch(id) => write!(f, "session command payload changed: {id}"),
            Self::SessionNotFound(id) => write!(f, "agent session not found: {}", id.as_str()),
            Self::TurnNotFound(id) => write!(f, "agent turn not found: {}", id.as_str()),
            Self::TurnAlreadyExists(id) => {
                write!(f, "agent turn already exists: {}", id.as_str())
            }
            Self::TurnInputMismatch(id) => {
                write!(f, "agent turn input changed: {}", id.as_str())
            }
            Self::ActiveTurnExists(id) => {
                write!(
                    f,
                    "agent session already has an active turn: {}",
                    id.as_str()
                )
            }
            Self::StaleRevision { expected, actual } => {
                write!(
                    f,
                    "stale session revision: expected {expected}, actual {actual}"
                )
            }
            Self::TurnWriterMismatch => {
                f.write_str("Turn command requires the registered Session Controller writer")
            }
            Self::InvalidSessionTransition => write!(f, "invalid agent session transition"),
            Self::EventPayloadMismatch(id) => write!(f, "agent event payload changed: {id}"),
            Self::EventOutOfOrder { expected, actual } => {
                write!(
                    f,
                    "agent event out of order: expected {expected}, actual {actual}"
                )
            }
            Self::ReadBeyondTranscript { requested, latest } => write!(
                f,
                "read marker is beyond the stored transcript: requested {requested}, latest {latest}"
            ),
            Self::LegacyOperationContent => {
                write!(f, "session data contains retired operation message parts")
            }
            Self::Persistence(message) => write!(f, "session persistence failed: {message}"),
            Self::Caused { failure, .. } => failure.fmt(f),
        }
    }
}

impl std::error::Error for SessionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Caused { cause, .. } => Some(cause.as_error()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum SessionCommandOutcome {
    Session(AgentSession),
    Sessions(Vec<AgentSession>),
    DelegatedFollowup {
        session: AgentSession,
        source_turn_id: TurnId,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionStore {
    #[serde(skip)]
    history_edits: Vec<history::HistoryEdit>,
    #[serde(skip)]
    turn_writer: std::sync::Weak<turn_command::WriteBasis>,
    sessions: BTreeMap<SessionId, AgentSession>,
    #[serde(skip)]
    navigation_summaries: BTreeMap<SessionId, SessionNavigationFacts>,
    #[serde(skip)]
    definition_preparation_reservations:
        BTreeMap<(SessionId, TurnId, String), DefinitionPreparationReservation>,
    #[serde(default)]
    message_queues: BTreeMap<SessionId, MessageQueue>,
    #[serde(default)]
    anchors: BTreeMap<SessionId, Vec<SessionAnchor>>,
    #[serde(skip)]
    plan_sources: BTreeMap<String, native_source::PlanVersionSource>,
    #[serde(skip)]
    initiative_sources: BTreeMap<String, native_source::InitiativeVersionSource>,
    #[serde(default)]
    part_categories: BTreeMap<TurnId, Vec<SessionPartCategory>>,
    #[serde(default)]
    definition_proposals: BTreeMap<String, DefinitionProposal>,
    #[serde(default)]
    definition_preparations: BTreeMap<TurnId, DefinitionPreparation>,
    #[serde(default)]
    definition_save_commands: BTreeMap<String, DefinitionSaveCommand>,
    #[serde(default)]
    definition_review_facts: BTreeMap<String, DefinitionReviewFact>,
    #[serde(default)]
    interaction_responses: BTreeMap<String, InteractionResponseFact>,
    #[serde(default)]
    interactions: BTreeMap<String, SessionInteraction>,
    #[serde(skip)]
    human_gate_changes: BTreeMap<(ChangeId, String), bool>,
    #[serde(default)]
    delegated_facts: BTreeMap<String, DelegatedFact>,
    #[serde(default)]
    pending_delegated_messages: BTreeMap<String, PendingDelegatedMessage>,
    #[serde(default)]
    pending_parent_deliveries: BTreeMap<TurnId, PendingParentDelivery>,
    #[serde(default)]
    turns: BTreeMap<TurnId, AgentTurn>,
    #[serde(default)]
    pending_delegated_followups: BTreeMap<SessionId, TurnId>,
    #[serde(default)]
    pending_action_receipts: BTreeMap<TurnId, String>,
    #[serde(default)]
    command_payloads: BTreeMap<String, String>,
    #[serde(default)]
    command_outcomes: BTreeMap<String, SessionCommandOutcome>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionReadRowCounts {
    pub sessions: usize,
    pub turns: usize,
    pub anchors: usize,
    pub part_categories: usize,
    pub queue_messages: usize,
    pub interactions: usize,
    pub interaction_responses: usize,
    pub command_receipts: usize,
    pub delegated_facts: usize,
}

impl SessionStore {
    pub fn row_counts(&self) -> SessionReadRowCounts {
        SessionReadRowCounts {
            sessions: self.sessions.len(),
            turns: self.turns.len(),
            anchors: self.anchors.values().map(Vec::len).sum(),
            part_categories: self.part_categories.values().map(Vec::len).sum(),
            queue_messages: self
                .message_queues
                .values()
                .map(|queue| queue.messages.len())
                .sum(),
            interactions: self.interactions.len(),
            interaction_responses: self.interaction_responses.len(),
            command_receipts: self.command_payloads.len() + self.command_outcomes.len(),
            delegated_facts: self.delegated_facts.len(),
        }
    }
}

mod action_receipt;
pub use sqlite::{SessionReadDiagnostic, SessionReadScope, observe_read_diagnostics};
mod anchors;
pub use anchors::{
    ConfirmedDefinitionReview, DefinitionProposal, SessionAnchor, SessionAnchorKind,
};
mod definition_review;
mod definition_revision_input;
pub use definition_review::{
    DefinitionReviewBundle, valid_document_file_path, validate_definition_review,
    validate_definition_review_for_binding, validate_document_file_paths,
    validate_documents_for_contract, validate_documents_for_workflow,
};
pub use definition_revision_input::DefinitionRevisionInput;
pub(crate) use definition_revision_input::validate_fields as validate_definition_revision_fields;
mod delegated_facts;
mod delegation;
pub use delegated_facts::{
    DelegatedFact, DelegatedFactAdmission, DelegatedFactKind, ParentDeliveryState,
    PendingDelegatedMessage, PendingParentDelivery,
};
pub use delegation::initial_delegated_turn_id;
mod interaction;
pub use interaction::{
    InteractionContinuation, InteractionKind, InteractionResult, SessionInteraction,
};
mod interaction_response;
pub use interaction_response::{
    InteractionResponseAdmission, InteractionResponseFact, InteractionResponseValue,
};
mod lifecycle;

pub(crate) use lifecycle::target_open_id;
mod structured_input;
pub use structured_input::StructuredInput;
mod message_queue;
mod message_steering;
pub use message_steering::SteeringSettlement;
mod navigation;
pub use navigation::{
    ChangeSessionFacts, ChangeSessionIdentity, ChangeSessionRead, ProjectSessionListEntry,
    ProjectSessionListPage, ProjectSessionListRow, SessionNavigationCursor, SessionNavigationFacts,
    SessionSummarySource,
};
mod input_sequence;
pub use input_sequence::{text_segments, utf16_len, validate_image_offsets};
mod persistence;
pub use message_queue::{
    MessageQueue, PromptDelivery, QueueMessageState, QueuePauseReason, QueuedMessage,
    QueuedMessageInput,
};
mod history;
mod placement;
pub use history::ideas::{
    IdeaAction, IdeaDraft, IdeaQuery, IdeaQueueState, IdeaSource, IdeaWriter,
};
pub use history::{
    AgentSteeringBoundary, AgentSteeringPartBoundary, AgentSteeringPosition, Experience,
    ExplorationAction, ExplorationQuery, HistoryEntry, HistoryWindow, StoredMessage,
};
pub use placement::SessionPlacement;
mod sqlite;
pub use sqlite::recover_non_turn_after_restart;
mod transcript;
mod turn;
mod turn_command;
pub use turn_command::{
    SessionTurnAuthority, SessionWriteScope, TurnAnchorCommand, TurnBeginCommand,
    TurnLifecycleCommand, TurnProjectRegistration,
};
#[cfg(any(test, feature = "test-support"))]
mod test_support;

fn stable_id(payload: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(payload.as_bytes());
    format!("session:{:x}", digest.finalize())
}

pub fn is_human_intent(kind: SessionEventKind) -> bool {
    matches!(
        kind,
        SessionEventKind::UserMessage | SessionEventKind::HumanCommand
    )
}

fn session_title(content: &str) -> Option<String> {
    let normalized = content.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() {
        return None;
    }
    let mut chars = normalized.chars();
    let title = chars.by_ref().take(48).collect::<String>();
    Some(if chars.next().is_some() {
        format!(
            "{}…",
            title.trim_end_matches(['.', ',', ';', ':', '。', '，', '；', '：'])
        )
    } else {
        title
    })
}

#[cfg(test)]
#[path = "../../../quality/cases/rust/sdable-core/session_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../quality/cases/rust/sdable-core/session/message_queue_tests.rs"]
mod message_queue_tests;
