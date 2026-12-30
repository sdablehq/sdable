use super::*;

impl SessionStore {
    pub(super) fn begin_turn_internal(
        &mut self,
        turn_id: TurnId,
        session_id: &SessionId,
        model: String,
        reasoning_effort: Option<String>,
        service_tier: Option<String>,
        permission_mode: Option<String>,
        input_fingerprint: String,
        event_id: String,
        started_at_ms: u64,
    ) -> Result<AgentTurn, SessionError> {
        let session = self
            .sessions
            .get(session_id)
            .ok_or_else(|| SessionError::SessionNotFound(session_id.clone()))?;
        if session.is_legacy() || session.status == SessionStatus::Archived {
            return Err(SessionError::InvalidSessionTransition);
        }
        if session.parent_session_id.is_none() && turn_id.as_str().starts_with("subagent-result:") {
            self.delegated_parent_continuation(session_id, &turn_id)?;
        }
        if let Some(parent_id) = session.parent_session_id.as_ref() {
            if turn_id == initial_delegated_turn_id(session_id)
                && (self.has_child_start_failure(session_id)
                    || !self.turns_for_session(session_id).is_empty()
                    || self
                        .delegated_fact(&format!("delegation-result:{}", turn_id.as_str()))
                        .is_some())
            {
                return Err(SessionError::InvalidSessionTransition);
            }
            self.require_child_turn_capacity(session_id)?;
            let parent = self
                .sessions
                .get(parent_id)
                .ok_or(SessionError::InvalidSessionTransition)?;
            if parent.status == SessionStatus::Archived
                || session.delegated_workspace.is_none()
                || self.message_queues.get(parent_id).is_some_and(|queue| {
                    queue.messages.iter().any(|message| {
                        matches!(
                            message.state,
                            QueueMessageState::Steering | QueueMessageState::Uncertain
                        ) || (message.state == QueueMessageState::Dispatching
                            && message.turn_id != turn_id)
                    })
                })
                || self.message_queues.get(session_id).is_some_and(|queue| {
                    queue.messages.iter().any(|message| {
                        matches!(
                            message.state,
                            QueueMessageState::Steering | QueueMessageState::Uncertain
                        ) || (message.state == QueueMessageState::Dispatching
                            && message.turn_id != turn_id)
                    })
                })
            {
                return Err(SessionError::InvalidSessionTransition);
            }
            if self
                .pending_delegated_followups
                .get(session_id)
                .is_some_and(|reserved| reserved != &turn_id)
            {
                return Err(SessionError::InvalidSessionTransition);
            }
        }
        if let Some(existing) = self.turns.get(&turn_id) {
            if &existing.session_id != session_id
                || existing.input_fingerprint.as_deref() != Some(input_fingerprint.as_str())
            {
                return Err(SessionError::TurnInputMismatch(turn_id));
            }
            return Err(SessionError::TurnAlreadyExists(turn_id));
        }
        if self
            .turns
            .values()
            .any(|turn| &turn.session_id == session_id && !turn.status.is_terminal())
        {
            return Err(SessionError::ActiveTurnExists(session_id.clone()));
        }
        let started_at_ms = self
            .turns
            .values()
            .filter(|turn| &turn.session_id == session_id)
            .map(|turn| turn.started_at_ms.saturating_add(1))
            .max()
            .unwrap_or(0)
            .max(started_at_ms);
        let intent_snapshot = self
            .message_queues
            .get(session_id)
            .and_then(|queue| {
                queue
                    .messages
                    .iter()
                    .find(|message| message.turn_id == turn_id)
            })
            .and_then(|message| message.input.intent_snapshot.clone());
        let turn = AgentTurn {
            provider_duration_ms: None,
            provider_session_id: None,
            provider_turns: Vec::new(),
            definition_draft_basis: None,
            intent_snapshot,
            id: turn_id.clone(),
            session_id: session_id.clone(),
            model: Some(model),
            reasoning_effort,
            service_tier,
            action_execution_id: None,
            permission_mode,
            input_fingerprint: Some(input_fingerprint),
            confirmed_definition_event_id: None,
            definition_confirmation_basis: None,
            event_id,
            status: AgentTurnStatus::Starting,
            phase: AgentTurnPhase::Accepted,
            outcome: None,
            provider_turn_id: None,
            started_at_ms,
            finished_at_ms: None,
            error: None,
            revision: 0,
        };
        self.pending_delegated_followups.remove(session_id);
        self.admit_queued_message(session_id, &turn_id)?;
        self.turns.insert(turn_id, turn.clone());
        Ok(turn)
    }

