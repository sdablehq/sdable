use super::owner_reads::ReviewFacts;
use super::*;
use crate::session::AgentSession;
use crate::{
    action::{
        ActionKey,
        ready_request::{ReadyRequest, ReadyRequestStatus},
    },
    error::ErrorInput,
    evidence::review::ReviewInput,
    session::{AgentTrigger, SessionId, SessionStore, TurnId},
    work_storage::{self, RecordSelection},
};

mod continuation;

impl AuthorityRepository {
    pub fn review_initial_dispatch_input(
        session: &AgentSession,
        sessions: &SessionStore,
        authority: &AuthorityStore,
        work: &ReviewFacts,
        basis: &str,
    ) -> Result<ReviewInput, ErrorInput> {
        if sessions.session(&session.id).as_ref() != Some(session)
            || session.status == crate::session::SessionStatus::Archived
            || !sessions.turns_for_session(&session.id).is_empty()
        {
            return Err(rejected(
                "Initial reviewer Session is unavailable or already has a Turn",
            ));
        }
        let input = Self::review_input_for_session_inner(session, authority, work, basis, false)?;
        let review = work
            .evidence
            .review_for_session(&session.id)
            .ok_or_else(|| rejected("Review is unavailable"))?;
        if review.result.is_some()
            || review.verdicts.is_some()
            || review.failure.is_some()
            || !work.evidence.review_input_is_current(review, &input)
        {
            return Err(rejected(
                "Initial Review is complete, failed, or its input changed",
            ));
        }
        let request = review
            .ready_request_id
            .as_ref()
            .and_then(|id| work.actions.submission_by_id(id))
            .ok_or_else(|| rejected("Review source is unavailable"))?;
        let requester = request
            .requester_session_id
            .as_ref()
            .and_then(|id| sessions.session(id))
            .ok_or_else(|| rejected("Review requester Session is unavailable"))?;
        if requester.project_id != session.project_id
            || requester.change_id() != session.change_id()
            || !requester_turn_eligible(&request, sessions, request_has_bound_round(work, &request))
        {
            return Err(rejected(
                "Review requester Turn is unavailable or has not settled",
            ));
        }
        require_current_review_source(work, review, &request)?;
        Ok(input)
    }

