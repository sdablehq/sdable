use super::*;
use sdable_core::session::{
    AgentTurn, AgentTurnStatus, SessionCorrectionTarget, SessionEvent, SessionEventKind,
    SessionMessagePart, SessionMessageSource, TurnAnchorCommand, TurnLifecycleCommand,
};

#[derive(Debug, Clone)]
pub(crate) struct TurnCorrectionSettlement {
    pub target: SessionCorrectionTarget,
    pub user_event_id: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub(crate) struct TurnOutputSettlement {
    pub assistant_event_id: String,
    pub assistant_message: String,
    pub parts: Vec<SessionMessagePart>,
    pub provider_turn_id: Option<String>,
    pub provider_turns: Vec<sdable_core::session::SessionProviderTurn>,
    pub correction: Option<TurnCorrectionSettlement>,
}

#[derive(Debug, Clone)]
pub(crate) struct TurnFailureSettlement {
    pub assistant_event_id: String,
    pub diagnostic: String,
    pub correction: Option<TurnCorrectionSettlement>,
}

#[derive(Debug, Clone)]
pub(crate) enum SessionTurnSettlement {
    Completed(TurnOutputSettlement),
    Interrupted(TurnOutputSettlement),
    Failed(TurnFailureSettlement),
    Unknown(TurnFailureSettlement),
}

impl SessionTurnGuard {
    pub(crate) fn settle(
        &mut self,
        settlement: SessionTurnSettlement,
    ) -> Result<AgentTurn, ErrorInput> {
        match settlement {
            SessionTurnSettlement::Completed(output) => {
                self.settle_output(output, AgentTurnStatus::Completed)
            }
            SessionTurnSettlement::Interrupted(output) => {
                self.settle_output(output, AgentTurnStatus::Interrupted)
            }
            SessionTurnSettlement::Failed(failure) => self.settle_failure(failure, false),
            SessionTurnSettlement::Unknown(failure) => self.settle_failure(failure, true),
        }
    }

    fn settle_output(
        &mut self,
        output: TurnOutputSettlement,
        status: AgentTurnStatus,
    ) -> Result<AgentTurn, ErrorInput> {
        let correction_cache = output.correction.as_ref().map(|correction| {
            (
                output.assistant_event_id.clone(),
                correction.target.user_event.event_id.clone(),
                correction.target.assistant_event.event_id.clone(),
            )
        });
        let correction_user = output.correction.as_ref().map(corrected_user_event);
        let anchor = output_anchor(&output, status == AgentTurnStatus::Interrupted);
        let command = match status {
            AgentTurnStatus::Completed => TurnLifecycleCommand::Completed {
                turn_id: self.turn_id.clone(),
                provider_turn_id: output.provider_turn_id.clone(),
                finished_at_ms: now_ms(),
                anchor,
            },
            AgentTurnStatus::Interrupted => TurnLifecycleCommand::Interrupted {
                turn_id: self.turn_id.clone(),
                provider_turn_id: output.provider_turn_id.clone(),
                diagnostic: None,
                finished_at_ms: now_ms(),
                anchor,
            },
            _ => return Err("Unsupported successful Turn settlement".into()),
        };
        let result = self.controller.with_scope_continuation_owned(
            &self.project_id,
            &sdable_core::session::SessionReadScope::Family(SessionId::from(
                self.session_id.clone(),
            )),
            &self.continuation,
            |store| {
                let mut next = store.clone();
                let current = next
                    .turn(&self.turn_id)
                    .ok_or_else(|| ErrorInput::message("Agent Turn disappeared"))?;
                if current.status.is_terminal() {
                    return Ok((current, false));
                }
                let durable = self
                    .controller
                    .turn_authority
                    .apply(&mut next, command)
                    .map_err(ErrorInput::source)?;
                let interrupted = durable.status == AgentTurnStatus::Interrupted;
                if output.correction.is_none() {
                    let mut event = visible_output(&output, interrupted);
                    event.provider_duration_ms = durable.provider_duration_ms;
                    next.stage_visible_message(
                        &durable.session_id,
                        sdable_core::session::HistoryEntry::new(event),
                    )?;
                }
                store.persist(next)?;
                self.controller.set_final_history_assistant(
                    &self.session_id,
                    &output.assistant_event_id,
                    output.assistant_message,
                    output.parts,
                )?;
                self.controller.finish_history_assistant(
                    &self.session_id,
                    &output.assistant_event_id,
                    interrupted,
                    output.provider_turn_id,
                )?;
                Ok((durable, true))
            },
        );
        let (durable, settled_now) = match result {
            Ok(result) => result,
            Err(error) => {
                let error = error
                    .context("Agent completed, but terminal settlement could not be committed");
                let summary = error.as_error().to_string();
                let mut failures = vec![error];
                if let Err(mark) = self.mark_unknown(summary) {
                    failures.push(mark.context("Could not record the unknown terminal state"));
                }
                return Err(ErrorInput::combined(
                    "Agent completed, but terminal handling encountered errors",
                    failures,
                ));
            }
        };
        self.mark_terminal_persisted();
        if settled_now
            && let Some((assistant_id, old_user_id, old_assistant_id)) = correction_cache
            && let Some(corrected_user) = correction_user
        {
            self.controller.replace_corrected_history_turn(
                &self.session_id,
                &old_user_id,
                &old_assistant_id,
                corrected_user,
                &assistant_id,
            )?;
        }
        Ok(durable)
    }