    pub fn turn_for_submission(
        &self,
        turn_id: &TurnId,
        session_id: &SessionId,
        input_fingerprint: &str,
    ) -> Result<Option<AgentTurn>, SessionError> {
        let Some(turn) = self.turns.get(turn_id) else {
            return Ok(None);
        };
        if &turn.session_id != session_id
            || turn.input_fingerprint.as_deref() != Some(input_fingerprint)
        {
            return Err(SessionError::TurnInputMismatch(turn_id.clone()));
        }
        Ok(Some(turn.clone()))
    }

    pub fn turn(&self, turn_id: &TurnId) -> Option<AgentTurn> {
        self.turns.get(turn_id).cloned()
    }

    pub(super) fn mark_turn_running_internal(
        &mut self,
        turn_id: &TurnId,
    ) -> Result<AgentTurn, SessionError> {
        let turn = self
            .turns
            .get_mut(turn_id)
            .ok_or_else(|| SessionError::TurnNotFound(turn_id.clone()))?;
        if turn.status != AgentTurnStatus::Starting {
            return Err(SessionError::InvalidSessionTransition);
        }
        turn.status = AgentTurnStatus::Running;
        turn.phase = AgentTurnPhase::Dispatching;
        turn.revision += 1;
        Ok(turn.clone())
    }

    pub(super) fn mark_turn_dispatched_internal(
        &mut self,
        turn_id: &TurnId,
    ) -> Result<AgentTurn, SessionError> {
        let turn = self
            .turns
            .get_mut(turn_id)
            .ok_or_else(|| SessionError::TurnNotFound(turn_id.clone()))?;
        if !matches!(
            turn.status,
            AgentTurnStatus::Running | AgentTurnStatus::Cancelling
        ) || !matches!(
            turn.phase,
            AgentTurnPhase::Dispatching | AgentTurnPhase::Dispatched
        ) {
            return Err(SessionError::InvalidSessionTransition);
        }
        if turn.phase != AgentTurnPhase::Dispatched {
            turn.phase = AgentTurnPhase::Dispatched;
            if let Some(queue) = self.message_queues.get_mut(&turn.session_id) {
                queue.observe_prompt(turn_id, PromptDelivery::Admitted);
            }
            turn.revision += 1;
        }
        Ok(turn.clone())
    }

    pub(super) fn mark_turn_streaming_internal(
        &mut self,
        turn_id: &TurnId,
    ) -> Result<AgentTurn, SessionError> {
        let turn = self
            .turns
            .get_mut(turn_id)
            .ok_or_else(|| SessionError::TurnNotFound(turn_id.clone()))?;
        if !matches!(
            turn.status,
            AgentTurnStatus::Running | AgentTurnStatus::Cancelling
        ) || !matches!(
            turn.phase,
            AgentTurnPhase::Dispatched | AgentTurnPhase::Streaming
        ) {
            return Err(SessionError::InvalidSessionTransition);
        }
        if turn.phase != AgentTurnPhase::Streaming {
            turn.phase = AgentTurnPhase::Streaming;
            turn.revision += 1;
        }
        Ok(turn.clone())
    }