    pub fn admit_evidence_review_continuation(
        &mut self,
        previous_sessions: &SessionStore,
        next_sessions: &SessionStore,
        reviewer_id: &SessionId,
        turn_id: &TurnId,
        basis: &str,
    ) -> Result<(), ErrorInput> {
        let session = previous_sessions
            .session(reviewer_id)
            .ok_or_else(|| rejected("Reviewer Session is unavailable"))?;
        if let Some(existing) = previous_sessions.turn(turn_id) {
            let original_queue = previous_sessions
                .message_queue(reviewer_id)
                .map_err(ErrorInput::message)?;
            let proposed_queue = next_sessions
                .message_queue(reviewer_id)
                .map_err(ErrorInput::message)?;
            let original = original_queue
                .messages
                .iter()
                .find(|message| &message.turn_id == turn_id);
            let proposed = proposed_queue
                .messages
                .iter()
                .find(|message| &message.turn_id == turn_id);
            if existing.session_id == *reviewer_id
                && next_sessions.turn(turn_id).as_ref() == Some(&existing)
                && original.is_some()
                && original == proposed
                && previous_sessions
                    .anchor(reviewer_id, &format!("user:{}", turn_id.as_str()))
                    .is_some()
            {
                return Ok(());
            }
            return Err(rejected("Continuation identity belongs to different input"));
        }
        let proposed = next_sessions
            .session(reviewer_id)
            .ok_or_else(|| rejected("Reviewer Session is unavailable"))?;
        if proposed.id != session.id
            || proposed.project_id != session.project_id
            || proposed.session_space != session.session_space
            || proposed.subject != session.subject
            || proposed.attempt_id != session.attempt_id
            || proposed.trigger != session.trigger
            || proposed.parent_session_id != session.parent_session_id
            || proposed.adapter != session.adapter
            || proposed.model != session.model
            || proposed.reasoning_effort != session.reasoning_effort
            || proposed.service_tier != session.service_tier
            || proposed.status != session.status
            || session.status == crate::session::SessionStatus::Archived
            || previous_sessions
                .active_turn_for_session(reviewer_id)
                .is_some()
        {
            return Err(rejected("Reviewer Session is unavailable or still active"));
        }
        let prior_turns = previous_sessions.turns_for_session(reviewer_id);
        if previous_sessions.turn(turn_id).is_some()
            || next_sessions
                .active_turn_for_session(reviewer_id)
                .is_none_or(|turn| &turn.id != turn_id)
        {
            return Err(rejected("Continuation must admit a new active Turn"));
        }
        let turn = next_sessions
            .turn(turn_id)
            .ok_or_else(|| rejected("Continuation Turn is unavailable"))?;
        let original_turn = prior_turns
            .iter()
            .min_by_key(|turn| turn.started_at_ms)
            .ok_or_else(|| rejected("Reviewer original Turn is unavailable"))?;
        let queue = next_sessions
            .message_queue(reviewer_id)
            .map_err(ErrorInput::message)?;
        let message = queue
            .messages
            .iter()
            .find(|m| &m.turn_id == turn_id)
            .ok_or_else(|| rejected("Continuation Human input is unavailable"))?;
        if turn.model != session.model
            || turn.model.as_deref() != Some(message.input.model.as_str())
            || turn.model != original_turn.model
            || turn.reasoning_effort != original_turn.reasoning_effort
            || turn.service_tier != original_turn.service_tier
            || turn.permission_mode != original_turn.permission_mode
            || turn.permission_mode.as_deref() != Some(message.input.permission_mode.as_str())
            || turn.reasoning_effort != message.input.reasoning_effort
            || turn.service_tier != message.input.service_tier
            || original_turn.permission_mode.is_none()
            || turn.input_fingerprint.is_none()
            || turn.intent_snapshot.as_ref().map(|s| s.intent)
                != Some(crate::session::AgentIntent::Review)
            || next_sessions
                .anchor(reviewer_id, &format!("user:{}", turn_id.as_str()))
                .is_none_or(|anchor| {
                    anchor.turn_id.as_ref() != Some(turn_id)
                        || anchor.kind != crate::session::SessionAnchorKind::UserMessage
                        || anchor.source != Some(crate::session::SessionMessageSource::Composer)
                })
        {
            return Err(rejected(
                "Continuation must retain reviewer identity and Human input",
            ));
        }
        let change_id = session
            .change_id()
            .ok_or_else(|| rejected("Reviewer requires a Change"))?
            .clone();
        let project = &session.project_id;
        let tx = self.begin_change_write(project, &change_id)?;
        let scope = RecordSelection::Change(change_id.clone());
        let before = ReviewFacts::read(&tx, project, &change_id)?;
        let mut authority =
            hydrate::change(&tx, project, &change_id, &[], &[]).map_err(ErrorInput::from)?;
        hydrate::human_decisions(&tx, &mut authority, &change_id).map_err(ErrorInput::from)?;
        Self::review_continuation_input(&session, previous_sessions, &authority, &before, basis)?;
        Self::review_input_for_turn(&session, turn_id, next_sessions, &authority, &before, basis)?;
        let mut after = before.clone();
        after.evidence.resume_review(reviewer_id)?;
        next_sessions
            .persist_owned_project_delta_in(&tx, project, previous_sessions)
            .map_err(ErrorInput::source)?;
        let changes =
            work_storage::save_domain(&tx, project, &scope, &before.evidence, &after.evidence)?;
        crate::change_history::append_work_changes(&tx, project, &changes)
            .map_err(ErrorInput::source)?;
        tx.commit().map_err(ErrorInput::source)
    }

    pub fn admit_evidence_review_session(
        &mut self,
        request: &ReadyRequest,
        previous_sessions: &SessionStore,
        next_sessions: &SessionStore,
        reviewer_id: &SessionId,
        input: &ReviewInput,
    ) -> Result<(), ErrorInput> {
        self.admit_evidence_review_with_git(request, previous_sessions, next_sessions, reviewer_id, input, None)
    }

