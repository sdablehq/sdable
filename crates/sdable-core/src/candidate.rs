
use crate::{
    ProjectId,
    acceptance::AcceptPresentedBasis,
    action::{
        ActionKey, ActionStore,
        ready_request::{ReadyRequest, ReadyRequestStatus},
    },
    authority::{AttemptId, ChangeId},
    candidate_gate::{CandidateGate, CandidateGateStore},
    error::{ErrorScope, ScopedError},
    evidence::{
        EvidenceId, EvidenceStore,
        review::{ReviewInput, ReviewResult, semantic_input_digest},
    },
    session::SessionId,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
#[cfg(test)]
mod fixture;
#[cfg(test)]
use std::{fs, io, path::Path};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CandidateId(String);

impl CandidateId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for CandidateId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateRecord {
    pub id: CandidateId,
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub attempt_id: AttemptId,
    pub candidate_basis: String,
    #[serde(default)]
    pub material_fingerprint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate_configuration_basis: Option<String>,
    pub requirement_keys: Vec<String>,
    pub evidence_ids: Vec<EvidenceId>,
    #[serde(deserialize_with = "present_option")]
    pub review_basis: Option<CandidateReviewBasis>,
    pub sealed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateReviewBasis {
    pub ready_request_id: String,
    pub review_session_id: SessionId,
    pub policy_digest: String,
    pub semantic_input_digest: String,
    pub result: ReviewResult,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateReviewNotApplicable(pub crate::checks::CheckReason);
impl CandidateReviewNotApplicable {
    pub(crate) fn new(code: &str, message: &str) -> Self {
        Self(crate::checks::CheckReason::new(code, message))
    }
    pub fn rejection(&self) -> ScopedError {
        let mut error =
            ErrorScope::named("changeAuthorityRejected").message(self.0.message.clone());
        error.context = serde_json::json!({"applicability": self.0});
        error
    }
}

impl CandidateRecord {
    pub(crate) fn applicable_review<'a>(
        &self,
        evidence: &'a EvidenceStore,
        current: &ReviewInput,
    ) -> Result<&'a crate::evidence::review::EvidenceReview, ScopedError> {
        self.inspect_review(evidence, current)
            .map(|(review, _)| review)
            .map_err(|reason| reason.rejection())
    }

    pub(crate) fn inspect_review<'a>(
        &self,
        evidence: &'a EvidenceStore,
        current: &ReviewInput,
    ) -> Result<
        (
            &'a crate::evidence::review::EvidenceReview,
            CandidateReviewBasis,
        ),
        CandidateReviewNotApplicable,
    > {
        if !self.sealed
            || self.project_id != current.project_id
            || self.change_id != current.change_id
            || self.attempt_id != current.attempt_id
            || self.candidate_basis != current.material_basis
        {
            let mut reason = CandidateReviewNotApplicable::new(
                "candidateIdentityOrMaterial",
                "Candidate identity or material differs from the current review input",
            );
            reason
                .0
                .details
                .push(crate::checks::CheckDetail::Comparison {
                    label: "materialBasis".into(),
                    expected: self.candidate_basis.clone(),
                    actual: current.material_basis.clone(),
                });
            return Err(reason);
        }
        let frozen_revision = current.frozen_definition_revision.ok_or_else(|| {
            CandidateReviewNotApplicable::new(
                "definitionBasisMissing",
                "Review has no observed frozen Definition identity",
            )
        })?;
        let mut observed = evidence.review_input(
            &current.project_id,
            &current.change_id,
            &current.attempt_id,
            &current.material_basis,
            current.requirements.clone(),
            frozen_revision,
        );
        observed.human_review = current.human_review.clone();
        observed.commit_message = current.commit_message.clone();
        if !observed.same_semantic_input(current) {
            let mut reason = CandidateReviewNotApplicable::new(
                "semanticInputChanged",
                "Persisted evidence differs from the current semantic input",
            );
            reason
                .0
                .details
                .push(crate::checks::CheckDetail::Comparison {
                    label: "semanticInputDigest".into(),
                    expected: semantic_input_digest(current),
                    actual: semantic_input_digest(&observed),
                });
            return Err(reason);
        }
        let review_basis = self.review_basis.as_ref().ok_or_else(|| {
            CandidateReviewNotApplicable::new(
                "reviewBasisMissing",
                "Candidate has no sealed review basis",
            )
        })?;
        let stored_review = evidence.review_for_session(&review_basis.review_session_id);
        let review = stored_review
            .filter(|review| evidence.review_is_applicable(review, current))
            .ok_or_else(|| {
                let mut reason = CandidateReviewNotApplicable::new(
                    "reviewUnavailableOrStale",
                    "Review is unavailable or stale for the current material",
                );
                reason
                    .0
                    .details
                    .push(crate::checks::CheckDetail::Comparison {
                        label: "reviewSessionId".into(),
                        expected: review_basis.review_session_id.as_str().into(),
                        actual: stored_review
                            .map(|review| review.session_id.as_str())
                            .unwrap_or("unavailable")
                            .into(),
                    });
                if let Some(review) = stored_review {
                    reason
                        .0
                        .details
                        .push(crate::checks::CheckDetail::Comparison {
                            label: "materialBasis".into(),
                            expected: current.material_basis.clone(),
                            actual: review.input.material_basis.clone(),
                        });
                    reason
                        .0
                        .details
                        .push(crate::checks::CheckDetail::Comparison {
                            label: "semanticInputDigest".into(),
                            expected: semantic_input_digest(current),
                            actual: semantic_input_digest(&review.input),
                        });
                }
                reason
            })?;
        let result = review.result.as_ref().ok_or_else(|| {
            CandidateReviewNotApplicable::new(
                "reviewResultMissing",
                "Review has no completed result",
            )
        })?;
        let actual = CandidateReviewBasis {
            ready_request_id: review_basis.ready_request_id.clone(),
            review_session_id: review.session_id.clone(),
            policy_digest: review.policy_digest.clone(),
            semantic_input_digest: semantic_input_digest(current),
            result: result.clone(),
        };
        if &actual != review_basis {
            return Err(CandidateReviewNotApplicable::new(
                "reviewBasisChanged",
                "Completed review differs from the sealed Candidate review basis",
            ));
        }
        Ok((review, actual))
    }
}

