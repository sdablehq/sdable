use super::acp_updates::{AcpSessionUpdateEffect, AcpStreamUpdate};
use super::agent_input::AcpPrompt;
use super::{AgentHistoryReadMode, AgentHistoryReadResult};
use crate::agents::{AgentTurnFailure, AgentTurnOutput, AgentTurnRequest, AgentTurnSnapshot};
use sdable_core::error::ErrorInput;
use sdable_core::session::{SessionMessagePartKind, SessionMessagePartStatus, SessionProviderTurn};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub(super) const SDK_CONTRACT_CANCEL_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SdkContractTurnEnd {
    Stream,
    Silent,
    #[cfg(test)]
    DisconnectAfterDispatch,
    #[cfg(test)]
    TerminalFailure,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SdkContractCapabilities {
    pub text_stream: bool,
    pub structured_tool_lifecycle: bool,
    pub stop: bool,
    pub error_classification: bool,
    pub persistence_round_trip: bool,
    pub session_continuation: bool,
}

impl SdkContractCapabilities {
    pub(super) fn complete() -> Self {
        Self {
            text_stream: true,
            structured_tool_lifecycle: true,
            stop: true,
            error_classification: true,
            persistence_round_trip: true,
            session_continuation: true,
        }
    }

    pub(super) fn missing_chat_capability(&self) -> Option<&'static str> {
        [
            (self.text_stream, "text streaming"),
            (self.structured_tool_lifecycle, "structured tool lifecycle"),
            (self.stop, "Stop"),
            (self.error_classification, "error classification"),
            (self.persistence_round_trip, "persistence round trip"),
            (self.session_continuation, "Session continuation"),
        ]
        .into_iter()
        .find_map(|(present, name)| (!present).then_some(name))
    }

    pub(super) fn chat_capable(&self) -> bool {
        self.missing_chat_capability().is_none()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SdkContractItemKind {
    Instruction,
    User,
    Image,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SdkContractItem {
    pub kind: SdkContractItemKind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SdkContractDelivery {
    pub submission_id: String,
    pub provider_session_id: String,
    pub items: Vec<SdkContractItem>,
}

pub(super) struct SdkContractConfig {
    pub adapter_id: String,
    pub capabilities: SdkContractCapabilities,
    pub cancel_timeout: Duration,
    pub tool_item: bool,
}

impl SdkContractConfig {
    pub(super) fn complete(adapter_id: impl Into<String>) -> Self {
        Self {
            adapter_id: adapter_id.into(),
            capabilities: SdkContractCapabilities::complete(),
            cancel_timeout: SDK_CONTRACT_CANCEL_TIMEOUT,
            tool_item: false,
        }
    }
}

struct SdkContractSession {
    provider_session_id: String,
    workspace: PathBuf,
}

struct SdkContractTurn {
    provider_turn_id: String,
}

pub(super) struct SdkContractHost {
    config: SdkContractConfig,
    sessions: Mutex<BTreeMap<String, SdkContractSession>>,
    turns: Mutex<BTreeMap<String, SdkContractTurn>>,
    deliveries: Mutex<Vec<SdkContractDelivery>>,
    turn_end: Mutex<SdkContractTurnEnd>,
    cancel_write_failure: Mutex<bool>,
    cancel_acknowledged: Mutex<bool>,
    next_session: AtomicU64,
    next_turn: AtomicU64,
}

impl SdkContractHost {
    pub(super) fn start(config: SdkContractConfig) -> Self {
        Self {
            config,
            sessions: Mutex::new(BTreeMap::new()),
            turns: Mutex::new(BTreeMap::new()),
            deliveries: Mutex::new(Vec::new()),
            turn_end: Mutex::new(SdkContractTurnEnd::Stream),
            cancel_write_failure: Mutex::new(false),
            cancel_acknowledged: Mutex::new(false),
            next_session: AtomicU64::new(1),
            next_turn: AtomicU64::new(1),
        }
    }

    pub(super) fn adapter_id(&self) -> &str {
        &self.config.adapter_id
    }

    pub(super) fn capabilities(&self) -> &SdkContractCapabilities {
        &self.config.capabilities
    }

    #[cfg(test)]
    pub(super) fn chat_capable(&self) -> bool {
        self.config.capabilities.chat_capable()
    }

    pub(super) fn is_initialized(&self) -> bool {
        self.config.capabilities.chat_capable()
    }

    pub(super) fn supports_steering(&self) -> bool {
        false
    }

    #[cfg(test)]
    pub(super) fn deliveries(&self) -> Vec<SdkContractDelivery> {
        self.deliveries
            .lock()
            .map(|deliveries| deliveries.clone())
            .unwrap_or_default()
    }

    #[cfg(test)]
    pub(super) fn set_turn_end(&self, end: SdkContractTurnEnd) -> Result<(), ErrorInput> {
        *self
            .turn_end
            .lock()
            .map_err(|_| "SDK contract turn end lock poisoned")? = end;
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn set_cancel_write_failure(&self, value: bool) -> Result<(), ErrorInput> {
        *self
            .cancel_write_failure
            .lock()
            .map_err(|_| "SDK contract cancel lock poisoned")? = value;
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn set_cancel_acknowledged(&self, value: bool) -> Result<(), ErrorInput> {
        *self
            .cancel_acknowledged
            .lock()
            .map_err(|_| "SDK contract cancel lock poisoned")? = value;
        Ok(())
    }

    pub(super) fn owned_session_ids(&self) -> Result<Vec<String>, ErrorInput> {
        Ok(self
            .sessions
            .lock()
            .map_err(|_| "SDK contract session lock poisoned")?
            .keys()
            .cloned()
            .collect())
    }

    pub(super) fn release_session(&self, session_id: &str) -> Result<(), ErrorInput> {
        let released = self
            .sessions
            .lock()
            .map_err(|_| "SDK contract session lock poisoned")?
            .remove(session_id);
        if let Some(released) = released {
            self.turns
                .lock()
                .map_err(|_| "SDK contract turn lock poisoned")?
                .remove(&released.provider_session_id);
        }
        Ok(())
    }

    pub(super) fn release_all(&self) {
        if let Ok(mut sessions) = self.sessions.lock() {
            sessions.clear();
        }
        if let Ok(mut turns) = self.turns.lock() {
            turns.clear();
        }
    }

    pub(super) fn read_history(&self) -> Result<AgentHistoryReadResult, ErrorInput> {
        if self.config.capabilities.session_continuation {
            Ok(AgentHistoryReadResult::ResumeOnly)
        } else {
            Ok(AgentHistoryReadResult::Unsupported)
        }
    }

    pub(super) fn history_read_mode(&self) -> AgentHistoryReadMode {
        if self.config.capabilities.session_continuation {
            AgentHistoryReadMode::ResumeOnly
        } else {
            AgentHistoryReadMode::Unsupported
        }
    }

    pub(super) fn run_turn_bound<P, F, G, H>(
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
        if let Some(missing) = self.config.capabilities.missing_chat_capability() {
            return Err(AgentTurnFailure::from(ErrorInput::message(format!(
                "{} SDK contract does not provide {missing}",
                self.config.adapter_id
            ))));
        }
        let provider_session_id = self
            .resolve_session(session_id, &request, on_opened)
            .map_err(|error| {
                AgentTurnFailure::from(ErrorInput::message(format!(
                    "SDK contract Session rejected: {}",
                    error.as_error()
                )))
            })?;
        let provider_turn_id = {
            let mut turns = self
                .turns
                .lock()
                .map_err(|_| "SDK contract turn lock poisoned")
                .map_err(|error| AgentTurnFailure::from(ErrorInput::message(error.to_string())))?;
            if let Some(active) = turns.get(&provider_session_id) {
                return Err(AgentTurnFailure::from(ErrorInput::message(format!(
                    "{} SDK contract already has Turn {} on this Session",
                    self.config.adapter_id, active.provider_turn_id
                ))));
            }
            let id = format!(
                "{}-turn-{}",
                self.config.adapter_id,
                self.next_turn.fetch_add(1, Ordering::SeqCst)
            );
            turns.insert(
                provider_session_id.clone(),
                SdkContractTurn {
                    provider_turn_id: id.clone(),
                },
            );
            id
        };
        let delivery = match build_delivery(
            &request,
            self.config.adapter_id.as_str(),
            &provider_session_id,
        ) {
            Ok(delivery) => delivery,
            Err(error) => {
                self.finish_turn(&provider_session_id);
                return Err(error.into());
            }
        };
        let user_text = delivery
            .items
            .iter()
            .filter(|item| item.kind == SdkContractItemKind::User)
            .map(|item| item.text.as_str())
            .collect::<Vec<_>>()
            .join("");
        let record = self
            .deliveries
            .lock()
            .map_err(|_| AgentTurnFailure::from("SDK contract delivery lock poisoned"))
            .and_then(|mut deliveries| {
                super::Dispatch::write(Some(&request.cancel), request.prompt.admission(), || {
                    deliveries.push(delivery);
                    Ok(())
                })
            });
        if !matches!(record, Ok(super::Dispatch::Forwarded(()))) {
            self.finish_turn(&provider_session_id);
            record?;
            return Ok(super::dispatch::stopped_before_dispatch(
                provider_session_id,
            ));
        }
        let turn_started_at_ms = observed_now_ms();
        if let Err(error) = on_dispatched() {
            self.finish_turn(&provider_session_id);
            return Err(AgentTurnFailure::unknown(error));
        }
        let end = *self.turn_end.lock().map_err(|_| {
            AgentTurnFailure::from(ErrorInput::message("SDK contract turn end lock poisoned"))
        })?;
        let mut snapshot = AgentTurnSnapshot::default();
        let part_id = format!("sdk:{provider_turn_id}:text");
        let mut reply = String::new();
        let mut emit = |snapshot: &mut AgentTurnSnapshot, delta: &str, on_delta: &mut F| {
            reply.push_str(delta);
            let part = snapshot.part_mut(&part_id, SessionMessagePartKind::Text);
            part.provider_turn_id = Some(provider_turn_id.clone());
            part.provider_item_id = Some(format!("{provider_turn_id}:text"));
            part.text = reply.clone();
            part.status = SessionMessagePartStatus::Running;
            on_delta(
                snapshot,
                AcpSessionUpdateEffect::VisibleChanged.with_native_change(false),
            );
        };
        let mut canceled = false;
        for delta in ["SDK contract ", "reply: ", user_text.as_str()] {
            if request.cancel.try_recv().is_ok() {
                canceled = true;
                break;
            }
            if end == SdkContractTurnEnd::Stream {
                emit(&mut snapshot, delta, on_delta);
            }
        }
        if !canceled && request.cancel.try_recv().is_ok() {
            canceled = true;
        }
        if canceled || end == SdkContractTurnEnd::Silent {
            return self.settle_cancel(
                &provider_session_id,
                &provider_turn_id,
                &mut snapshot,
                &part_id,
                &request,
                canceled,
                on_delta,
            );
        }
        match end {
            #[cfg(test)]
            SdkContractTurnEnd::DisconnectAfterDispatch => {
                self.finish_turn(&provider_session_id);
                Err(AgentTurnFailure::unknown(ErrorInput::message(format!(
                    "{} SDK contract transport disconnected after dispatch; provider outcome is unknown",
                    self.config.adapter_id
                ))))
            }
            #[cfg(test)]
            SdkContractTurnEnd::TerminalFailure => {
                self.finish_turn(&provider_session_id);
                Err(AgentTurnFailure::from(ErrorInput::message(format!(
                    "{} SDK contract final response reported failure",
                    self.config.adapter_id
                ))))
            }
            SdkContractTurnEnd::Stream | SdkContractTurnEnd::Silent => {
                if self.config.tool_item {
                    let tool_part = snapshot.part_mut(
                        &format!("sdk:{provider_turn_id}:tool"),
                        SessionMessagePartKind::ToolCall,
                    );
                    tool_part.provider_turn_id = Some(provider_turn_id.clone());
                    tool_part.provider_item_id = Some(format!("{provider_turn_id}:tool"));
                    tool_part.tool_name = Some("sdk_contract_tool".into());
                    tool_part.arguments = Some("{}".into());
                    tool_part.result = Some("ok".into());
                    tool_part.status = SessionMessagePartStatus::Complete;
                }
                if let Some(part) = snapshot.parts.iter_mut().find(|part| part.id == part_id) {
                    part.status = SessionMessagePartStatus::Complete;
                }
                on_delta(
                    &snapshot,
                    AcpSessionUpdateEffect::VisibleChanged.with_native_change(false),
                );
                self.finish_turn(&provider_session_id);
                let assistant_message = snapshot.assistant_text();
                let provider_turn = SessionProviderTurn {
                    provider_turn_id: provider_turn_id.clone(),
                    started_at_ms: Some(turn_started_at_ms),
                    completed_at_ms: Some(observed_now_ms()),
                    duration_ms: Some(observed_now_ms().saturating_sub(turn_started_at_ms)),
                };
                Ok(AgentTurnOutput {
                    stopped_before_dispatch: false,
                    provider_duration_ms: provider_turn.duration_ms,
                    native_tool_bindings: Vec::new(),
                    tool_invocation_bindings: Vec::new(),
                    provider_session_id: Some(provider_session_id),
                    provider_turn_id: Some(provider_turn_id),
                    provider_turns: vec![provider_turn],
                    interrupted: false,
                    assistant_message,
                    parts: snapshot.parts,
                })
            }
        }
    }

    fn resolve_session<H>(
        &self,
        session_id: &str,
        request: &AgentTurnRequest<'_, impl AcpPrompt>,
        on_opened: &mut H,
    ) -> Result<String, ErrorInput>
    where
        H: FnMut(&str, &Path) -> Result<(), ErrorInput>,
    {
        let workspace = request.cwd.to_path_buf();
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "SDK contract session lock poisoned")?;
        if let Some(requested) = request.provider_session_id {
            if let Some(existing) = sessions.get_mut(session_id) {
                if existing.provider_session_id != requested || existing.workspace != workspace {
                    return Err(ErrorInput::message(
                        "Provider Session identity or Workspace no longer matches this Session",
                    ));
                }
                return Ok(existing.provider_session_id.clone());
            }
            if !self.config.capabilities.session_continuation {
                return Err(ErrorInput::message(format!(
                    "{} SDK contract cannot restore an existing Session",
                    self.config.adapter_id
                )));
            }
            sessions.insert(
                session_id.to_owned(),
                SdkContractSession {
                    provider_session_id: requested.to_owned(),
                    workspace,
                },
            );
            return Ok(requested.to_owned());
        }
        if sessions.contains_key(session_id) {
            return Err(ErrorInput::message(
                "Existing Provider Session requires its original identity",
            ));
        }
        let provider_session_id = format!(
            "{}-session-{}",
            self.config.adapter_id,
            self.next_session.fetch_add(1, Ordering::SeqCst)
        );
        drop(sessions);
        on_opened(&provider_session_id, request.cwd)?;
        self.sessions
            .lock()
            .map_err(|_| "SDK contract session lock poisoned")?
            .insert(
                session_id.to_owned(),
                SdkContractSession {
                    provider_session_id: provider_session_id.clone(),
                    workspace: request.cwd.to_path_buf(),
                },
            );
        Ok(provider_session_id)
    }

    #[allow(clippy::too_many_arguments)]
    fn settle_cancel<P, F>(
        &self,
        provider_session_id: &str,
        provider_turn_id: &str,
        snapshot: &mut AgentTurnSnapshot,
        part_id: &str,
        request: &AgentTurnRequest<'_, P>,
        cancel_already_received: bool,
        on_delta: &mut F,
    ) -> Result<AgentTurnOutput, AgentTurnFailure>
    where
        F: FnMut(&AgentTurnSnapshot, AcpStreamUpdate),
    {
        if !cancel_already_received {
            while request.cancel.try_recv().is_err() {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        if *self
            .cancel_write_failure
            .lock()
            .unwrap_or_else(|error| error.into_inner())
        {
            self.finish_turn(provider_session_id);
            return Err(AgentTurnFailure::unknown(ErrorInput::message(format!(
                "{} SDK contract cancellation write failed; provider outcome is unknown",
                self.config.adapter_id
            ))));
        }
        let acknowledged = *self
            .cancel_acknowledged
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if acknowledged {
            snapshot.mark_running_incomplete();
            self.finish_turn(provider_session_id);
            let assistant_message = snapshot.assistant_text();
            return Ok(AgentTurnOutput {
                stopped_before_dispatch: false,
                provider_duration_ms: None,
                native_tool_bindings: Vec::new(),
                tool_invocation_bindings: Vec::new(),
                provider_session_id: Some(provider_session_id.to_owned()),
                provider_turn_id: Some(provider_turn_id.to_owned()),
                provider_turns: vec![SessionProviderTurn {
                    provider_turn_id: provider_turn_id.to_owned(),
                    started_at_ms: Some(observed_now_ms()),
                    completed_at_ms: Some(observed_now_ms()),
                    duration_ms: Some(0),
                }],
                interrupted: true,
                assistant_message,
                parts: std::mem::take(&mut snapshot.parts),
            });
        }
        let sent_at = Instant::now();
        let mut late_output = 0usize;
        loop {
            let _ = request.cancel.try_recv();
            if late_output < 3 {
                late_output += 1;
                let part = snapshot.part_mut(part_id, SessionMessagePartKind::Text);
                part.provider_turn_id = Some(provider_turn_id.to_owned());
                part.provider_item_id = Some(format!("{provider_turn_id}:text"));
                part.status = SessionMessagePartStatus::Running;
                part.text.push_str("late");
                on_delta(
                    snapshot,
                    AcpSessionUpdateEffect::VisibleChanged.with_native_change(false),
                );
            } else {
                on_delta(
                    snapshot,
                    AcpSessionUpdateEffect::ControlOnly.with_native_change(false),
                );
            }
            if sent_at.elapsed() >= self.config.cancel_timeout {
                if let Some(part) = snapshot.parts.iter_mut().find(|part| part.id == part_id) {
                    part.status = SessionMessagePartStatus::Incomplete;
                }
                self.finish_turn(provider_session_id);
                return Err(AgentTurnFailure::unknown(ErrorInput::message(format!(
                    "{} turn cancellation timed out after {} seconds; provider outcome is unknown",
                    self.config.adapter_id,
                    self.config.cancel_timeout.as_secs()
                ))));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn finish_turn(&self, provider_session_id: &str) {
        if let Ok(mut turns) = self.turns.lock() {
            turns.remove(provider_session_id);
        }
    }
}

fn build_delivery(
    request: &AgentTurnRequest<'_, impl AcpPrompt>,
    adapter_id: &str,
    provider_session_id: &str,
) -> Result<SdkContractDelivery, ErrorInput> {
    let meta = request.prompt.supplement_meta().unwrap_or(Value::Null);
    let claim = meta.get(super::agent_input::CLAIM_KEY);
    let submission_id = claim
        .and_then(|claim| claim.get("turnId"))
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{adapter_id}-submission"));
    let mut items = Vec::new();
    let supplement = meta.get(super::agent_input::SUPPLEMENT_KEY);
    let instructions = supplement
        .and_then(|supplement| supplement.get("instructions"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let context = supplement
        .and_then(|supplement| supplement.get("context"))
        .filter(|context| !is_empty_context(context))
        .map(|context| serde_json::to_string(context).unwrap_or_default())
        .unwrap_or_default();
    if !instructions.trim().is_empty() || !context.is_empty() {
        items.push(SdkContractItem {
            kind: SdkContractItemKind::Instruction,
            text: format!("{instructions}\n{context}"),
        });
    }
    let user_text = request
        .prompt
        .text_blocks()?
        .iter()
        .filter_map(|block| block.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("");
    if !user_text.is_empty() {
        items.push(SdkContractItem {
            kind: SdkContractItemKind::User,
            text: user_text,
        });
    }
    for image in request.images {
        items.push(SdkContractItem {
            kind: SdkContractItemKind::Image,
            text: image.clone(),
        });
    }
    if items.is_empty() {
        return Err(ErrorInput::message(
            "SDK contract input has no deliverable content",
        ));
    }
    Ok(SdkContractDelivery {
        submission_id,
        provider_session_id: provider_session_id.to_owned(),
        items,
    })
}

fn is_empty_context(context: &Value) -> bool {
    match context {
        Value::Null => true,
        Value::Object(map) => map.is_empty(),
        Value::Array(items) => items.is_empty(),
        _ => false,
    }
}

fn observed_now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests;