    pub fn admit_evidence_review_with_git(
        &mut self,
        request: &ReadyRequest,
        previous_sessions: &SessionStore,
        next_sessions: &SessionStore,
        reviewer_id: &SessionId,
        input: &ReviewInput,
        git: Option<&crate::evidence::review::ReviewGitObservation>,
    ) -> Result<(), ErrorInput> {
        let project = &input.project_id;
        let scope = RecordSelection::Change(input.change_id.clone());
        let tx = self.begin_change_write(project, &input.change_id)?;
        let before = ReviewFacts::read(&tx, project, &input.change_id)?;
        let accepted = before
            .actions
            .submission_by_id(&request.request_id)
            .ok_or("Review Ready request is unavailable")?;
        if accepted.execution_id != request.execution_id
            || accepted.request_key != request.request_key
            || accepted.requester_session_id != request.requester_session_id
            || accepted.requester_turn_id != request.requester_turn_id
            || accepted.commit_message != request.commit_message
            || accepted.commit_message.is_none()
            || accepted.commit_message != input.commit_message
            || accepted.created_at_ms != request.created_at_ms
        {
            return Err("Review Ready request source changed".into());
        }
        let requester_id = accepted
            .requester_session_id
            .as_ref()
            .ok_or("Historical Ready request has no proven requester")?;
        if accepted.requester_turn_id.is_none() {
            return Err("Historical Ready request has no proven requester Turn".into());
        }
        let requester = previous_sessions
            .session(requester_id)
            .ok_or("Ready requester Session is unavailable")?;
        if requester.project_id != *project || requester.change_id() != Some(&input.change_id) {
            return Err("Ready requester belongs to another scope".into());
        }
        let reviewer = next_sessions
            .session(reviewer_id)
            .ok_or("Reviewer Session is unavailable")?;
        if reviewer.project_id != *project
            || reviewer.change_id() != Some(&input.change_id)
            || reviewer.attempt_id.as_ref() != Some(&input.attempt_id)
            || reviewer.trigger != Some(AgentTrigger::EvidenceReview)
            || reviewer.parent_session_id.is_some()
            || reviewer_id == requester_id
        {
            return Err("Reviewer Session does not match its independent review scope".into());
        }
        let execution = before
            .actions
            .execution(&accepted.execution_id)
            .ok_or("Review objective is unavailable")?;
        if execution.kind != ActionKey::ImplementChange
            || !execution.permits_accepted_review(&accepted)
            || !review_turn_matches_source(&before, execution, &accepted, previous_sessions)
            || execution.project_id != *project
            || execution.change_id.as_ref() != Some(&input.change_id)
            || execution.attempt_id.as_ref() != Some(&input.attempt_id)
        {
            return Err("Review Ready request belongs to another objective".into());
        }
        let mut after = before.clone();
        if after
            .evidence
            .review_for_ready_request(&accepted.request_id)
            .is_none()
        {
            let authority = hydrate::change(&tx, project, &input.change_id, &[], &[])
                .map_err(ErrorInput::from)?;
            let change = authority
                .changes()
                .find(|change| change.id == input.change_id)
                .ok_or("Review Change is unavailable")?;
            if accepted.status != ReadyRequestStatus::Working
                || change.stage != Stage::Running
                || input.frozen_definition_revision.is_none()
                || input.frozen_definition_revision
                    != change
                        .frozen_definition
                        .as_ref()
                        .map(|frozen| frozen.revision)
                || change.attempt_id.as_ref() != Some(&input.attempt_id)
                || change
                    .definition_revision
                    .as_ref()
                    .is_some_and(|pending| pending.approved)
            {
                return Err(
                    "Review requires a running Change, working Ready request and active objective"
                        .into(),
                );
            }
        }
        let new_review = before.evidence.review_for_session(reviewer_id).is_none();
        after.evidence.begin_review(
            reviewer_id.clone(),
            accepted.execution_id,
            accepted.request_id,
            input.clone(),
        )?;
        next_sessions
            .persist_owned_project_delta_in(&tx, project, previous_sessions)
            .map_err(ErrorInput::source)?;
        let changes =
            work_storage::save_domain(&tx, project, &scope, &before.evidence, &after.evidence)?;
        if new_review && let Some(git) = git {
            tx.execute("INSERT INTO work_review_git(review_id,head,target_head) VALUES(?1,?2,?3)",
                (reviewer_id.as_str(), git.head.as_deref(), &git.target_head))?;
        }
        crate::change_history::append_work_changes(&tx, project, &changes)
            .map_err(ErrorInput::source)?;
        tx.commit().map_err(ErrorInput::source)
    }
}

