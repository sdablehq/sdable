use super::*;
mod delegated;
use crate::error::ErrorInput;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteeringSettlement {
    Injected,
    NoRunningTurn,
    Rejected,
    Uncertain,
}

impl SessionStore {
    pub fn resend_uncertain_steering_message(
        &mut self,
        id: &SessionId,
        message_id: &TurnId,
        revision: u64,
    ) -> Result<(), ErrorInput> {
        self.editable_queue_owner(id).map_err(ErrorInput::message)?;
        if self.queued_message_source(id, message_id) != SessionMessageSource::Composer {
            return Err("Only an ordinary Composer message can be resent".into());
        }
        let queue = self.message_queues.get_mut(id).ok_or("Queue is missing")?;
        let message = queue
            .messages
            .iter_mut()
            .find(|message| &message.turn_id == message_id)
            .ok_or("Queued message is missing")?;
        if message.state != QueueMessageState::Uncertain {
            if message.revision > revision
                && matches!(
                    message.state,
                    QueueMessageState::Pending
                        | QueueMessageState::Dispatching
                        | QueueMessageState::Steering
                        | QueueMessageState::Dispatched
                )
            {
                return Ok(());
            }
            return Err("Queued message is not waiting for a delivery decision".into());
        }
        if message.revision != revision {
            return Err("Queued message changed; refresh before resending".into());
        }
        message.state = QueueMessageState::Pending;
        message.revision += 1;
        let held = queue.messages.iter().any(|message| {
            matches!(
                message.state,
                QueueMessageState::Suspended | QueueMessageState::Uncertain
            )
        });
        if held {
            if queue.pause_reason == Some(QueuePauseReason::Uncertain) {
                queue.pause_reason = Some(QueuePauseReason::TurnEnded);
            }
        } else {
            queue.paused = false;
            queue.pause_reason = None;
            queue.error = None;
        }
        Ok(())
    }

    pub fn queue_can_steer_new_message(&self, id: &SessionId) -> bool {
        self.message_queues.get(id).is_none_or(|queue| {
            !queue.messages.iter().any(|message| {
                matches!(
                    message.state,
                    QueueMessageState::Pending
                        | QueueMessageState::Dispatching
                        | QueueMessageState::Steering
                        | QueueMessageState::Uncertain
                )
            })
        })
    }

    pub fn claim_steering_message(
        &mut self,
        id: &SessionId,
        message_id: &TurnId,
        revision: u64,
        active_turn: &TurnId,
    ) -> Result<QueuedMessage, ErrorInput> {
        self.editable_queue_owner(id).map_err(ErrorInput::message)?;
        let turn = self.turn(active_turn).ok_or("Active Turn is missing")?;
        if &turn.session_id != id
            || turn.status != AgentTurnStatus::Running
            || matches!(
                turn.phase,
                AgentTurnPhase::Settling | AgentTurnPhase::Terminal
            )
        {
            return Err("Session has no running Turn to steer".into());
        }
        let projection = self.message_queue(id).map_err(ErrorInput::message)?;
        if self.queue_has_unresolved_steering(id) {
            return Err("Session queue has unresolved steering input".into());
        }
        let candidate = projection
            .messages
            .iter()
            .find(|message| {
                matches!(
                    message.state,
                    QueueMessageState::Pending | QueueMessageState::Dispatching
                )
            })
            .filter(|message| &message.turn_id == message_id)
            .ok_or("Queued message is not at the head of the dispatch queue")?;
        if candidate.transcript_sequence.is_some()
            || candidate.state != QueueMessageState::Pending
            || candidate.revision != revision
        {
            return Err("Queued message changed or dispatch started".into());
        }
        let message = self
            .message_queues
            .get_mut(id)
            .unwrap()
            .messages
            .iter_mut()
            .find(|message| &message.turn_id == message_id)
            .unwrap();
        message.state = QueueMessageState::Steering;
        message.revision += 1;
        Ok(message.clone())
    }

    pub fn settle_steering_message(
        &mut self,
        id: &SessionId,
        message_id: &TurnId,
        target: &TurnId,
        result: SteeringSettlement,
        error: Option<String>,
    ) -> Result<QueueMessageState, ErrorInput> {
        let turn = self
            .turn(target)
            .filter(|turn| &turn.session_id == id)
            .ok_or_else(|| SessionError::TurnNotFound(target.clone()))?;
        if let Some(fact) = self
            .delegated_fact(message_id.as_str())
            .filter(|fact| &fact.target_session_id == id)
        {
            return self.settle_delegated_steering(id, message_id, result, error, fact);
        }
        let allow_next_turn = result == SteeringSettlement::NoRunningTurn
            && !matches!(
                turn.status,
                AgentTurnStatus::Cancelling | AgentTurnStatus::Interrupted
            )
            && self.queued_message_source(id, message_id) == SessionMessageSource::Composer;
        let queue = self.message_queues.get_mut(id).ok_or("Queue is missing")?;
        let message = queue
            .messages
            .iter_mut()
            .find(|message| &message.turn_id == message_id)
            .ok_or("Queued message is missing")?;
        if message.state != QueueMessageState::Steering {
            return Err("Queued message is not owned by a steering request".into());
        }
        let state = match result {
            SteeringSettlement::Injected => QueueMessageState::Dispatched,
            SteeringSettlement::NoRunningTurn
                if allow_next_turn
                    && !(queue.paused
                        && matches!(
                            queue.pause_reason,
                            Some(QueuePauseReason::Interrupted | QueuePauseReason::Uncertain)
                        )) =>
            {
                QueueMessageState::Pending
            }
            SteeringSettlement::NoRunningTurn | SteeringSettlement::Rejected => {
                QueueMessageState::Suspended
            }
            SteeringSettlement::Uncertain => QueueMessageState::Uncertain,
        };
        message.state = state;
        message.revision += 1;
        match state {
            QueueMessageState::Dispatched => {
                self.publish_queued_message(id, message_id)?;
            }
            QueueMessageState::Suspended | QueueMessageState::Uncertain => {
                queue.paused = true;
                if state == QueueMessageState::Uncertain {
                    queue.pause_reason = Some(QueuePauseReason::Uncertain);
                } else if !matches!(
                    queue.pause_reason,
                    Some(QueuePauseReason::Interrupted | QueuePauseReason::Uncertain)
                ) {
                    queue.pause_reason = Some(QueuePauseReason::TurnEnded);
                }
                queue.error = error;
            }
            _ => {}
        }
        Ok(state)
    }
}
