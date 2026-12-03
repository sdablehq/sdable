use super::*;
use crate::authority::RequirementRecord;
use crate::error::{ErrorScope, ScopedError};

mod context;
mod policy;
pub use context::*;
pub use policy::{POLICY, SHARED_RULES, turn_prompt};
pub fn policy_digest() -> String {
    stable(POLICY)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewReceipt {
    pub review_session_id: crate::session::SessionId,
    execution_id: crate::action::ActionExecutionId,
    ready_request_id: Option<String>,
    policy_digest: String,
    material_basis: String,
    codebase: Option<CodebaseVerdict>,
    verdicts: Option<Vec<crate::evidence::review::RequirementVerdict>>,
    preview_context: Option<crate::evidence::review::ReviewPreviewContext>,
}

impl From<&EvidenceReview> for ReviewReceipt {
    fn from(review: &EvidenceReview) -> Self {
        Self {
            review_session_id: review.session_id.clone(),
            execution_id: review.execution_id.clone(),
            ready_request_id: review.ready_request_id.clone(),
            policy_digest: review.policy_digest.clone(),
            material_basis: review.input.material_basis.clone(),
            codebase: review.result.as_ref().map(|result| result.codebase.clone()),
            verdicts: review.result.as_ref().map(|result| result.verdicts.clone()),
            preview_context: review.input.preview_context.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewGitObservation {
    pub head: Option<String>,
    pub target_head: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewInput {
    #[serde(deserialize_with = "present_option")]
    pub commit_message: Option<String>,
    #[serde(default)]
    pub human_review: Option<crate::authority::review::ReviewDraft>,
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub attempt_id: AttemptId,
    pub material_basis: String,
    pub requirements: Vec<RequirementRecord>,
    pub evidence: Vec<EvidenceRecord>,
    pub bindings: Vec<EvidenceBinding>,
    #[serde(deserialize_with = "present_option")]
    pub preview_context: Option<ReviewPreviewContext>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frozen_definition_revision: Option<crate::authority::Revision>,
}

impl ReviewInput {
    pub fn same_semantic_input(&self, current: &Self) -> bool {
        same_semantic_input(self, current)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BindingVerdict {
    pub binding_id: EvidenceBindingId,
    pub approved: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequirementVerdict {
    #[serde(deserialize_with = "present_option")]
    pub summary: Option<String>,
    pub requirement_key: String,
    pub approved: bool,
    pub reason: String,
    #[serde(default)]
    pub evidence_feedback: Vec<BindingFeedback>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BindingFeedback {
    pub binding_id: EvidenceBindingId,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CodebaseVerdict {
    #[serde(deserialize_with = "present_option")]
    pub summary: Option<String>,
    pub approved: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewResult {
    pub codebase: CodebaseVerdict,
    pub verdicts: Vec<RequirementVerdict>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceReview {
    pub session_id: SessionId,
    pub execution_id: ActionExecutionId,
    #[serde(deserialize_with = "present_option")]
    pub ready_request_id: Option<String>,
    pub policy_digest: String,
    pub input: ReviewInput,
    pub verdicts: Option<Vec<BindingVerdict>>,
    #[serde(deserialize_with = "present_option")]
    pub result: Option<ReviewResult>,
    pub failure: Option<String>,
    #[serde(deserialize_with = "present_option")]
    pub failure_diagnostic: Option<serde_json::Value>,
}

pub(super) fn present_option<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReviewResultStatus {
    Pending,
    Approved,
    ChangesRequested,
    Failed,
    Historical,
}

pub fn review_result_status(
    codebase_approved: Option<bool>,
    has_failure: bool,
    has_historical_verdicts: bool,
) -> ReviewResultStatus {
    if let Some(approved) = codebase_approved {
        if approved {
            ReviewResultStatus::Approved
        } else {
            ReviewResultStatus::ChangesRequested
        }
    } else if has_failure {
        ReviewResultStatus::Failed
    } else if has_historical_verdicts {
        ReviewResultStatus::Historical
    } else {
        ReviewResultStatus::Pending
    }
}

impl EvidenceReview {
    pub fn result_status(&self) -> ReviewResultStatus {
        review_result_status(
            self.result.as_ref().map(|result| result.codebase.approved),
            self.failure.is_some(),
            self.verdicts.is_some(),
        )
    }

    pub fn requirement_verdicts(&self) -> Option<Vec<RequirementVerdict>> {
        self.result.as_ref().map(|result| result.verdicts.clone())
    }

    pub fn gaps(&self) -> Vec<String> {
        self.requirement_verdicts()
            .unwrap_or_default()
            .into_iter()
            .filter(|verdict| !verdict.approved)
            .map(|verdict| verdict.reason)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
}

fn semantic_input(input: &ReviewInput) -> ReviewInput {
    let mut input = input.clone();
    input.preview_context = None;
    input
        .requirements
        .sort_by(|a, b| a.id.as_str().cmp(b.id.as_str()));
    input.evidence.sort_by(|a, b| a.id.cmp(&b.id));
    input.bindings.sort_by(|a, b| a.id.cmp(&b.id));
    input
}

fn same_semantic_input(prior: &ReviewInput, current: &ReviewInput) -> bool {
    current.frozen_definition_revision.is_some() && semantic_input(prior) == semantic_input(current)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HistoricalSemanticInput<'a> {
    human_review: &'a Option<crate::authority::review::ReviewDraft>,
    project_id: &'a ProjectId,
    change_id: &'a ChangeId,
    attempt_id: &'a AttemptId,
    material_basis: &'a str,
    requirements: &'a [RequirementRecord],
    evidence: &'a [EvidenceRecord],
    bindings: &'a [EvidenceBinding],
    preview_context: &'a Option<ReviewPreviewContext>,
    #[serde(skip_serializing_if = "Option::is_none")]
    frozen_definition_revision: Option<crate::authority::Revision>,
}

pub fn semantic_input_digest(input: &ReviewInput) -> String {
    let input = semantic_input(input);
    let encoded = if input.commit_message.is_none() {
        serde_json::to_string(&HistoricalSemanticInput {
            human_review: &input.human_review,
            project_id: &input.project_id,
            change_id: &input.change_id,
            attempt_id: &input.attempt_id,
            material_basis: &input.material_basis,
            requirements: &input.requirements,
            evidence: &input.evidence,
            bindings: &input.bindings,
            preview_context: &input.preview_context,
            frozen_definition_revision: input.frozen_definition_revision,
        })
    } else {
        serde_json::to_string(&input)
    }
    .expect("ReviewInput is serializable");
    stable(&encoded)
}

impl EvidenceStore {
    pub fn review_input(
        &self,
        p: &ProjectId,
        c: &ChangeId,
        a: &AttemptId,
        basis: &str,
        requirements: Vec<RequirementRecord>,
        frozen_definition_revision: crate::authority::Revision,
    ) -> ReviewInput {
        let mut evidence: Vec<_> = self
            .evidence_for_change(p, c)
            .into_iter()
            .filter(|e| &e.attempt_id == a)
            .collect();
        let bindings: Vec<_> = self
            .bindings
            .values()
            .filter(|b| {
                b.material_basis == basis
                    && requirements
                        .iter()
                        .any(|requirement| requirement.id.as_str() == b.requirement_key)
                    && evidence.iter().any(|e| e.id == b.evidence_id)
            })
            .cloned()
            .collect();
        evidence.retain(|record| {
            bindings
                .iter()
                .any(|binding| binding.evidence_id == record.id)
        });
        ReviewInput {
            commit_message: None,
            human_review: None,
            project_id: p.clone(),
            change_id: c.clone(),
            attempt_id: a.clone(),
            material_basis: basis.into(),
            requirements,
            evidence,
            bindings,
            preview_context: None,
            frozen_definition_revision: Some(frozen_definition_revision),
        }
    }

    pub fn finish_review_result(
        &mut self,
        session: &SessionId,
        current: &ReviewInput,
        mut result: ReviewResult,
    ) -> Result<EvidenceReview, ScopedError> {
        let validate_summary = |value: &Option<String>| {
            value
                .as_deref()
                .ok_or(EvidenceError::InvalidSummary)
                .and_then(normalize_summary)
                .map_err(|error| {
                    ErrorScope::named("evidenceReviewInvalidResult")
                        .source(crate::error::OperationRejection::from_source(error))
                })
        };
        result.codebase.summary = Some(validate_summary(&result.codebase.summary)?);
        for verdict in &mut result.verdicts {
            verdict.summary = Some(validate_summary(&verdict.summary)?);
        }
        let expected: BTreeSet<_> = current.requirements.iter().map(|r| r.id.as_str()).collect();
        let supplied: BTreeSet<_> = result
            .verdicts
            .iter()
            .map(|v| v.requirement_key.as_str())
            .collect();
        if expected != supplied
            || supplied.len() != result.verdicts.len()
            || result.codebase.reason.trim().is_empty()
            || result.verdicts.iter().any(|v| v.reason.trim().is_empty())
        {
            let mut error = ErrorScope::named("evidenceReviewInvalidResult")
                .rejection("Review must explain its codebase decision and every Requirement");
            let mut seen = BTreeSet::new();
            error.context = serde_json::json!({
                "missingRequirementKeys": expected.difference(&supplied).collect::<Vec<_>>(),
                "unexpectedRequirementKeys": supplied.difference(&expected).collect::<Vec<_>>(),
                "duplicateRequirementKeys": result.verdicts.iter().filter(|verdict| !seen.insert(verdict.requirement_key.as_str())).map(|verdict| &verdict.requirement_key).collect::<Vec<_>>(),
                "emptyReasonRequirementKeys": result.verdicts.iter().filter(|verdict| verdict.reason.trim().is_empty()).map(|verdict| &verdict.requirement_key).collect::<Vec<_>>()
            });
            return Err(error);
        }
        for verdict in &mut result.verdicts {
            let expected_bindings: BTreeSet<_> = current
                .bindings
                .iter()
                .filter(|binding| binding.requirement_key == verdict.requirement_key)
                .map(|binding| &binding.id)
                .collect();
            let supplied_bindings: BTreeSet<_> = verdict
                .evidence_feedback
                .iter()
                .map(|feedback| &feedback.binding_id)
                .collect();
            if supplied_bindings.len() != verdict.evidence_feedback.len()
                || verdict
                    .evidence_feedback
                    .iter()
                    .any(|feedback| feedback.reason.trim().is_empty())
                || !supplied_bindings.is_subset(&expected_bindings)
            {
                return Err(ErrorScope::named("evidenceReviewInvalidResult")
                    .rejection("Evidence feedback must identify distinct selected Bindings of its Requirement with nonempty reasons"));
            }
            verdict
                .evidence_feedback
                .sort_by(|a, b| a.binding_id.cmp(&b.binding_id));
        }
        result
            .verdicts
            .sort_by(|a, b| a.requirement_key.cmp(&b.requirement_key));
        self.finish_review(session, current, result)
    }

    #[cfg(test)]
    fn completed_review_gaps(&self, input: &ReviewInput) -> Option<Vec<String>> {
        self.only_completed_review_fixture(input)
            .map(EvidenceReview::gaps)
    }

    pub fn completed_review_gaps_for_session(
        &self,
        session: &SessionId,
        input: &ReviewInput,
    ) -> Option<Vec<String>> {
        let review = self.review_for_session(session)?;
        self.review_is_applicable(review, input)
            .then(|| review.gaps())
    }

    #[cfg(test)]
    fn only_completed_review_fixture(&self, input: &ReviewInput) -> Option<&EvidenceReview> {
        let mut matches = self
            .reviews
            .values()
            .filter(|review| self.review_is_applicable(review, input));
        let result = matches.next();
        assert!(
            matches.next().is_none(),
            "Use recorded proof selection for multiple Reviews"
        );
        result
    }

    pub fn review_is_applicable(&self, review: &EvidenceReview, input: &ReviewInput) -> bool {
        let Some(_) = &review.result else {
            return false;
        };
        same_semantic_input(&review.input, input) && review.failure.is_none()
    }

    pub fn review_input_is_current(&self, review: &EvidenceReview, input: &ReviewInput) -> bool {
        review.policy_digest == policy_digest() && same_semantic_input(&review.input, input)
    }

    pub fn begin_review(
        &mut self,
        session_id: SessionId,
        execution_id: ActionExecutionId,
        ready_request_id: String,
        input: ReviewInput,
    ) -> Result<(), ScopedError> {
        let scope = ErrorScope::named("evidenceReviewSession");
        if input.frozen_definition_revision.is_none() {
            return Err(scope.rejection("Review requires its observed frozen Definition identity"));
        }
        if ready_request_id.is_empty() {
            return Err(scope.rejection("Review requires its accepted Ready request"));
        }
        if let Some(existing) = self.reviews.get(&session_id) {
            return if existing.execution_id == execution_id
                && existing.ready_request_id.as_deref() == Some(&ready_request_id)
                && same_semantic_input(&existing.input, &input)
            {
                Ok(())
            } else {
                Err(scope.rejection("Reviewer session already has a different source or input"))
            };
        }
        if self.review_for_ready_request(&ready_request_id).is_some() {
            return Err(scope.rejection("Ready request already has a reviewer Session"));
        }
        self.reviews.insert(
            session_id.clone(),
            EvidenceReview {
                session_id,
                execution_id,
                ready_request_id: Some(ready_request_id),
                policy_digest: policy_digest(),
                input,
                verdicts: None,
                result: None,
                failure: None,
                failure_diagnostic: None,
            },
        );
        Ok(())
    }
    pub fn review_for_session(&self, session: &SessionId) -> Option<&EvidenceReview> {
        self.reviews.get(session)
    }

    pub(crate) fn resume_review(&mut self, session: &SessionId) -> Result<(), ScopedError> {
        let review = self.reviews.get_mut(session).ok_or_else(|| {
            ErrorScope::named("evidenceReviewSession").rejection("Unknown review")
        })?;
        if review.result.is_some() || review.verdicts.is_some() {
            return Err(ErrorScope::named("evidenceReviewSession")
                .rejection("Review already has a formal result"));
        }
        review.failure = None;
        review.failure_diagnostic = None;
        Ok(())
    }
    pub fn reviews_for_change(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Vec<EvidenceReview> {
        self.reviews
            .values()
            .filter(|review| {
                &review.input.project_id == project && &review.input.change_id == change
            })
            .cloned()
            .collect()
    }
    pub fn review_for_ready_request(&self, request_id: &str) -> Option<&EvidenceReview> {
        self.reviews
            .values()
            .find(|review| review.ready_request_id.as_deref() == Some(request_id))
    }

    fn finish_review(
        &mut self,
        session: &SessionId,
        current: &ReviewInput,
        result: ReviewResult,
    ) -> Result<EvidenceReview, ScopedError> {
        let frozen_revision = current.frozen_definition_revision.ok_or_else(|| {
            ErrorScope::named("evidenceReviewStale")
                .rejection("Historical review has no observed frozen Definition identity")
        })?;
        let mut observed = self.review_input(
            &current.project_id,
            &current.change_id,
            &current.attempt_id,
            &current.material_basis,
            current.requirements.clone(),
            frozen_revision,
        );
        observed.human_review = current.human_review.clone();
        observed.commit_message = current.commit_message.clone();
        if !same_semantic_input(&observed, current) {
            return Err(ErrorScope::named("evidenceReviewStale")
                .rejection("Evidence changed before admission"));
        }
        let review = self.reviews.get(session).ok_or_else(|| {
            ErrorScope::named("evidenceReviewSession").rejection("Unknown review")
        })?;
        if review.failure.is_some() {
            return Err(
                ErrorScope::named("evidenceReviewSession").rejection("Review already failed")
            );
        }
        if review.policy_digest != policy_digest() || !same_semantic_input(&review.input, current) {
            return Err(ErrorScope::named("evidenceReviewStale")
                .rejection("Review input or policy changed"));
        }
        if let Some(prior) = &review.result {
            if prior != &result {
                return Err(ErrorScope::named("evidenceReviewConflict")
                    .rejection("Review already has a different formal result"));
            }
            if !self.review_is_applicable(review, &observed) {
                return Err(ErrorScope::named("evidenceReviewStale")
                    .rejection("Completed review no longer applies to current input"));
            }
            return Ok(review.clone());
        }
        self.reviews
            .get_mut(session)
            .expect("checked review")
            .result = Some(result);
        Ok(self.reviews.get(session).expect("checked review").clone())
    }

    pub fn fail_review_error(&mut self, session: &SessionId, error: &ScopedError) {
        if let Some(review) = self.reviews.get_mut(session) {
            if review.result.is_none() && review.verdicts.is_none() && review.failure.is_none() {
                review.failure = Some(error.technical_detail.clone());
                review.failure_diagnostic = Some(serde_json::json!({
                    "code": error.code, "data": error.diagnostic_data(), "message": error.technical_detail
                }));
            }
        }
    }
}

#[cfg(test)]
impl EvidenceStore {
    pub(crate) fn finish_requirement_review_fixture(
        &mut self,
        session: &SessionId,
        current: &ReviewInput,
        verdicts: Vec<RequirementVerdict>,
    ) -> Result<EvidenceReview, ScopedError> {
        self.finish_review_result(
            session,
            current,
            ReviewResult {
                codebase: CodebaseVerdict {
                    summary: Some("Codebase assessment completed".into()),
                    approved: true,
                    reason: "Codebase assessment completed".into(),
                },
                verdicts,
            },
        )
    }
}

#[cfg(test)]
mod persistence_tests;
#[cfg(test)]
mod policy_tests;
#[cfg(test)]
mod result_tests;
#[cfg(test)]
mod tests;
