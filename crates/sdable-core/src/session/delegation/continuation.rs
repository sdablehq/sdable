use super::*;

const CONTINUATION_PREFIX: &str = "subagent-result:";

impl SessionStore {
    pub(crate) fn managed_result_source(
        &self,
        child_id: &SessionId,
        child_turn_id: &TurnId,
    ) -> Option<(SessionId, TurnId)> {
        let child = self.session(child_id)?;
        let parent_id = child.parent_session_id.clone()?;
        if *child_turn_id == initial_delegated_turn_id(child_id) {
            let admitted = self.command_outcomes.iter().any(|(command, outcome)| {
                command.starts_with("delegation:")
                    && matches!(outcome, SessionCommandOutcome::Session(session) if session.id == *child_id)
            });
            return admitted.then_some((parent_id, child.delegated_from_turn_id.clone()?));
        }
        self.command_outcomes.iter().find_map(|(command, outcome)| {
            if !command.starts_with("delegation-followup:")
                || child_turn_id.as_str() != stable_id(&format!("followup:{command}"))
            {
                return None;
            }
            match outcome {
                SessionCommandOutcome::DelegatedFollowup {
                    session,
                    source_turn_id,
                } if session.id == *child_id => Some((parent_id.clone(), source_turn_id.clone())),
                _ => None,
            }
        })
    }

    pub(crate) fn record_managed_child_result(
        &mut self,
        child_id: &SessionId,
        child_turn_id: &TurnId,
    ) -> Result<Option<DelegatedFact>, SessionError> {
        let Some((parent_id, source_turn_id)) = self.managed_result_source(child_id, child_turn_id)
        else {
            return Ok(None);
        };
        let admission =
            self.record_delegated_result(&parent_id, &source_turn_id, child_id, child_turn_id, "")?;
        Ok(admission.created.then_some(admission.fact))
    }

    pub(in crate::session) fn continuation_source_id(
        &self,
        parent_id: &SessionId,
        continuation_id: &TurnId,
    ) -> Result<TurnId, SessionError> {
        let child_turn_id = continuation_id
            .as_str()
            .strip_prefix(CONTINUATION_PREFIX)
            .ok_or(SessionError::InvalidSessionTransition)?;
        let fact = self
            .delegated_fact(&format!("delegation-result:{child_turn_id}"))
            .filter(|fact| &fact.target_session_id == parent_id)
            .ok_or(SessionError::InvalidSessionTransition)?;
        let DelegatedFactKind::Result {
            parent_turn_id,
            child_turn_id: recorded,
            ..
        } = fact.kind
        else {
            return Err(SessionError::InvalidSessionTransition);
        };
        if recorded.as_str() != child_turn_id {
            return Err(SessionError::InvalidSessionTransition);
        }
        self.child_for_parent(parent_id, &fact.source_session_id)?;
        Ok(parent_turn_id)
    }

    pub fn delegated_parent_continuation(
        &self,
        parent_id: &SessionId,
        continuation_id: &TurnId,
    ) -> Result<AgentTurn, SessionError> {
        let parent = self
            .session(parent_id)
            .ok_or(SessionError::InvalidSessionTransition)?;
        if parent.parent_session_id.is_some()
            || parent.is_legacy()
            || parent.status == SessionStatus::Archived
            || self.active_turn_for_session(parent_id).is_some()
            || self.turn(continuation_id).is_some()
            || self
                .parent_delivery(continuation_id)
                .is_none_or(|delivery| {
                    delivery.state != ParentDeliveryState::Pending || delivery.content.is_none()
                })
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        if self.message_queues.get(parent_id).is_some_and(|queue| {
            queue.paused
                || queue.messages.iter().any(|message| {
                    matches!(
                        message.state,
                        QueueMessageState::Pending
                            | QueueMessageState::Dispatching
                            | QueueMessageState::Steering
                            | QueueMessageState::Uncertain
                    )
                })
        }) {
            return Err(SessionError::InvalidSessionTransition);
        }
        let source_id = self.continuation_source_id(parent_id, continuation_id)?;
        let source = self
            .turn(&source_id)
            .filter(|turn| {
                &turn.session_id == parent_id && turn.status == AgentTurnStatus::Completed
            })
            .ok_or(SessionError::InvalidSessionTransition)?;
        let latest = self
            .turns_for_session(parent_id)
            .into_iter()
            .max_by_key(|turn| turn.started_at_ms)
            .ok_or(SessionError::InvalidSessionTransition)?;
        if latest.status != AgentTurnStatus::Completed
            || (latest.id != source.id
                && self.continuation_source_id(parent_id, &latest.id)? != source.id)
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        let input = self
            .anchor(parent_id, &format!("user:{}", source.id.as_str()))
            .ok_or(SessionError::InvalidSessionTransition)?;
        if self.anchors_for_session(parent_id).iter().any(|anchor| {
            anchor.active
                && anchor.sequence > input.sequence
                && anchor.source != Some(SessionMessageSource::Delegated)
                && matches!(
                    anchor.kind,
                    SessionAnchorKind::UserMessage | SessionAnchorKind::HumanCommand
                )
        }) {
            return Err(SessionError::InvalidSessionTransition);
        }
        Ok(source)
    }
}

#[cfg(test)]
#[path = "../../../../../quality/cases/rust/sdable-core/session/delegation/continuation/tests.rs"]
mod tests;