fn present_option<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CandidateError {
    DuplicateCommand(String),
    CommandPayloadMismatch(String),
    ReviewUnavailable,
    CodebaseRejected(String),
    CandidateGateIncomplete,
    Persistence(String),
}

impl std::fmt::Display for CandidateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateCommand(id) => write!(f, "candidate command already applied: {id}"),
            Self::CommandPayloadMismatch(id) => {
                write!(f, "candidate command payload changed: {id}")
            }
            Self::ReviewUnavailable => write!(f, "current complete codebase review is unavailable"),
            Self::CodebaseRejected(reason) => write!(f, "codebase review rejected: {reason}"),
            Self::CandidateGateIncomplete => write!(
                f,
                "candidate gate has not succeeded on the exact material and configuration basis"
            ),
            Self::Persistence(message) => write!(f, "candidate persistence failed: {message}"),
        }
    }
}

impl std::error::Error for CandidateError {}

impl CandidateError {
    pub fn into_scoped(self) -> ScopedError {
        match self {
            Self::ReviewUnavailable | Self::CodebaseRejected(_) => {
                ErrorScope::named("changeAuthorityRejected").source(self)
            }
            _ => ErrorScope::named("agentToolFailed").source(self),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum CandidateCommandOutcome {
    Candidate(CandidateRecord),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CandidateStore {
    pub(crate) candidates: BTreeMap<CandidateId, CandidateRecord>,
    #[serde(default)]
    pub(crate) command_payloads: BTreeMap<String, String>,
    #[serde(default)]
    pub(crate) command_outcomes: BTreeMap<String, CandidateCommandOutcome>,
}

pub enum AcceptBasisApplicability {
    Applicable(CandidateRecord, AcceptPresentedBasis),
    Missing,
    NotApplicable(crate::acceptance::AcceptBasisNotApplicable),
}

impl CandidateStore {
    #[cfg(test)]
    pub fn load(path: &Path) -> Result<Self, CandidateError> {
        match fs::read_to_string(path) {
            Ok(contents) => serde_json::from_str(&contents)
                .map_err(|error| CandidateError::Persistence(error.to_string())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(CandidateError::Persistence(error.to_string())),
        }
    }

    #[cfg(test)]
    pub fn persist(&self, path: &Path) -> Result<(), CandidateError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| CandidateError::Persistence(error.to_string()))?;
        }
        let contents = serde_json::to_string_pretty(self)
            .map_err(|error| CandidateError::Persistence(error.to_string()))?;
        let temporary = path.with_extension("json.tmp");
        fs::write(&temporary, contents)
            .map_err(|error| CandidateError::Persistence(error.to_string()))?;
        fs::rename(&temporary, path)
            .map_err(|error| CandidateError::Persistence(error.to_string()))?;
        Ok(())
    }

    pub fn seal_exact(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        attempt_id: &AttemptId,
        candidate_basis: String,
        requirement_keys: Vec<String>,
        evidence: &EvidenceStore,
        actions: &ActionStore,
        ready_request: &ReadyRequest,
        review_session_id: &SessionId,
        review_input: &ReviewInput,
        material_fingerprint: String,
        configured_gate: Option<&CandidateGate>,
        gate_results: Option<&CandidateGateStore>,
        command_id: String,
    ) -> Result<CandidateRecord, CandidateError> {
        let required: Vec<_> = review_input
            .requirements
            .iter()
            .map(|requirement| requirement.id.as_str().to_owned())
            .collect();
        if review_input.project_id != *project_id
            || review_input.change_id != *change_id
            || review_input.attempt_id != *attempt_id
            || review_input.material_basis != candidate_basis
            || required != requirement_keys
        {
            return Err(CandidateError::ReviewUnavailable);
        }
        let frozen_revision = review_input
            .frozen_definition_revision
            .ok_or(CandidateError::ReviewUnavailable)?;
        let mut observed = evidence.review_input(
            project_id,
            change_id,
            attempt_id,
            &candidate_basis,
            review_input.requirements.clone(),
            frozen_revision,
        );
        observed.human_review = review_input.human_review.clone();
        observed.commit_message = review_input.commit_message.clone();
        if !observed.same_semantic_input(review_input) {
            return Err(CandidateError::ReviewUnavailable);
        }
        let review = evidence
            .review_for_session(review_session_id)
            .filter(|review| evidence.review_is_applicable(review, review_input))
            .ok_or(CandidateError::ReviewUnavailable)?;
        let result = review
            .result
            .as_ref()
            .ok_or(CandidateError::ReviewUnavailable)?;
        if !result.codebase.approved {
            return Err(CandidateError::CodebaseRejected(
                result.codebase.reason.clone(),
            ));
        }
        if ready_request.commit_message != review_input.commit_message
            || ready_request.commit_message.is_none()
            || ready_request.status != ReadyRequestStatus::Working
            || actions.submission_by_id(&ready_request.request_id).as_ref() != Some(ready_request)
        {
            return Err(CandidateError::ReviewUnavailable);
        }
        let _execution = actions
            .execution(&ready_request.execution_id)
            .filter(|execution| {
                execution.kind == ActionKey::ImplementChange
                    && execution.project_id == *project_id
                    && execution.change_id.as_ref() == Some(change_id)
                    && execution.attempt_id.as_ref() == Some(attempt_id)
            })
            .ok_or(CandidateError::ReviewUnavailable)?;
        let review_basis = CandidateReviewBasis {
            ready_request_id: ready_request.request_id.clone(),
            review_session_id: review.session_id.clone(),
            policy_digest: review.policy_digest.clone(),
            semantic_input_digest: semantic_input_digest(review_input),
            result: result.clone(),
        };
        let applicable_gate = (!requirement_keys.is_empty())
            .then_some(configured_gate)
            .flatten();
        let payload = format!(
            "seal|{}|{}|{}|{}|{}|{:?}|{:?}|{:?}",
            project_id.as_str(),
            change_id.as_str(),
            attempt_id.as_str(),
            candidate_basis,
            material_fingerprint,
            requirement_keys,
            applicable_gate.map(|gate| &gate.configuration_basis),
            review_basis,
        );
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                CandidateCommandOutcome::Candidate(candidate) => Ok(candidate),
            };
        }
        if !requirement_keys.is_empty()
            && let Some(gate) = applicable_gate
            && !gate_results.is_some_and(|results| {
                results.has_success(
                    project_id,
                    change_id,
                    attempt_id,
                    &material_fingerprint,
                    &gate.configuration_basis,
                )
            })
        {
            return Err(CandidateError::CandidateGateIncomplete);
        }
        let evidence_ids = review_input
            .bindings
            .iter()
            .map(|binding| binding.evidence_id.clone())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let candidate = CandidateRecord {
            id: CandidateId::from(stable_id(&payload)),
            project_id: project_id.clone(),
            change_id: change_id.clone(),
            attempt_id: attempt_id.clone(),
            candidate_basis,
            material_fingerprint,
            gate_configuration_basis: applicable_gate.map(|gate| gate.configuration_basis.clone()),
            requirement_keys,
            evidence_ids,
            review_basis: Some(review_basis),
            sealed: true,
        };
        self.candidates
            .insert(candidate.id.clone(), candidate.clone());
        self.command_payloads
            .insert(command_id.clone(), stable_id(&payload));
        self.command_outcomes.insert(
            command_id,
            CandidateCommandOutcome::Candidate(candidate.clone()),
        );
        Ok(candidate)
    }