    fn settle_failure(
        &mut self,
        failure: TurnFailureSettlement,
        unknown: bool,
    ) -> Result<AgentTurn, ErrorInput> {
        let correction_cache = failure.correction.as_ref().map(|correction| {
            (
                correction.target.user_event.event_id.clone(),
                correction.target.assistant_event.event_id.clone(),
            )
        });
        let correction_user = failure.correction.as_ref().map(corrected_user_event);
        let result = self.controller.with_scope_continuation_owned(
            &self.project_id,
            &sdable_core::session::SessionReadScope::Family(SessionId::from(
                self.session_id.clone(),
            )),
            &self.continuation,
            |store| {
                let mut next = store.clone();
                let current = next
                    .turn(&self.turn_id)
                    .ok_or_else(|| ErrorInput::message("Agent Turn disappeared"))?;
                if current.status.is_terminal() {
                    return Ok((current, false, false));
                }
                let partial = self
                    .controller
                    .history
                    .cached_event(&self.session_id, &failure.assistant_event_id)?
                    .filter(|event| !event.content.is_empty() || !event.parts.is_empty());
                let had_partial = partial.is_some();
                if failure.correction.is_none()
                    && let Some(mut event) = partial.clone()
                {
                    history::settle_parts(&mut event, true);
                    next.stage_visible_message(
                        &current.session_id,
                        sdable_core::session::HistoryEntry::new(event),
                    )?;
                }
                let anchor = partial.and_then(|partial| {
                    failure
                        .correction
                        .as_ref()
                        .map(|correction| TurnAnchorCommand::Correct {
                            expected_user_event_id: correction.target.user_event.event_id.clone(),
                            corrected_user: corrected_user_event(correction),
                            corrected_assistant: partial_assistant_event(
                                partial,
                                correction,
                                failure.diagnostic.clone(),
                            ),
                        })
                        .or(Some(TurnAnchorCommand::SettleAssistant {
                            interrupted: true,
                            provider_turn_id: None,
                            replaces_event_id: None,
                        }))
                });
                let command = if unknown {
                    TurnLifecycleCommand::Unknown {
                        turn_id: self.turn_id.clone(),
                        diagnostic: failure.diagnostic.clone(),
                        finished_at_ms: now_ms(),
                        anchor,
                    }
                } else {
                    TurnLifecycleCommand::Failed {
                        turn_id: self.turn_id.clone(),
                        diagnostic: failure.diagnostic.clone(),
                        finished_at_ms: now_ms(),
                        anchor,
                    }
                };
                let durable = self
                    .controller
                    .turn_authority
                    .apply(&mut next, command)
                    .map_err(ErrorInput::source)?;
                store.persist(next)?;
                self.controller.finish_history_assistant(
                    &self.session_id,
                    &failure.assistant_event_id,
                    true,
                    None,
                )?;
                Ok((durable, had_partial, true))
            },
        );
        let (durable, had_partial, settled_now) = match result {
            Ok(result) => result,
            Err(settlement_error) => {
                let mut failures = vec![
                    ErrorInput::message(failure.diagnostic.clone())
                        .context("Agent failure was observed"),
                    settlement_error.context("Agent failure settlement encountered an error"),
                ];
                if let Err(mark) = self.mark_unknown(format!(
                    "Agent failure was observed, but terminal settlement did not complete: {}",
                    failure.diagnostic
                )) {
                    failures.push(mark.context(
                        "Could not record the unknown terminal state after settlement failed",
                    ));
                }
                return Err(ErrorInput::combined(
                    "Agent failure and terminal handling both encountered errors",
                    failures,
                ));
            }
        };
        self.mark_terminal_persisted();
        if settled_now
            && had_partial
            && let Some((old_user_id, old_assistant_id)) = correction_cache
            && let Some(corrected_user) = correction_user
        {
            self.controller.replace_corrected_history_turn(
                &self.session_id,
                &old_user_id,
                &old_assistant_id,
                corrected_user,
                &failure.assistant_event_id,
            )?;
        }
        Ok(durable)
    }

