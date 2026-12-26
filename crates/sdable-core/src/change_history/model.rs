use super::*;
use crate::{
    acceptance::{AcceptPresentedBasis, AcceptStep, AcceptStepState},
    action::{ActionActor, ActionExecutionId, ActionJournalRecord, ActionKey, ActionStepStatus},
    authority::{
        AttemptId, AttemptRecord, CommandId, DefinitionDocuments, ExecutionState, FrozenDefinition,
        ReceiptId, ReceiptState, RequirementRecord, Revision, SpecImpact, Stage,
        cleanup::{CleanupKind, CleanupStep},
        definition_revision::DefinitionRevision,
        review::ReviewDraft,
    },
    candidate::CandidateRecord,
    candidate_gate::CandidateGateResult,
    evidence::{EvidenceBinding, EvidenceId, EvidenceRecord, review::EvidenceReview},
    session::SessionId,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum HistorySource {
    Change {
        revision: Revision,
        command_id: Option<CommandId>,
    },
    Attempt {
        attempt_id: AttemptId,
    },
    Action {
        execution_id: ActionExecutionId,
        revision: Revision,
    },
    Evidence {
        evidence_id: EvidenceId,
    },
    EvidenceReview {
        session_id: SessionId,
        execution_id: ActionExecutionId,
    },
    Candidate {
        candidate_id: crate::candidate::CandidateId,
    },
    Gate {
        execution_id: ActionExecutionId,
        material_basis: String,
        configuration_basis: String,
    },
    Review {
        command_id: CommandId,
        revision: Revision,
        candidate_basis: String,
    },
    Effect {
        receipt_id: ReceiptId,
    },
    Accept {
        command_id: String,
    },
    Cleanup {
        request_key: String,
    },
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryFact {
    pub source: HistorySource,
    pub occurred_at_ms: Option<u64>,
    pub data: HistoryData,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "field",
    content = "value",
    rename_all = "camelCase",
    deny_unknown_fields
)]
pub enum DraftField {
    Title(String),
    Description(String),
    SpecKeys(Vec<String>),
    SpecImpacts(Vec<SpecImpact>),
    Requirements(Vec<RequirementRecord>),
    PrincipleKeys(Vec<String>),
    ContextChangeIds(Vec<ChangeId>),
    DestinationRef(Option<String>),
    DefinitionDocuments(Option<DefinitionDocuments>),
    DefinitionFingerprint(Option<String>),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionContent {
    pub frozen: FrozenDefinition,
    pub description: String,
    pub documents: Option<DefinitionDocuments>,
    pub requirements: Vec<RequirementRecord>,
    pub supersedes_revision: Option<Revision>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum HistoryData {
    ImportedNote {
        text: String,
    },
    ImportedBaseline {
        revision: Revision,
        stage: Stage,
    },
    ChangeCreated {
        fields: Vec<DraftField>,
    },
    DraftUpdated {
        fields: Vec<DraftField>,
    },
    DefinitionConfirmed {
        content: DefinitionContent,
    },
    DefinitionRevisionRecorded {
        pending: Option<DefinitionRevision>,
    },
    ChangeStageChanged {
        from: Stage,
        to: Stage,
    },
    ExecutionStateChanged {
        from: ExecutionState,
        to: ExecutionState,
    },
    AttemptAllocated {
        attempt: AttemptRecord,
    },
    AttemptBound {
        attempt: AttemptRecord,
    },
    AttemptFailed {
        attempt: AttemptRecord,
    },
    AttemptRetired {
        attempt: AttemptRecord,
    },
    ActionStarted {
        key: ActionKey,
        actor: ActionActor,
        session_id: Option<SessionId>,
        attempt_id: Option<AttemptId>,
        supersedes_execution_id: Option<ActionExecutionId>,
        steps: Vec<String>,
    },
    ActionStepRecorded {
        action_key: ActionKey,
        key: String,
        status: ActionStepStatus,
        started_at_ms: Option<u64>,
        finished_at_ms: Option<u64>,
    },
    ActionSettled {
        receipt: ActionJournalRecord,
    },
    ActionObservationPreserved {
        execution: Box<crate::action::ActionExecution>,
    },
    HumanAttentionRaised {
        execution_id: ActionExecutionId,
        blockers: Vec<crate::change_history::HistoricalHumanBlocker>,
        confirmation_basis: Option<String>,
    },
    HumanDecisionRecorded {
        execution_id: ActionExecutionId,
        command_id: CommandId,
        resolution: String,
        original_blockers: Vec<crate::change_history::HistoricalHumanBlocker>,
        definition_revision: Option<Revision>,
    },
    ReviewSaved {
        review: ReviewDraft,
        supersedes_revision: Option<Revision>,
    },
    EvidenceRecorded {
        record: EvidenceRecord,
    },
    EvidenceAdmitted {
        binding: EvidenceBinding,
    },
    EvidenceReviewRecorded {
        review: EvidenceReview,
    },
    CandidateSealed {
        record: CandidateRecord,
    },
    ProofApplicabilityChanged {
        previous_candidate_basis: String,
        current_candidate_basis: Option<String>,
    },
    GateResultRecorded {
        result: CandidateGateResult,
    },
    EffectPrepared {
        state: ReceiptState,
    },
    EffectSettled {
        state: ReceiptState,
    },
    AcceptRequested {
        revision: Revision,
        candidate_basis: Option<String>,
        #[serde(deserialize_with = "present_option")]
        presented_basis: Option<AcceptPresentedBasis>,
    },
    AcceptStepRecorded {
        step: AcceptStep,
        state: AcceptStepState,
        receipt_id: Option<ReceiptId>,
    },
    AcceptSettled {
        done: bool,
        failed: bool,
    },
    CleanupRequested {
        cleanup_kind: CleanupKind,
        expected_revision: Revision,
    },
    CleanupStepRecorded {
        step: CleanupStep,
    },
    CleanupFailed {
        failure_digest: Option<String>,
    },
    ChangeDeleted {
        request_key: String,
    },
}

fn present_option<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}
impl HistoryData {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::ImportedNote { .. } => "importedNote",
            Self::ImportedBaseline { .. } => "importedBaseline",
            Self::ChangeCreated { .. } => "changeCreated",
            Self::DraftUpdated { .. } => "draftUpdated",
            Self::DefinitionConfirmed { .. } => "definitionConfirmed",
            Self::DefinitionRevisionRecorded { .. } => "definitionRevisionRecorded",
            Self::ChangeStageChanged { .. } => "changeStageChanged",
            Self::ExecutionStateChanged { .. } => "executionStateChanged",
            Self::AttemptAllocated { .. } => "attemptAllocated",
            Self::AttemptBound { .. } => "attemptBound",
            Self::AttemptFailed { .. } => "attemptFailed",
            Self::AttemptRetired { .. } => "attemptRetired",
            Self::ActionStarted { .. } => "actionStarted",
            Self::ActionStepRecorded { .. } => "actionStepRecorded",
            Self::ActionSettled { .. } => "actionSettled",
            Self::ActionObservationPreserved { .. } => "actionObservationPreserved",
            Self::HumanAttentionRaised { .. } => "humanAttentionRaised",
            Self::HumanDecisionRecorded { .. } => "humanDecisionRecorded",
            Self::ReviewSaved { .. } => "reviewSaved",
            Self::EvidenceRecorded { .. } => "evidenceRecorded",
            Self::EvidenceAdmitted { .. } => "evidenceAdmitted",
            Self::EvidenceReviewRecorded { .. } => "evidenceReviewRecorded",
            Self::CandidateSealed { .. } => "candidateSealed",
            Self::ProofApplicabilityChanged { .. } => "proofApplicabilityChanged",
            Self::GateResultRecorded { .. } => "gateResultRecorded",
            Self::EffectPrepared { .. } => "effectPrepared",
            Self::EffectSettled { .. } => "effectSettled",
            Self::AcceptRequested { .. } => "acceptRequested",
            Self::AcceptStepRecorded { .. } => "acceptStepRecorded",
            Self::AcceptSettled { .. } => "acceptSettled",
            Self::CleanupRequested { .. } => "cleanupRequested",
            Self::CleanupStepRecorded { .. } => "cleanupStepRecorded",
            Self::CleanupFailed { .. } => "cleanupFailed",
            Self::ChangeDeleted { .. } => "changeDeleted",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoricalHumanBlocker {
    pub title: String,
    pub explanation: String,
    pub human_action: String,
}