#[cfg(test)]
mod tests;

fn rejected(message: &str) -> ErrorInput {
    crate::error::ErrorScope::named("changeAuthorityRejected")
        .rejection(message)
        .into()
}
fn require_current_review_source(
    work: &ReviewFacts,
    review: &crate::evidence::review::EvidenceReview,
    source: &ReadyRequest,
) -> Result<(), ErrorInput> {
    for other in work
        .evidence
        .reviews_for_change(&review.input.project_id, &review.input.change_id)
    {
        if other.session_id == review.session_id {
            continue;
        }
        let request = other
            .ready_request_id
            .as_ref()
            .and_then(|id| work.actions.submission_by_id(id))
            .ok_or_else(|| rejected("Review ordering is unknown"))?;
        if request.created_at_ms >= source.created_at_ms {
            return Err(rejected(
                "Review was superseded or its ordering is ambiguous",
            ));
        }
    }
    Ok(())
}
fn review_execution_turn_eligible(
    execution: &crate::action::ActionExecution,
    request: &ReadyRequest,
    sessions: &SessionStore,
) -> bool {
    if execution.status != crate::action::ActionStatus::Completed {
        return true;
    }
    requester_turn_eligible(request, sessions, false)
}
fn requester_turn_eligible(
    request: &ReadyRequest,
    sessions: &SessionStore,
    released_round: bool,
) -> bool {
    request
        .requester_turn_id
        .as_ref()
        .and_then(|id| sessions.turn(id))
        .is_some_and(|turn| {
            Some(&turn.session_id) == request.requester_session_id.as_ref()
                && if released_round {
                    turn.status.is_terminal()
                } else {
                    matches!(
                        turn.status,
                        crate::session::AgentTurnStatus::Starting
                            | crate::session::AgentTurnStatus::Running
                    ) || (turn.status == crate::session::AgentTurnStatus::Completed
                        && turn.outcome == Some(crate::session::AgentTurnOutcome::Completed))
                }
        })
}
fn request_has_bound_round(work: &ReviewFacts, request: &ReadyRequest) -> bool {
    request
        .round_id
        .as_ref()
        .and_then(|id| work.rounds.rounds.get(id))
        .is_some_and(|round| {
            round.submission_id.as_ref() == Some(&request.request_id)
                && request.requester_session_id.as_ref() == Some(&round.worker_session_id)
        })
}
fn review_turn_matches_source(
    work: &ReviewFacts,
    execution: &crate::action::ActionExecution,
    request: &ReadyRequest,
    sessions: &SessionStore,
) -> bool {
    if request_has_bound_round(work, request) {
        requester_turn_eligible(request, sessions, true)
    } else {
        review_execution_turn_eligible(execution, request, sessions)
    }
}

impl AuthorityRepository {
    pub fn require_review_change(
        session: &AgentSession,
        change: &crate::authority::ChangeRecord,
    ) -> Result<(), ErrorInput> {
        if session.trigger != Some(crate::session::AgentTrigger::EvidenceReview)
            || session.parent_session_id.is_some()
            || change.project_id != session.project_id
            || session.change_id() != Some(&change.id)
            || change.stage != Stage::Running
            || change
                .definition_revision
                .as_ref()
                .is_some_and(|pending| pending.approved)
            || session.attempt_id.is_none()
            || change.attempt_id != session.attempt_id
        {
            return Err(rejected(
                "Reviewer requires its current Running and Active Change/Attempt",
            ));
        }
        Ok(())
    }
    pub fn review_input_for_session(
        session: &AgentSession,
        authority: &AuthorityStore,
        work: &ReviewFacts,
        basis: &str,
    ) -> Result<ReviewInput, ErrorInput> {
        Self::review_input_for_session_inner(session, authority, work, basis, false)
    }