    pub(super) fn mark_turn_settling_internal(
        &mut self,
        turn_id: &TurnId,
    ) -> Result<AgentTurn, SessionError> {
        let turn = self
            .turns
            .get_mut(turn_id)
            .ok_or_else(|| SessionError::TurnNotFound(turn_id.clone()))?;
        if !matches!(
            turn.status,
            AgentTurnStatus::Running | AgentTurnStatus::Cancelling
        ) || !matches!(
            turn.phase,
            AgentTurnPhase::Dispatched | AgentTurnPhase::Streaming | AgentTurnPhase::Settling
        ) {
            return Err(SessionError::InvalidSessionTransition);
        }
        if turn.phase != AgentTurnPhase::Settling {
            turn.phase = AgentTurnPhase::Settling;
            turn.revision += 1;
        }
        Ok(turn.clone())
    }

    pub(super) fn mark_turn_cancelling_internal(
        &mut self,
        turn_id: &TurnId,
    ) -> Result<AgentTurn, SessionError> {
        let turn = self
            .turns
            .get_mut(turn_id)
            .ok_or_else(|| SessionError::TurnNotFound(turn_id.clone()))?;
        if turn.status == AgentTurnStatus::Cancelling || turn.status.is_terminal() {
            return Ok(turn.clone());
        }
        if !matches!(
            turn.status,
            AgentTurnStatus::Starting | AgentTurnStatus::Running
        ) {
            return Err(SessionError::InvalidSessionTransition);
        }
        let queue = self
            .message_queues
            .entry(turn.session_id.clone())
            .or_default();
        queue.suspend_unadmitted();
        queue.paused = true;
        queue.pause_reason = Some(QueuePauseReason::Interrupted);
        turn.status = AgentTurnStatus::Cancelling;
        turn.revision += 1;
        Ok(turn.clone())
    }

    pub(super) fn finish_turn_internal(
        &mut self,
        turn_id: &TurnId,
        status: AgentTurnStatus,
        provider_turn_id: Option<String>,
        error: Option<String>,
        finished_at_ms: u64,
    ) -> Result<AgentTurn, SessionError> {
        if !status.is_terminal() {
            return Err(SessionError::InvalidSessionTransition);
        }
        let turn = self
            .turns
            .get_mut(turn_id)
            .ok_or_else(|| SessionError::TurnNotFound(turn_id.clone()))?;
        if turn.status.is_terminal() {
            let result = turn.clone();
            self.record_managed_child_result(&result.session_id, turn_id)?;
            return Ok(result);
        }
        let status =
            if turn.status == AgentTurnStatus::Cancelling && status == AgentTurnStatus::Completed {
                AgentTurnStatus::Interrupted
            } else {
                status
            };
        if status == AgentTurnStatus::Interrupted && turn.status != AgentTurnStatus::Cancelling {
            let queue = self
                .message_queues
                .entry(turn.session_id.clone())
                .or_default();
            queue.suspend_unadmitted();
            queue.paused = true;
            if queue.pause_reason != Some(QueuePauseReason::Interrupted) {
                queue.pause_reason = Some(QueuePauseReason::Interrupted);
            }
        }
        if turn.phase == AgentTurnPhase::Accepted
            && status != AgentTurnStatus::Completed
            && let Some(queue) = self.message_queues.get_mut(&turn.session_id)
        {
            queue.observe_prompt(turn_id, PromptDelivery::NotSent);
        }
        let delivery_state = if status != AgentTurnStatus::Completed
            && matches!(
                turn.phase,
                AgentTurnPhase::Accepted | AgentTurnPhase::Dispatching
            ) {
            ParentDeliveryState::Pending
        } else {
            ParentDeliveryState::Settled
        };
        turn.status = status;
        turn.phase = AgentTurnPhase::Terminal;
        turn.outcome = Some(match status {
            AgentTurnStatus::Completed => AgentTurnOutcome::Completed,
            AgentTurnStatus::Failed => AgentTurnOutcome::Failed,
            AgentTurnStatus::Interrupted => AgentTurnOutcome::Interrupted,
            AgentTurnStatus::Starting | AgentTurnStatus::Running | AgentTurnStatus::Cancelling => {
                return Err(SessionError::InvalidSessionTransition);
            }
        });
        turn.provider_turn_id = provider_turn_id;
        turn.error = error;
        turn.finished_at_ms = Some(finished_at_ms);
        turn.revision += 1;
        let result = turn.clone();
        self.scrub_terminal_queue_input(turn_id);
        self.settle_turn_inputs(&result.session_id, turn_id, delivery_state);
        self.record_managed_child_result(&result.session_id, turn_id)?;
        Ok(result)
    }

