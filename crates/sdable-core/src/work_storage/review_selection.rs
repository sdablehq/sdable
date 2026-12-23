use super::*;
use crate::{
    authority::{AuthorityStore, ChangeRecord, Stage},
    error::{ErrorScope, ScopedError},
    evidence::review::ReviewInput,
};

pub struct ReviewSelection<'a> {
    actions: &'a ActionStore,
    evidence: &'a EvidenceStore,
    candidates: &'a CandidateStore,
}

impl<'a> ReviewSelection<'a> {
    pub fn new(
        actions: &'a ActionStore,
        evidence: &'a EvidenceStore,
        candidates: &'a CandidateStore,
    ) -> Self {
        Self {
            actions,
            evidence,
            candidates,
        }
    }

    pub fn completed_review_for_input(
        &self,
        change: &ChangeRecord,
        input: &ReviewInput,
    ) -> Result<Option<&'a EvidenceReview>, ScopedError> {
        let invalid = |message| ErrorScope::named("evidenceReviewSession").message(message);
        if change.project_id != input.project_id
            || change.id != input.change_id
            || change.attempt_id.as_ref() != Some(&input.attempt_id)
            || input.frozen_definition_revision.is_none()
            || input.frozen_definition_revision
                != change
                    .frozen_definition
                    .as_ref()
                    .map(|frozen| frozen.revision)
        {
            return Err(invalid(
                "Review input does not belong to the current Change Attempt and Definition",
            ));
        }
        if let Some(basis) = &change.candidate_basis {
            if basis == &input.material_basis {
                if change.stage == crate::authority::Stage::Ready {
                    let (_, candidate) = crate::rework_context::successful_ready_candidate_after(
                        self.actions,
                        self.candidates,
                        change,
                        input.human_review.as_ref().map(|review| review.revision),
                    )
                    .map_err(|error| {
                        ErrorScope::named("evidenceReviewSession")
                            .capture(crate::error::ErrorInput::source(error))
                    })?
                    .ok_or_else(|| invalid("Current Ready request source is missing"))?;
                    return candidate.applicable_review(self.evidence, input).map(Some);
                }
                let candidates = self
                    .candidates
                    .candidates_for_change(&input.project_id, &input.change_id);
                let recorded: Vec<_> = candidates
                    .iter()
                    .filter(|candidate| {
                        candidate.sealed
                            && candidate.attempt_id == input.attempt_id
                            && &candidate.candidate_basis == basis
                    })
                    .collect();
                if recorded.is_empty() {
                    return Err(invalid("Current Candidate review source is missing"));
                }
                let mut selected = None;
                let mut broken = None;
                for candidate in recorded {
                    let original = candidate.review_basis.as_ref().and_then(|basis| {
                        self.evidence.review_for_session(&basis.review_session_id)
                    });
                    if original.is_some_and(|review| !review.input.same_semantic_input(input))
                        && candidate.review_basis.as_ref().is_some_and(|basis| {
                            basis.semantic_input_digest
                                != crate::evidence::review::semantic_input_digest(input)
                        })
                    {
                        continue;
                    }
                    match candidate.applicable_review(self.evidence, input) {
                        Ok(review) if selected.is_none() => selected = Some(review),
                        Ok(_) => {
                            return Err(invalid("Current Candidate review source is ambiguous"));
                        }
                        Err(error) => broken = Some(error),
                    }
                }
                if selected.is_some() {
                    return Ok(selected);
                }
                if let Some(error) = broken {
                    return Err(error);
                }
            }
        }
        let reviews: Vec<_> = self
            .evidence
            .reviews
            .values()
            .filter(|review| self.evidence.review_is_applicable(review, input))
            .collect();
        self.latest_completed_review(reviews)
    }

    fn latest_completed_review(
        &self,
        reviews: Vec<&'a EvidenceReview>,
    ) -> Result<Option<&'a EvidenceReview>, ScopedError> {
        let invalid = |message| ErrorScope::named("evidenceReviewSession").message(message);
        if reviews.len() < 2 {
            return Ok(reviews.first().copied());
        }
        let mut latest = None;
        let mut latest_at = None;
        let mut tied = false;
        for review in reviews {
            let request = review
                .ready_request_id
                .as_ref()
                .and_then(|id| self.actions.submission_by_id(id))
                .ok_or_else(|| {
                    invalid("Matching completed Reviews have incomplete Ready request sources")
                })?;
            self.actions
                .execution(&request.execution_id)
                .filter(|execution| {
                    execution.project_id == review.input.project_id
                        && execution.change_id.as_ref() == Some(&review.input.change_id)
                        && execution.attempt_id.as_ref() == Some(&review.input.attempt_id)
                        && execution.id == review.execution_id
                        && execution.kind == crate::action::ActionKey::ImplementChange
                })
                .ok_or_else(|| {
                    invalid("Completed Review Ready source does not match its execution")
                })?;
            if latest_at.is_none_or(|at| request.created_at_ms > at) {
                latest = Some(review);
                latest_at = Some(request.created_at_ms);
                tied = false;
            } else if latest_at == Some(request.created_at_ms) {
                tied = true;
            }
        }
        if tied {
            return Err(invalid(
                "Matching completed Reviews have the same Ready admission time",
            ));
        }
        Ok(latest)
    }

    pub fn read_recorded_projection(
        &self,
        runtime: &crate::change_runtime::ChangeRuntime,
        authority: &AuthorityStore,
        gates: &CandidateGateStore,
    ) -> (
        crate::change_read_projection::ChangeReadProjection,
        Option<ScopedError>,
    ) {
        let (candidate, review, review_fixed, diagnostic) =
            match self.recorded_review(&runtime.change, authority) {
                Ok((candidate, review, fixed)) => (candidate, review, fixed, None),
                Err(error) => (None, None, false, Some(error)),
            };
        let mut projection =
            runtime.read_projection(self.evidence, gates, None, review, true, review_fixed);
        if runtime.change.stage == Stage::Ready || candidate.is_some() {
            projection.candidate = candidate;
        }
        (projection, diagnostic)
    }

    fn recorded_review(
        &self,
        change: &ChangeRecord,
        authority: &AuthorityStore,
    ) -> Result<
        (
            Option<crate::candidate::CandidateRecord>,
            Option<&'a EvidenceReview>,
            bool,
        ),
        ScopedError,
    > {
        let scope = ErrorScope::named("evidenceReviewSession");
        if change.stage == Stage::Done
            && let Some(basis) = authority
                .accept_progress(&change.id)
                .filter(|progress| progress.done)
                .and_then(|progress| progress.presented_basis)
                .map(|presented| presented.review_basis)
        {
            let review = self
                .evidence
                .review_for_session(&basis.review_session_id)
                .filter(|review| {
                    review.input.project_id == change.project_id
                        && review.input.change_id == change.id
                        && review.result.as_ref() == Some(&basis.result)
                })
                .ok_or_else(|| {
                    scope.message(
                        "Accepted Review source is missing or does not match the fixed result",
                    )
                })?;
            return Ok((None, Some(review), true));
        }
        let ready = change.stage == Stage::Ready;
        let (Some(attempt), Some(definition)) = (&change.attempt_id, &change.frozen_definition)
        else {
            return if ready {
                Err(scope
                    .message("Ready review source has no current Attempt or frozen Definition"))
            } else {
                Ok((None, None, false))
            };
        };
        let human_review = authority.latest_rework_review(&change.id);
        let matches = |review: &EvidenceReview| {
            review.input.project_id == change.project_id
                && review.input.change_id == change.id
                && &review.input.attempt_id == attempt
                && review.input.frozen_definition_revision == Some(definition.revision)
                && review.input.requirements == change.requirements
                && review.input.human_review.as_ref() == human_review
                && review.result.is_some()
                && review.failure.is_none()
        };
        if ready || change.candidate_basis.is_some() {
            let source = crate::rework_context::successful_ready_candidate(
                self.actions,
                self.candidates,
                change,
                authority,
            )
            .map_err(|error| scope.capture(crate::error::ErrorInput::source(error)))?;
            if let Some((request, candidate)) = source {
                let review = candidate
                    .review_basis
                    .as_ref()
                    .and_then(|basis| self.evidence.review_for_session(&basis.review_session_id))
                    .filter(|review| {
                        matches(review) && review.input.commit_message == request.commit_message
                    })
                    .map(|review| candidate.applicable_review(self.evidence, &review.input))
                    .transpose()?;
                if ready && review.is_none() {
                    return Err(scope.message("Ready Candidate has no matching recorded Review"));
                }
                return Ok((Some(candidate), review, false));
            }
            if ready {
                return Err(scope.message("Current Ready request source is missing"));
            }
            return Ok((None, None, false));
        }
        self.latest_completed_review(
            self.evidence
                .reviews
                .values()
                .filter(|review| matches(review))
                .collect(),
        )
        .map(|review| (None, review, false))
    }

    pub fn read_recorded_requirement_statuses(
        &self,
        change: &ChangeRecord,
        authority: &AuthorityStore,
    ) -> Result<Vec<crate::change_read_projection::RequirementReadStatus>, ScopedError> {
        if change.requirements.is_empty() {
            return Ok(Vec::new());
        }
        let (_, review, review_fixed) = self.recorded_review(change, authority)?;
        let review = review.ok_or_else(|| {
            ErrorScope::named("evidenceReviewSession")
                .message("Recorded review source is unavailable")
        })?;
        let bindings = crate::change_read_projection::recorded_requirement_bindings(
            &change.requirements,
            self.evidence.evidence.values(),
            self.evidence.bindings.values(),
            change.attempt_id.as_ref(),
        );
        let reviewed_bindings =
            crate::change_read_projection::reviewed_bindings_by_requirement(
                &review.input.bindings,
            );
        let ready_basis = (change.stage == Stage::Ready)
            .then_some(review.input.material_basis.as_str());
        Ok(crate::change_read_projection::evaluate_requirements(
            &change.requirements,
            &bindings,
            &reviewed_bindings,
            ready_basis,
            review.result.as_ref(),
            true,
            review_fixed,
        )
        .into_iter()
        .map(|item| item.status)
        .collect())
    }

    pub fn read_projection(
        &self,
        runtime: &crate::change_runtime::ChangeRuntime,
        input: Option<&ReviewInput>,
        gates: &CandidateGateStore,
    ) -> Result<crate::change_read_projection::ChangeReadProjection, ScopedError> {        let input = input.filter(|input| {
            input.project_id == runtime.change.project_id
                && input.change_id == runtime.change.id
                && runtime
                    .attempt
                    .as_ref()
                    .is_some_and(|attempt| input.attempt_id == attempt.id)
                && input.frozen_definition_revision.is_some()
                && input.frozen_definition_revision
                    == runtime
                        .change
                        .frozen_definition
                        .as_ref()
                        .map(|frozen| frozen.revision)
                && input.requirements == runtime.change.requirements
        });
        let selected = input
            .map(|input| self.completed_review_for_input(&runtime.change, input))
            .transpose()?
            .flatten();
        Ok(runtime.read_projection(self.evidence, gates, input, selected, false, false))
    }
}

#[cfg(test)]
mod tests;
