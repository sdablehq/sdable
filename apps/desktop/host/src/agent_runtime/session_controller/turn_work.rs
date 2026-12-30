use super::*;

pub(crate) struct SessionTurnWorkGuard {
    controller: Arc<SessionController>,
    session_id: String,
    worker: Option<Arc<AtomicUsize>>,
}

impl Drop for SessionTurnWorkGuard {
    fn drop(&mut self) {
        self.controller.runtime.end_turn(&self.session_id);
        if let Some(worker) = &self.worker {
            worker.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

impl SessionTurnWorkGuard {
    pub(crate) fn run_turn_with_rework<F>(
        self,
        adapter: &str,
        request: AgentTurnRequest<'_, impl AcpPrompt>,
        rework: Option<ReworkPrompt>,
        on_delta: F,
    ) -> Result<AgentTurnOutput, agents::AgentTurnFailure>
    where
        F: FnMut(crate::AgentMessageUpdatePayload),
    {
        self.controller
            .run_turn(&self.session_id, adapter, request, rework, on_delta)
    }
}

impl SessionController {
    pub(crate) fn begin_session_use(
        self: &Arc<Self>,
        session_id: &str,
    ) -> Result<SessionTurnWorkGuard, ErrorInput> {
        loop {
            self.wait_for_idle_release(session_id, false)?;
            if self
                .runtime
                .try_begin_session_use(session_id, || self.idle_close_pending(session_id))?
            {
                return Ok(SessionTurnWorkGuard {
                    controller: Arc::clone(self),
                    session_id: session_id.to_owned(),
                    worker: None,
                });
            }
        }
    }

    pub(crate) fn begin_turn_work(
        self: &Arc<Self>,
        session_id: &str,
    ) -> Result<SessionTurnWorkGuard, ErrorInput> {
        let turns = self
            .active_turns
            .lock()
            .map_err(|_| "active turn lock poisoned")?;
        let worker = turns
            .values()
            .find(|turn| turn.session_id.as_str() == session_id)
            .map(|turn| Arc::clone(&turn.worker_count))
            .ok_or("Session has no admitted live Turn for its worker")?;
        worker.fetch_add(1, Ordering::SeqCst);
        if let Err(error) = self.runtime.begin_turn(session_id) {
            worker.fetch_sub(1, Ordering::SeqCst);
            return Err(error);
        }
        Ok(SessionTurnWorkGuard {
            controller: Arc::clone(self),
            session_id: session_id.to_owned(),
            worker: Some(worker),
        })
    }

    pub(in crate::agent_runtime) fn bind_opened_provider_session(
        &self,
        session_id: &str,
        provider_id: &str,
        cwd: &Path,
    ) -> Result<(), ErrorInput> {
        let owner = self
            .active_turns
            .lock()
            .map_err(|_| "Session Controller turn lock poisoned")?
            .values()
            .find(|turn| turn.session_id.as_str() == session_id)
            .cloned()
            .ok_or_else(|| "Agent session has no active Turn identity claim")?;
        let turn_id = owner.turn_id;
        let id = SessionId::from(session_id.to_string());
        let workspace = cwd.to_string_lossy().into_owned();
        let mut new_session = false;
        self.mutate_turn_continuation(&owner.project_id, &turn_id, &owner.continuation, |store| {
            let session = store
                .session(&id)
                .ok_or_else(|| sdable_core::session::SessionError::SessionNotFound(id.clone()))?;
            let turn = store
                .turn(&turn_id)
                .ok_or_else(|| sdable_core::session::SessionError::TurnNotFound(turn_id.clone()))?;
            if turn.session_id != id || turn.status.is_terminal() {
                return Err(sdable_core::session::SessionError::InvalidSessionTransition);
            }
            if session
                .provider_session_id
                .as_deref()
                .is_some_and(|existing| existing != provider_id)
                || session
                    .provider_workspace
                    .as_deref()
                    .is_some_and(|existing| existing != workspace)
            {
                return Err(sdable_core::session::SessionError::InvalidSessionTransition);
            }
            new_session = session.provider_session_id.is_none();
            store
                .record_provider_session(&id, provider_id.to_owned(), workspace.clone())
                .map(|_| ())
        })?;
        self.history
            .bind_live(session_id, provider_id, &workspace, new_session)
    }

    pub(in crate::agent_runtime) fn current_steering_target(
        &self,
        id: &SessionId,
    ) -> Result<Option<(sdable_core::session::TurnId, String, Arc<AtomicBool>)>, ErrorInput> {
        Ok(self
            .active_turns
            .lock()
            .map_err(|_| "Session Controller turn lock poisoned")?
            .values()
            .find(|turn| &turn.session_id == id)
            .map(|turn| {
                (
                    turn.turn_id.clone(),
                    turn.adapter.clone(),
                    Arc::clone(&turn.cancel.revoked),
                )
            }))
    }

    pub(in crate::agent_runtime) fn mark_session_turn_dispatched(
        &self,
        session_id: &str,
    ) -> Result<(), ErrorInput> {
        let owner = self
            .active_turns
            .lock()
            .map_err(|_| "Session Controller turn lock poisoned")?
            .values()
            .find(|turn| turn.session_id.as_str() == session_id)
            .cloned()
            .ok_or_else(|| "Agent session has no active Turn dispatch claim")?;
        let turn_id = owner.turn_id;
        let mut change_id = None;
        self.mutate_turn_continuation(&owner.project_id, &turn_id, &owner.continuation, |store| {
            let id = SessionId::from(session_id.to_string());
            let session = store
                .session(&id)
                .ok_or_else(|| sdable_core::session::SessionError::SessionNotFound(id.clone()))?;
            if session.status != sdable_core::session::SessionStatus::Connected
                || session.last_error.is_some()
            {
                store.record_connection(
                    &id,
                    format!("provider-session-connected:{}", turn_id.as_str()),
                    session.revision,
                    sdable_core::session::SessionStatus::Connected,
                    None,
                )?;
            }
            change_id = session.change_id().cloned();
            self.turn_authority
                .apply(
                    store,
                    TurnLifecycleCommand::Dispatched {
                        turn_id: turn_id.clone(),
                    },
                )
                .map(|_| ())
        })?;
        self.state_notifications.publish(
            crate::control_plane::session_realtime::SessionStateChange::steering(
                owner.project_id,
                SessionId::from(session_id.to_owned()),
                change_id,
            ),
        );
        crate::runtime_log::agent_timing::phase(
            "promptSent",
            session_id,
            Some(turn_id.as_str()),
            serde_json::json!({}),
        );
        Ok(())
    }

    fn run_turn<F>(
        &self,
        session_id: &str,
        adapter: &str,
        request: AgentTurnRequest<'_, impl AcpPrompt>,
        rework: Option<ReworkPrompt>,
        mut on_delta: F,
    ) -> Result<AgentTurnOutput, agents::AgentTurnFailure>
    where
        F: FnMut(crate::AgentMessageUpdatePayload),
    {
        use sdable_core::session::PromptDelivery;
        let owner = self
            .active_turns
            .lock()
            .map_err(|_| ErrorInput::message("Session Controller turn lock poisoned"))?
            .values()
            .find(|turn| turn.session_id.as_str() == session_id)
            .cloned()
            .ok_or("Native worker has no admitted Core dispatch")?;
        let core_turn_id = &owner.turn_id;
        let mut forwarded = false;
        let mut checkpoint_error = None;
        let result = self.runtime.run_turn_bound(
            session_id,
            adapter,
            request,
            rework,
            |provider_id, cwd| self.bind_opened_provider_session(session_id, provider_id, cwd),
            || {
                forwarded = true;
                self.mark_session_turn_dispatched(session_id)
            },
            |snapshot, effect| {
                if let Some(usage) = effect.usage {
                    crate::runtime_log::host_diagnostics::record_observation(
                        "acpUsage",
                        json!({
                            "sessionId": session_id, "turnId": core_turn_id, "scope": "session",
                            "source": "live", "usage": usage,
                        }),
                    );
                    return;
                }
                if checkpoint_error.is_none() {
                    match self.update_stream(session_id, snapshot, effect) {
                        Err(error) => checkpoint_error = Some(error),
                        Ok(Some(update)) => on_delta(update),
                        Ok(None) => {}
                    }
                }
            },
        );
        if let Ok(output) = &result
            && (output.provider_duration_ms.is_some()
                || output.parts.iter().any(|part| {
                    part.activity_kind.is_some()
                        && part.provider_turn_id.is_some()
                        && part.provider_item_id.is_some()
                })
                || !output.provider_turns.is_empty()
                || !output.native_tool_bindings.is_empty()
                || !output.tool_invocation_bindings.is_empty())
        {
            let observation = (|| {
                self.record_native_observation(
                    session_id,
                    core_turn_id.as_str(),
                    output
                        .provider_session_id
                        .as_deref()
                        .ok_or("Native output omitted its Provider Session")?,
                    &output.provider_turns,
                    &output.native_tool_bindings,
                    &output.parts,
                    &output.tool_invocation_bindings,
                    output.provider_duration_ms,
                )
            })();
            if let Err(error) = observation {
                retain_checkpoint_error(&mut checkpoint_error, error);
            }
        }
        // Capture the driver's conclusion before checkpoint/settlement errors can
        // obscure it. The original Turn owns this evidence even after a Stop.
        let delivery = match &result {
            Ok(output) if output.stopped_before_dispatch => PromptDelivery::NotSent,
            Ok(output) if !output.interrupted => PromptDelivery::Accepted,
            Ok(_) => PromptDelivery::Unknown,
            Err(failure) => failure.prompt_delivery.unwrap_or_else(|| {
                if !forwarded && !failure.outcome_unknown {
                    PromptDelivery::NotSent
                } else {
                    PromptDelivery::Unknown
                }
            }),
        };
        if let Err(error) = self.mutate_turn_continuation(
            &owner.project_id,
            core_turn_id,
            &owner.continuation,
            |store| {
                self.turn_authority
                    .apply(
                        store,
                        TurnLifecycleCommand::PromptReceipt {
                            turn_id: core_turn_id.clone(),
                            delivery,
                        },
                    )
                    .map(|_| ())
            },
        ) {
            retain_checkpoint_error(&mut checkpoint_error, error);
        }
        finish_observed_turn(result, checkpoint_error)
    }
}

fn retain_checkpoint_error(checkpoint: &mut Option<ErrorInput>, error: ErrorInput) {
    *checkpoint = Some(match checkpoint.take() {
        None => error,
        Some(primary) => {
            let mut primary =
                sdable_core::error::ErrorScope::named("agentTransportFailed").capture(primary);
            primary.handling_failed(
                sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(error),
            );
            primary.into()
        }
    });
}

fn finish_observed_turn(
    result: Result<AgentTurnOutput, agents::AgentTurnFailure>,
    checkpoint_error: Option<ErrorInput>,
) -> Result<AgentTurnOutput, agents::AgentTurnFailure> {
    match (result, checkpoint_error) {
        (Ok(_), Some(error)) => Err(error.into()),
        (result @ Ok(_), None) => result,
        (Err(error), None) => Err(error),
        (Err(primary), Some(error)) => Err(primary.with_handling_error(error)),
    }
}

#[cfg(test)]
#[path = "turn_observation_tests.rs"]
mod tests;
