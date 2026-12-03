use super::*;
use crate::session::{AgentTurn, AgentTurnOutcome, MessageQueue, QueueMessageState};

impl AuthorityRepository {
    pub fn review_continuation_input(
        session: &AgentSession,
        sessions: &SessionStore,
        authority: &AuthorityStore,
        work: &ReviewFacts,
        basis: &str,
    ) -> Result<ReviewInput, ErrorInput> {
        let (turns, queue) = Self::review_continuation_scope(session, sessions)?;
        if queue_has_unresolved_delivery(&queue) {
            return Err(rejected("Prior reviewer delivery outcome is unknown"));
        }
        if review_has_unknown_execution(&turns) && queue.paused {
            return Err(rejected(
                "Prior reviewer execution outcome is unknown; explicitly recover it first",
            ));
        }
        Self::review_continuation_basis(session, sessions, authority, work, basis)
    }

    pub fn review_automatic_continuation_input(
        session: &AgentSession,
        sessions: &SessionStore,
        authority: &AuthorityStore,
        work: &ReviewFacts,
        basis: &str,
    ) -> Result<ReviewInput, ErrorInput> {
        Self::review_input_for_session(session, authority, work, basis)?;
        let input = Self::review_continuation_input(session, sessions, authority, work, basis)?;
        let latest = sessions
            .turns_for_session(&session.id)
            .into_iter()
            .max_by_key(|turn| turn.started_at_ms)
            .ok_or_else(|| rejected("Reviewer original Turn is unavailable"))?;
        let review = work
            .evidence
            .review_for_session(&session.id)
            .ok_or_else(|| rejected("Review is unavailable"))?;
        let ordinary_missing = review.failure.is_none()
            || review
                .failure_diagnostic
                .as_ref()
                .is_some_and(|diagnostic| {
                    diagnostic.get("code").and_then(serde_json::Value::as_u64)
                        == Some(
                            crate::error::ErrorScope::named("evidenceReviewResultMissing")
                                .descriptor()
                                .code
                                .get() as u64,
                        )
                        && diagnostic
                            .pointer("/data/context/ordinaryRejection")
                            .and_then(serde_json::Value::as_bool)
                            == Some(true)
                });
        if latest.outcome != Some(AgentTurnOutcome::Completed) || !ordinary_missing {
            return Err(rejected(
                "Automatic reviewer continuation requires a completed Turn without an explicit failure",
            ));
        }
        Ok(input)
    }

    pub fn review_recovery_input(
        session: &AgentSession,
        sessions: &SessionStore,
        authority: &AuthorityStore,
        work: &ReviewFacts,
        basis: &str,
    ) -> Result<ReviewInput, ErrorInput> {
        let (turns, queue) = Self::review_continuation_scope(session, sessions)?;
        if !review_has_unknown_execution(&turns) {
            return Err(rejected("No unknown reviewer execution requires recovery"));
        }
        if !queue.paused && !queue_has_unresolved_delivery(&queue) {
            return Err(rejected(
                "Reviewer delivery is already settled; start an explicit continuation",
            ));
        }
        Self::review_continuation_basis(session, sessions, authority, work, basis)
    }

    fn review_continuation_scope(
        session: &AgentSession,
        sessions: &SessionStore,
    ) -> Result<(Vec<AgentTurn>, MessageQueue), ErrorInput> {
        if sessions.session(&session.id).as_ref() != Some(session)
            || session.status == crate::session::SessionStatus::Archived
            || sessions.active_turn_for_session(&session.id).is_some()
        {
            return Err(rejected("Reviewer Session is unavailable or still active"));
        }
        let turns = sessions.turns_for_session(&session.id);
        if turns.is_empty() || turns.iter().any(|turn| !turn.status.is_terminal()) {
            return Err(rejected("Prior reviewer Turn has not settled"));
        }
        let mut timestamps: Vec<_> = turns.iter().map(|turn| turn.started_at_ms).collect();
        timestamps.sort_unstable();
        if timestamps.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(rejected("Reviewer Turn order is ambiguous"));
        }
        let original = turns
            .iter()
            .min_by_key(|turn| turn.started_at_ms)
            .expect("nonempty turns");
        if original.model.is_none()
            || original.model != session.model
            || original.reasoning_effort != session.reasoning_effort
            || original.service_tier != session.service_tier
            || original
                .intent_snapshot
                .as_ref()
                .map(|snapshot| snapshot.intent)
                != Some(crate::session::AgentIntent::Review)
        {
            return Err(rejected(
                "Original reviewer intent or configuration is unavailable or changed",
            ));
        }
        if original.permission_mode.as_deref() != Some("requestApproval") {
            return Err(rejected(
                "Original reviewer permission is unavailable or unsupported; continuation requires requestApproval",
            ));
        }
        let queue = sessions
            .message_queue(&session.id)
            .map_err(ErrorInput::message)?;
        Ok((turns, queue))
    }

    fn review_continuation_basis(
        session: &AgentSession,
        sessions: &SessionStore,
        authority: &AuthorityStore,
        work: &ReviewFacts,
        basis: &str,
    ) -> Result<ReviewInput, ErrorInput> {
        let input = Self::review_input_for_session_inner(session, authority, work, basis, true)?;
        let review = work
            .evidence
            .review_for_session(&session.id)
            .ok_or_else(|| rejected("Review is unavailable"))?;
        if review.result.is_some()
            || review.verdicts.is_some()
            || !work.evidence.review_input_is_current(review, &input)
        {
            return Err(rejected("Review is complete or its input changed"));
        }
        let source = review
            .ready_request_id
            .as_ref()
            .and_then(|id| work.actions.submission_by_id(id))
            .ok_or_else(|| rejected("Review source is unavailable"))?;
        let execution = work
            .actions
            .execution(&review.execution_id)
            .ok_or_else(|| rejected("Review objective is unavailable"))?;
        if !review_turn_matches_source(work, execution, &source, sessions) {
            return Err(rejected("Review requester Turn has not settled"));
        }
        require_current_review_source(work, review, &source)?;
        Ok(input)
    }
}

fn review_has_unknown_execution(turns: &[AgentTurn]) -> bool {
    turns
        .iter()
        .max_by_key(|turn| turn.started_at_ms)
        .is_some_and(|turn| turn.outcome == Some(AgentTurnOutcome::Unknown))
}

fn queue_has_unresolved_delivery(queue: &MessageQueue) -> bool {
    queue.messages.iter().any(|message| {
        matches!(
            message.state,
            QueueMessageState::Pending
                | QueueMessageState::Dispatching
                | QueueMessageState::Steering
                | QueueMessageState::Uncertain
        )
    })
}
