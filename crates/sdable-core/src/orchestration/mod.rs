mod observation;
use crate::{ProjectId, authority::ChangeId};
pub use observation::{acceptance_retry_required, observed_waiting_reason};
use serde::{Deserialize, Serialize};
pub(crate) mod queue;
mod queue_move;
pub(crate) use queue::QUEUE_SCHEMA;
pub use queue::{
    ProjectQueueMember, ProjectQueueObject, QueueAnchor, QueueMoveTarget, QueueObjectKind,
    QueueZone,
};
mod repository;
pub(crate) use repository::withdraw_initiative_authorization;
pub use repository::{
    AdvanceObservation, AdvanceReceipt, OrchestrationRepository, PreparedDraftCandidate,
};
#[cfg(test)]
mod adoption_tests;
#[cfg(test)]
mod advance_tests;
#[cfg(test)]
mod human_start_tests;
#[cfg(test)]
mod policy_tests;
#[cfg(test)]
mod queue_move_tests;
#[cfg(test)]
mod queue_tests;
#[cfg(test)]
mod retirement_tests;
mod scheduling;
#[cfg(test)]
mod tests;
pub(crate) const SCHEMA: &str = include_str!("schema.sql");
pub const POLICY: &str = "change-orchestration-v1";
pub use crate::authority::PreparedMarker;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Delegation {
    pub id: String,
    pub policy: String,
    pub granted_at_ms: u64,
}
impl Delegation {
    fn is_current(&self) -> bool {
        self.policy == POLICY && !self.id.is_empty()
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectOrchestration {
    pub project_id: ProjectId,
    pub revision: u64,
    #[serde(default)]
    pub wait_for_human: bool,
    pub work_limit: u32,
    pub blocked_limit: u32,
    pub authorization: Option<Delegation>,
}
impl ProjectOrchestration {
    pub fn new(project_id: ProjectId) -> Self {
        Self {
            project_id,
            revision: 0,
            wait_for_human: false,
            work_limit: 2,
            blocked_limit: 2,
            authorization: None,
        }
    }

    pub fn valid_authorization(&self) -> Option<&Delegation> {
        self.authorization
            .as_ref()
            .filter(|authorization| authorization.is_current())
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Group {
    Work,
    Blocked,
    Settled,
}
mod history;
pub use history::{AutoAdvance, ContinueIntent};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OrchestrationSource {
    #[serde(rename_all = "camelCase")]
    PreparedMarker {
        #[serde(rename = "markerId")]
        marker_id: String,
    },
    #[serde(rename_all = "camelCase")]
    ManualAdoption {
        command_id: String,
        adopted_at_ms: u64,
        previous_subscription_id: Option<String>,
    },
}
impl OrchestrationSource {
    pub fn prepared_marker(marker_id: String) -> Self {
        Self::PreparedMarker { marker_id }
    }
    pub fn manual_adoption(
        command_id: String,
        adopted_at_ms: u64,
        previous_subscription_id: Option<String>,
    ) -> Self {
        Self::ManualAdoption {
            command_id,
            adopted_at_ms,
            previous_subscription_id,
        }
    }
    pub fn key(&self) -> &str {
        match self {
            Self::PreparedMarker { marker_id } => marker_id,
            Self::ManualAdoption { command_id, .. } => command_id,
        }
    }
    pub fn is_re_adoption(&self) -> bool {
        matches!(
            self,
            Self::ManualAdoption {
                previous_subscription_id: Some(_),
                ..
            }
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrchestrationSubscription {
    pub id: String,
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub source: OrchestrationSource,
    pub group: Group,
    pub waiting_reason: Option<String>,
    pub acceptance_wait: Option<crate::acceptance::AcceptPreflight>,
    pub active_operation_id: Option<String>,
    pub last_operation_id: Option<String>,
    pub continue_intents: Vec<ContinueIntent>,
    pub handed_over: bool,
    pub settled_reason: Option<String>,
    #[serde(default)]
    pub auto_advance: AutoAdvance,
}
impl OrchestrationSubscription {
    pub fn current(&self) -> bool {
        !self.handed_over && !self.settled()
    }

    pub fn settled(&self) -> bool {
        self.group == Group::Settled || self.settled_reason.is_some()
    }

    pub fn settle(&mut self, reason: String, preserve_group: bool) {
        if !preserve_group {
            self.group = Group::Settled;
        }
        self.settled_reason = Some(reason);
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OperationKind {
    Start,
    Continue,
    PrepareAccept,
    Accept,
    Advance,
    HumanStart,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OperationState {
    Recorded,
    Accepted,
    Succeeded,
    Failed,
    Unknown,
}
impl OperationState {
    pub fn unsettled(self) -> bool {
        matches!(self, Self::Recorded | Self::Accepted | Self::Unknown)
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum OperationSource {
    Delegation {
        authorization: Delegation,
    },
    #[serde(rename_all = "camelCase")]
    Human {
        command_id: String,
        started_at_ms: u64,
        reason: String,
    },
}
impl OperationSource {
    pub fn delegation(&self) -> Option<&Delegation> {
        match self {
            Self::Delegation { authorization } => Some(authorization),
            Self::Human { .. } => None,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrchestrationOperation {
    pub id: String,
    pub subscription_id: String,
    pub kind: OperationKind,
    pub state: OperationState,
    pub source: OperationSource,
    pub basis: serde_json::Value,
    pub result: Option<serde_json::Value>,
}
impl OrchestrationOperation {
    pub fn link(&self) -> OperationLink {
        OperationLink {
            id: self.id.clone(),
            task_id: self.subscription_id.clone(),
            kind: self.kind,
            state: self.state,
            source: self.source.clone(),
            basis: self.basis.clone(),
            result: self.result.clone(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OperationLink {
    pub id: String,
    pub task_id: String,
    pub kind: OperationKind,
    pub state: OperationState,
    pub source: OperationSource,
    pub basis: serde_json::Value,
    pub result: Option<serde_json::Value>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrchestratedChange {
    pub id: String,
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub marker_id: String,
    pub human_start: Option<OperationLink>,
    pub group: Group,
    pub waiting_reason: Option<String>,
    pub acceptance_wait: Option<crate::acceptance::AcceptPreflight>,
    pub operation: Option<String>,
    pub last_operation: Option<String>,
    pub continue_intents: Vec<ContinueIntent>,
    pub handed_over: bool,
    pub settled_reason: Option<String>,
    pub temporary: bool,
    #[serde(default)]
    pub auto_advance: AutoAdvance,
}
#[derive(Debug, Clone)]
pub struct AdmittedOperation {
    pub(crate) project: ProjectId,
    pub(crate) change: ChangeId,
    pub(crate) operation: OrchestrationOperation,
}
impl AdmittedOperation {
    pub fn restore(
        project: ProjectId,
        change: ChangeId,
        operation: OrchestrationOperation,
    ) -> Self {
        Self {
            project,
            change,
            operation,
        }
    }

    pub fn operation(&self) -> &OrchestrationOperation {
        &self.operation
    }
    pub fn link(&self) -> OperationLink {
        self.operation.link()
    }
    pub fn project(&self) -> &ProjectId {
        &self.project
    }
    pub fn change(&self) -> &ChangeId {
        &self.change
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedCardMarker {
    pub change_id: ChangeId,
    pub marked: bool,
    pub revision: u64,
}

impl From<PreparedMarker> for PreparedCardMarker {
    fn from(marker: PreparedMarker) -> Self {
        Self {
            change_id: marker.change_id,
            marked: marker.marked,
            revision: marker.revision,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MergedMarker {
    pub change_id: ChangeId,
    pub command_id: String,
}

impl MergedMarker {
    pub fn from_completed_accept(progress: &crate::acceptance::AcceptProgress) -> Option<Self> {
        use crate::acceptance::AcceptExecutionSource;
        if !progress.done
            || !matches!(
                progress.presented_basis.as_ref()?.execution_source,
                Some(AcceptExecutionSource::Delegated { .. })
            )
        {
            return None;
        }
        Some(Self {
            change_id: progress.change_id.clone(),
            command_id: progress.command_id.clone(),
        })
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationSummary {
    pub configuration: ProjectOrchestration,
    pub tasks: Vec<OrchestrationMembership>,
    pub backpressure: bool,
    pub human_start_count: usize,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationMembership {
    pub change_id: ChangeId,
    pub group: Group,
    pub handed_over: bool,
    pub temporary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationSnapshot {
    pub configuration: ProjectOrchestration,
    pub subscriptions: Vec<OrchestrationSubscription>,
    pub operations: Vec<OrchestrationOperation>,
    pub backpressure: bool,
}
impl OrchestrationSnapshot {
    pub fn current_subscription(&self, change: &ChangeId) -> Option<&OrchestrationSubscription> {
        self.subscriptions
            .iter()
            .find(|subscription| &subscription.change_id == change && subscription.current())
    }
    pub fn projection(&self) -> OrchestrationProjection {
        OrchestrationProjection {
            configuration: self.configuration.clone(),
            tasks: self
                .subscriptions
                .iter()
                .map(|subscription| OrchestratedChange {
                    id: subscription.id.clone(),
                    project_id: subscription.project_id.clone(),
                    change_id: subscription.change_id.clone(),
                    marker_id: subscription.source.key().to_owned(),
                    human_start: self
                        .active_human_start(&subscription.change_id)
                        .filter(|operation| operation.subscription_id == subscription.id)
                        .map(OrchestrationOperation::link),
                    group: subscription.group,
                    waiting_reason: subscription.waiting_reason.clone(),
                    acceptance_wait: subscription.acceptance_wait.clone(),
                    operation: subscription.active_operation_id.clone(),
                    last_operation: subscription.last_operation_id.clone(),
                    continue_intents: subscription.continue_intents.clone(),
                    handed_over: subscription.handed_over,
                    settled_reason: subscription.settled_reason.clone(),
                    temporary: self.holds_temporary_slot(&subscription.id)
                        || self.has_active_human_start(&subscription.id),
                    auto_advance: subscription.auto_advance.clone(),
                })
                .collect(),
            requests: self
                .operations
                .iter()
                .map(OrchestrationOperation::link)
                .collect(),
            backpressure: self.backpressure,
            human_start_count: self.temporary_count(),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationProjection {
    pub configuration: ProjectOrchestration,
    pub tasks: Vec<OrchestratedChange>,
    pub requests: Vec<OperationLink>,
    pub backpressure: bool,
    pub human_start_count: usize,
}
