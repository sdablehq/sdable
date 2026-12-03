use crate::{
    action::{
        ActionExecution, ActionExecutionId, ActionKey, ActionStatus, ActionStore,
        ready_request::ReadyRequest,
    },
    authority::{AuthorityStore, ChangeRecord, Stage, review::ReviewDraft},
    candidate::{CandidateRecord, CandidateStore},
    evidence::{
        EvidenceStore,
        review::{ReviewInput, ReviewResult},
    },
    session::SessionId,
};
use serde::{Deserialize, Serialize};

mod ready_source;
pub(crate) use ready_source::successful_ready_candidate_after;
pub use ready_source::{ReadySourceError, successful_ready_candidate};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReworkExecution {
    pub execution_id: ActionExecutionId,
    pub kind: ActionKey,
    pub attempt_id: Option<crate::authority::AttemptId>,
    pub session_id: Option<SessionId>,
    pub status: ActionStatus,
    pub objective: Option<String>,
    pub trigger: Option<String>,
    pub supersedes_execution_id: Option<ActionExecutionId>,
    pub material_basis: Option<String>,
    pub result_reason: Option<String>,
    pub error_code: Option<crate::action::ErrorCode>,
    pub blocker: Option<String>,
    pub result_summary: Option<serde_json::Value>,
    pub result_source_turn_id: Option<crate::session::TurnId>,
    pub started_at_ms: u64,
    pub updated_at_ms: u64,
    pub revision: u64,
}