    pub(crate) fn settle_host_loss(
        &mut self,
        reason: Option<String>,
    ) -> Result<AgentTurn, ErrorInput> {
        let pause_queue = reason.is_none();
        let command = match reason {
            Some(reason) if self.dispatch_started.load(Ordering::SeqCst) => {
                TurnLifecycleCommand::Unknown {
                    turn_id: self.turn_id.clone(),
                    diagnostic: reason,
                    finished_at_ms: now_ms(),
                    anchor: None,
                }
            }
            Some(reason) => TurnLifecycleCommand::NotDispatched {
                turn_id: self.turn_id.clone(),
                diagnostic: reason,
                finished_at_ms: now_ms(),
            },
            None => TurnLifecycleCommand::HostLossRecovery {
                turn_id: self.turn_id.clone(),
                diagnostic: None,
                finished_at_ms: now_ms(),
            },
        };
        let session = SessionId::from(self.session_id.clone());
        self.controller.with_scope_continuation_owned(
            &self.project_id,
            &sdable_core::session::SessionReadScope::Family(session.clone()),
            &self.continuation,
            |store| {
                let mut next = store.clone();
                let current = next
                    .turn(&self.turn_id)
                    .ok_or_else(|| ErrorInput::message("Agent Turn disappeared"))?;
                if current.status.is_terminal() {
                    return Ok(current);
                }
                if pause_queue {
                    next.pause_message_queue(&session, None);
                }
                let turn = self
                    .controller
                    .turn_authority
                    .apply(&mut next, command)
                    .map_err(ErrorInput::source)?;
                store.persist(next)?;
                Ok(turn)
            },
        )
    }

    // Resolve Stop and the start of dispatch under the same session write lock.
    // A stop that won this race has no provider side effects to reconcile.
    pub(crate) fn start_or_interrupt(
        &mut self,
        assistant_event_id: &str,
    ) -> Result<Option<AgentTurn>, ErrorInput> {
        let started = self.apply_command_when(|store| {
            if store.turn(&self.turn_id).is_some_and(|turn| {
                turn.status == AgentTurnStatus::Cancelling
                    && turn.phase == sdable_core::session::AgentTurnPhase::Accepted
            }) {
                return None;
            }
            Some(TurnLifecycleCommand::Running {
                turn_id: self.turn_id.clone(),
            })
        })?;
        if started.is_some() {
            return Ok(None);
        }
        self.interrupt_before_dispatch(assistant_event_id).map(Some)
    }

    pub(crate) fn settle_if_stopped_before_dispatch(
        &mut self,
        result: &Result<AgentTurnOutput, agents::AgentTurnFailure>,
        assistant_event_id: &str,
    ) -> Result<Option<AgentTurn>, ErrorInput> {
        if !result
            .as_ref()
            .is_ok_and(|turn| turn.stopped_before_dispatch)
        {
            return Ok(None);
        }
        self.interrupt_before_dispatch(assistant_event_id).map(Some)
    }

    fn interrupt_before_dispatch(
        &mut self,
        assistant_event_id: &str,
    ) -> Result<AgentTurn, ErrorInput> {
        self.settle(SessionTurnSettlement::Interrupted(TurnOutputSettlement {
            assistant_event_id: assistant_event_id.to_string(),
            assistant_message: String::new(),
            parts: Vec::new(),
            provider_turn_id: None,
            provider_turns: Vec::new(),
            correction: None,
        }))
    }

    pub(super) fn apply_command(
        &self,
        command: TurnLifecycleCommand,
    ) -> Result<AgentTurn, ErrorInput> {
        self.apply_command_when(|_| Some(command))?
            .ok_or_else(|| "Turn command was not applied".into())
    }

