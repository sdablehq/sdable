use crate::{
    authority::AttemptRecord,
    candidate::CandidateRecord,
    candidate_gate::{CandidateGateResult, CandidateGateStore},
    change_runtime::ChangeRuntime,
    evidence::{
        EvidenceBinding, EvidenceBindingId, EvidenceId, EvidenceRecord, EvidenceStore,
        review::{BindingFeedback, ReviewInput},
    },
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BindingReadProjection {
    pub binding_id: String,
    pub stale: Option<bool>,
    pub missing_rationale: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RequirementReadStatus {
    Unverified,
    NotApproved,
    Approved,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequirementReadProjection {
    pub requirement_key: String,
    pub evidence_ids: Vec<EvidenceId>,
    pub binding_ids: Vec<EvidenceBindingId>,
    pub status: RequirementReadStatus,
    pub review_reason: Option<String>,
    pub review_summary: Option<String>,
    pub evidence_feedback: Vec<BindingFeedback>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeReadProjection {
    pub attempt: Option<AttemptRecord>,
    pub recorded_basis: Option<String>,
    pub candidate: Option<CandidateRecord>,
    pub gate_result: Option<CandidateGateResult>,
    pub evidence: Vec<EvidenceRecord>,
    pub evidence_bindings: Vec<EvidenceBinding>,
    pub requirement_evidence: Vec<RequirementReadProjection>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub recorded_review: bool,
    pub bindings: Vec<BindingReadProjection>,
}

impl ChangeRuntime {
    pub(crate) fn read_projection(
        &self,
        evidence: &EvidenceStore,
        gates: &CandidateGateStore,
        current_input: Option<&ReviewInput>,
        selected_review: Option<&crate::evidence::review::EvidenceReview>,
        recorded: bool,
        review_fixed: bool,
    ) -> ChangeReadProjection {
        let basis = self.change.candidate_basis.clone();
        let candidates: Vec<_> = self
            .candidates
            .iter()
            .filter(|candidate| {
                candidate.sealed
                    && Some(&candidate.attempt_id) == self.change.attempt_id.as_ref()
                    && Some(&candidate.candidate_basis) == basis.as_ref()
                    && current_input.is_none_or(|input| {
                        candidate
                            .applicable_review(evidence, input)
                            .ok()
                            .is_some_and(|review| {
                                selected_review.is_some_and(|selected| {
                                    selected.session_id == review.session_id
                                })
                            })
                    })
            })
            .collect();
        let candidate = (candidates.len() == 1).then(|| candidates[0].clone());
        let gate = gates.gate(&self.change.project_id);
        let gate_result = self
            .candidate_gate_results
            .iter()
            .rev()
            .find(|result| {
                Some(&result.attempt_id) == self.change.attempt_id.as_ref()
                    && Some(&result.material_basis) == basis.as_ref()
                    && gate
                        .as_ref()
                        .is_some_and(|gate| gate.configuration_basis == result.configuration_basis)
            })
            .cloned();
        let input = current_input.filter(|input| {
            input.project_id == self.change.project_id
                && input.change_id == self.change.id
                && self
                    .attempt
                    .as_ref()
                    .is_some_and(|attempt| input.attempt_id == attempt.id)
                && input.requirements == self.change.requirements
        });
        let result = selected_review
            .filter(|_| recorded || input.is_some())
            .and_then(|review| review.result.as_ref());
        let bindings = if recorded {
            let requirement_ids: BTreeSet<_> = self
                .change
                .requirements
                .iter()
                .map(|item| item.id.as_str())
                .collect();
            let evidence_ids: BTreeSet<_> = self
                .evidence
                .iter()
                .filter(|item| Some(&item.attempt_id) == self.change.attempt_id.as_ref())
                .map(|item| &item.id)
                .collect();
            self.evidence_bindings
                .iter()
                .filter(|binding| {
                    requirement_ids.contains(binding.requirement_key.as_str())
                        && evidence_ids.contains(&binding.evidence_id)
                })
                .cloned()
                .collect()
        } else {
            input.map_or_else(Vec::new, |input| input.bindings.clone())
        };
        let mut reviewed_bindings: BTreeMap<_, BTreeMap<_, _>> = BTreeMap::new();
        if recorded && let Some(review) = selected_review {
            for binding in &review.input.bindings {
                reviewed_bindings
                    .entry(binding.requirement_key.as_str())
                    .or_default()
                    .insert(&binding.id, binding);
            }
        }
        let ready_basis = selected_review
            .filter(|_| recorded && self.change.stage == crate::authority::Stage::Ready)
            .map(|review| review.input.material_basis.as_str());
        let requirement_evidence: Vec<_> = self
            .change
            .requirements
            .iter()
            .map(|requirement| {
                let key = requirement.id.as_str();
                let selected: Vec<_> = bindings
                    .iter()
                    .filter(|binding| binding.requirement_key == key)
                    .collect();
                let assessed = selected.iter().copied().filter(|binding| {
                    ready_basis.is_none_or(|basis| binding.material_basis == basis)
                });
                let matching_bindings = review_fixed
                    || !recorded
                    || match reviewed_bindings.get(key) {
                        Some(reviewed) => {
                            assessed.clone().count() == reviewed.len()
                                && assessed
                                    .into_iter()
                                    .all(|binding| reviewed.get(&binding.id) == Some(&binding))
                        }
                        None => assessed.count() == 0,
                    };
                let verdict = result.filter(|_| matching_bindings).and_then(|result| {
                    result
                        .verdicts
                        .iter()
                        .find(|verdict| verdict.requirement_key == key)
                });
                RequirementReadProjection {
                    requirement_key: key.to_owned(),
                    evidence_ids: selected
                        .iter()
                        .map(|binding| binding.evidence_id.clone())
                        .collect(),
                    binding_ids: selected.iter().map(|binding| binding.id.clone()).collect(),
                    status: match verdict.map(|verdict| verdict.approved) {
                        Some(true) => RequirementReadStatus::Approved,
                        Some(false) => RequirementReadStatus::NotApproved,
                        None => RequirementReadStatus::Unverified,
                    },
                    review_reason: verdict.map(|verdict| verdict.reason.clone()),
                    review_summary: verdict.and_then(|verdict| verdict.summary.clone()),
                    evidence_feedback: verdict
                        .map_or_else(Vec::new, |verdict| verdict.evidence_feedback.clone()),
                }
            })
            .collect();
        let selected_evidence: BTreeSet<_> = bindings
            .iter()
            .map(|binding| &binding.evidence_id)
            .collect();
        let bound_evidence: BTreeSet<_> = self
            .evidence_bindings
            .iter()
            .map(|binding| &binding.evidence_id)
            .collect();
        ChangeReadProjection {
            attempt: self.attempt.clone(),
            recorded_basis: basis,
            candidate,
            gate_result,
            evidence: self
                .evidence
                .iter()
                .filter(|record| {
                    (if recorded {
                        selected_evidence.contains(&record.id)
                    } else {
                        input.is_some_and(|input| {
                            input
                                .evidence
                                .iter()
                                .any(|selected| selected.id == record.id)
                        })
                    }) || (Some(&record.attempt_id) == self.change.attempt_id.as_ref()
                        && !bound_evidence.contains(&record.id))
                })
                .map(|record| {
                    let mut metadata = record.clone();
                    let capture_facts = record.kind == crate::evidence::EvidenceKind::Text
                        && record.content.len() <= 64 * 1024
                        && serde_json::from_str::<serde_json::Value>(&record.content)
                            .ok()
                            .is_some_and(|value| {
                                value.get("imageEvidenceId").is_some()
                                    && value.get("capture").is_some()
                            });
                    if !capture_facts {
                        metadata.content.clear();
                    }
                    metadata
                })
                .collect(),
            evidence_bindings: bindings,
            recorded_review: recorded
                && requirement_evidence
                    .iter()
                    .any(|item| item.status != RequirementReadStatus::Unverified),
            requirement_evidence,
            bindings: self
                .evidence_bindings
                .iter()
                .map(|binding| {
                    let stale = input.map(|input| input.material_basis != binding.material_basis);
                    let missing_rationale = binding.applicability_rationale.trim().is_empty();
                    BindingReadProjection {
                        binding_id: binding.id.as_str().to_string(),
                        stale,
                        missing_rationale,
                    }
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests;