    fn review_input_for_session_inner(
        session: &AgentSession,
        authority: &AuthorityStore,
        work: &ReviewFacts,
        basis: &str,
        allow_failed: bool,
    ) -> Result<ReviewInput, ErrorInput> {
        let change_id = session
            .change_id()
            .ok_or_else(|| rejected("Reviewer requires a bound Change"))?;
        let change = authority
            .changes()
            .find(|change| &change.id == change_id)
            .ok_or_else(|| rejected("Review Change is unavailable"))?;
        Self::require_review_change(session, change)?;
        let review = work
            .evidence
            .review_for_session(&session.id)
            .ok_or_else(|| rejected("Session has no persisted evidence review"))?;
        if change.attempt_id.as_ref() != Some(&review.input.attempt_id)
            || session.attempt_id.as_ref() != Some(&review.input.attempt_id)
            || review.input.project_id != session.project_id
            || &review.input.change_id != change_id
        {
            return Err(rejected(
                "Reviewer scope or current Change no longer matches the bound review",
            ));
        }
        let request_id = review
            .ready_request_id
            .as_deref()
            .ok_or_else(|| rejected("Review has no proven Ready request"))?;
        let request = work
            .actions
            .submission_by_id(request_id)
            .ok_or_else(|| rejected("Review Ready request is unavailable"))?;
        let execution = work
            .actions
            .execution(&review.execution_id)
            .ok_or_else(|| rejected("Review objective is unavailable"))?;
        if request.execution_id != review.execution_id
            || request.requester_session_id.is_none()
            || request.requester_turn_id.is_none()
            || request.commit_message.is_none()
            || request.requester_session_id.as_ref() == Some(&session.id)
            || !(request.status == ReadyRequestStatus::Working
                || (allow_failed && request.status == ReadyRequestStatus::Failed))
            || execution.kind != ActionKey::ImplementChange
            || !execution.permits_accepted_review(&request)
            || execution.project_id != session.project_id
            || execution.change_id.as_ref() != Some(change_id)
            || execution.attempt_id.as_ref() != Some(&review.input.attempt_id)
        {
            return Err(rejected(
                "Review requires its working Ready request and active implementation objective",
            ));
        }
        let mut input = work.evidence.review_input(
            &session.project_id,
            change_id,
            &review.input.attempt_id,
            basis,
            change.requirements.clone(),
            change
                .frozen_definition
                .as_ref()
                .ok_or_else(|| rejected("Review requires a frozen Definition"))?
                .revision,
        );
        input.human_review = authority.latest_rework_review(change_id).cloned();
        input.commit_message = request.commit_message.clone();
        input.preview_context = review.input.preview_context.clone();
        Ok(input)
    }

    pub fn review_turn_is_current(
        sessions: &SessionStore,
        reviewer_id: &SessionId,
        turn_id: &TurnId,
    ) -> bool {
        let turns = sessions.turns_for_session(reviewer_id);
        let Some(current) = turns.iter().find(|turn| &turn.id == turn_id) else {
            return false;
        };
        turns
            .iter()
            .all(|turn| turn.id == current.id || turn.started_at_ms < current.started_at_ms)
    }

    pub fn review_input_for_turn(
        session: &AgentSession,
        turn_id: &TurnId,
        sessions: &SessionStore,
        authority: &AuthorityStore,
        work: &ReviewFacts,
        basis: &str,
    ) -> Result<ReviewInput, ErrorInput> {
        Self::review_input_for_review_turn(session, turn_id, sessions, authority, work, basis, true)
    }