    fn settle_turn_inputs(
        &mut self,
        session_id: &SessionId,
        turn_id: &TurnId,
        state: ParentDeliveryState,
    ) {
        let queue = self.message_queues.get(session_id);
        let awaits_steering_receipt = |fact_id: &str| {
            queue.is_some_and(|queue| {
                queue.messages.iter().any(|message| {
                    message.turn_id.as_str() == fact_id
                        && matches!(
                            message.state,
                            QueueMessageState::Steering | QueueMessageState::Uncertain
                        )
                })
            })
        };
        for message in self
            .pending_delegated_messages
            .values_mut()
            .filter(|message| {
                message.claimed_by_turn_id.as_ref() == Some(turn_id)
                    && !awaits_steering_receipt(&message.fact_id)
            })
        {
            match state {
                ParentDeliveryState::Pending => message.claimed_by_turn_id = None,
                ParentDeliveryState::Settled => message.content = None,
                ParentDeliveryState::Uncertain => {}
            }
        }
        for delivery in self
            .pending_parent_deliveries
            .values_mut()
            .filter(|delivery| {
                delivery
                    .claimed_by_turn_id
                    .as_ref()
                    .unwrap_or(&delivery.continuation_turn_id)
                    == turn_id
                    && !awaits_steering_receipt(&delivery.result_fact_id)
            })
        {
            delivery.state = state;
            match state {
                ParentDeliveryState::Pending => delivery.claimed_by_turn_id = None,
                ParentDeliveryState::Settled => delivery.content = None,
                ParentDeliveryState::Uncertain => {}
            }
        }
    }

    pub(super) fn finish_turn_unknown_internal(
        &mut self,
        turn_id: &TurnId,
        error: String,
        finished_at_ms: u64,
    ) -> Result<AgentTurn, SessionError> {
        let current = self
            .turns
            .get(turn_id)
            .ok_or_else(|| SessionError::TurnNotFound(turn_id.clone()))?;
        if current.status.is_terminal() {
            let result = current.clone();
            self.record_managed_child_result(&result.session_id, turn_id)?;
            return Ok(result);
        }
        let turn = self
            .turns
            .get_mut(turn_id)
            .expect("non-terminal Turn still exists");
        turn.status = AgentTurnStatus::Interrupted;
        turn.phase = AgentTurnPhase::Terminal;
        turn.outcome = Some(AgentTurnOutcome::Unknown);
        let queue = self
            .message_queues
            .entry(turn.session_id.clone())
            .or_default();
        queue.suspend_unadmitted();
        queue.paused = true;
        queue.pause_reason = Some(QueuePauseReason::Uncertain);
        turn.error = Some(error);
        turn.finished_at_ms = Some(finished_at_ms);
        turn.revision += 1;
        let result = turn.clone();
        self.settle_turn_inputs(&result.session_id, turn_id, ParentDeliveryState::Uncertain);
        self.record_managed_child_result(&result.session_id, turn_id)?;
        Ok(result)
    }

    pub(super) fn finish_turn_not_dispatched_internal(
        &mut self,
        turn_id: &TurnId,
        error: String,
        finished_at_ms: u64,
    ) -> Result<AgentTurn, SessionError> {
        let current = self
            .turns
            .get(turn_id)
            .ok_or_else(|| SessionError::TurnNotFound(turn_id.clone()))?;
        if current.status.is_terminal() {
            let result = current.clone();
            self.record_managed_child_result(&result.session_id, turn_id)?;
            return Ok(result);
        }
        if matches!(
            current.phase,
            AgentTurnPhase::Dispatched | AgentTurnPhase::Streaming | AgentTurnPhase::Settling
        ) {
            return self.finish_turn_unknown_internal(turn_id, error, finished_at_ms);
        }
        if let Some(queue) = self.message_queues.get_mut(&current.session_id) {
            queue.observe_prompt(turn_id, PromptDelivery::NotSent);
        }
        self.finish_turn_internal(
            turn_id,
            AgentTurnStatus::Failed,
            None,
            Some(error),
            finished_at_ms,
        )
    }

