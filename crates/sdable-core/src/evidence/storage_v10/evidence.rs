use crate::{
    ProjectId,
    action::ActionExecutionId,
    authority::{AttemptId, ChangeId},
    evidence::{EvidenceBindingId, EvidenceId, EvidenceKind, EvidenceSource},
    session::SessionId,
};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum EvidenceAdmission {
    HostProven,
    HumanAdmitted,
    AgentReviewed,
    #[default]
    AgentProposed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceRecord {
    pub id: EvidenceId,
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub attempt_id: AttemptId,
    pub observer_session: Option<SessionId>,
    #[serde(default)]
    pub source: EvidenceSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_action_execution: Option<ActionExecutionId>,
    pub kind: EvidenceKind,
    pub content_hash: String,
    #[serde(default)]
    pub content_summary: String,
    pub content: String,
    #[serde(
        default,
        rename = "requirementKey",
        skip_serializing_if = "Option::is_none"
    )]
    legacy_requirement_key: Option<String>,
    #[serde(
        default,
        rename = "candidateBasis",
        skip_serializing_if = "Option::is_none"
    )]
    legacy_basis: Option<String>,
    #[serde(default, rename = "limitations", skip_serializing_if = "Vec::is_empty")]
    legacy_limitations: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceBinding {
    pub id: EvidenceBindingId,
    pub evidence_id: EvidenceId,
    pub requirement_key: String,
    pub applicability_rationale: String,
    pub limitations: Vec<String>,
    pub source: EvidenceSource,
    pub material_basis: String,
    pub admission: EvidenceAdmission,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_action_execution: Option<ActionExecutionId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceSubmissionResult {
    pub evidence: EvidenceRecord,
    pub bindings: Vec<EvidenceBinding>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Outcome {
    Submission(EvidenceSubmissionResult),
    Bindings(Vec<EvidenceBinding>),
    Evidence(EvidenceRecord),
    Batch(Vec<EvidenceRecord>),
}

impl EvidenceRecord {
    pub(crate) fn current(&self) -> crate::evidence::EvidenceRecord {
        crate::evidence::EvidenceRecord {
            id: self.id.clone(),
            project_id: self.project_id.clone(),
            change_id: self.change_id.clone(),
            attempt_id: self.attempt_id.clone(),
            observer_session: self.observer_session.clone(),
            source: self.source,
            source_action_execution: self.source_action_execution.clone(),
            kind: self.kind,
            content_hash: self.content_hash.clone(),
            summary: None,
            content: self.content.clone(),
            origin: None,
            legacy_requirement_key: self.legacy_requirement_key.clone(),
            legacy_basis: self.legacy_basis.clone(),
            legacy_limitations: self.legacy_limitations.clone(),
        }
    }
}
impl EvidenceBinding {
    pub(crate) fn current(&self) -> crate::evidence::EvidenceBinding {
        crate::evidence::EvidenceBinding {
            id: self.id.clone(),
            evidence_id: self.evidence_id.clone(),
            requirement_key: self.requirement_key.clone(),
            applicability_rationale: self.applicability_rationale.clone(),
            limitations: self.limitations.clone(),
            source: self.source,
            material_basis: self.material_basis.clone(),
            source_action_execution: self.source_action_execution.clone(),
        }
    }
}
impl Outcome {
    pub(crate) fn current(&self) -> crate::evidence::Outcome {
        use crate::evidence::Outcome as Current;
        match self {
            Self::Submission(value) => {
                Current::Submission(crate::evidence::EvidenceSubmissionResult {
                    evidence: value.evidence.current(),
                    bindings: value
                        .bindings
                        .iter()
                        .map(EvidenceBinding::current)
                        .collect(),
                })
            }
            Self::Bindings(values) => {
                Current::Bindings(values.iter().map(EvidenceBinding::current).collect())
            }
            Self::Evidence(value) => Current::Evidence(value.current()),
            Self::Batch(values) => {
                Current::Batch(values.iter().map(EvidenceRecord::current).collect())
            }
        }
    }
}

impl Outcome {
    pub(crate) fn observation_owners(&self) -> Vec<(ProjectId, ChangeId, EvidenceId)> {
        let records: Vec<&EvidenceRecord> = match self {
            Self::Submission(value) => vec![&value.evidence],
            Self::Evidence(value) => vec![value],
            Self::Batch(values) => values.iter().collect(),
            Self::Bindings(_) => vec![],
        };
        records
            .into_iter()
            .map(|value| {
                (
                    value.project_id.clone(),
                    value.change_id.clone(),
                    value.id.clone(),
                )
            })
            .collect()
    }
    pub(crate) fn evidence_references(&self) -> Vec<EvidenceId> {
        match self {
            Self::Bindings(values) => values
                .iter()
                .map(|value| value.evidence_id.clone())
                .collect(),
            value => value
                .observation_owners()
                .into_iter()
                .map(|(_, _, id)| id)
                .collect(),
        }
    }
}
