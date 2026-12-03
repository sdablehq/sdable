use super::*;

#[cfg(test)]
mod fixture;

impl ChangeRecord {
    pub fn check_reviewed_definition(
        &self,
        observed_revision: Revision,
    ) -> Result<(), AuthorityError> {
        let frozen = self.frozen_definition.as_ref().ok_or_else(|| {
            AuthorityError::CandidateReviewInvalid("Change has no frozen Definition".into())
        })?;
        if observed_revision > self.revision || frozen.revision > observed_revision {
            return Err(AuthorityError::StaleRevision {
                expected: observed_revision,
                actual: self.revision,
            });
        }
        Ok(())
    }
}

impl AuthorityStore {
    pub(super) fn transition(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        next_stage: Stage,
        owner: TransitionOwner,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.ensure_change_mutable(
            change_id,
            crate::authority::cleanup::OrdinaryMutationOperation::Stage,
        )?;
        let change = self
            .changes
            .get(change_id)
            .cloned()
            .ok_or_else(|| AuthorityError::ChangeNotFound(change_id.clone()))?;
        if &change.project_id != project_id {
            return Err(AuthorityError::ProjectMismatch);
        }
        let payload = format!(
            "transition|{}|{}|{}|{:?}|{:?}",
            project_id.as_str(),
            change_id.as_str(),
            expected_revision,
            next_stage,
            owner
        );
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                CommandOutcome::Change(change) => Ok(change),
                _ => Err(AuthorityError::DuplicateCommand(command_id)),
            };
        }
        if change.stage == Stage::Ready
            && next_stage == Stage::Running
            && change.revision != expected_revision
        {
            return Err(AuthorityError::StaleRevision {
                expected: expected_revision,
                actual: change.revision,
            });
        }
        let expected_owner = transition_owner(change.stage, next_stage).ok_or(
            AuthorityError::InvalidTransition {
                from: change.stage,
                to: next_stage,
            },
        )?;
        if expected_owner != owner {
            return Err(AuthorityError::WrongTransitionOwner {
                expected: expected_owner,
                actual: owner,
            });
        }
        if next_stage == Stage::Ready
            && change
                .definition_revision
                .as_ref()
                .is_some_and(|pending| pending.approved)
        {
            return Err(AuthorityError::PendingDefinitionRevision(change_id.clone()));
        }
        let now_ms = self.command_time_ms()?;
        if change.stage == Stage::Ready && next_stage == Stage::Running {
            self.submit_review_for_rework(change_id);
        }
        let change = self
            .changes
            .get_mut(change_id)
            .expect("change checked above");
        let previous_stage = change.stage;
        change.enter_stage(next_stage, now_ms);
        change.execution_state = if previous_stage == Stage::Ready && next_stage == Stage::Running {
            ExecutionState::Idle
        } else if next_stage == Stage::Running {
            ExecutionState::Active
        } else {
            ExecutionState::Idle
        };
        if previous_stage == Stage::Ready && next_stage == Stage::Running {
            change.candidate_basis = None;
        }
        if next_stage == Stage::Done {
            change.workspace.state = WorkspaceState::Removed;
            change.workspace.revision += 1;
        }
        let result = change.clone();
        self.record_command(command_id, &payload, CommandOutcome::Change(result.clone()));
        Ok(result)
    }

    pub fn form_ready(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        attempt_id: AttemptId,
        candidate_basis: String,
        candidate_id: &crate::candidate::CandidateId,
        ready_request_id: &str,
        candidates: &crate::candidate::CandidateStore,
        evidence: &crate::evidence::EvidenceStore,
        actions: &crate::action::ActionStore,
        current_input: &crate::evidence::review::ReviewInput,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.ensure_change_mutable(
            change_id,
            crate::authority::cleanup::OrdinaryMutationOperation::Stage,
        )?;
        let change = self
            .changes
            .get(change_id)
            .cloned()
            .ok_or_else(|| AuthorityError::ChangeNotFound(change_id.clone()))?;
        if &change.project_id != project_id {
            return Err(AuthorityError::ProjectMismatch);
        }
        let payload = format!(
            "form-ready|{}|{}|{}|{}|{}|{}|{}",
            project_id.as_str(),
            change_id.as_str(),
            expected_revision,
            attempt_id.as_str(),
            candidate_basis,
            candidate_id.as_str(),
            ready_request_id,
        );
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                CommandOutcome::Change(change) => Ok(change),
                _ => Err(AuthorityError::DuplicateCommand(command_id)),
            };
        }
        self.require_registered_workspace_recovery(project_id, change_id)?;
        change.check_reviewed_definition(expected_revision)?;
        if change.stage != Stage::Running {
            return Err(AuthorityError::InvalidTransition {
                from: change.stage,
                to: Stage::Ready,
            });
        }
        if change.attempt_id.as_ref() != Some(&attempt_id) {
            return Err(AuthorityError::AttemptConflict(attempt_id));
        }
        if change
            .definition_revision
            .as_ref()
            .is_some_and(|pending| pending.approved)
        {
            return Err(AuthorityError::PendingDefinitionRevision(change_id.clone()));
        }
        if current_input.frozen_definition_revision
            != change
                .frozen_definition
                .as_ref()
                .map(|frozen| frozen.revision)
            || current_input.requirements != change.requirements
            || current_input.human_review != self.latest_rework_review(change_id).cloned()
        {
            return Err(AuthorityError::CandidateReviewInvalid(
                "current Definition, Requirements or Human review differ from the frozen Change"
                    .into(),
            ));
        }
        let candidate = candidates
            .candidate(candidate_id)
            .filter(|candidate| {
                candidate.project_id == *project_id
                    && candidate.change_id == *change_id
                    && candidate.attempt_id == attempt_id
                    && candidate.candidate_basis == candidate_basis
                    && candidate
                        .review_basis
                        .as_ref()
                        .is_some_and(|basis| basis.ready_request_id == ready_request_id)
            })
            .ok_or_else(|| {
                AuthorityError::CandidateReviewInvalid(
                    "exact sealed Candidate is unavailable".into(),
                )
            })?;
        let active_request = actions
            .submission_by_id(ready_request_id)
            .is_some_and(|request| {
                request.status == crate::action::ready_request::ReadyRequestStatus::Working
                    && actions
                        .execution(&request.execution_id)
                        .is_some_and(|execution| {
                            execution.permits_accepted_review(&request)
                                && execution.project_id == *project_id
                                && execution.change_id.as_ref() == Some(change_id)
                                && execution.attempt_id.as_ref() == Some(&attempt_id)
                        })
            });
        if !active_request {
            return Err(AuthorityError::CandidateReviewInvalid(
                "Ready requires its working request and eligible implementation receipt".into(),
            ));
        }
        let presented = crate::acceptance::AcceptPresentedBasis::for_current(
            &candidate,
            evidence,
            actions,
            current_input,
        )
        .map_err(|error| {
            AuthorityError::CandidateReviewInvalid(
                "current codebase review or material does not match Candidate".into(),
            )
            .with_cause(error)
        })?;
        if presented.final_commit_message.is_none() {
            return Err(AuthorityError::CandidateReviewInvalid(
                "Ready requires the submitted and reviewed commit message".into(),
            ));
        }
        let now_ms = self.command_time_ms()?;
        let change = self
            .changes
            .get_mut(change_id)
            .expect("change checked above");
        change.enter_stage(Stage::Ready, now_ms);
        change.execution_state = ExecutionState::Idle;
        change.candidate_basis = Some(candidate_basis);
        change.review_revision = change.review_revision.checked_add(1).ok_or_else(|| {
            AuthorityError::Persistence("Change review revision exhausted".into())
        })?;
        let result = change.clone();
        self.record_command(command_id, &payload, CommandOutcome::Change(result.clone()));
        Ok(result)
    }
}
