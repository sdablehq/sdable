use crate::{
    ProjectId,
    authority::{AttemptId, ChangeId},
    session::{SessionId, TurnId},
};
use serde::{Deserialize, Serialize};
pub mod association;
use std::collections::BTreeMap;
#[cfg(test)]
use std::{collections::BTreeSet, fs};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct ErrorCode(u32);

impl ErrorCode {
    pub const AGENT_TURN_FAILED: Self = Self::new(30_003);
    pub const DEFINE_CHANGE_FAILED: Self = Self::new(40_007);

    pub const fn new(value: u32) -> Self {
        assert!(
            value >= 10_001 && value <= 99_999,
            "error code must be five digits"
        );
        Self(value)
    }

    pub const fn get(self) -> u32 {
        self.0
    }

    pub const fn domain(self) -> u32 {
        self.0 / 10_000
    }

    pub const fn is_valid(self) -> bool {
        self.0 >= 10_001 && self.0 <= 99_999
    }

    pub const fn belongs_to(self, domain: ActionDomain) -> bool {
        self.domain() == domain.code_domain() || self.domain() == ActionDomain::System.code_domain()
    }
}

impl<'de> Deserialize<'de> for ErrorCode {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = u32::deserialize(deserializer)?;
        if !(10_001..=99_999).contains(&value) {
            return Err(serde::de::Error::custom(
                "error code must be a five-digit registered domain code",
            ));
        }
        Ok(Self(value))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ActionExecutionId(String);

impl ActionExecutionId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for ActionExecutionId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActionDomain {
    System,
    Project,
    Session,
    Change,
    Preview,
    Behavior,
    Evidence,
    Acceptance,
}

impl ActionDomain {
    pub const fn code_domain(self) -> u32 {
        match self {
            Self::Project => 2,
            Self::Session => 3,
            Self::Change => 4,
            Self::Preview => 5,
            Self::Behavior => 6,
            Self::Evidence => 7,
            Self::Acceptance => 8,
            Self::System => 9,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ActionActor {
    Human,
    Agent { session_id: String },
    HostRecovery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActionKey {
    DefineChange,
    ImplementChange,
    VerifyCandidate,
    ApproveAndRun,
    ResumeChange,
    AcceptChange,
    AgentTurn,
    PreviewCapture,
    StartPreview,
    StopPreview,
    IntegratePreview,
    AdmitEvidence,
    StopAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActionStatus {
    Active,
    NeedsInput,
    Completed,
    Failed,
    Cancelled,
}

impl ActionExecution {
    pub const DISPATCH_TURN_COMPLETED_REASON: &'static str =
        "Session Turn completed; inspect current Change facts for its outcome";

    pub const HOST_RESTART_INTERRUPTED_CODE: ErrorCode = ErrorCode::new(90_003);
    pub const DISPATCH_TURN_INTERRUPTED_REASON: &'static str = "Session execution was interrupted";

    pub fn permits_accepted_review(
        &self,
        request: &crate::work_round::WorkRoundSubmission,
    ) -> bool {
        self.kind == ActionKey::ImplementChange
            && self.id == request.execution_id
            && if request.round_id.is_some() {
                matches!(
                    self.status,
                    ActionStatus::Active
                        | ActionStatus::Completed
                        | ActionStatus::Failed
                        | ActionStatus::Cancelled
                )
            } else {
                matches!(self.status, ActionStatus::Active | ActionStatus::Completed)
                    && self.error_code.is_none()
            }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActionStepStatus {
    #[default]
    Pending,
    Active,
    Completed,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActionPresentation {
    None,
    Inline,
    Dialog,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionDefinition {
    pub key: ActionKey,
    pub domain: ActionDomain,
    pub title: &'static str,
    pub presentation: ActionPresentation,
    pub steps: &'static [&'static str],
}

impl ActionDefinition {
    pub fn registered(key: ActionKey) -> Self {
        match key {
            ActionKey::DefineChange => Self::new(
                key,
                ActionDomain::Change,
                "Define Change",
                ActionPresentation::Inline,
                definition_plan::ROOTS,
            ),
            ActionKey::ImplementChange => Self::new(
                key,
                ActionDomain::Change,
                "Implement Change",
                ActionPresentation::Inline,
                &["implement"],
            ),
            ActionKey::VerifyCandidate => Self::new(
                key,
                ActionDomain::Evidence,
                "Verify Candidate",
                ActionPresentation::Inline,
                &["runCandidateGate"],
            ),
            ActionKey::ApproveAndRun => Self::new(
                key,
                ActionDomain::Change,
                "Approve & Run",
                ActionPresentation::Dialog,
                &["preflight", "execute"],
            ),
            ActionKey::ResumeChange => Self::new(
                key,
                ActionDomain::Change,
                "Run Again",
                ActionPresentation::Dialog,
                &["preflight"],
            ),
            ActionKey::AcceptChange => Self::new(
                key,
                ActionDomain::Acceptance,
                "Accept Change",
                ActionPresentation::Dialog,
                crate::acceptance::ACTION_STEP_KEYS,
            ),
            ActionKey::AgentTurn => Self::new(
                key,
                ActionDomain::Session,
                "Agent Turn",
                ActionPresentation::Inline,
                &["dispatching", "generating"],
            ),
            ActionKey::IntegratePreview => Self::new(
                key,
                ActionDomain::Preview,
                "Integrate Preview",
                ActionPresentation::Dialog,
                &["applyFiles"],
            ),
            ActionKey::StartPreview => Self::new(
                key,
                ActionDomain::Preview,
                "Start Preview",
                ActionPresentation::Inline,
                &[],
            ),
            ActionKey::StopPreview => Self::new(
                key,
                ActionDomain::Preview,
                "Stop Preview",
                ActionPresentation::Inline,
                &[],
            ),
            ActionKey::PreviewCapture => Self::new(
                key,
                ActionDomain::Preview,
                "Capture Preview",
                ActionPresentation::Inline,
                &["capturing"],
            ),
            ActionKey::AdmitEvidence => Self::new(
                key,
                ActionDomain::Evidence,
                "Admit Evidence",
                ActionPresentation::Inline,
                &["admitEvidence"],
            ),
            ActionKey::StopAll => Self::new(
                key,
                ActionDomain::Session,
                "Stop All",
                ActionPresentation::Dialog,
                &["settleChanges", "stopTurns", "stopRuntimes"],
            ),
        }
    }

    pub fn initial_steps(&self) -> Vec<ActionStep> {
        self.steps
            .iter()
            .map(|key| {
                let prerequisite = match (self.key, *key) {
                    (ActionKey::DefineChange, "recordDescription") => Some("createDraft"),
                    (ActionKey::DefineChange, "prepareWorkspace") => Some("recordDescription"),
                    (ActionKey::DefineChange, "writeDocuments") => Some("prepareWorkspace"),
                    (ActionKey::DefineChange, "validate") => Some("writeDocuments"),
                    (ActionKey::DefineChange, "projectRequirements") => Some("validate"),
                    (ActionKey::DefineChange, "finish") => Some("projectRequirements"),
                    (ActionKey::AgentTurn, "generating") => Some("dispatching"),
                    (ActionKey::ApproveAndRun, "execute") => Some("preflight"),
                    (ActionKey::AcceptChange, "commitWorktree") => Some("archiveOpenSpec"),
                    (ActionKey::AcceptChange, "fastForwardDestination") => Some("commitWorktree"),
                    (ActionKey::AcceptChange, "stopChangeSessions") => {
                        Some("fastForwardDestination")
                    }
                    (ActionKey::AcceptChange, "cleanupWorktree") => Some("stopChangeSessions"),
                    (ActionKey::AcceptChange, "recordDone") => Some("cleanupWorktree"),
                    (ActionKey::StopAll, "stopTurns") => Some("settleChanges"),
                    (ActionKey::StopAll, "stopRuntimes") => Some("stopTurns"),
                    _ => None,
                };
                ActionStep {
                    key: (*key).into(),
                    depends_on: Some(prerequisite.into_iter().map(str::to_owned).collect()),
                    ..Default::default()
                }
            })
            .collect()
    }

    const fn new(
        key: ActionKey,
        domain: ActionDomain,
        title: &'static str,
        presentation: ActionPresentation,
        steps: &'static [&'static str],
    ) -> Self {
        Self {
            key,
            domain,
            title,
            presentation,
            steps,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionStep {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagnostic: Option<serde_json::Value>,
    pub status: ActionStepStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_step_dependencies"
    )]
    pub depends_on: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_seconds: Option<u64>,
}

impl ActionStep {
    pub fn dependencies(&self) -> &[String] {
        self.depends_on.as_deref().unwrap_or(&[])
    }
}

fn deserialize_step_dependencies<'de, D>(deserializer: D) -> Result<Option<Vec<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Vec::<String>::deserialize(deserializer).map(Some)
}

pub mod progress;
pub mod startup;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionOutput {
    pub kind: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionNext {
    pub key: String,
    pub label: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionExecution {
    pub id: ActionExecutionId,
    pub project_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_id: Option<ChangeId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt_id: Option<AttemptId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    pub domain: ActionDomain,
    pub actor: ActionActor,
    pub kind: ActionKey,
    pub title: String,
    pub presentation: ActionPresentation,
    pub status: ActionStatus,
    pub started_at_ms: u64,
    pub updated_at_ms: u64,
    pub deadline_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supersedes_execution_id: Option<ActionExecutionId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_basis: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub configuration_basis: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result_reason: Option<String>,
    #[serde(deserialize_with = "present_option")]
    pub result_source_turn_id: Option<TurnId>,
    #[serde(default)]
    pub source_command_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmation_basis: Option<String>,
    pub steps: Vec<ActionStep>,
    #[serde(default)]
    pub outputs: Vec<ActionOutput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocker: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_action: Option<ActionNext>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_code: Option<ErrorCode>,
    #[serde(default)]
    pub recoverable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result_summary: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projection_revision: Option<u64>,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GovernanceBindingAnchor {
    pub version: u64,
    pub digest: String,
    pub action_execution_id: String,
}

pub const GOVERNANCE_BINDING_KEY: &str = "governanceBinding";

impl ActionExecution {
    pub fn governance_binding(&self) -> Result<Option<GovernanceBindingAnchor>, String> {
        let Some(summary) = &self.result_summary else {
            return Ok(None);
        };
        let Some(object) = summary.as_object() else {
            return Ok(None);
        };
        let Some(value) = object.get(GOVERNANCE_BINDING_KEY) else {
            return Ok(None);
        };
        let anchor: GovernanceBindingAnchor = serde_json::from_value(value.clone())
            .map_err(|error| format!("governance binding is invalid: {error}"))?;
        if anchor.version != 1 {
            return Err("governance binding version must be 1".into());
        }
        if anchor.action_execution_id != self.id.as_str() {
            return Err("governance binding belongs to another ActionExecution".into());
        }
        let Some(hex) = anchor.digest.strip_prefix("sha256:") else {
            return Err("governance binding digest must use sha256".into());
        };
        if hex.len() != 64
            || !hex
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err("governance binding digest must be lowercase SHA-256".into());
        }
        Ok(Some(anchor))
    }

    fn preserve_governance_binding_after_summary_clear(&mut self) {
        let anchor = self
            .result_summary
            .as_ref()
            .and_then(|summary| summary.as_object())
            .and_then(|summary| summary.get(GOVERNANCE_BINDING_KEY))
            .cloned();
        self.result_summary = anchor.map(|anchor| {
            serde_json::json!({
                GOVERNANCE_BINDING_KEY: anchor,
            })
        });
    }

    pub fn complete(&mut self) {
        if self.error_code.is_some() {
            self.preserve_governance_binding_after_summary_clear();
        }
        self.status = ActionStatus::Completed;
        self.error_code = None;
        self.blocker = None;
        self.result_reason = None;
        self.recoverable = false;
        for step in &mut self.steps {
            if step.parent_key.is_some() {
                continue;
            }
            step.status = match step.status {
                ActionStepStatus::Active => ActionStepStatus::Completed,
                ActionStepStatus::Pending => ActionStepStatus::Skipped,
                current => current,
            };
        }
    }

    pub fn cancel(&mut self) {
        self.status = ActionStatus::Cancelled;
        self.error_code = None;
        self.blocker = None;
        self.next_action = None;
        self.recoverable = false;
        for step in &mut self.steps {
            if matches!(
                step.status,
                ActionStepStatus::Active | ActionStepStatus::Pending
            ) {
                step.status = ActionStepStatus::Skipped;
            }
        }
    }

    pub(super) fn failure_diagnostic(&self) -> Option<(ErrorCode, &serde_json::Value)> {
        let code = self.error_code?;
        let value = self.result_summary.as_ref()?;
        (value.get("code").and_then(serde_json::Value::as_u64) == Some(u64::from(code.get()))
            && value.get("data").is_some())
        .then_some((code, value))
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.id.as_str().trim().is_empty() {
            return Err("action execution id cannot be empty".into());
        }
        self.governance_binding()?;
        let definition = ActionDefinition::registered(self.kind);
        if self.domain != definition.domain {
            return Err(format!(
                "action domain {:?} does not own {:?}",
                self.domain, self.kind
            ));
        }
        if self.presentation != definition.presentation {
            return Err(format!(
                "action presentation {:?} does not match {:?}",
                self.presentation, self.kind
            ));
        }
        progress::validate(&self.steps).map_err(|error| error.technical_detail)?;
        let actual_steps = self
            .steps
            .iter()
            .filter(|step| step.parent_key.is_none())
            .map(|step| step.key.as_str())
            .collect::<Vec<_>>();
        let dependency_startup = matches!(
            self.kind,
            ActionKey::ApproveAndRun | ActionKey::ResumeChange
        ) && actual_steps != definition.steps;
        let preview_lifecycle =
            matches!(self.kind, ActionKey::StartPreview | ActionKey::StopPreview);
        if preview_lifecycle {
            startup::validate(&self.steps)?;
        } else if dependency_startup {
            let roots = self
                .steps
                .iter()
                .filter(|step| step.parent_key.is_none())
                .cloned()
                .collect::<Vec<_>>();
            startup::validate_execution(&roots)?;
        } else if self.kind == ActionKey::DefineChange {
            definition_plan::validate(&self.steps)?;
        } else if self.kind == ActionKey::StopAll
            && self.source_command_id.is_none()
            && actual_steps == ["stopTurns", "stopRuntimes", "settleChanges"]
        {
        } else if self.kind == ActionKey::AcceptChange
            && ((self.source_command_id.is_none() && actual_steps == ["preflight", "integrate"])
                || actual_steps
                    == [
                        "archiveOpenSpec",
                        "commitWorktree",
                        "fastForwardDestination",
                        "cleanupWorktree",
                        "stopChangeSessions",
                    ]
                || actual_steps
                    == [
                        "archiveOpenSpec",
                        "commitWorktree",
                        "fastForwardDestination",
                        "cleanupWorktree",
                        "stopChangeSessions",
                        "recordDone",
                    ]
                || actual_steps
                    == [
                        "archiveOpenSpec",
                        "commitWorktree",
                        "fastForwardDestination",
                        "stopChangeSessions",
                        "cleanupWorktree",
                    ]
                || actual_steps
                    == [
                        "archiveOpenSpec",
                        "commitWorktree",
                        "fastForwardDestination",
                        "stopChangeSessions",
                        "cleanupWorktree",
                        "recordDone",
                    ])
        {
        } else if actual_steps != definition.steps {
            return Err(format!(
                "action steps {:?} do not match {:?}",
                actual_steps, definition.steps
            ));
        }
        let active_steps = self
            .steps
            .iter()
            .filter(|step| step.status == ActionStepStatus::Active)
            .count();
        let active_roots = self
            .steps
            .iter()
            .filter(|step| step.parent_key.is_none() && step.status == ActionStepStatus::Active)
            .count();
        if active_roots > 1 && !dependency_startup && !preview_lifecycle {
            return Err("an action execution cannot have more than one active step".into());
        }
        if self.updated_at_ms < self.started_at_ms || self.deadline_at_ms < self.started_at_ms {
            return Err("action execution timestamps are out of order".into());
        }
        if matches!(
            self.status,
            ActionStatus::Completed | ActionStatus::Failed | ActionStatus::Cancelled
        ) && active_steps != 0
        {
            return Err("a terminal action execution cannot retain an active step".into());
        }
        if self.status == ActionStatus::Completed
            && self
                .steps
                .iter()
                .any(|step| step.parent_key.is_some() && step.status == ActionStepStatus::Pending)
        {
            return Err("a completed action cannot retain an unstarted admitted child".into());
        }
        if self.status == ActionStatus::Failed && self.error_code.is_none() {
            return Err("a failed action execution requires an error code".into());
        }
        if self.status == ActionStatus::Completed && self.error_code.is_some() {
            return Err("a completed action execution cannot retain an error code".into());
        }
        if let Some(code) = self.error_code
            && !code.is_valid()
        {
            return Err(format!("invalid source error code {}", code.get()));
        }
        if self.status == ActionStatus::Failed
            && let Some(summary) = &self.result_summary
            && summary.get("data").is_some()
            && summary
                .get("message")
                .and_then(serde_json::Value::as_str)
                .is_some()
            && let Some(code) = summary.get("code").and_then(serde_json::Value::as_u64)
            && self.error_code.map(|error| u64::from(error.get())) != Some(code)
        {
            return Err(
                "failure receipt and diagnostic envelope must share one source code".into(),
            );
        }
        Ok(())
    }
}

fn present_option<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectionInvalidation {
    pub domain: ActionDomain,
    pub project_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_id: Option<String>,
    pub revision: u64,
}

mod accept_projection;
mod capture_projection;
pub mod commit;
pub mod ready_request;
mod receipts;
mod store;
pub use store::{ActionStore, ActionStoreError};

mod journal;
pub use journal::{ActionJournal, ActionJournalRecord};

#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod receipt_tests;

#[cfg(test)]
mod preview_lifecycle_tests;

pub mod definition_plan;
