use super::*;

struct TurnRoute<'a> {
    host: &'a CursorSdkHost,
    session_id: &'a str,
}

impl Drop for TurnRoute<'_> {
    fn drop(&mut self) {
        if let Ok(mut sessions) = self.host.sessions.lock()
            && let Some(session) = sessions.get_mut(self.session_id)
        {
            session.active_run = None;
        }
        if let Ok(mut events) = self.host.events.lock() {
            events.remove(self.session_id);
        }
    }
}

impl CursorSdkHost {
    pub(in crate::agent_runtime) fn run_turn_bound<P, F, G, H>(
        &self,
        session_id: &str,
        request: AgentTurnRequest<'_, P>,
        on_opened: &mut H,
        on_dispatched: &mut G,
        on_delta: &mut F,
    ) -> Result<AgentTurnOutput, AgentTurnFailure>
    where
        P: AcpPrompt,
        F: FnMut(&AgentTurnSnapshot, AcpStreamUpdate),
        G: FnMut() -> Result<(), ErrorInput>,
        H: FnMut(&str, &Path) -> Result<(), ErrorInput>,
    {
        if let Err(error) =
            crate::agent_runtime::permission::validate_cursor_permission(request.permission_mode)
        {
            return Err(error.into());
        }
        let (text, images) =
            match build_prompt(&request.prompt, request.images, request.image_offsets) {
                Ok(prompt) => prompt,
                Err(error) => return Err(error.into()),
            };
        let (sender, receiver) = mpsc::channel();
        {
            let mut events = self
                .events
                .lock()
                .map_err(|_| "Cursor SDK event lock poisoned")?;
            let std::collections::btree_map::Entry::Vacant(slot) =
                events.entry(session_id.to_owned())
            else {
                return Err("Cursor SDK Session already has an active Turn".into());
            };
            slot.insert(sender);
        }
        let _route = TurnRoute {
            host: self,
            session_id,
        };
        let agent_id = self.ensure_session(session_id, &request, on_opened)?;
        let mcp = self.mcp_params(session_id)?;
        let mut params = json!({
            "sessionId": session_id,
            "text": text,
            "images": images,
            "model": request.model.unwrap_or_default(),
            "reasoningEffort": request.reasoning_effort,
            "serviceTier": request.service_tier,
            "mcp": mcp,
        });
        if let Some(schema) = request.prompt.output_schema() {
            params["outputSchema"] = schema.clone();
        }
        let receipt = self
            .exchange(
                "send",
                params,
                REQUEST_TIMEOUT,
                Some(&request.cancel),
                request.prompt.admission(),
            )
            .and_then(|reply| match reply {
                Dispatch::Stopped => Ok(Dispatch::Stopped),
                Dispatch::Forwarded(value) => value
                    .get("runId")
                    .and_then(Value::as_str)
                    .filter(|run| {
                        !run.trim().is_empty()
                            && value.get("accepted").and_then(Value::as_bool) == Some(true)
                    })
                    .map(|run| Dispatch::Forwarded(run.to_owned()))
                    .ok_or_else(|| {
                        AgentTurnFailure::unknown(
                            "Cursor SDK omitted its acceptance or run identity",
                        )
                    }),
            });
        let run_id = match receipt? {
            Dispatch::Forwarded(run_id) => run_id,
            Dispatch::Stopped => {
                return Ok(crate::agent_runtime::dispatch::stopped_before_dispatch(
                    agent_id,
                ));
            }
        };
        let registered = (|| -> Result<(), ErrorInput> {
            let mut sessions = self
                .sessions
                .lock()
                .map_err(|_| "Cursor SDK Session lock poisoned")?;
            let session = sessions
                .get_mut(session_id)
                .ok_or("Cursor SDK Session closed after acceptance")?;
            session.active_run = Some(run_id.clone());
            Ok(())
        })();
        let dispatched = registered.and_then(|()| on_dispatched());
        let mut snapshot = AgentTurnSnapshot {
            provider_turns: vec![SessionProviderTurn {
                provider_turn_id: run_id.clone(),
                started_at_ms: None,
                completed_at_ms: None,
                duration_ms: None,
            }],
            ..Default::default()
        };
        // The SDK has accepted the input even if the first event never arrives.
        on_delta(
            &snapshot,
            AcpSessionUpdateEffect::NotSessionUpdate.with_native_change(true),
        );
        let cancel_run = || {
            if let Some(admission) = request.prompt.admission() {
                admission.retire();
            }
            self.request(
                "cancel",
                json!({"sessionId": session_id, "runId": run_id}),
                REQUEST_TIMEOUT,
            )
        };
        if let Err(error) = dispatched {
            let failure = AgentTurnFailure::unknown(error);
            return Err(match cancel_run() {
                Ok(_) => failure,
                Err(cleanup) => failure.with_handling_error(cleanup),
            });
        }
        let mut cancel_deadline: Option<Instant> = None;
        let mut pause: Option<mpsc::Receiver<()>> = None;
        let terminal = loop {
            if cancel_deadline.is_none() && request.cancel.try_recv().is_ok() {
                cancel_deadline = Some(Instant::now());
                if let Err(error) = cancel_run() {
                    let mut failure = AgentTurnFailure::unknown(error);
                    failure = failure.with_handling_error(ErrorInput::message(
                        "Cursor SDK cancellation could not be confirmed",
                    ));
                    return Err(failure);
                }
            }
            let next = if let Some(resume) = &pause {
                if !matches!(
                    resume.recv_timeout(EVENT_POLL),
                    Err(RecvTimeoutError::Timeout)
                ) {
                    pause = None;
                }
                Err(RecvTimeoutError::Timeout)
            } else {
                receiver.recv_timeout(EVENT_POLL)
            };
            match next {
                Ok(event) => {
                    if event.get("event").and_then(Value::as_str) == Some("disconnected") {
                        return Err(AgentTurnFailure::unknown(ErrorInput::message(
                            "Cursor SDK bridge disconnected after dispatch; provider outcome is unknown",
                        )));
                    }
                    // A delayed response may have lost its pending request while
                    // the same Session is already serving another native run.
                    if event.get("runId").and_then(Value::as_str) == Some(run_id.as_str()) {
                        if event["event"] == "steering-cut" {
                            pause = self.capture_cut(session_id, &run_id, &event)?;
                            continue;
                        }
                        apply_event(&mut snapshot, &run_id, &event, on_delta);
                        if matches!(
                            event.get("event").and_then(Value::as_str),
                            Some("turn-completed" | "turn-failed" | "turn-cancelled")
                        ) {
                            break event;
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(AgentTurnFailure::unknown(ErrorInput::message(
                        "Cursor SDK bridge disconnected after dispatch; provider outcome is unknown",
                    )));
                }
            }
            if let Some(deadline) = cancel_deadline
                && deadline.elapsed() >= CURSOR_SDK_CANCEL_TIMEOUT
            {
                snapshot.mark_running_incomplete();
                return Err(AgentTurnFailure::unknown(ErrorInput::message(
                    "Cursor SDK turn cancellation timed out after 30 seconds; provider outcome is unknown",
                )));
            }
        };
        if terminal.get("event").and_then(Value::as_str) == Some("turn-failed") {
            let message = terminal
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("Cursor SDK run failed");
            return Err(AgentTurnFailure::from(ErrorInput::message(message)));
        }
        // A cancel acknowledgement only confirms receipt of the request.
        // The same run may have completed before the stop took effect.
        let interrupted = terminal.get("event").and_then(Value::as_str) == Some("turn-cancelled");
        if interrupted {
            snapshot.mark_running_incomplete();
        } else {
            if !snapshot
                .parts
                .iter()
                .any(|part| part.kind == SessionMessagePartKind::Text)
                && let Some(text) = terminal.get("text").and_then(Value::as_str)
                && !text.is_empty()
            {
                let part = snapshot.part_mut(
                    &format!("cursor:{run_id}:text"),
                    SessionMessagePartKind::Text,
                );
                part.provider_turn_id = Some(run_id.clone());
                part.provider_item_id = Some(format!("{run_id}:text"));
                part.text = text.to_owned();
            }
            for part in &mut snapshot.parts {
                if part.status == SessionMessagePartStatus::Running {
                    part.status = SessionMessagePartStatus::Complete;
                }
            }
        }
        let duration_ms = terminal.get("durationMs").and_then(Value::as_u64);
        snapshot.provider_duration_ms = duration_ms;
        if let Some(turn) = snapshot.provider_turns.first_mut() {
            turn.duration_ms = duration_ms;
        }
        if !snapshot.parts.is_empty() {
            on_delta(
                &snapshot,
                AcpSessionUpdateEffect::VisibleChanged.with_native_change(false),
            );
        }
        let assistant_message = if !interrupted && request.prompt.output_schema().is_some() {
            let Some(output) = terminal.get("structuredOutput").filter(|v| v.is_object()) else {
                return Err(AgentTurnFailure::from(ErrorInput::message(
                    "Cursor omitted the structured response",
                )));
            };
            output.to_string()
        } else {
            snapshot.assistant_text()
        };
        Ok(AgentTurnOutput {
            stopped_before_dispatch: false,
            provider_duration_ms: duration_ms,
            native_tool_bindings: Vec::new(),
            tool_invocation_bindings: Vec::new(),
            provider_session_id: Some(agent_id),
            provider_turn_id: Some(run_id),
            provider_turns: snapshot.provider_turns,
            interrupted,
            assistant_message,
            parts: snapshot.parts,
        })
    }
}

fn apply_event<F>(snapshot: &mut AgentTurnSnapshot, run_id: &str, event: &Value, on_delta: &mut F)
where
    F: FnMut(&AgentTurnSnapshot, AcpStreamUpdate),
{
    let visible = match event
        .get("event")
        .and_then(Value::as_str)
        .unwrap_or_default()
    {
        channel @ ("delta" | "thinking") => {
            let text = event
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if text.is_empty() {
                return;
            }
            let (kind, label) = if channel == "delta" {
                (SessionMessagePartKind::Text, "text")
            } else {
                (SessionMessagePartKind::Reasoning, "reasoning")
            };
            if let Some(tail) = snapshot.parts.last_mut()
                && tail.kind == kind
                && tail.provider_turn_id.as_deref() == Some(run_id)
                && tail.status == SessionMessagePartStatus::Running
            {
                tail.text.push_str(text);
            } else {
                let index = snapshot
                    .parts
                    .iter()
                    .filter(|part| part.kind == kind)
                    .count();
                let item_id = if index == 0 {
                    format!("{run_id}:{label}")
                } else {
                    format!("{run_id}:{label}:{}", index + 1)
                };
                let part = snapshot.part_mut(&format!("cursor:{item_id}"), kind);
                part.provider_turn_id = Some(run_id.to_owned());
                part.provider_item_id = Some(item_id);
                part.text.push_str(text);
            }
            true
        }
        "thinking-completed" => {
            let Some(part) = snapshot.parts.iter_mut().rev().find(|part| {
                part.kind == SessionMessagePartKind::Reasoning
                    && part.provider_turn_id.as_deref() == Some(run_id)
            }) else {
                return;
            };
            if part.status != SessionMessagePartStatus::Running {
                return;
            }
            part.status = SessionMessagePartStatus::Complete;
            true
        }
        "tool" => {
            let item_id = event
                .get("callId")
                .and_then(Value::as_str)
                .filter(|id| !id.trim().is_empty())
                .map(|id| format!("{run_id}:tool:{id}"));
            let part_id = match &item_id {
                Some(id) => format!("cursor:{id}"),
                None => format!("cursor:{run_id}:unidentified-tool:{}", snapshot.parts.len()),
            };
            let tool_call = &event["toolCall"];
            let part = snapshot.part_mut(&part_id, SessionMessagePartKind::ToolCall);
            part.provider_turn_id = Some(run_id.to_owned());
            part.provider_item_id = item_id;
            if let Some(name) = tool_call
                .get("name")
                .and_then(Value::as_str)
                .or_else(|| tool_call.get("type").and_then(Value::as_str))
            {
                part.tool_name = Some(name.to_owned());
            }
            if let Some(args) = tool_call.get("args") {
                part.arguments = Some(args.to_string());
            }
            if let Some(result) = tool_call.get("result") {
                part.result = Some(result.to_string());
            }
            part.status = match event.get("status").and_then(Value::as_str) {
                Some("completed") => SessionMessagePartStatus::Complete,
                Some("failed" | "error") => SessionMessagePartStatus::Failed,
                _ => part.status,
            };
            true
        }
        "usage" | "turn-completed" => {
            if let Some(data) = usage_observation(run_id, event) {
                crate::runtime_log::host_diagnostics::record_observation("cursorSdkUsage", data);
            }
            false
        }
        _ => false,
    };
    if visible {
        on_delta(
            snapshot,
            AcpSessionUpdateEffect::VisibleChanged.with_native_change(false),
        );
    }
}

fn usage_observation(run_id: &str, event: &Value) -> Option<Value> {
    let scope = match event["event"].as_str()? {
        "usage" => "turn",
        "turn-completed" => "run",
        _ => return None,
    };
    let session = event["sessionId"]
        .as_str()
        .filter(|id| !id.trim().is_empty())?;
    if event["runId"].as_str()? != run_id || run_id.trim().is_empty() {
        return None;
    }
    let reported = event["usage"].as_object()?;
    let mut usage = serde_json::Map::new();
    for key in [
        "inputTokens",
        "outputTokens",
        "cacheReadTokens",
        "cacheWriteTokens",
        "reasoningTokens",
        "totalTokens",
    ] {
        if let Some(count) = reported.get(key).and_then(Value::as_u64) {
            usage.insert(key.to_owned(), json!(count));
        }
    }
    (!usage.is_empty())
        .then(|| json!({"sessionId":session,"runId":run_id,"scope":scope,"usage":usage}))
}

#[cfg(test)]
mod tests;