    pub fn review_input_for_settlement(
        session: &AgentSession,
        turn_id: &TurnId,
        sessions: &SessionStore,
        authority: &AuthorityStore,
        work: &ReviewFacts,
        basis: &str,
    ) -> Result<ReviewInput, ErrorInput> {
        Self::review_input_for_review_turn(
            session, turn_id, sessions, authority, work, basis, false,
        )
    }

    fn review_input_for_review_turn(
        session: &AgentSession,
        turn_id: &TurnId,
        sessions: &SessionStore,
        authority: &AuthorityStore,
        work: &ReviewFacts,
        basis: &str,
        require_active: bool,
    ) -> Result<ReviewInput, ErrorInput> {
        let canonical = sessions
            .session(&session.id)
            .ok_or_else(|| rejected("Reviewer Session is unavailable"))?;
        if canonical.status == crate::session::SessionStatus::Archived
            || canonical.project_id != session.project_id
            || canonical.subject != session.subject
            || canonical.attempt_id != session.attempt_id
            || canonical.trigger != session.trigger
            || canonical.adapter != session.adapter
            || canonical.parent_session_id != session.parent_session_id
            || canonical.model != session.model
            || canonical.reasoning_effort != session.reasoning_effort
            || canonical.service_tier != session.service_tier
            || !Self::review_turn_is_current(sessions, &session.id, turn_id)
            || sessions.turn(turn_id).is_none_or(|turn| {
                turn.status == crate::session::AgentTurnStatus::Cancelling
                    || (require_active && turn.status.is_terminal())
            })
        {
            return Err(rejected("Reviewer Turn is not current and active"));
        }
        let human = sessions
            .anchor(&session.id, &format!("user:{}", turn_id.as_str()))
            .is_some_and(|anchor| {
                anchor.turn_id.as_ref() == Some(turn_id)
                    && anchor.kind == crate::session::SessionAnchorKind::UserMessage
                    && anchor.source == Some(crate::session::SessionMessageSource::Composer)
            });
        let input = Self::review_input_for_session_inner(session, authority, work, basis, human)?;
        let review = work
            .evidence
            .review_for_session(&session.id)
            .ok_or_else(|| rejected("Review is unavailable"))?;
        let request = review
            .ready_request_id
            .as_ref()
            .and_then(|id| work.actions.submission_by_id(id))
            .ok_or_else(|| rejected("Review source is unavailable"))?;
        if review.result.is_none() {
            require_current_review_source(work, review, &request)?;
        }
        if !require_active
            && request.status == ReadyRequestStatus::Failed
            && sessions.turn(turn_id).is_some_and(|turn| {
                matches!(
                    turn.outcome,
                    Some(
                        crate::session::AgentTurnOutcome::Interrupted
                            | crate::session::AgentTurnOutcome::Unknown
                    )
                )
            })
        {
            return Err(rejected(
                "Interrupted reviewer cannot consume a failed Ready request",
            ));
        }
        let applicable = if !require_active && review.result.is_some() {
            work.evidence.review_is_applicable(review, &input)
        } else {
            work.evidence.review_input_is_current(review, &input)
        };
        if !applicable {
            return Err(rejected("Review input or policy changed"));
        }
        Ok(input)
    }