    pub fn candidate(&self, candidate_id: &CandidateId) -> Option<CandidateRecord> {
        self.candidates.get(candidate_id).cloned()
    }

    pub fn candidates_for_change(
        &self,
        project_id: &ProjectId,
        change_id: &ChangeId,
    ) -> Vec<CandidateRecord> {
        self.candidates
            .values()
            .filter(|candidate| {
                &candidate.project_id == project_id && &candidate.change_id == change_id
            })
            .cloned()
            .collect()
    }

    pub fn delete_for_change(&mut self, project_id: &ProjectId, change_id: &ChangeId) -> usize {
        let candidate_ids = self
            .candidates
            .values()
            .filter(|candidate| {
                &candidate.project_id == project_id && &candidate.change_id == change_id
            })
            .map(|candidate| candidate.id.clone())
            .collect::<Vec<_>>();
        self.candidates
            .retain(|candidate_id, _| !candidate_ids.contains(candidate_id));
        self.command_outcomes.retain(|_, outcome| match outcome {
            CandidateCommandOutcome::Candidate(candidate) => !candidate_ids.contains(&candidate.id),
        });
        self.command_payloads
            .retain(|command_id, _| self.command_outcomes.contains_key(command_id));
        candidate_ids.len()
    }

    pub fn has_sealed_basis(
        &self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        attempt_id: &AttemptId,
        candidate_basis: &str,
    ) -> bool {
        self.candidates.values().any(|candidate| {
            candidate.sealed
                && &candidate.project_id == project_id
                && &candidate.change_id == change_id
                && &candidate.attempt_id == attempt_id
                && candidate.candidate_basis == candidate_basis
        })
    }