    fn apply_command_when(
        &self,
        choose: impl FnOnce(&sdable_core::session::SessionStore) -> Option<TurnLifecycleCommand>,
    ) -> Result<Option<AgentTurn>, ErrorInput> {
        self.controller.with_scope_continuation_owned(
            &self.project_id,
            &sdable_core::session::SessionReadScope::Family(SessionId::from(
                self.session_id.clone(),
            )),
            &self.continuation,
            |store| {
                let Some(command) = choose(store) else {
                    return Ok(None);
                };
                let mut next = store.clone();
                let turn = self
                    .controller
                    .turn_authority
                    .apply(&mut next, command)
                    .map_err(ErrorInput::source)?;
                store.persist(next)?;
                Ok(Some(turn))
            },
        )
    }

    pub(crate) fn mark_unknown_command(&mut self, error: String) -> Result<(), ErrorInput> {
        let turn = self.apply_command(TurnLifecycleCommand::Unknown {
            turn_id: self.turn_id.clone(),
            diagnostic: error,
            finished_at_ms: now_ms(),
            anchor: None,
        })?;
        let _ = turn;
        self.terminal = true;
        Ok(())
    }

    pub(crate) fn mark_not_dispatched_command(&mut self, error: String) -> Result<(), ErrorInput> {
        let turn = self.apply_command(TurnLifecycleCommand::NotDispatched {
            turn_id: self.turn_id.clone(),
            diagnostic: error,
            finished_at_ms: now_ms(),
        })?;
        let _ = turn;
        self.terminal = true;
        Ok(())
    }

    pub(crate) fn settle_receipt(
        &self,
        changes: &crate::control_plane::change::ChangeController,
        action_id: &str,
    ) -> Result<Vec<sdable_core::action::ActionExecution>, ErrorInput> {
        self.controller.with_scope_continuation_owned(
            &self.project_id,
            &sdable_core::session::SessionReadScope::Family(SessionId::from(
                self.session_id.clone(),
            )),
            &self.continuation,
            |store| match changes.commit_owned_turn_receipt(self, store, action_id)? {
                Some(receipt) => store.adopt_receipt(receipt),
                None => Ok(Vec::new()),
            },
        )
    }
}

fn visible_output(output: &TurnOutputSettlement, interrupted: bool) -> SessionEvent {
    let mut event = SessionEvent {
        provider_duration_ms: None,
        images: Vec::new(),
        image_offsets: Vec::new(),
        source: None,
        event_id: output.assistant_event_id.clone(),
        sequence: output
            .correction
            .as_ref()
            .map_or(0, |correction| correction.target.assistant_event.sequence),
        kind: SessionEventKind::AssistantMessage,
        content: output.assistant_message.clone(),
        parts: output.parts.clone(),
        provider_turn_id: output.provider_turn_id.clone(),
        provider_turns: output.provider_turns.clone(),
        interrupted,
        replaces_event_id: output
            .correction
            .as_ref()
            .map(|c| c.target.assistant_event.event_id.clone()),
    };
    history::settle_parts(&mut event, interrupted);
    event
}

fn output_anchor(output: &TurnOutputSettlement, interrupted: bool) -> Option<TurnAnchorCommand> {
    output
        .correction
        .as_ref()
        .map(|correction| TurnAnchorCommand::Correct {
            expected_user_event_id: correction.target.user_event.event_id.clone(),
            corrected_user: corrected_user_event(correction),
            corrected_assistant: visible_output(output, interrupted),
        })
        .or(Some(TurnAnchorCommand::SettleAssistant {
            interrupted,
            provider_turn_id: output.provider_turn_id.clone(),
            replaces_event_id: None,
        }))
}

fn corrected_user_event(correction: &TurnCorrectionSettlement) -> SessionEvent {
    SessionEvent {
        provider_duration_ms: None,
        images: Vec::new(),
        image_offsets: Vec::new(),
        source: Some(SessionMessageSource::Composer),
        event_id: correction.user_event_id.clone(),
        sequence: correction.target.user_event.sequence,
        kind: SessionEventKind::UserMessage,
        content: correction.content.clone(),
        parts: Vec::new(),
        provider_turn_id: None,
        provider_turns: Vec::new(),
        interrupted: false,
        replaces_event_id: Some(correction.target.user_event.event_id.clone()),
    }
}

fn partial_assistant_event(
    mut event: SessionEvent,
    correction: &TurnCorrectionSettlement,
    diagnostic: String,
) -> SessionEvent {
    history::settle_parts(&mut event, true);
    event.replaces_event_id = Some(correction.target.assistant_event.event_id.clone());
    event.sequence = correction.target.assistant_event.sequence;
    if event.content.is_empty() {
        event.content = diagnostic;
    }
    event
}
