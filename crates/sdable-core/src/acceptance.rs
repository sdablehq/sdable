pub mod preparation_requests;

use crate::{
    ProjectId,
    action::{ActionKey, ActionStore, ready_request::ReadyRequestStatus},
    authority::{AttemptId, ChangeId, ReceiptId, Revision},
    candidate::{CandidateId, CandidateRecord, CandidateReviewBasis},
    error::ScopedError,
    evidence::{EvidenceStore, review::ReviewInput},
    git_material::{GitObservation, ManagedWorktreeObservation},
    openspec::OpenSpecRuntimeStatus,
};
use serde::{Deserialize, Serialize};

const ISOLATED_ARCHIVE_RECEIPT: &str = "accept-isolated-archive:v1:";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IsolatedArchiveReceipt {
    pub command: String,
    pub original: crate::git_material::WorkspaceCleanupBasis,
}

impl IsolatedArchiveReceipt {
    pub fn description(&self) -> Result<String, serde_json::Error> {
        Ok(format!(
            "{ISOLATED_ARCHIVE_RECEIPT}{}",
            serde_json::to_string(self)?
        ))
    }

    pub fn from_description(description: &str) -> Result<Option<Self>, serde_json::Error> {
        description
            .strip_prefix(ISOLATED_ARCHIVE_RECEIPT)
            .map(serde_json::from_str)
            .transpose()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AcceptPreflightBlocker {
    RuntimeInconsistent,
    NotReady,
    NoFrozenDefinition,
    NoAttempt,
    AttemptNotBound,
    CandidateBasisMissing,
    CandidateNotSealed,
    ReviewNotApplicable,
    WorktreeMissing,
    WorktreeConflict,
    DestinationAdvanced,
    DestinationNotCheckedOut,
    DestinationDirty,
    DestinationConflict,
    OpenSpecUnavailable,
    OpenSpecInvalid,
    WriterBusy,
    AcceptInProgress,
    AcceptanceBasisChanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AcceptPreflightOperation {
    Accept,
    Recover,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptPreflight {
    pub final_commit_message: Option<String>,
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub revision: Revision,
    pub operation: AcceptPreflightOperation,
    pub acceptance_basis: Option<String>,
    pub checks: Vec<crate::checks::CheckItem>,
    pub eligible: bool,
    pub blockers: Vec<AcceptPreflightBlocker>,
    pub attempt_id: Option<AttemptId>,
    pub candidate_basis: Option<String>,
    pub destination_ref: Option<String>,
    pub destination_observation: Option<GitObservation>,
    pub worktree_observation: Option<ManagedWorktreeObservation>,
    pub openspec: OpenSpecRuntimeStatus,
    pub openspec_validation: Option<crate::openspec::OpenSpecValidationResult>,
    pub writer_holder: Option<String>,
    pub basis_changes: Option<AcceptBasisChanges>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptExecution {
    pub execution_id: String,
    pub stop_failure: Option<serde_json::Value>,
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub command_id: String,
    pub step: Option<AcceptStep>,
    pub stopping: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptBasisChanges {
    pub current_spec_paths: Vec<std::path::PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptPreparation {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub revision: Revision,
    pub acceptance_basis: String,
    pub preparation_id: Option<String>,
    pub destination_ref: String,
    pub destination_head: String,
    pub current_spec_paths: Vec<std::path::PathBuf>,
    pub conflicts: Vec<std::path::PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptIntegrationBasis {
    pub definition_digest: String,
    pub destination_ref: String,
    pub destination_parent: String,
    pub final_tree: String,
    pub preparation_id: String,
    pub current_spec_paths: Vec<std::path::PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_workspace_cleanup: Option<crate::git_material::WorkspaceCleanupBasis>,
}

pub fn acceptance_basis(
    project_id: &ProjectId,
    change_id: &ChangeId,
    revision: Revision,
    operation: AcceptPreflightOperation,
    presented: Option<&AcceptPresentedBasis>,
    recovery_command_id: Option<&str>,
) -> Result<Option<String>, crate::error::ErrorInput> {
    use sha2::{Digest, Sha256};
    match operation {
        AcceptPreflightOperation::Accept
            if presented.is_none() || recovery_command_id.is_some() =>
        {
            return Ok(None);
        }
        AcceptPreflightOperation::Recover if recovery_command_id.is_none() => return Ok(None),
        _ => {}
    }
    let bytes = serde_json::to_vec(&(
        project_id,
        change_id,
        revision,
        operation,
        presented,
        recovery_command_id,
    ))
    .map_err(crate::error::ErrorInput::from)?;
    Ok(Some(format!("sha256:{:x}", Sha256::digest(bytes))))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AcceptStep {
    ArchiveOpenSpec,
    CommitWorktree,
    FastForwardDestination,
    CleanupWorktree,
    StopChangeSessions,
}

impl AcceptStep {
    pub const ALL: [Self; 5] = [
        Self::ArchiveOpenSpec,
        Self::CommitWorktree,
        Self::FastForwardDestination,
        Self::StopChangeSessions,
        Self::CleanupWorktree,
    ];
    pub const KEYS: &'static [&'static str] = &Self::keys();
    const fn keys() -> [&'static str; 5] {
        let mut keys = [""; 5];
        let mut index = 0;
        while index < Self::ALL.len() {
            keys[index] = Self::ALL[index].key();
            index += 1;
        }
        keys
    }
    pub const fn key(self) -> &'static str {
        match self {
            Self::ArchiveOpenSpec => "archiveOpenSpec",
            Self::CommitWorktree => "commitWorktree",
            Self::FastForwardDestination => "fastForwardDestination",
            Self::CleanupWorktree => "cleanupWorktree",
            Self::StopChangeSessions => "stopChangeSessions",
        }
    }
}

pub const RECORD_DONE_KEY: &str = "recordDone";

pub const ACTION_STEP_KEYS: &[&str] = &[
    "archiveOpenSpec",
    "commitWorktree",
    "fastForwardDestination",
    "stopChangeSessions",
    "cleanupWorktree",
    RECORD_DONE_KEY,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AcceptStepState {
    Pending,
    Active,
    Completed,
    Skipped,
    Failed,
}

pub(crate) fn external_effects_complete_for(
    state: impl Fn(AcceptStep) -> Option<AcceptStepState>,
) -> bool {
    [
        AcceptStep::CommitWorktree,
        AcceptStep::FastForwardDestination,
        AcceptStep::CleanupWorktree,
        AcceptStep::StopChangeSessions,
    ]
    .iter()
    .all(|step| state(*step) == Some(AcceptStepState::Completed))
        && matches!(
            state(AcceptStep::ArchiveOpenSpec),
            Some(AcceptStepState::Completed | AcceptStepState::Skipped)
        )
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptStepProgress {
    pub step: AcceptStep,
    pub state: AcceptStepState,
    pub receipt_id: Option<ReceiptId>,
    pub result: Option<String>,
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagnostic: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AcceptClosingState {
    NotClosing,
    Observing,
    AwaitingDecision,
    Failed,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptClosing {
    pub remaining: Vec<AcceptClosingRemaining>,
    pub observed_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptClosingRemaining {
    pub session_id: String,
    pub instance_id: String,
    pub observation_id: String,
    pub phase: AcceptClosingPhase,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagnostic: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AcceptClosingPhase {
    ProtocolNotification,
    ChildReap,
    ResourceVerification,
    OutputDrain,
    RecordCommit,
    OwnershipUnknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptProgress {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub revision: Revision,
    pub command_id: String,
    pub failed: bool,
    pub done: bool,
    pub failure: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closing: Option<AcceptClosing>,
    pub steps: Vec<AcceptStepProgress>,
    #[serde(deserialize_with = "present_option")]
    pub presented_basis: Option<AcceptPresentedBasis>,
    #[serde(default)]
    pub finalization_started_at_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AcceptExecutionSource {
    Human,
    Delegated {
        authorization_id: String,
        policy: String,
        granted_at_ms: u64,
        task_id: String,
        operation_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptPresentedBasis {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_source: Option<AcceptExecutionSource>,
    #[serde(deserialize_with = "present_option")]
    pub final_commit_message: Option<String>,
    pub candidate_id: CandidateId,
    pub candidate_basis: String,
    pub review_basis: CandidateReviewBasis,
    pub limitations: Vec<AcceptRequirementLimitation>,
    #[serde(deserialize_with = "present_option")]
    pub integration: Option<AcceptIntegrationBasis>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptRequirementLimitation {
    pub requirement_key: String,
    pub limitations: Vec<String>,
}

pub use crate::candidate::CandidateReviewNotApplicable as AcceptBasisNotApplicable;
impl AcceptPresentedBasis {
    pub fn for_current(
        candidate: &CandidateRecord,
        evidence: &EvidenceStore,
        actions: &ActionStore,
        current: &ReviewInput,
    ) -> Result<Self, ScopedError> {
        Self::inspect_current(candidate, evidence, actions, current)
            .map_err(|reason| reason.rejection())
    }
}

impl AcceptPresentedBasis {
    pub fn inspect_current(
        candidate: &CandidateRecord,
        evidence: &EvidenceStore,
        actions: &ActionStore,
        current: &ReviewInput,
    ) -> Result<Self, AcceptBasisNotApplicable> {
        let (_, actual) = candidate.inspect_review(evidence, current)?;
        if !actual.result.codebase.approved {
            return Err(AcceptBasisNotApplicable::new(
                "codeReviewRejected",
                "Codebase review did not approve this material",
            ));
        }
        let review_basis = &actual;
        let request = actions
            .submission_by_id(&review_basis.ready_request_id)
            .ok_or_else(|| {
                AcceptBasisNotApplicable::new(
                    "readyRequestMissing",
                    "Candidate Ready request is unavailable",
                )
            })?;
        if !matches!(
            request.status,
            ReadyRequestStatus::Working | ReadyRequestStatus::Completed
        ) {
            return Err(AcceptBasisNotApplicable::new(
                "readyRequestInactive",
                "Candidate Ready request is not working or completed",
            ));
        }
        if request.commit_message != current.commit_message {
            return Err(AcceptBasisNotApplicable::new(
                "commitMessageChanged",
                "Candidate review does not match its Ready request message",
            ));
        }
        let final_commit_message = request.commit_message.as_ref().map(|message| {
            format!(
                "{}\nSdable-Accept: {}\n",
                message,
                current.change_id.as_str()
            )
        });
        let execution = actions.execution(&request.execution_id).ok_or_else(|| {
            AcceptBasisNotApplicable::new(
                "implementationMissing",
                "Ready request implementation is unavailable",
            )
        })?;
        if execution.kind != ActionKey::ImplementChange
            || execution.project_id != current.project_id
            || execution.change_id.as_ref() != Some(&current.change_id)
            || execution.attempt_id.as_ref() != Some(&current.attempt_id)
        {
            return Err(AcceptBasisNotApplicable::new(
                "implementationIdentityChanged",
                "Ready request implementation does not belong to this material",
            ));
        }
        let limitations = current
            .requirements
            .iter()
            .map(|requirement| {
                let mut limitations = current
                    .bindings
                    .iter()
                    .filter(|binding| binding.requirement_key == requirement.id.as_str())
                    .flat_map(|binding| binding.limitations.iter().cloned())
                    .collect::<Vec<_>>();
                limitations.sort();
                limitations.dedup();
                AcceptRequirementLimitation {
                    requirement_key: requirement.id.as_str().to_owned(),
                    limitations,
                }
            })
            .collect();
        Ok(Self {
            execution_source: None,
            final_commit_message,
            candidate_id: candidate.id.clone(),
            candidate_basis: candidate.candidate_basis.clone(),
            review_basis: actual,
            limitations,
            integration: None,
        })
    }
}

fn present_option<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

impl AcceptProgress {
    pub fn new(
        project_id: ProjectId,
        change_id: ChangeId,
        revision: Revision,
        command_id: String,
    ) -> Self {
        let steps = AcceptStep::ALL
            .into_iter()
            .map(|step| AcceptStepProgress {
                step,
                state: AcceptStepState::Pending,
                receipt_id: None,
                result: None,
                error: None,
                diagnostic: None,
            })
            .collect();
        Self {
            project_id,
            change_id,
            revision,
            command_id,
            failed: false,
            done: false,
            failure: None,
            closing: None,
            steps,
            presented_basis: None,
            finalization_started_at_ms: None,
        }
    }

    pub fn step_dependencies(&self, step: AcceptStep) -> &'static [AcceptStep] {
        if self.steps.iter().map(|item| item.step).eq(AcceptStep::ALL)
            && step == AcceptStep::CleanupWorktree
        {
            &[AcceptStep::StopChangeSessions]
        } else {
            &[]
        }
    }

    pub fn closing_state(&self) -> AcceptClosingState {
        if self.done
            || self
                .step(AcceptStep::StopChangeSessions)
                .is_some_and(|step| step.state == AcceptStepState::Completed)
        {
            return AcceptClosingState::Closed;
        }
        if self.closing.is_none() {
            return AcceptClosingState::NotClosing;
        }
        if self.failed {
            return AcceptClosingState::Failed;
        }
        if self
            .step(AcceptStep::StopChangeSessions)
            .is_some_and(|step| step.state == AcceptStepState::Active && step.result.is_some())
        {
            return AcceptClosingState::AwaitingDecision;
        }
        AcceptClosingState::Observing
    }

    pub fn blocks_new_session_turn(&self) -> bool {
        !self.done && (self.closing.is_some() || !self.failed || self.integration_effects_complete())
    }

    pub fn begin_closing_observation(&mut self) {
        if let Some(step) = self.step_mut(AcceptStep::StopChangeSessions) {
            if step.state != AcceptStepState::Completed {
                step.result = None;
                step.error = None;
            }
        }
        self.failed = false;
        self.failure = None;
    }

    pub fn workspace_cleanup_admissible(&self) -> bool {
        self.step(AcceptStep::StopChangeSessions)
            .is_some_and(|step| step.state == AcceptStepState::Completed)
            && self
                .closing
                .as_ref()
                .is_none_or(|closing| closing.remaining.is_empty())
    }

    pub fn external_effects_complete(&self) -> bool {
        external_effects_complete_for(|step| self.step(step).map(|progress| progress.state))
    }

    pub fn integration_effects_complete(&self) -> bool {
        [
            AcceptStep::CommitWorktree,
            AcceptStep::FastForwardDestination,
            AcceptStep::CleanupWorktree,
        ]
        .iter()
        .all(|step| {
            self.step(*step)
                .is_some_and(|item| item.state == AcceptStepState::Completed)
        }) && self.step(AcceptStep::ArchiveOpenSpec).is_some_and(|item| {
            matches!(
                item.state,
                AcceptStepState::Completed | AcceptStepState::Skipped
            )
        })
    }

    pub fn ensure_terminal_session_step(&mut self) {
        if self.step(AcceptStep::StopChangeSessions).is_none() {
            self.steps.push(AcceptStepProgress {
                step: AcceptStep::StopChangeSessions,
                state: AcceptStepState::Pending,
                receipt_id: None,
                result: None,
                error: None,
                diagnostic: None,
            });
        }
    }

    pub fn step_mut(&mut self, step: AcceptStep) -> Option<&mut AcceptStepProgress> {
        self.steps.iter_mut().find(|item| item.step == step)
    }

    pub fn step(&self, step: AcceptStep) -> Option<&AcceptStepProgress> {
        self.steps.iter().find(|item| item.step == step)
    }

    pub fn skip_step(&mut self, step: AcceptStep, reason: impl Into<String>) {
        if let Some(item) = self.step_mut(step) {
            item.state = AcceptStepState::Skipped;
            item.receipt_id = None;
            item.result = Some(reason.into());
            item.error = None;
        }
    }

    pub fn abandon_unfinished_steps(&mut self, reason: impl Into<String>) -> Vec<ReceiptId> {
        let reason = reason.into();
        let mut receipt_ids = Vec::new();
        for item in &mut self.steps {
            if matches!(
                item.state,
                AcceptStepState::Completed | AcceptStepState::Skipped
            ) {
                continue;
            }
            if let Some(receipt_id) = item.receipt_id.clone() {
                receipt_ids.push(receipt_id);
            }
            item.state = AcceptStepState::Failed;
            item.result = None;
            item.error = Some(reason.clone());
        }
        self.failed = true;
        self.failure = Some(reason);
        receipt_ids
    }
}

#[cfg(test)]
mod tests;