impl From<&ActionExecution> for ReworkExecution {
    fn from(value: &ActionExecution) -> Self {
        Self {
            execution_id: value.id.clone(),
            kind: value.kind,
            attempt_id: value.attempt_id.clone(),
            session_id: value.session_id.clone(),
            status: value.status,
            objective: value.objective.clone(),
            trigger: value.trigger.clone(),
            supersedes_execution_id: value.supersedes_execution_id.clone(),
            material_basis: value.material_basis.clone(),
            result_reason: value.result_reason.clone(),
            error_code: value.error_code,
            blocker: value.blocker.clone(),
            result_summary: value.result_summary.clone(),
            result_source_turn_id: value.result_source_turn_id.clone(),
            started_at_ms: value.started_at_ms,
            updated_at_ms: value.updated_at_ms,
            revision: value.revision,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReworkReadySource {
    pub receipt: ReadyRequest,
    pub change_revision: u64,
    pub execution: ReworkExecution,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReworkReview {
    pub session_id: SessionId,
    pub execution_id: ActionExecutionId,
    pub ready_request_id: Option<String>,
    pub policy_digest: String,
    pub input: ReviewInput,
    pub result: Option<ReviewResult>,
    pub failure: Option<String>,
    pub failure_diagnostic: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReworkContext {
    pub submitted_review: ReviewDraft,
    pub original_ready: Option<ReworkReadySource>,
    pub original_candidate: Option<CandidateRecord>,
    pub original_review: Option<ReworkReview>,
    pub executions: Vec<ReworkExecution>,
    pub limitations: Vec<String>,
}

impl ReworkContext {
    pub fn build(
        change: &ChangeRecord,
        authority: &AuthorityStore,
        actions: &ActionStore,
        evidence: &EvidenceStore,
        candidates: &CandidateStore,
    ) -> Option<Self> {
        if change.stage != Stage::Running
            || !authority
                .changes()
                .any(|owned| owned.id == change.id && owned.project_id == change.project_id)
        {
            return None;
        }
        let (submitted_review, previous_reviews) =
            authority.rework_reviews(&change.id).split_last()?;
        let previous_revision = previous_reviews.last().map(|review| review.revision);
        let executions = actions
            .executions_for_project(&change.project_id)
            .into_iter()
            .filter(|a| a.change_id.as_ref() == Some(&change.id))
            .map(|a| ReworkExecution::from(&a))
            .collect();
        let mut context = Self {
            submitted_review: submitted_review.clone(),
            original_ready: None,
            original_candidate: None,
            original_review: None,
            executions,
            limitations: Vec::new(),
        };
        context.resolve(change, previous_revision, actions, evidence, candidates);
        Some(context)
    }

    fn resolve(
        &mut self,
        change: &ChangeRecord,
        previous_revision: Option<u64>,
        actions: &ActionStore,
        evidence: &EvidenceStore,
        candidates: &CandidateStore,
    ) {
        let (revision, request, execution) = match ready_source::request(
            actions,
            change,
            &self.submitted_review.candidate_basis,
            self.submitted_review.revision,
            previous_revision,
        ) {
            Ok(Some(source)) => source,
            Ok(None) => {
                self.limitations
                    .push("原 Ready 回执缺失或没有可确认的原轮次关联。".into());
                return;
            }
            Err(ReadySourceError::AmbiguousReceipt) => {
                self.limitations
                    .push("原 Ready revision 对应多个回执，无法唯一确定来源。".into());
                return;
            }
            Err(_) => unreachable!("request selection returns only receipt ambiguity"),
        };
        self.original_ready = Some(ReworkReadySource {
            receipt: request.clone(),
            change_revision: revision,
            execution: (&execution).into(),
        });
        let candidate = match ready_source::candidate(
            candidates,
            change,
            &self.submitted_review.candidate_basis,
            &request,
            &execution,
        ) {
            Ok(candidate) => candidate,
            Err(ReadySourceError::CandidateMissing) => {
                self.limitations
                    .push("原 Ready 的精确 Candidate 或 review_basis 缺失。".into());
                return;
            }
            Err(ReadySourceError::CandidateAmbiguous) => {
                self.limitations
                    .push("原 Ready 对应多个 Candidate，无法唯一确定来源。".into());
                return;
            }
            Err(ReadySourceError::ReviewIdentityMismatch) => {
                self.limitations
                    .push("原 Ready 回执与 Candidate 的 Review 身份不一致。".into());
                return;
            }
            Err(_) => unreachable!("candidate selection returns only candidate errors"),
        };
        let basis = candidate
            .review_basis
            .as_ref()
            .expect("selected review basis");
        let session = &basis.review_session_id;
        let receipt_session = request
            .result
            .as_ref()
            .and_then(|v| v.pointer("/review/reviewSessionId"))
            .and_then(|v| v.as_str());
        if receipt_session.is_none() {
            self.limitations
                .push("原 Ready 回执缺少 Review 身份；使用 Candidate 已封存的精确引用。".into());
        }
        let review = evidence.review_for_session(session);
        if let Some(review) = review.filter(|review| {
            review.input.project_id == change.project_id
                && review.input.change_id == change.id
                && review.input.attempt_id == candidate.attempt_id
                && review.input.material_basis == candidate.candidate_basis
                && review.result.as_ref() == Some(&basis.result)
        }) {
            let source_request = review
                .ready_request_id
                .as_ref()
                .and_then(|id| actions.submission_by_id(id));
            let source_execution = actions.execution(&review.execution_id);
            if !source_request
                .as_ref()
                .is_some_and(|request| request.execution_id == review.execution_id)
                || !source_execution.is_some_and(|execution| {
                    execution.project_id == change.project_id
                        && execution.change_id.as_ref() == Some(&change.id)
                        && execution.attempt_id.as_ref() == Some(&candidate.attempt_id)
                        && execution.kind == ActionKey::ImplementChange
                })
            {
                self.limitations.push(
                    "原 Review 的执行或请求来源缺失或不匹配；保留精确 Review 原件，不推断其来源。"
                        .into(),
                );
            }
            if review.result.as_ref().is_some_and(|result| {
                result.codebase.summary.is_none()
                    || result
                        .verdicts
                        .iter()
                        .any(|verdict| verdict.summary.is_none())
            }) {
                self.limitations
                    .push("历史复核存在缺失的作者摘要；保留原理由，不补写摘要。".into());
            }
            self.original_review = Some(ReworkReview {
                session_id: review.session_id.clone(),
                execution_id: review.execution_id.clone(),
                ready_request_id: review.ready_request_id.clone(),
                policy_digest: review.policy_digest.clone(),
                input: review.input.clone(),
                result: review.result.clone(),
                failure: review.failure.clone(),
                failure_diagnostic: review.failure_diagnostic.clone(),
            });
        } else {
            self.limitations.push(
                "精确 Review 原件缺失或与封存结论不符；Candidate 中保留历史结论快照。".into(),
            );
        }
        self.original_candidate = Some(candidate);
    }
}

#[cfg(test)]
mod tests;
