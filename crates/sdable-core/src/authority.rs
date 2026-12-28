use crate::{ProjectId, acceptance::AcceptProgress};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[cfg(test)]
use std::{fs, io};

pub type Revision = u64;

pub(crate) const SAVED_CHANGE_CONTENT_SQL: &str = "trim(description, char(9,10,11,12,13,32,133,160,5760,8192,8193,8194,8195,8196,8197,8198,8199,8200,8201,8202,8232,8233,8239,8287,12288)) <> ''";

pub fn change_has_saved_content(description: &str) -> bool {
    !description.trim().is_empty()
}

macro_rules! id_type {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self(value)
            }
        }
    };
}

id_type!(ChangeId);
id_type!(WorkspaceId);
id_type!(AttemptId);
id_type!(CommandId);
id_type!(ReceiptId);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Draft,
    Running,
    Ready,
    Done,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransitionOwner {
    C1,
    R1,
    W1,
    A1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReceiptState {
    Prepared,
    Settled,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttemptState {
    Allocating,
    Bound,
    Failed,
    Retired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum WorkspaceState {
    #[default]
    Planned,
    Active,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRecord {
    pub id: Option<WorkspaceId>,
    #[serde(default)]
    pub state: WorkspaceState,
    #[serde(default)]
    pub base_ref: Option<String>,
    #[serde(default)]
    pub base_head: Option<String>,
    #[serde(default)]
    pub revision: Revision,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FileRestoration {
    pub commit: String,
    pub path: String,
    pub oid: String,
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftGitObservation {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restoration: Option<FileRestoration>,
    pub ref_name: String,
    pub commit: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionSpecDocument {
    pub capability: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionContextDocument {
    pub context: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionFileDocument {
    pub path: String,
    pub content: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionDocuments {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<references::DefinitionReference>,
    #[serde(default)]
    pub proposal: String,
    #[serde(default)]
    pub specs: Vec<DefinitionSpecDocument>,
    #[serde(default)]
    pub design: String,
    #[serde(default)]
    pub tasks: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contexts: Vec<DefinitionContextDocument>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<DefinitionFileDocument>,
}

impl DefinitionDocuments {
    pub const STRUCTURED_REQUIRED_FIELDS: [&str; 4] = ["proposal", "specs", "design", "tasks"];
    pub const EXTERNAL_REQUIRED_FIELDS: [&str; 1] = ["files"];

    pub fn uses_files(&self) -> bool {
        !self.files.is_empty()
    }

    pub fn spec_delta_capability(path: &str) -> Option<&str> {
        let capability = path
            .trim()
            .strip_prefix("specs/")?
            .strip_suffix("/spec.md")?;
        (!capability.is_empty()
            && crate::action::definition_plan::valid_capability_path(capability))
        .then_some(capability)
    }

    pub fn has_spec_delta_shape(path: &str) -> bool {
        path.trim()
            .strip_prefix("specs/")
            .is_some_and(|path| path.ends_with("/spec.md"))
    }

    pub fn file_spec_documents(&self) -> Vec<DefinitionSpecDocument> {
        self.files
            .iter()
            .filter_map(|file| {
                let capability = Self::spec_delta_capability(&file.path)?;
                Some(DefinitionSpecDocument {
                    capability: capability.to_owned(),
                    content: file.content.clone(),
                })
            })
            .collect()
    }
}

pub fn definition_documents_fingerprint(documents: &DefinitionDocuments) -> String {
    let serialized = serde_json::to_vec(documents)
        .expect("DefinitionDocuments only contains serializable strings");
    format!("definition-documents:{:x}", Sha256::digest(serialized))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ExecutionState {
    #[default]
    Idle,
    Active,
    AwaitRun,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeRecord {
    pub id: ChangeId,
    pub project_id: ProjectId,
    pub title: String,
    pub stage: Stage,
    #[serde(default)]
    pub created_at_ms: Option<u64>,
    #[serde(default)]
    pub stage_entered_at_ms: Option<u64>,
    #[serde(default)]
    pub stage_entry_times: std::collections::BTreeMap<String, u64>,
    #[serde(default)]
    pub execution_state: ExecutionState,
    pub revision: Revision,
    pub attempt_id: Option<AttemptId>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub spec_keys: Vec<String>,
    #[serde(default)]
    pub spec_impacts: Vec<SpecImpact>,
    #[serde(default)]
    pub requirement_keys: Vec<String>,
    #[serde(default)]
    pub requirements: Vec<RequirementRecord>,
    #[serde(default)]
    pub principle_keys: Vec<String>,
    #[serde(default)]
    pub context_change_ids: Vec<ChangeId>,
    #[serde(default)]
    pub destination_ref: Option<String>,
    #[serde(default)]
    pub observation: Option<DraftGitObservation>,
    #[serde(default)]
    pub frozen_definition: Option<FrozenDefinition>,
    #[serde(default)]
    pub candidate_basis: Option<String>,
    #[serde(default)]
    pub open_spec_change_name: Option<String>,
    #[serde(default)]
    pub workspace: WorkspaceRecord,
    #[serde(default, rename = "definitionWorktreePath", skip_serializing)]
    pub legacy_definition_worktree_path: Option<String>,
    #[serde(default)]
    pub definition_fingerprint: Option<String>,
    #[serde(default)]
    pub definition_documents: Option<DefinitionDocuments>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub draft_originals: Vec<references::Original>,
    #[serde(default)]
    pub predecessor_change_id: Option<ChangeId>,
    #[serde(default)]
    pub definition_revision: Option<definition_revision::DefinitionRevision>,
    #[serde(default, skip_serializing_if = "definition_edit_revision_is_zero")]
    pub definition_edit_revision: Revision,
    #[serde(default, skip_serializing_if = "review_revision_is_zero")]
    pub review_revision: Revision,
}

fn review_revision_is_zero(revision: &Revision) -> bool {
    *revision == 0
}

fn definition_edit_revision_is_zero(revision: &Revision) -> bool {
    *revision == 0
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RequirementId(String);

impl RequirementId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for RequirementId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RequirementOperation {
    Added,
    Modified,
    Removed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum RequirementKind {
    #[default]
    OpenSpec,
    VisualResult,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequirementDefinition {
    #[serde(default)]
    pub kind: RequirementKind,
    pub spec: String,
    pub operation: RequirementOperation,
    pub content: String,
    pub scenarios: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequirementRecord {
    pub id: RequirementId,
    pub change_id: ChangeId,
    #[serde(default)]
    pub kind: RequirementKind,
    pub spec: String,
    pub operation: RequirementOperation,
    pub content: String,
    pub scenarios: Vec<String>,
    pub content_fingerprint: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SpecImpactKind {
    Added,
    Modified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecImpact {
    pub key: String,
    pub title: String,
    pub kind: SpecImpactKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrozenDefinition {
    pub revision: Revision,
    pub destination_ref: String,
    pub destination_head: String,
    pub semantic_fingerprint: String,
    pub spec_keys: Vec<String>,
    pub requirement_keys: Vec<String>,
    pub principle_keys: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PreflightBlocker {
    NotFrozen,
    NoAttempt,
    WorktreeMissing,
    DestinationAdvanced,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionPreflight {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub revision: Revision,
    pub stage: Stage,
    pub eligible: bool,
    pub blockers: Vec<PreflightBlocker>,
    pub attempt_id: Option<AttemptId>,
    pub worktree_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttemptRecord {
    pub id: AttemptId,
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub target_ref: String,
    #[serde(default)]
    pub workspace_id: Option<WorkspaceId>,
    #[serde(default, rename = "worktreePath", skip_serializing)]
    pub legacy_worktree_path: Option<String>,
    #[serde(default, rename = "allocationReceiptId", skip_serializing)]
    pub legacy_allocation_receipt_id: Option<ReceiptId>,
    pub state: AttemptState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriterLease {
    pub project_id: ProjectId,
    pub holder: String,
    pub epoch: u64,
    pub fence: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectReceipt {
    pub id: ReceiptId,
    pub project_id: ProjectId,
    #[serde(default)]
    pub change_id: Option<ChangeId>,
    pub lease: WriterLease,
    pub description: String,
    pub state: ReceiptState,
    pub result: Option<String>,
}

#[derive(Debug, Clone)]
pub enum AuthorityError {
    DuplicateCommand(CommandId),
    CommandPayloadMismatch(CommandId),
    EmptyChangeTitle,
    EmptyChangeContent,
    DraftRequirementsUnsupported,
    ChangeNotFound(ChangeId),
    UnsupportedContentFormat(ChangeId),
    ContentDecode(String),
    InvalidContextChanges(String),
    ProjectMismatch,
    StaleRevision {
        expected: Revision,
        actual: Revision,
    },
    HistoryActionTypeConflict {
        execution_id: String,
        expected: crate::action::ActionKey,
        actual: crate::action::ActionKey,
    },
    HistoryVersionChanged {
        expected: u64,
        actual: u64,
    },
    InvalidTransition {
        from: Stage,
        to: Stage,
    },
    WrongTransitionOwner {
        expected: TransitionOwner,
        actual: TransitionOwner,
    },
    LeaseHeld(ProjectId),
    LeaseNotFound(ProjectId),
    StaleLease,
    ReceiptNotFound(ReceiptId),
    ReceiptChangeMismatch(ReceiptId),
    ReceiptAlreadySettled(ReceiptId),
    AttemptNotFound(AttemptId),
    AttemptConflict(AttemptId),
    AttemptPathOutsideManagedRoot(AttemptId),
    FrozenChange(ChangeId),
    ExecutionNotPrepared(ChangeId),
    InvalidExecutionState {
        expected: ExecutionState,
        actual: ExecutionState,
    },
    CleanupConflict {
        request: cleanup::CleanupRequestIdentity,
        attempt: cleanup::CleanupConflictAttempt,
        diagnostic: String,
    },
    CleanupRequestNotFound(String),
    AcceptFinalizationPending(ChangeId),
    PendingDefinitionRevision(ChangeId),
    CandidateReviewInvalid(String),
    WorkspaceRecoveryInvalid(String),
    Persistence(String),
    Caused {
        failure: Box<Self>,
        cause: crate::error::ErrorInput,
    },
}

impl AuthorityError {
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

impl PartialEq for AuthorityError {
    fn eq(&self, other: &Self) -> bool {
        use AuthorityError::*;
        match (self.root_failure(), other.root_failure()) {
            (DuplicateCommand(a), DuplicateCommand(b))
            | (CommandPayloadMismatch(a), CommandPayloadMismatch(b)) => a == b,
            (ChangeNotFound(a), ChangeNotFound(b))
            | (UnsupportedContentFormat(a), UnsupportedContentFormat(b))
            | (FrozenChange(a), FrozenChange(b))
            | (ExecutionNotPrepared(a), ExecutionNotPrepared(b))
            | (AcceptFinalizationPending(a), AcceptFinalizationPending(b))
            | (PendingDefinitionRevision(a), PendingDefinitionRevision(b)) => a == b,
            (ContentDecode(a), ContentDecode(b))
            | (InvalidContextChanges(a), InvalidContextChanges(b))
            | (CandidateReviewInvalid(a), CandidateReviewInvalid(b))
            | (WorkspaceRecoveryInvalid(a), WorkspaceRecoveryInvalid(b))
            | (Persistence(a), Persistence(b)) => a == b,
            (
                CleanupConflict {
                    request: a,
                    attempt: b,
                    diagnostic: _,
                },
                CleanupConflict {
                    request: c,
                    attempt: d,
                    diagnostic: _,
                },
            ) => a == c && b == d,
            (CleanupRequestNotFound(a), CleanupRequestNotFound(b)) => a == b,
            (LeaseHeld(a), LeaseHeld(b)) | (LeaseNotFound(a), LeaseNotFound(b)) => a == b,
            (ReceiptNotFound(a), ReceiptNotFound(b))
            | (ReceiptChangeMismatch(a), ReceiptChangeMismatch(b))
            | (ReceiptAlreadySettled(a), ReceiptAlreadySettled(b)) => a == b,
            (AttemptNotFound(a), AttemptNotFound(b))
            | (AttemptConflict(a), AttemptConflict(b))
            | (AttemptPathOutsideManagedRoot(a), AttemptPathOutsideManagedRoot(b)) => a == b,
            (
                StaleRevision {
                    expected: a,
                    actual: b,
                },
                StaleRevision {
                    expected: c,
                    actual: d,
                },
            ) => a == c && b == d,
            (
                HistoryVersionChanged {
                    expected: a,
                    actual: b,
                },
                HistoryVersionChanged {
                    expected: c,
                    actual: d,
                },
            ) => a == c && b == d,
            (
                HistoryActionTypeConflict {
                    execution_id: a,
                    expected: b,
                    actual: c,
                },
                HistoryActionTypeConflict {
                    execution_id: d,
                    expected: e,
                    actual: f,
                },
            ) => a == d && b == e && c == f,
            (InvalidTransition { from: a, to: b }, InvalidTransition { from: c, to: d }) => {
                a == c && b == d
            }
            (
                WrongTransitionOwner {
                    expected: a,
                    actual: b,
                },
                WrongTransitionOwner {
                    expected: c,
                    actual: d,
                },
            ) => a == c && b == d,
            (
                InvalidExecutionState {
                    expected: a,
                    actual: b,
                },
                InvalidExecutionState {
                    expected: c,
                    actual: d,
                },
            ) => a == c && b == d,
            (EmptyChangeTitle, EmptyChangeTitle)
            | (EmptyChangeContent, EmptyChangeContent)
            | (DraftRequirementsUnsupported, DraftRequirementsUnsupported)
            | (ProjectMismatch, ProjectMismatch)
            | (StaleLease, StaleLease) => true,
            (Caused { .. }, _) | (_, Caused { .. }) => {
                unreachable!("root failure has no cause wrapper")
            }
            _ => false,
        }
    }
}
impl Eq for AuthorityError {}

impl std::fmt::Display for AuthorityError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PendingDefinitionRevision(id) => write!(
                f,
                "Change has a pending Definition revision: {}",
                id.as_str()
            ),
            Self::DuplicateCommand(id) => write!(f, "command already applied: {}", id.as_str()),
            Self::CommandPayloadMismatch(id) => {
                write!(f, "command payload changed: {}", id.as_str())
            }
            Self::EmptyChangeTitle => write!(f, "change title cannot be empty"),
            Self::EmptyChangeContent => write!(f, "change content cannot be empty"),
            Self::DraftRequirementsUnsupported => write!(
                f,
                "Draft Requirements are projected only from a validated OpenSpec Change"
            ),
            Self::ChangeNotFound(id) => write!(f, "change not found: {}", id.as_str()),
            Self::UnsupportedContentFormat(id) => {
                write!(f, "unsupported Change content format: {}", id.as_str())
            }
            Self::ContentDecode(message) => write!(f, "stored content decode failed: {message}"),
            Self::InvalidContextChanges(reason) => write!(f, "invalid context Changes: {reason}"),
            Self::ProjectMismatch => write!(f, "project does not own this change"),
            Self::StaleRevision { expected, actual } => {
                write!(f, "stale revision: expected {expected}, actual {actual}")
            }
            Self::HistoryActionTypeConflict {
                execution_id,
                expected,
                actual,
            } => write!(
                f,
                "History Action {execution_id} type conflicts: expected {expected:?}, actual {actual:?}"
            ),
            Self::HistoryVersionChanged { expected, actual } => {
                write!(
                    f,
                    "History version changed: expected {expected}, actual {actual}"
                )
            }
            Self::InvalidTransition { from, to } => {
                write!(f, "invalid stage transition: {from:?} -> {to:?}")
            }
            Self::WrongTransitionOwner { expected, actual } => {
                write!(
                    f,
                    "wrong transition owner: expected {expected:?}, got {actual:?}"
                )
            }
            Self::LeaseHeld(project) => {
                write!(f, "writer lease already held for {}", project.as_str())
            }
            Self::LeaseNotFound(project) => {
                write!(f, "writer lease not found for {}", project.as_str())
            }
            Self::StaleLease => write!(f, "writer lease is stale or fenced"),
            Self::ReceiptNotFound(id) => write!(f, "effect receipt not found: {}", id.as_str()),
            Self::ReceiptChangeMismatch(id) => {
                write!(
                    f,
                    "effect receipt belongs to another Change: {}",
                    id.as_str()
                )
            }
            Self::ReceiptAlreadySettled(id) => {
                write!(f, "effect receipt already settled: {}", id.as_str())
            }
            Self::AttemptNotFound(id) => write!(f, "attempt not found: {}", id.as_str()),
            Self::AttemptConflict(id) => write!(f, "attempt is already bound: {}", id.as_str()),
            Self::AttemptPathOutsideManagedRoot(id) => write!(
                f,
                "attempt worktree path is outside its managed root: {}",
                id.as_str()
            ),
            Self::FrozenChange(id) => write!(f, "change is already frozen: {}", id.as_str()),
            Self::ExecutionNotPrepared(id) => {
                write!(f, "change is not prepared to run: {}", id.as_str())
            }
            Self::InvalidExecutionState { expected, actual } => {
                write!(
                    f,
                    "invalid execution state: expected {expected:?}, actual {actual:?}"
                )
            }
            Self::AcceptFinalizationPending(id) => write!(
                f,
                "Accept finalization is pending for {}; recover Accept before modifying it",
                id.as_str()
            ),
            Self::CleanupConflict {
                request,
                diagnostic,
                ..
            } => write!(
                f,
                "cleanup conflict for {}/{} ({}): {diagnostic}",
                request.project_id.as_str(),
                request.change_id.as_str(),
                request.request_key
            ),
            Self::CleanupRequestNotFound(key) => {
                write!(f, "cleanup request not found: {key}")
            }
            Self::WorkspaceRecoveryInvalid(message) => {
                write!(f, "workspace recovery invalid: {message}")
            }
            Self::CandidateReviewInvalid(message) => {
                write!(f, "candidate review invalid: {message}")
            }
            Self::Persistence(message) => write!(f, "authority persistence failed: {message}"),
            Self::Caused { failure, .. } => failure.fmt(f),
        }
    }
}

impl std::error::Error for AuthorityError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Caused { cause, .. } => Some(cause.as_error()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum CommandOutcome {
    Change(ChangeRecord),
    AttentionResolution(decisions::AttentionResolution),
    Changes(Vec<ChangeRecord>),
    Receipt(EffectReceipt),
    Attempt(AttemptRecord),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AuthorityStore {
    #[cfg(test)]
    #[serde(skip)]
    clock_ms: Option<u64>,
    #[serde(default)]
    reviews: review::ReviewLedger,
    changes: BTreeMap<ChangeId, ChangeRecord>,
    #[serde(default)]
    attempts: BTreeMap<AttemptId, AttemptRecord>,
    command_payloads: BTreeMap<CommandId, String>,
    command_outcomes: BTreeMap<CommandId, CommandOutcome>,
    epochs: BTreeMap<ProjectId, u64>,
    leases: BTreeMap<ProjectId, WriterLease>,
    receipts: BTreeMap<ReceiptId, EffectReceipt>,
    #[serde(default)]
    accept_progress: BTreeMap<ChangeId, AcceptProgress>,
    #[serde(default)]
    cleanup_progress: BTreeMap<String, cleanup::CleanupProgress>,
}

mod accept_finalization;
pub mod cleanup;
mod creation;
mod creation_repository;
pub(crate) use creation_repository::create_observed_draft_in;
pub mod decisions;
mod repository;
pub use creation::CreateChangeInput;
pub(crate) use repository::human_decisions::WAITING_SQL as HUMAN_DECISION_WAIT_SQL;
pub use repository::{
    ActionRecoveryFailure, AuthorityTransaction, ChangeCard, ChangeCardBatch, ChangeCardRecord,
    ChangeCountProjection, ChangeLifecycleObservation, ChangeListProjection, ChangeListQuery,
    ChangeListRecord, ChangeQueryPage, ChangeRequirementSummary, ChangeSummaryBatch,
    ChatReadyBasis, CommittedTurnReceipt, DefinitionRevisionReview, DraftStartBasis,
    RailChangePage, RecordedProofs, RequirementSummary, ReviewFacts, ReworkReviewBasis,
    RoundSubmissionDisplay, WorkRoundHistory, WorkRoundHistoryItem,
};
pub use repository::{
    HumanDecisionItem, HumanDecisionPending, HumanDecisionProjection, HumanDecisionWait,
};
mod definition;
pub mod definition_revision;
mod effects;
mod execution;
pub mod references;
#[cfg(test)]
mod references_tests;
mod workspace_recovery;
pub use workspace_recovery::WorkspaceRecoveryBasis;
pub(crate) use workspace_recovery::pending_for as pending_workspace_recovery_for;
pub(crate) use workspace_recovery::{
    RecoveryFact as WorkspaceRecoveryFact, RecoveryScope as WorkspaceRecoveryScope,
    pending_from_facts as pending_workspace_recovery_from_facts,
};
mod lifecycle;
mod persistence;
pub mod review;
mod temporal;

impl AuthorityStore {
    pub(crate) fn ensure_change_mutable(
        &self,
        id: &ChangeId,
        operation: cleanup::OrdinaryMutationOperation,
    ) -> Result<(), AuthorityError> {
        self.ensure_not_cleaning(
            id,
            cleanup::CleanupConflictAttempt::OrdinaryMutation(operation),
        )?;
        if self
            .accept_progress
            .get(id)
            .is_some_and(|p| !p.done && p.finalization_started_at_ms.is_some())
        {
            return Err(AuthorityError::AcceptFinalizationPending(id.clone()));
        }
        Ok(())
    }
}

fn transition_owner(from: Stage, to: Stage) -> Option<TransitionOwner> {
    match (from, to) {
        (Stage::Draft, Stage::Running) => Some(TransitionOwner::C1),
        (Stage::Running, Stage::Ready) => Some(TransitionOwner::R1),
        (Stage::Ready, Stage::Running) => Some(TransitionOwner::W1),
        (Stage::Ready, Stage::Done) => Some(TransitionOwner::A1),
        _ => None,
    }
}

pub(crate) fn stable_id(prefix: &str, payload: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(payload.as_bytes());
    format!("{prefix}:{:x}", digest.finalize())
}

fn workspace_id(change_id: &ChangeId) -> WorkspaceId {
    let digest = stable_id("workspace", change_id.as_str());
    WorkspaceId::from(digest.replacen(':', "-", 1))
}

fn open_spec_change_name(title: &str, change_id: &ChangeId) -> String {
    let mut slug = String::new();
    for character in title.chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character.to_ascii_lowercase());
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    let digest = stable_id("openspec-change", change_id.as_str());
    let suffix = digest
        .strip_prefix("openspec-change:")
        .unwrap_or(digest.as_str());
    let base = if slug.is_empty() {
        "change".to_string()
    } else {
        slug.chars().take(48).collect::<String>()
    };
    format!("{base}-{}", &suffix[..12])
}

#[cfg(test)]
#[path = "../../../quality/cases/rust/sdable-core/authority_tests.rs"]
mod tests;

mod first_start;
mod prepared;
pub(crate) use first_start::CURRENT_DEFINITION_SQL;
pub use first_start::{FirstStartPlanIssue, first_start_plan_issue, first_start_qualified};
pub use prepared::PreparedMarker;