    pub fn turns_for_session(&self, session_id: &SessionId) -> Vec<AgentTurn> {
        self.turns
            .values()
            .filter(|turn| &turn.session_id == session_id)
            .cloned()
            .collect()
    }

    pub fn nonterminal_turn_ids(&self) -> Vec<TurnId> {
        self.turns
            .values()
            .filter(|turn| !turn.status.is_terminal())
            .map(|turn| turn.id.clone())
            .collect()
    }

    pub fn active_turn_for_session(&self, session_id: &SessionId) -> Option<AgentTurn> {
        self.turns
            .values()
            .find(|turn| &turn.session_id == session_id && !turn.status.is_terminal())
            .cloned()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(super) fn reconcile_interrupted_turns_internal(&mut self, finished_at_ms: u64) -> usize {
        let active_turn_ids = self
            .turns
            .values()
            .filter(|turn| !turn.status.is_terminal())
            .map(|turn| turn.id.clone())
            .collect::<Vec<_>>();
        for turn_id in &active_turn_ids {
            self.reconcile_turn_after_host_loss_internal(turn_id, finished_at_ms)
                .expect("active Turn still exists");
        }
        active_turn_ids.len()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(super) fn reconcile_turn_after_host_loss_internal(
        &mut self,
        turn_id: &TurnId,
        finished_at_ms: u64,
    ) -> Result<AgentTurn, SessionError> {
        self.reconcile_turn_after_host_loss_with_error_internal(turn_id, None, finished_at_ms)
    }

    pub(super) fn reconcile_turn_after_host_loss_with_error_internal(
        &mut self,
        turn_id: &TurnId,
        diagnostic: Option<String>,
        finished_at_ms: u64,
    ) -> Result<AgentTurn, SessionError> {
        let current = self
            .turns
            .get(turn_id)
            .ok_or_else(|| SessionError::TurnNotFound(turn_id.clone()))?;
        if current.status.is_terminal() {
            return Ok(current.clone());
        }
        let delivery_state = if current.phase == AgentTurnPhase::Accepted {
            ParentDeliveryState::Pending
        } else {
            ParentDeliveryState::Uncertain
        };
        let dispatched = delivery_state != ParentDeliveryState::Pending;
        if let Some(queue) = self.message_queues.get_mut(&current.session_id) {
            queue.observe_prompt(
                turn_id,
                if dispatched {
                    PromptDelivery::Unknown
                } else {
                    PromptDelivery::NotSent
                },
            );
        }
        let turn = self
            .turns
            .get_mut(turn_id)
            .expect("non-terminal Turn still exists");
        turn.status = if dispatched {
            AgentTurnStatus::Interrupted
        } else {
            AgentTurnStatus::Failed
        };
        turn.phase = AgentTurnPhase::Terminal;
        turn.outcome = Some(if dispatched {
            AgentTurnOutcome::Unknown
        } else {
            AgentTurnOutcome::Failed
        });
        turn.finished_at_ms = Some(finished_at_ms);
        turn.error = Some(diagnostic.unwrap_or_else(|| {
            if dispatched {
                "Agent Host ended after dispatch; the Provider outcome is unknown".to_string()
            } else {
                "Agent Host ended before Provider dispatch".to_string()
            }
        }));
        turn.revision += 1;
        let result = turn.clone();
        if !dispatched {
            self.scrub_terminal_queue_input(turn_id);
        }
        self.settle_turn_inputs(&result.session_id, turn_id, delivery_state);
        self.record_managed_child_result(&result.session_id, turn_id)?;
        Ok(result)
    }
}