    pub fn submit_evidence_review_for_turn(
        &mut self,
        session: &AgentSession,
        turn_id: &TurnId,
        sessions: &SessionStore,
        revision: u64,
        read_basis: impl FnOnce(&ChangeRecord) -> Result<String, ErrorInput>,
        result: crate::evidence::review::ReviewResult,
    ) -> Result<crate::evidence::review::EvidenceReview, ErrorInput> {
        let change = session
            .change_id()
            .ok_or_else(|| rejected("Reviewer requires a bound Change"))?;
        let observed = self.change(&session.project_id, change)?;
        observed
            .check_reviewed_definition(revision)
            .map_err(|error| {
                crate::error::ErrorScope::named("evidenceReviewStale").source(error)
            })?;
        let basis = read_basis(&observed)?;
        self.submit_observed_evidence_review_for_turn(
            session, turn_id, sessions, revision, &observed, &basis, result,
        ).map(|(review, _)| review)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn submit_observed_evidence_review_for_turn(
        &mut self,
        session: &AgentSession,
        turn_id: &TurnId,
        sessions: &SessionStore,
        revision: u64,
        observed: &ChangeRecord,
        basis: &str,
        result: crate::evidence::review::ReviewResult,
    ) -> Result<(crate::evidence::review::EvidenceReview, Option<String>), ErrorInput> {
        let change = session
            .change_id()
            .ok_or_else(|| rejected("Reviewer requires a bound Change"))?;
        observed
            .check_reviewed_definition(revision)
            .map_err(|error| {
                crate::error::ErrorScope::named("evidenceReviewStale").source(error)
            })?;
        self.edit_change_domains(
            &session.project_id,
            change,
            &[],
            &[],
            |authority, work: &mut ReviewFacts| {
                let current = authority
                    .changes()
                    .find(|current| &current.id == change)
                    .ok_or_else(|| rejected("Review Change is unavailable"))?;
                current
                    .check_reviewed_definition(revision)
                    .map_err(|error| {
                        crate::error::ErrorScope::named("evidenceReviewStale").source(error)
                    })?;
                if current != observed {
                    return Err(crate::error::ErrorScope::named("evidenceReviewStale")
                        .rejection("Review Change changed during material observation")
                        .into());
                }
                let input = Self::review_input_for_turn(
                    session, turn_id, sessions, authority, work, basis,
                )?;
                work.evidence
                    .finish_review_result(&session.id, &input, result)?;
                let review = work
                    .evidence
                    .review_for_session(&session.id)
                    .expect("validated review")
                    .clone();
                let round_id = review.ready_request_id.as_ref()
                    .and_then(|request| work.actions.submission_by_id(request))
                    .and_then(|submission| submission.round_id.clone());
                Ok((review, round_id))
            },
        )
    }

    pub fn fail_evidence_review_for_turn(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        reviewer_id: &SessionId,
        turn_id: &TurnId,
        sessions: &SessionStore,
        primary: &crate::error::ScopedError,
    ) -> Result<(), ErrorInput> {
        if !Self::review_turn_is_current(sessions, reviewer_id, turn_id) {
            return Err(rejected("Reviewer settlement belongs to an older Turn"));
        }
        self.fail_evidence_review(project, change, reviewer_id, primary)
    }

    pub fn fail_evidence_review_before_first_turn(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        reviewer_id: &SessionId,
        sessions: &SessionStore,
        primary: &crate::error::ScopedError,
    ) -> Result<(), ErrorInput> {
        if !sessions.turns_for_session(reviewer_id).is_empty() {
            return Err(rejected("Reviewer already has an admitted Turn"));
        }
        let session = sessions
            .session(reviewer_id)
            .ok_or_else(|| rejected("Reviewer Session is unavailable"))?;
        if session.project_id != *project
            || session.change_id() != Some(change)
            || session.trigger != Some(AgentTrigger::EvidenceReview)
            || session.parent_session_id.is_some()
        {
            return Err(rejected("Reviewer Session does not match its source"));
        }
        self.edit_domains(
            project,
            &RecordSelection::Change(change.clone()),
            |(actions, evidence): &mut (
                crate::action::ActionStore,
                crate::evidence::EvidenceStore,
            )| {
                let review = evidence
                    .review_for_session(reviewer_id)
                    .ok_or_else(|| rejected("Review is unavailable"))?;
                let request = review
                    .ready_request_id
                    .as_ref()
                    .and_then(|id| actions.submission_by_id(id))
                    .ok_or_else(|| rejected("Review source is unavailable"))?;
                if review.input.project_id != *project
                    || review.input.change_id != *change
                    || request.status != ReadyRequestStatus::Working
                    || request.execution_id != review.execution_id
                {
                    return Err(rejected("Initial review source is no longer working"));
                }
                evidence.fail_review_error(reviewer_id, primary);
                Ok(())
            },
        )
    }
}
