use super::*;

impl SessionStore {
    pub fn prepare_delegated_steering(
        &mut self,
        target: &SessionId,
        active: &TurnId,
        fact_id: &str,
        locale: &str,
    ) -> Result<Option<QueuedMessage>, ErrorInput> {
        let key = TurnId::from(fact_id.to_owned());
        if self.queued_message(target, &key).is_some() || !self.queue_can_steer_new_message(target)
        {
            return Ok(None);
        }
        let Some(turn) = self.turn(active).filter(|turn| {
            &turn.session_id == target
                && turn.status == AgentTurnStatus::Running
                && !matches!(
                    turn.phase,
                    AgentTurnPhase::Settling | AgentTurnPhase::Terminal
                )
        }) else {
            return Ok(None);
        };
        let Some(fact) = self
            .delegated_fact(fact_id)
            .filter(|fact| &fact.target_session_id == target)
        else {
            return Ok(None);
        };
        let content = match fact.kind {
            DelegatedFactKind::Message { .. } => {
                let Some(message) = self
                    .pending_delegated_messages_for_turn(target, active)
                    .into_iter()
                    .find(|message| {
                        message.fact_id == fact_id && message.claimed_by_turn_id.is_none()
                    })
                else {
                    return Ok(None);
                };
                self.claim_delegated_message_ids(target, active, &[fact_id.into()])?;
                message.content
            }
            DelegatedFactKind::Result {
                child_turn_id,
                parent_turn_id,
                ..
            } => {
                if active != &parent_turn_id
                    && !self
                        .continuation_source_id(target, active)
                        .is_ok_and(|source| source == parent_turn_id)
                {
                    return Ok(None);
                }
                let continuation =
                    TurnId::from(format!("subagent-result:{}", child_turn_id.as_str()));
                let Some(delivery) = self
                    .pending_parent_deliveries
                    .get_mut(&continuation)
                    .filter(|delivery| {
                        delivery.claimed_by_turn_id.is_none()
                            && delivery.state == ParentDeliveryState::Pending
                            && delivery.content.is_some()
                    })
                else {
                    return Ok(None);
                };
                delivery.state = ParentDeliveryState::Uncertain;
                delivery.claimed_by_turn_id = Some(active.clone());
                delivery.content.clone()
            }
            DelegatedFactKind::StopRequested { .. } => return Ok(None),
        };
        let input = QueuedMessageInput {
            content: content.ok_or("Delegated input is unavailable")?,
            intent_snapshot: turn.intent_snapshot,
            model: turn.model.ok_or("Active Turn model is unavailable")?,
            reasoning_effort: turn.reasoning_effort,
            service_tier: turn.service_tier,
            permission_mode: turn
                .permission_mode
                .ok_or("Active Turn permission is unavailable")?,
            output_locale: locale.into(),
            images: Vec::new(),
            image_offsets: Vec::new(),
        };
        let message = QueuedMessage {
            structured: None,
            turn_id: key,
            transcript_sequence: None,
            original_input_digest: Self::queued_input_digest(&input)?,
            original_input: input.clone(),
            input,
            revision: 1,
            state: QueueMessageState::Steering,
        };
        self.message_queues
            .entry(target.clone())
            .or_default()
            .messages
            .push(message.clone());
        Ok(Some(message))
    }

    pub(super) fn settle_delegated_steering(
        &mut self,
        target: &SessionId,
        key: &TurnId,
        result: SteeringSettlement,
        diagnostic: Option<String>,
        fact: DelegatedFact,
    ) -> Result<QueueMessageState, ErrorInput> {
        let queue = self
            .message_queues
            .get_mut(target)
            .ok_or("Queue is missing")?;
        let message = queue
            .messages
            .iter_mut()
            .find(|message| &message.turn_id == key && message.state == QueueMessageState::Steering)
            .ok_or("Delegated steering receipt is no longer in flight")?;
        let state = match result {
            SteeringSettlement::Injected => QueueMessageState::Dispatched,
            SteeringSettlement::NoRunningTurn | SteeringSettlement::Rejected => {
                QueueMessageState::Removed
            }
            SteeringSettlement::Uncertain => QueueMessageState::Uncertain,
        };
        message.state = state;
        message.revision += 1;
        if state == QueueMessageState::Uncertain {
            queue.error = diagnostic;
            queue.paused = true;
            queue.pause_reason = Some(QueuePauseReason::Uncertain);
        }
        if state != QueueMessageState::Uncertain {
            message.input.content.clear();
            message.original_input.content.clear();
        }
        match fact.kind {
            DelegatedFactKind::Message { .. } if state == QueueMessageState::Removed => {
                self.pending_delegated_messages
                    .get_mut(&fact.id)
                    .ok_or("Delegated input is unavailable")?
                    .claimed_by_turn_id = None;
            }
            DelegatedFactKind::Result { child_turn_id, .. }
                if state != QueueMessageState::Uncertain =>
            {
                let continuation =
                    TurnId::from(format!("subagent-result:{}", child_turn_id.as_str()));
                let delivery = self
                    .pending_parent_deliveries
                    .get_mut(&continuation)
                    .ok_or("Delegated result is unavailable")?;
                delivery.state = ParentDeliveryState::Pending;
                if state == QueueMessageState::Removed {
                    delivery.claimed_by_turn_id = None;
                }
            }
            _ => {}
        }
        Ok(state)
    }
}