    pub fn applicable_accept_basis(
        &self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        attempt_id: &AttemptId,
        candidate_basis: &str,
        evidence: &EvidenceStore,
        actions: &ActionStore,
        current: &ReviewInput,
    ) -> Result<Option<(CandidateRecord, AcceptPresentedBasis)>, ScopedError> {
        match self.inspect_accept_basis(
            project_id,
            change_id,
            attempt_id,
            candidate_basis,
            evidence,
            actions,
            current,
        )? {
            AcceptBasisApplicability::Applicable(candidate, basis) => Ok(Some((candidate, basis))),
            AcceptBasisApplicability::Missing => Ok(None),
            AcceptBasisApplicability::NotApplicable(reason) => Err(reason.rejection()),
        }
    }

    pub fn has_sealed_accept_basis(
        &self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        attempt_id: &AttemptId,
        candidate_basis: &str,
    ) -> bool {
        self.sealed_accept_candidates(project_id, change_id, attempt_id, candidate_basis)
            .next()
            .is_some()
    }

    fn sealed_accept_candidates<'a>(
        &'a self,
        project_id: &'a ProjectId,
        change_id: &'a ChangeId,
        attempt_id: &'a AttemptId,
        candidate_basis: &'a str,
    ) -> impl Iterator<Item = &'a CandidateRecord> {
        self.candidates.values().filter(move |candidate| {
            candidate.sealed
                && &candidate.project_id == project_id
                && &candidate.change_id == change_id
                && &candidate.attempt_id == attempt_id
                && candidate.candidate_basis == candidate_basis
        })
    }

    pub fn inspect_accept_basis(
        &self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        attempt_id: &AttemptId,
        candidate_basis: &str,
        evidence: &EvidenceStore,
        actions: &ActionStore,
        current: &ReviewInput,
    ) -> Result<AcceptBasisApplicability, ScopedError> {
        let candidates =
            self.sealed_accept_candidates(project_id, change_id, attempt_id, candidate_basis);
        let mut applicable = None;
        let mut inapplicable = None;
        for candidate in candidates {
            match AcceptPresentedBasis::inspect_current(candidate, evidence, actions, current) {
                Ok(basis) if applicable.is_none() => applicable = Some((candidate.clone(), basis)),
                Ok(_) => {
                    return Err(ErrorScope::named("changeAuthorityRejected").message(
                        "multiple applicable sealed Candidates share this material basis",
                    ));
                }
                Err(error) => inapplicable = Some(error),
            }
        }
        match applicable {
            Some((candidate, basis)) => Ok(AcceptBasisApplicability::Applicable(candidate, basis)),
            None => match inapplicable {
                Some(reason) => Ok(AcceptBasisApplicability::NotApplicable(reason)),
                None => Ok(AcceptBasisApplicability::Missing),
            },
        }
    }

    pub fn has_sealed_material_basis(
        &self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        attempt_id: &AttemptId,
        candidate_basis: &str,
        material_fingerprint: &str,
    ) -> bool {
        self.candidates.values().any(|candidate| {
            candidate.sealed
                && &candidate.project_id == project_id
                && &candidate.change_id == change_id
                && &candidate.attempt_id == attempt_id
                && candidate.candidate_basis == candidate_basis
                && candidate.material_fingerprint == material_fingerprint
        })
    }

    fn existing_command(
        &self,
        command_id: &str,
        payload: &str,
    ) -> Result<Option<CandidateCommandOutcome>, CandidateError> {
        let payload_hash = stable_id(payload);
        match self.command_payloads.get(command_id) {
            None => Ok(None),
            Some(previous) if previous == &payload_hash => {
                Ok(self.command_outcomes.get(command_id).cloned())
            }
            Some(_) => Err(CandidateError::CommandPayloadMismatch(
                command_id.to_string(),
            )),
        }
    }
}

fn stable_id(payload: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(payload.as_bytes());
    format!("candidate:{:x}", digest.finalize())
}

#[cfg(test)]
mod tests;
