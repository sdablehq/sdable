use super::*;
use sdable_core::session::PromptDelivery;

impl AcpHost {
    pub(super) fn run_turn_with_identity_and_cancel_timeout<F, G, H>(
        &self,
        session_id: &str,
        request: AgentTurnRequest<'_, impl AcpPrompt>,
        material: Option<super::super::turn_material::TurnMaterial>,
        on_opened: &mut H,
        on_dispatched: &mut G,
        on_delta: &mut F,
        cancel_timeout: Duration,
    ) -> Result<AgentTurnOutput, agents::AgentTurnFailure>
    where
        F: FnMut(&AgentTurnSnapshot, AcpStreamUpdate),
        G: FnMut() -> Result<(), ErrorInput>,
        H: FnMut(&str, &Path) -> Result<(), ErrorInput>,
    {
        let (record, server, provider_session_recreated) =
            match self.open_turn_session(session_id, &request, on_opened) {
                Ok(opened) => opened,
                Err(error) => {
                    let failure = agents::AgentTurnFailure::from(error);
                    return Err(failure);
                }
            };
        if provider_session_recreated {
            return Err("ACP Provider Session was replaced instead of restored".into());
        }
        let prepared = record.material_receipt.prepare(material)?;
        let prompt: &dyn AcpPrompt = match &prepared {
            Some(material) => material.prompt.as_ref(),
            None => &request.prompt,
        };
        let content =
            prompt.content_blocks(self.config.provider, request.images, request.image_offsets)?;
        let (sender, receiver) = mpsc::channel();
        server
            .by_session
            .lock()
            .map_err(|_| {
                format!(
                    "{} ACP session routing lock poisoned",
                    self.config.display_name
                )
            })
            .map_err(ErrorInput::message)?
            .insert(record.provider_session_id.clone(), sender.clone());
        server.begin_steering_output_route(&record.provider_session_id)?;
        let (permission_failure_sender, permission_failure_receiver) =
            mpsc::channel::<ErrorInput>();
        if let Some(handler) = request.permission_handler.as_ref() {
            let mut route = super::super::acp_permission::AcpPermissionRoute::new(
                Arc::clone(handler),
                permission_failure_sender,
                super::super::mcp_registry::turn_surface(session_id),
            );
            route.elicitation_handler = request.elicitation_handler.clone();
            server
                .permission_handlers
                .lock()
                .map_err(|_| "ACP permission lock poisoned")?
                .insert(record.provider_session_id.clone(), route);
        }
        let prompt_id = server.command_id();
        server
            .pending
            .lock()
            .map_err(|_| {
                ErrorInput::message(format!(
                    "{} ACP request lock poisoned",
                    self.config.display_name
                ))
            })?
            .insert(prompt_id, sender.clone());
        let mut observation = provider_definition(self.config.provider)
            .local
            .begin_turn_observation(
                &server.initialized_capabilities.support,
                &record.provider_session_id,
                &prompt_id.to_string(),
            );
        let mut retry_observation = provider_definition(self.config.provider)
            .local
            .begin_retry_observation(
                &server.initialized_capabilities.support,
                &record.provider_session_id,
            );
        let mut native_observation = provider_definition(self.config.provider)
            .local
            .begin_native_observation(
                &server.initialized_capabilities.support,
                &record.provider_session_id,
                &prompt_id.to_string(),
            );
        let mut prompt_params = json!({
            "sessionId": record.provider_session_id,
            "prompt": content
        });
        if let Some(observation) = observation.as_ref() {
            prompt_params["_meta"] = observation.prompt_meta();
        }
        if let Some(native) = native_observation.as_ref() {
            if prompt_params["_meta"].is_null() {
                prompt_params["_meta"] = json!({});
            }
            if let Some(metadata) = native.prompt_meta().as_object() {
                for (key, value) in metadata {
                    prompt_params["_meta"][key] = value.clone();
                }
            }
        }
        if let Some(metadata) = prompt.supplement_meta() {
            if prompt_params["_meta"].is_null() {
                prompt_params["_meta"] = json!({});
            }
            let supplemented = matches!(
                provider_definition(self.config.provider)
                    .local
                    .supplement_delivery(),
                super::super::providers::SupplementDelivery::Meta
            );
            for (key, value) in metadata.as_object().into_iter().flatten() {
                if key == super::super::agent_input::SUPPLEMENT_KEY && !supplemented {
                    continue;
                }
                prompt_params["_meta"][key] = value.clone();
            }
        }
        let mut notices = prompt
            .notifications()
            .filter(|_| {
                matches!(
                    self.config.provider,
                    AcpProviderId::Claude | AcpProviderId::Codex
                )
            })
            .map(|source| super::super::notifications::Window::open(source, &mut prompt_params));
        let prompt_started = std::time::Instant::now();
        let mut first_delta_ms: Option<u64> = None;
        let dispatch = server.write_cancellable(
            json!({
                "jsonrpc": "2.0",
                "id": prompt_id,
                "method": "session/prompt",
                "params": prompt_params
            }),
            Some(&request.cancel),
            request.prompt.admission(),
        );
        if !matches!(dispatch, Ok(Dispatch::Forwarded(()))) {
            server
                .permissions
                .cancel_session(&record.provider_session_id);
            server
                .elicitations
                .cancel_session(&record.provider_session_id);
            if let Ok(mut pending) = server.pending.lock() {
                pending.remove(&prompt_id);
            }
            if let Ok(mut active) = server.by_session.lock() {
                active.remove(&record.provider_session_id);
            }
            server.end_steering_output_route(&record.provider_session_id);
            if let Ok(mut handlers) = server.permission_handlers.lock() {
                handlers.remove(&record.provider_session_id);
            }
            let Err(mut failure) = dispatch else {
                return Ok(dispatch::stopped_before_dispatch(
                    record.provider_session_id,
                ));
            };
            let phase = if failure.outcome_unknown {
                "write"
            } else {
                "prepare"
            };
            failure.error = server.request_failure(
                failure.error,
                "session/prompt",
                Some(prompt_id),
                phase,
                Some(&record.provider_session_id),
            );
            failure.message = failure.error.as_error().to_string();
            if !failure.outcome_unknown {
                return Err(failure);
            }
            server.alive.store(false, Ordering::Release);
            return Err(match server.process.request_normal_close() {
                Ok(()) => failure,
                Err(cleanup) => failure.with_handling_error(cleanup),
            });
        }
        let cancel_prompt = || {
            if let Some(admission) = request.prompt.admission() {
                admission.retire();
            }
            server
                .permissions
                .cancel_session(&record.provider_session_id);
            server
                .elicitations
                .cancel_session(&record.provider_session_id);
            let [cancel_request, cancel_session] =
                agent_transport::acp::cancel_prompt(prompt_id, &record.provider_session_id);
            server.write(cancel_request)?;
            server.write(cancel_session)
        };
        if let Err(error) = on_dispatched() {
            let _ = cancel_prompt();
            if let Ok(mut pending) = server.pending.lock() {
                pending.remove(&prompt_id);
            }
            if let Ok(mut active) = server.by_session.lock() {
                active.remove(&record.provider_session_id);
            }
            server.end_steering_output_route(&record.provider_session_id);
            if let Ok(mut handlers) = server.permission_handlers.lock() {
                handlers.remove(&record.provider_session_id);
            }
            server.alive.store(false, Ordering::Release);
            let failure = agents::AgentTurnFailure::unknown(error);
            return Err(match server.process.request_normal_close() {
                Ok(()) => failure,
                Err(cleanup) => failure.with_handling_error(cleanup),
            });
        }
        let mut snapshot = AgentTurnSnapshot::default();
        let mut cancel_sent_at: Option<Instant> = None;
        let trace_cancel = |phase, response: Option<&Value>| {
            crate::runtime_log::agent_timing::acp_cancel(
                phase,
                session_id,
                prompt_id,
                Some(&record.provider_session_id),
                response,
            );
        };
        let result = loop {
            if let Ok(error) = permission_failure_receiver.try_recv() {
                break Err(agents::AgentTurnFailure::unknown(error));
            }
            if request.cancel.try_recv().is_ok() && cancel_sent_at.is_none() {
                if let Err(error) = cancel_prompt() {
                    break Err(agents::AgentTurnFailure::unknown(error));
                }
                notices = None;
                cancel_sent_at = Some(Instant::now());
                trace_cancel("hostCancelSent", None);
                observation = None;
                retry_observation = None;
                let retry_cleared = snapshot.internal_retry.take().is_some();
                if snapshot.context_preparation.take().is_some() || retry_cleared {
                    on_delta(
                        &snapshot,
                        AcpSessionUpdateEffect::ControlOnly.with_native_change(false),
                    );
                }
            }
            if cancel_sent_at.is_some_and(|sent| sent.elapsed() >= cancel_timeout) {
                trace_cancel("hostCancelDeadline", None);
                break Err(agents::AgentTurnFailure::unknown(server.request_failure(
                    ErrorInput::source(mpsc::RecvTimeoutError::Timeout).context(format!("{} turn cancellation timed out after {} seconds; provider outcome is unknown", self.config.display_name, cancel_timeout.as_secs())),
                    "session/prompt", Some(prompt_id), "wait", Some(&record.provider_session_id))));
            }
            if let Some(reply) = notices
                .as_mut()
                .and_then(super::super::notifications::Window::completed)
                && let Err(error) = server.write(reply)
            {
                break Err(agents::AgentTurnFailure::unknown(error));
            }
            let wait = if notices.as_ref().is_some_and(|window| window.waiting()) {
                10
            } else {
                100
            };
            let value = match receiver.recv_timeout(Duration::from_millis(wait)) {
                Ok(value) => value,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(error @ mpsc::RecvTimeoutError::Disconnected) => {
                    break Err(agents::AgentTurnFailure::unknown(server.request_failure(
                        ErrorInput::source(error),
                        "session/prompt",
                        Some(prompt_id),
                        "wait",
                        Some(&record.provider_session_id),
                    )));
                }
            };
            if value.get(ACP_TRANSPORT_CLOSED_KEY).and_then(Value::as_bool) == Some(true) {
                let error = super::super::acp_transport::readers::closed_error(&value)
                    .map(ErrorInput::from)
                    .unwrap_or_else(|| "ACP response reader closed".into());
                break Err(agents::AgentTurnFailure::unknown(server.request_failure(
                    error,
                    "session/prompt",
                    Some(prompt_id),
                    "wait",
                    Some(&record.provider_session_id),
                )));
            }
            if provider_definition(server.provider)
                .local
                .intercept_native_message(&server, &value)?
            {
                continue;
            }
            if value["method"] == super::super::notifications::METHOD {
                if !notices
                    .as_mut()
                    .is_some_and(|window| window.request(&server.process, &value))
                    && let Err(error) = server.write(json!({
                        "jsonrpc":"2.0", "id":value["id"], "result":null
                    }))
                {
                    break Err(agents::AgentTurnFailure::unknown(error));
                }
                continue;
            }
            let cancelled = json!({ "stopReason": "cancelled" });
            let valid_error = value.get("result").is_none()
                && value
                    .pointer("/error/code")
                    .and_then(Value::as_i64)
                    .is_some()
                && value
                    .pointer("/error/message")
                    .and_then(Value::as_str)
                    .is_some();
            let response = if valid_error
                && value.get("id").and_then(Value::as_i64) == Some(prompt_id)
                && value.pointer("/error/code").and_then(Value::as_i64) == Some(-32800)
            {
                Some(Ok(&cancelled))
            } else {
                agents::rpc_response(&value, prompt_id)
            };
            if let Some(response) = response {
                trace_cancel("hostPromptResponseHandled", Some(&value));
                match response {
                    Ok(result) => {
                        if result.get("stopReason").and_then(Value::as_str) == Some("end_turn")
                            && let Some(error) = provider_definition(self.config.provider)
                                .local
                                .terminal_failure_from_response(result)
                        {
                            break Err(agents::AgentTurnFailure::from(error)
                                .with_delivery(PromptDelivery::Accepted));
                        }
                        let interrupted = match result.get("stopReason").and_then(Value::as_str) {
                            Some("end_turn") => false,
                            Some("cancelled") => true,
                            Some(reason @ ("max_tokens" | "max_turn_requests" | "refusal")) => {
                                break Err(agents::AgentTurnFailure::from(server.request_failure(sdable_core::error::ErrorInput::message(format!(
                                    "{} ACP prompt stopped before normal completion: stopReason={reason}",
                                    self.config.display_name
                                )), "session/prompt", Some(prompt_id), "response", Some(&record.provider_session_id))).with_delivery(PromptDelivery::Accepted));
                            }
                            reason => {
                                break Err(agents::AgentTurnFailure::unknown(server.request_failure(sdable_core::error::ErrorInput::message(format!(
                                    "{} ACP prompt did not complete normally: stopReason={}",
                                    self.config.display_name,
                                    reason.unwrap_or("<missing or invalid>")
                                )), "session/prompt", Some(prompt_id), "response", Some(&record.provider_session_id))));
                            }
                        };
                        if interrupted {
                            snapshot.mark_running_incomplete();
                        } else {
                            settle_completed_prompt(
                                &mut snapshot,
                                self.config
                                    .provider_definition()
                                    .local
                                    .completes_with_explicit_items(),
                            );
                        }
                        if snapshot.context_preparation.take().is_some() {
                            on_delta(
                                &snapshot,
                                AcpSessionUpdateEffect::VisibleChanged.with_native_change(false),
                            );
                        }
                        let assistant = if !interrupted
                            && prompt.output_schema().is_some()
                            && self.config.provider_definition().output
                                == structured::OutputMode::ManagedAcp
                        {
                            let Some(text) = result
                                .pointer("/_meta/sdable.com~1structured-output")
                                .filter(|output| output["version"] == 1)
                                .and_then(|output| output["text"].as_str())
                            else {
                                break Err(agents::AgentTurnFailure::from(ErrorInput::message(
                                    "Managed ACP omitted the structured response",
                                ))
                                .with_delivery(PromptDelivery::Accepted));
                            };
                            text.to_owned()
                        } else {
                            snapshot.assistant_text()
                        };
                        break Ok(AgentTurnOutput {
                            stopped_before_dispatch: false,
                            provider_duration_ms: snapshot.provider_duration_ms,
                            tool_invocation_bindings: std::mem::take(
                                &mut snapshot.tool_invocation_bindings,
                            ),
                            native_tool_bindings: std::mem::take(
                                &mut snapshot.native_tool_bindings,
                            ),
                            provider_session_id: Some(record.provider_session_id.clone()),
                            provider_turn_id: (snapshot.provider_turns.len() == 1)
                                .then(|| snapshot.provider_turns[0].provider_turn_id.clone()),
                            provider_turns: std::mem::take(&mut snapshot.provider_turns),
                            interrupted,
                            assistant_message: assistant,
                            parts: std::mem::take(&mut snapshot.parts),
                        });
                    }
                    Err(error) => {
                        let outcome_unknown =
                            !valid_error || self.config.instruction_hook_outcome_unknown(&error);
                        let error = server.request_failure(
                            error,
                            "session/prompt",
                            Some(prompt_id),
                            "response",
                            Some(&record.provider_session_id),
                        );
                        break Err(if outcome_unknown {
                            agents::AgentTurnFailure::unknown(error)
                        } else {
                            agents::AgentTurnFailure::from(error)
                                .with_delivery(PromptDelivery::Rejected)
                        });
                    }
                }
            }
            let effect = match server.apply_session_update(&mut snapshot, &value) {
                Ok(effect) => effect,
                Err(error) => {
                    break Err(agents::AgentTurnFailure::unknown(server.request_failure(
                        error,
                        "session/prompt",
                        Some(prompt_id),
                        "response",
                        Some(&record.provider_session_id),
                    )));
                }
            };
            if let Some(usage) =
                acp_updates::live_usage(&value, &record.provider_session_id, self.config.provider)
            {
                on_delta(&snapshot, usage);
            }
            let native_changed = match native_observation
                .as_mut()
                .map(|native| {
                    let mut capabilities = server
                        .connection_capabilities
                        .lock()
                        .map_err(|_| ErrorInput::message("Connection capability lock poisoned"))?;
                    native.apply(&mut snapshot, &value, &mut capabilities)
                })
                .transpose()
            {
                Ok(changed) => changed.unwrap_or(false),
                Err(error) => {
                    break Err(agents::AgentTurnFailure::unknown(server.request_failure(
                        error,
                        "session/prompt",
                        Some(prompt_id),
                        "response",
                        Some(&record.provider_session_id),
                    )));
                }
            };
            let observation_changed = match observation
                .as_mut()
                .map(|observation| observation.apply(&mut snapshot, &value))
                .transpose()
            {
                Ok(changed) => changed.unwrap_or(false),
                Err(error) => {
                    break Err(agents::AgentTurnFailure::unknown(server.request_failure(
                        error,
                        "session/prompt",
                        Some(prompt_id),
                        "response",
                        Some(&record.provider_session_id),
                    )));
                }
            };
            let retry_effect = retry_observation
                .as_mut()
                .map(|observation| observation.apply(&mut snapshot, &value))
                .unwrap_or_default();
            let retry_changed = retry_effect != ProviderObservationChange::Unchanged;
            let update = project_provider_effect(effect.content, retry_effect)
                .with_native_change(effect.native_changed || native_changed);
            if update.content.is_visible()
                || observation_changed
                || retry_changed
                || update.native_changed
            {
                if first_delta_ms.is_none() && update.content.is_visible() {
                    first_delta_ms = Some(prompt_started.elapsed().as_millis() as u64);
                }
                on_delta(&snapshot, update);
            }
        };
        server
            .permissions
            .cancel_session(&record.provider_session_id);
        server
            .elicitations
            .cancel_session(&record.provider_session_id);
        let mut result = result;
        while let Ok(error) = permission_failure_receiver.try_recv() {
            result = match result {
                Err(failure) => Err(failure.with_handling_error(error)),
                Ok(output) if !output.interrupted => Err(agents::AgentTurnFailure::unknown(error)
                    .with_delivery(PromptDelivery::Accepted)),
                Ok(_) => Err(agents::AgentTurnFailure::unknown(error)),
            };
        }
        record
            .material_receipt
            .settle(&record.provider_session_id, prepared, &result);
        crate::runtime_log::agent_timing::first_delta(
            session_id,
            first_delta_ms,
            if result.is_ok() { "ok" } else { "error" },
        );
        let retry_cleared = snapshot.internal_retry.take().is_some();
        if snapshot.context_preparation.take().is_some() || retry_cleared {
            on_delta(
                &snapshot,
                AcpSessionUpdateEffect::ControlOnly.with_native_change(false),
            );
        }
        if let Ok(mut pending) = server.pending.lock() {
            pending.remove(&prompt_id);
        }
        if let Ok(mut active) = server.by_session.lock() {
            active.remove(&record.provider_session_id);
        }
        server.end_steering_output_route(&record.provider_session_id);
        if let Ok(mut handlers) = server.permission_handlers.lock() {
            handlers.remove(&record.provider_session_id);
        }
        if cancel_sent_at.is_none() && result.as_ref().is_err_and(|error| error.outcome_unknown) {
            server.alive.store(false, Ordering::Release);
            if let Err(error) = server.process.request_normal_close() {
                let mut failure = match result {
                    Err(failure) => failure.with_handling_error(error),
                    Ok(_) => agents::AgentTurnFailure::unknown(error),
                };
                failure.outcome_unknown = true;
                return Err(failure);
            }
        }
        result
    }
}
