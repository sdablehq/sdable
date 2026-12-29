use super::acp_updates::{AcpSessionUpdateEffect, AcpStreamUpdate};
use super::agent_input::AcpPrompt;
use super::{AgentHistoryReadMode, AgentHistoryReadResult};
use crate::agents::{
    AgentModelOption, AgentTurnFailure, AgentTurnOutput, AgentTurnRequest, AgentTurnSnapshot,
};
use agent_transport::{RegistrationError, Routes};
use sdable_core::error::ErrorInput;
use sdable_core::session::{SessionMessagePartKind, SessionMessagePartStatus, SessionProviderTurn};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(super) const CURSOR_SDK_CANCEL_TIMEOUT: Duration = Duration::from_secs(30);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const STEER_TIMEOUT: Duration = Duration::from_secs(20);
const EVENT_POLL: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CursorSdkConfig {
    pub adapter_id: String,
    pub node: PathBuf,
    pub script: PathBuf,
    pub mcp_host_script: Option<PathBuf>,
}

pub(super) struct CursorSdkHost {
    config: CursorSdkConfig,
    child: Mutex<Child>,
    stdin: Mutex<Option<ChildStdin>>,
    pending: Arc<Mutex<BTreeMap<u64, mpsc::Sender<Value>>>>,
    events: Arc<Mutex<BTreeMap<String, mpsc::Sender<Value>>>>,
    sessions: Mutex<BTreeMap<String, CursorSdkSession>>,
    mcp_listener: Mutex<Option<Arc<super::acp_mcp_bridge::ProviderMcpListener>>>,
    bridges: Mutex<BTreeMap<String, Arc<super::acp_mcp_bridge::AcpMcpBridge>>>,
    next_id: AtomicU64,
    alive: Arc<AtomicBool>,
}

struct CursorSdkSession {
    provider_session_id: String,
    cwd: PathBuf,
}

impl CursorSdkHost {
    #[expect(
        clippy::disallowed_methods,
        reason = "The Cursor SDK Host owns the bridge reader and stderr workers; every response, event or disconnect is settled into the Host's request and event routes"
    )]
    pub(super) fn start(config: CursorSdkConfig) -> Result<Self, ErrorInput> {
        if !config.script.is_file() {
            return Err(ErrorInput::message(format!(
                "Cursor SDK bridge is unavailable at {}",
                config.script.display()
            )));
        }
        let mut command = Command::new(&config.node);
        command
            .arg(&config.script)
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        sdable_core::node_runtime::configure_node_runtime_path(&mut command, &config.node)
            .map_err(sdable_core::error::ErrorInput::message)?;
        let mut child = command.spawn().map_err(|error| {
            ErrorInput::source(error).context("Could not start the Cursor SDK bridge")
        })?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| ErrorInput::message("Cursor SDK bridge stdin was unavailable"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| ErrorInput::message("Cursor SDK bridge stdout was unavailable"))?;
        let pending: Arc<Mutex<BTreeMap<u64, mpsc::Sender<Value>>>> =
            Arc::new(Mutex::new(BTreeMap::new()));
        let events: Arc<Mutex<BTreeMap<String, mpsc::Sender<Value>>>> =
            Arc::new(Mutex::new(BTreeMap::new()));
        let alive = Arc::new(AtomicBool::new(true));
        let reader_pending = Arc::clone(&pending);
        let reader_events = Arc::clone(&events);
        let reader_alive = Arc::clone(&alive);
        std::thread::Builder::new()
            .name("cursor-sdk-reader".into())
            .spawn(move || {
                let routes = agent_transport::Routes {
                    pending: &reader_pending,
                    sessions: &reader_events,
                    alive: &reader_alive,
                };
                for frame in agent_transport::json_lines(BufReader::new(stdout)) {
                    let Ok(value) = frame else { break };
                    let sender = if let Some(id) = value.get("id").and_then(Value::as_u64) {
                        routes.take_response(&id)
                    } else {
                        value
                            .get("sessionId")
                            .and_then(Value::as_str)
                            .and_then(|id| routes.session(id))
                    };
                    if let Some(sender) = sender {
                        let _ = sender.send(value);
                    }
                }
                routes.disconnect(
                    &json!({"error":{"message":"Cursor SDK bridge disconnected"}}),
                    &json!({"event":"disconnected"}),
                );
            })
            .map_err(|error| {
                ErrorInput::source(error).context("Could not observe the Cursor SDK bridge")
            })?;
        let stderr = child
            .stderr
            .take()
            .ok_or("Cursor SDK bridge stderr was unavailable")?;
        let (startup_output, startup_error) = mpsc::channel();
        let initialized = Arc::new(AtomicBool::new(false));
        let ready = Arc::clone(&initialized);
        std::thread::Builder::new()
            .name("cursor-sdk-stderr".into())
            .spawn(move || {
                let mut detail = String::new();
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    if ready.load(Ordering::Acquire) {
                        crate::runtime_log::host_diagnostics::record_observation(
                            "cursorSdkBridge",
                            json!({"operation": "cursorSdkBridge", "line": line}),
                        );
                    } else {
                        detail.extend(
                            line.chars()
                                .chain(['\n'])
                                .take(4096usize.saturating_sub(detail.len())),
                        );
                    }
                }
                let _ = startup_output.send(detail);
            })
            .map_err(|error| {
                ErrorInput::source(error).context("Could not observe Cursor SDK diagnostics")
            })?;
        let host = Self {
            config,
            child: Mutex::new(child),
            stdin: Mutex::new(Some(stdin)),
            pending,
            events,
            sessions: Mutex::new(BTreeMap::new()),
            mcp_listener: Mutex::new(None),
            bridges: Mutex::new(BTreeMap::new()),
            next_id: AtomicU64::new(1),
            alive,
        };
        if let Err(error) = host.request("initialize", json!({}), REQUEST_TIMEOUT) {
            host.release_all();
            if let Ok(detail) = startup_error.recv_timeout(Duration::from_secs(1))
                && !detail.trim().is_empty()
            {
                return Err(error.context(format!(
                    "Cursor SDK initialization failed: {}",
                    detail.trim()
                )));
            }
            return Err(error);
        }
        initialized.store(true, Ordering::Release);
        Ok(host)
    }

    pub(super) fn matches(&self, config: &CursorSdkConfig) -> bool {
        self.config == *config
    }

    pub(super) fn is_initialized(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }

    pub(super) fn supports_steering(&self) -> bool {
        true
    }

    pub(super) fn owned_session_ids(&self) -> Result<Vec<String>, ErrorInput> {
        Ok(self
            .sessions
            .lock()
            .map_err(|_| "Cursor SDK Session lock poisoned")?
            .keys()
            .cloned()
            .collect())
    }

    pub(super) fn release_session(&self, session_id: &str) -> Result<(), ErrorInput> {
        let existed = self
            .sessions
            .lock()
            .map_err(|_| "Cursor SDK Session lock poisoned")?
            .remove(session_id)
            .is_some();
        if existed {
            let _ = self.request("release", json!({"sessionId": session_id}), REQUEST_TIMEOUT);
        }
        if let Ok(mut bridges) = self.bridges.lock()
            && let Some(bridge) = bridges.remove(session_id)
        {
            let _ = bridge.close();
        }
        Ok(())
    }

    pub(super) fn release_all(&self) {
        let sessions = self
            .sessions
            .lock()
            .map(|mut sessions| std::mem::take(&mut *sessions))
            .unwrap_or_default();
        for session in sessions.keys() {
            let _ = self.request(
                "release",
                json!({"sessionId": session}),
                Duration::from_secs(2),
            );
        }
        if let Ok(mut bridges) = self.bridges.lock() {
            for (_, bridge) in std::mem::take(&mut *bridges) {
                let _ = bridge.close();
            }
        }
        if let Ok(mut listener) = self.mcp_listener.lock()
            && let Some(listener) = listener.take()
        {
            let _ = listener.close_until(Instant::now() + Duration::from_secs(2), false);
        }
        self.alive.store(false, Ordering::SeqCst);
        if let Ok(mut stdin) = self.stdin.lock() {
            *stdin = None;
        }
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    pub(super) fn read_history(&self) -> Result<AgentHistoryReadResult, ErrorInput> {
        Ok(AgentHistoryReadResult::ResumeOnly)
    }

    pub(super) fn history_read_mode(&self) -> AgentHistoryReadMode {
        AgentHistoryReadMode::ResumeOnly
    }

    fn request(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, ErrorInput> {
        if !self.is_initialized() {
            return Err(ErrorInput::message("Cursor SDK bridge is not running"));
        }
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let routes = Routes {
            pending: &self.pending,
            sessions: &self.events,
            alive: &self.alive,
        };
        let receiver = routes.register(id).map_err(|error| {
            ErrorInput::from(match error {
                RegistrationError::Closed => "Cursor SDK bridge is not running",
                RegistrationError::Duplicate => "Duplicate in-flight Cursor SDK request identity",
                RegistrationError::Poisoned => "Cursor SDK pending request lock poisoned",
            })
        })?;
        if let Err(error) = self.write_request(id, method, params) {
            let _ = routes.take_response(&id);
            return Err(error);
        }
        match receiver.recv_timeout(timeout) {
            Ok(value) => {
                if let Some(error) = value.get("error") {
                    return Err(ErrorInput::message(
                        error
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or("Cursor SDK bridge request failed"),
                    ));
                }
                Ok(value.get("result").cloned().unwrap_or(Value::Null))
            }
            Err(RecvTimeoutError::Timeout) => {
                let _ = routes.take_response(&id);
                Err(ErrorInput::message(format!(
                    "Cursor SDK bridge did not answer {method} in time"
                )))
            }
            Err(RecvTimeoutError::Disconnected) => {
                Err(ErrorInput::message("Cursor SDK bridge disconnected"))
            }
        }
    }

    fn write_request(&self, id: u64, method: &str, params: Value) -> Result<(), ErrorInput> {
        let line = serde_json::to_vec(&json!({"id": id, "method": method, "params": params}))
            .map_err(ErrorInput::source)?;
        {
            let mut stdin = self
                .stdin
                .lock()
                .map_err(|_| "Cursor SDK bridge stdin lock poisoned")?;
            let stdin = stdin
                .as_mut()
                .ok_or_else(|| ErrorInput::message("Cursor SDK bridge stdin is closed"))?;
            stdin
                .write_all(&line)
                .and_then(|_| stdin.write_all(b"\n"))
                .and_then(|_| stdin.flush())
                .map_err(|error| {
                    ErrorInput::source(error).context("Could not write to the Cursor SDK bridge")
                })?;
        }
        Ok(())
    }

    fn ensure_bridge(
        &self,
        session_id: &str,
    ) -> Result<Arc<super::acp_mcp_bridge::AcpMcpBridge>, ErrorInput> {
        let mut bridges = self
            .bridges
            .lock()
            .map_err(|_| "Cursor SDK MCP bridge lock poisoned")?;
        if let Some(bridge) = bridges.get(session_id) {
            return Ok(Arc::clone(bridge));
        }
        let mut listener = self
            .mcp_listener
            .lock()
            .map_err(|_| "Cursor SDK MCP listener lock poisoned")?;
        if listener.as_ref().is_none_or(|owner| !owner.is_running()) {
            *listener = Some(super::acp_mcp_bridge::ProviderMcpListener::start(
                &self.config.adapter_id,
            )?);
        }
        let bridge = Arc::new(super::acp_mcp_bridge::AcpMcpBridge::attach(
            Arc::clone(
                listener
                    .as_ref()
                    .expect("Cursor SDK MCP listener was prepared"),
            ),
            session_id.to_owned(),
        )?);
        bridges.insert(session_id.to_owned(), Arc::clone(&bridge));
        Ok(bridge)
    }

    fn mcp_params(&self, session_id: &str) -> Result<Value, ErrorInput> {
        let Some(mcp_host_script) = self.config.mcp_host_script.as_ref() else {
            return Ok(Value::Null);
        };
        let bridge = self.ensure_bridge(session_id)?;
        Ok(json!({
            "command": self.config.node,
            "args": [mcp_host_script, bridge.endpoint, bridge.token],
        }))
    }

    fn ensure_session(
        &self,
        session_id: &str,
        request: &AgentTurnRequest<'_, impl AcpPrompt>,
    ) -> Result<(String, bool), ErrorInput> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "Cursor SDK Session lock poisoned")?;
        if let Some(existing) = sessions.get(session_id) {
            if let Some(requested) = request.provider_session_id {
                if requested != existing.provider_session_id || request.cwd != existing.cwd {
                    return Err(ErrorInput::message(
                        "Provider Session identity or Workspace no longer matches this Session",
                    ));
                }
            } else {
                return Err(ErrorInput::message(
                    "Existing Provider Session requires its original identity",
                ));
            }
            return Ok((existing.provider_session_id.clone(), false));
        }
        let provider_session_id = request.provider_session_id.map(str::to_owned);
        let (agent_id, created) = match provider_session_id {
            Some(agent_id) => (agent_id, false),
            None => {
                let mcp = self.mcp_params(session_id)?;
                let result = self.request(
                    "agent",
                    json!({
                        "sessionId": session_id,
                        "cwd": request.cwd,
                        "model": request.model.unwrap_or_default(),
                        "reasoningEffort": request.reasoning_effort,
                        "serviceTier": request.service_tier,
                        "permissionMode": permission_mode_id(request.permission_mode),
                        "mcp": mcp,
                    }),
                    REQUEST_TIMEOUT,
                )?;
                let agent_id = result
                    .get("agentId")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ErrorInput::message("Cursor SDK omitted its agent identity"))?
                    .to_owned();
                (agent_id, true)
            }
        };
        if !created {
            let mcp = self.mcp_params(session_id)?;
            let result = self.request(
                "agent",
                json!({
                    "sessionId": session_id,
                    "agentId": agent_id,
                    "cwd": request.cwd,
                    "model": request.model.unwrap_or_default(),
                    "reasoningEffort": request.reasoning_effort,
                    "serviceTier": request.service_tier,
                    "permissionMode": permission_mode_id(request.permission_mode),
                    "mcp": mcp,
                }),
                REQUEST_TIMEOUT,
            )?;
            let resumed = result
                .get("agentId")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    ErrorInput::message("Cursor SDK omitted its resumed agent identity")
                })?
                .to_owned();
            if resumed != agent_id {
                return Err(ErrorInput::message(
                    "Cursor SDK resumed a different agent identity",
                ));
            }
        }
        sessions.insert(
            session_id.to_owned(),
            CursorSdkSession {
                provider_session_id: agent_id.clone(),
                cwd: request.cwd.to_path_buf(),
            },
        );
        Ok((agent_id, created))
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
        if let Err(error) = super::permission::validate_cursor_permission(request.permission_mode) {
            return Err(error.into());
        }
        let (text, images) =
            match build_prompt(&request.prompt, request.images, request.image_offsets) {
                Ok(prompt) => prompt,
                Err(error) => return Err(error.into()),
            };
        let (agent_id, created) = match self.ensure_session(session_id, &request) {
            Ok(session) => session,
            Err(error) => return Err(error.into()),
        };
        if created && let Err(error) = on_opened(&agent_id, request.cwd) {
            let _ = self.release_session(session_id);
            return Err(AgentTurnFailure::unknown(error));
        }
        let (sender, receiver) = mpsc::channel();
        if let Ok(mut events) = self.events.lock() {
            events.insert(session_id.to_owned(), sender);
        }
        let mcp = match self.mcp_params(session_id) {
            Ok(mcp) => mcp,
            Err(error) => {
                if let Ok(mut events) = self.events.lock() {
                    events.remove(session_id);
                }
                return Err(AgentTurnFailure::from(error));
            }
        };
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
        let accepted = self.request("send", params, REQUEST_TIMEOUT);
        let accepted = match accepted {
            Ok(accepted) => accepted,
            Err(error) => {
                if let Ok(mut events) = self.events.lock() {
                    events.remove(session_id);
                }
                return Err(AgentTurnFailure::from(error));
            }
        };
        let run_id = match accepted
            .get("runId")
            .and_then(Value::as_str)
            .filter(|run_id| !run_id.is_empty())
        {
            Some(run_id) => run_id.to_owned(),
            None => {
                if let Ok(mut events) = self.events.lock() {
                    events.remove(session_id);
                }
                return Err(AgentTurnFailure::from(ErrorInput::message(
                    "Cursor SDK omitted its run identity",
                )));
            }
        };
        if let Err(error) = on_dispatched() {
            let _ = self.request("cancel", json!({"sessionId": session_id}), REQUEST_TIMEOUT);
            if let Ok(mut events) = self.events.lock() {
                events.remove(session_id);
            }
            return Err(AgentTurnFailure::unknown(error));
        }
        let started_at_ms = observed_now_ms();
        let mut snapshot = AgentTurnSnapshot::default();
        let mut cancelled = false;
        let mut cancel_deadline: Option<Instant> = None;
        let terminal = loop {
            if !cancelled && request.cancel.try_recv().is_ok() {
                cancelled = true;
                cancel_deadline = Some(Instant::now());
                if let Err(error) =
                    self.request("cancel", json!({"sessionId": session_id}), REQUEST_TIMEOUT)
                {
                    if let Ok(mut events) = self.events.lock() {
                        events.remove(session_id);
                    }
                    let mut failure = AgentTurnFailure::unknown(error);
                    failure = failure.with_handling_error(ErrorInput::message(
                        "Cursor SDK cancellation could not be confirmed",
                    ));
                    return Err(failure);
                }
            }
            match receiver.recv_timeout(EVENT_POLL) {
                Ok(event) => {
                    if event.get("event").and_then(Value::as_str) == Some("disconnected") {
                        if let Ok(mut events) = self.events.lock() {
                            events.remove(session_id);
                        }
                        return Err(AgentTurnFailure::unknown(ErrorInput::message(
                            "Cursor SDK bridge disconnected after dispatch; provider outcome is unknown",
                        )));
                    }
                    if let Some(failure) = apply_event(&mut snapshot, &run_id, &event, on_delta) {
                        if let Ok(mut events) = self.events.lock() {
                            events.remove(session_id);
                        }
                        return Err(failure);
                    }
                    if matches!(
                        event.get("event").and_then(Value::as_str),
                        Some("turn-completed" | "turn-failed" | "turn-cancelled")
                    ) {
                        break event;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    if let Ok(mut events) = self.events.lock() {
                        events.remove(session_id);
                    }
                    return Err(AgentTurnFailure::unknown(ErrorInput::message(
                        "Cursor SDK bridge disconnected after dispatch; provider outcome is unknown",
                    )));
                }
            }
            if let Some(deadline) = cancel_deadline
                && deadline.elapsed() >= CURSOR_SDK_CANCEL_TIMEOUT
            {
                snapshot.mark_running_incomplete();
                if let Ok(mut events) = self.events.lock() {
                    events.remove(session_id);
                }
                return Err(AgentTurnFailure::unknown(ErrorInput::message(
                    "Cursor SDK turn cancellation timed out after 30 seconds; provider outcome is unknown",
                )));
            }
        };
        if let Ok(mut events) = self.events.lock() {
            events.remove(session_id);
        }
        if terminal.get("event").and_then(Value::as_str) == Some("turn-failed") {
            let message = terminal
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("Cursor SDK run failed");
            return Err(AgentTurnFailure::from(ErrorInput::message(message)));
        }
        let interrupted =
            cancelled || terminal.get("event").and_then(Value::as_str) == Some("turn-cancelled");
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
        on_delta(
            &snapshot,
            AcpSessionUpdateEffect::ControlOnly.with_native_change(false),
        );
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
        let completed_at_ms = observed_now_ms();
        let duration_ms = terminal.get("durationMs").and_then(Value::as_u64);
        Ok(AgentTurnOutput {
            provider_duration_ms: duration_ms,
            native_tool_bindings: Vec::new(),
            tool_invocation_bindings: Vec::new(),
            provider_session_id: Some(agent_id),
            provider_turn_id: Some(run_id.clone()),
            provider_turns: vec![SessionProviderTurn {
                provider_turn_id: run_id,
                started_at_ms: Some(started_at_ms),
                completed_at_ms: Some(completed_at_ms),
                duration_ms,
            }],
            interrupted,
            assistant_message,
            parts: snapshot.parts,
        })
    }

    pub(super) fn steer(
        &self,
        session_id: &str,
        text: String,
        claim_id: &str,
    ) -> Result<CursorSteerOutcome, ErrorInput> {
        let result = self.request(
            "steer",
            json!({"sessionId": session_id, "text": text, "claimId": claim_id}),
            STEER_TIMEOUT,
        )?;
        match result.get("outcome").and_then(Value::as_str) {
            Some("complete_delivered" | "delivered_position_unknown" | "queued") => {
                Ok(CursorSteerOutcome::Delivered)
            }
            Some("revert_to_followup") => Ok(CursorSteerOutcome::NotDelivered),
            Some("unknown") => Err(ErrorInput::message(
                "Cursor SDK could not prove the earlier steering delivery; the input is not resent",
            )),
            Some(other) => Err(ErrorInput::message(format!(
                "Cursor SDK returned an unsupported steering outcome: {other}"
            ))),
            None => Err(ErrorInput::message(
                "Cursor SDK omitted its steering outcome",
            )),
        }
    }
}

impl Drop for CursorSdkHost {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::SeqCst);
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CursorSteerOutcome {
    Delivered,
    NotDelivered,
}

pub(super) fn permission_mode_id(mode: crate::agents::AgentPermissionMode) -> &'static str {
    match mode {
        crate::agents::AgentPermissionMode::FullAccess => "fullAccess",
        crate::agents::AgentPermissionMode::ApproveForMe => "approveForMe",
        crate::agents::AgentPermissionMode::RequestApproval => "requestApproval",
    }
}

pub(super) fn build_steering_text(prompt: &impl AcpPrompt) -> Result<String, ErrorInput> {
    build_prompt(prompt, &[], &[]).map(|(text, _)| text)
}

fn build_prompt(
    prompt: &impl AcpPrompt,
    images: &[String],
    image_offsets: &[usize],
) -> Result<(String, Vec<Value>), ErrorInput> {
    if !image_offsets.is_empty() {
        return Err(ErrorInput::message(
            "Cursor SDK input cannot preserve ordered image positions",
        ));
    }
    let body = prompt
        .text_blocks()?
        .iter()
        .filter_map(|block| block.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("");
    let text = if prompt.requires_supplement() {
        let meta = prompt
            .supplement_meta()
            .ok_or_else(|| ErrorInput::message("Cursor SDK input omitted its Sdable frame"))?;
        let claim = meta
            .get(super::agent_input::CLAIM_KEY)
            .ok_or_else(|| ErrorInput::message("Cursor SDK input omitted its input claim"))?;
        let supplement = meta
            .get(super::agent_input::SUPPLEMENT_KEY)
            .map(|supplement| {
                let instructions = supplement
                    .get("instructions")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let context = supplement.get("context").filter(|context| match context {
                    Value::Null => false,
                    Value::Object(map) => !map.is_empty(),
                    Value::Array(items) => !items.is_empty(),
                    _ => true,
                });
                match context {
                    None => instructions.to_owned(),
                    Some(context) => format!(
                        "{instructions}\n\n{}",
                        serde_json::to_string(context).unwrap_or_default()
                    ),
                }
            })
            .unwrap_or_default();
        let frame = super::sdable_frame::frame(
            claim
                .get("sessionId")
                .and_then(Value::as_str)
                .ok_or_else(|| ErrorInput::message("Input claim omitted its Session"))?,
            claim
                .get("turnId")
                .and_then(Value::as_str)
                .ok_or_else(|| ErrorInput::message("Input claim omitted its Turn"))?,
            claim
                .get("userEventId")
                .and_then(Value::as_str)
                .ok_or_else(|| ErrorInput::message("Input claim omitted its user event"))?,
            &body,
            &supplement,
        )?;
        format!("{frame}\n{body}")
    } else {
        body
    };
    if text.is_empty() && images.is_empty() {
        return Err(ErrorInput::message(
            "Cursor SDK input has no deliverable content",
        ));
    }
    let images = images
        .iter()
        .map(|image| cursor_image(image))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((text, images))
}

fn cursor_image(data_url: &str) -> Result<Value, ErrorInput> {
    let payload = data_url
        .strip_prefix("data:")
        .ok_or_else(|| ErrorInput::message("Cursor image input was not a data URL"))?;
    let (metadata, data) = payload
        .split_once(',')
        .ok_or_else(|| ErrorInput::message("Cursor image data URL omitted its payload"))?;
    let (mime_type, encoding) = metadata
        .split_once(';')
        .ok_or_else(|| ErrorInput::message("Cursor image data URL omitted its encoding"))?;
    if encoding != "base64" || !mime_type.starts_with("image/") || data.is_empty() {
        return Err(ErrorInput::message(
            "Cursor image input must be a base64 image data URL",
        ));
    }
    Ok(json!({"mimeType": mime_type, "data": data}))
}

fn apply_event<F>(
    snapshot: &mut AgentTurnSnapshot,
    run_id: &str,
    event: &Value,
    on_delta: &mut F,
) -> Option<AgentTurnFailure>
where
    F: FnMut(&AgentTurnSnapshot, AcpStreamUpdate),
{
    let kind = event.get("event").and_then(Value::as_str)?;
    let visible = match kind {
        "delta" => {
            let text = event
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if text.is_empty() {
                return None;
            }
            let part = snapshot.part_mut(
                &format!("cursor:{run_id}:text"),
                SessionMessagePartKind::Text,
            );
            part.provider_turn_id = Some(run_id.to_owned());
            part.provider_item_id = Some(format!("{run_id}:text"));
            part.text.push_str(text);
            part.status = SessionMessagePartStatus::Running;
            true
        }
        "thinking" => {
            let text = event
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if text.is_empty() {
                return None;
            }
            let part = snapshot.part_mut(
                &format!("cursor:{run_id}:reasoning"),
                SessionMessagePartKind::Reasoning,
            );
            part.provider_turn_id = Some(run_id.to_owned());
            part.provider_item_id = Some(format!("{run_id}:reasoning"));
            part.text.push_str(text);
            part.status = SessionMessagePartStatus::Running;
            true
        }
        "tool" => {
            let call_id = event
                .get("callId")
                .and_then(Value::as_str)
                .unwrap_or("tool");
            let tool_call = event.get("toolCall").cloned().unwrap_or(Value::Null);
            let part = snapshot.part_mut(
                &format!("cursor:{run_id}:tool:{call_id}"),
                SessionMessagePartKind::ToolCall,
            );
            part.provider_turn_id = Some(run_id.to_owned());
            part.provider_item_id = Some(format!("{run_id}:tool:{call_id}"));
            part.tool_name = tool_call
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .or_else(|| {
                    tool_call
                        .get("type")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                });
            part.arguments = tool_call
                .get("args")
                .map(|args| args.to_string())
                .or_else(|| part.arguments.clone());
            part.result = tool_call
                .get("result")
                .map(|result| result.to_string())
                .or_else(|| part.result.clone());
            part.status = match event.get("status").and_then(Value::as_str) {
                Some("completed") => SessionMessagePartStatus::Complete,
                Some("failed" | "error") => SessionMessagePartStatus::Failed,
                _ => SessionMessagePartStatus::Running,
            };
            true
        }
        "diagnostic" => false,
        _ => false,
    };
    if visible {
        on_delta(
            snapshot,
            AcpSessionUpdateEffect::VisibleChanged.with_native_change(false),
        );
    }
    None
}

pub(super) fn read_catalog(
    node: &Path,
    script: &Path,
    cwd: &Path,
    budget: crate::agents::ModelDiscoveryBudget,
) -> Result<Vec<AgentModelOption>, ErrorInput> {
    let mut command = Command::new(node);
    command
        .arg(script)
        .arg("models")
        .current_dir(cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    sdable_core::node_runtime::configure_node_runtime_path(&mut command, node)
        .map_err(sdable_core::error::ErrorInput::message)?;
    let output = crate::agents::run_model_command_blocking(command, budget)?;
    let value: Value = serde_json::from_slice(&output.stdout).map_err(|error| {
        ErrorInput::source(error).context("Cursor SDK catalog returned invalid diagnostics")
    })?;
    if !output.status.success() || value.get("error").is_some() {
        let error = value.get("error").cloned().unwrap_or(Value::Null);
        let code = error
            .get("code")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("Cursor SDK catalog could not be read");
        let error = ErrorInput::message(message);
        return if code == "authentication_required" {
            Err(crate::agents::authentication_required(error))
        } else {
            Err(error)
        };
    }
    parse_cursor_models(&value)
}

pub(super) fn select_model_parameters(
    options: Vec<AgentModelOption>,
    model: &str,
    name: String,
    description: Option<String>,
    is_default: bool,
) -> Result<AgentModelOption, ErrorInput> {
    let mut option = options
        .into_iter()
        .find(|option| option.id == model)
        .ok_or_else(|| {
            ErrorInput::message(format!(
                "Cursor SDK catalog no longer contains the selected model {model}"
            ))
        })?;
    option.name = name;
    option.description = description.or(option.description);
    option.is_default = is_default;
    Ok(option)
}

pub(super) fn parse_cursor_models(value: &Value) -> Result<Vec<AgentModelOption>, ErrorInput> {
    let models = value
        .get("models")
        .and_then(Value::as_array)
        .ok_or_else(|| ErrorInput::message("Cursor SDK catalog omitted its models"))?;
    let options = models
        .iter()
        .enumerate()
        .map(|(index, model)| cursor_model_option(model, index == 0))
        .collect::<Vec<_>>();
    if options.is_empty() {
        return Err(ErrorInput::message("Cursor SDK catalog is empty"));
    }
    Ok(options)
}

fn cursor_model_option(model: &Value, is_default: bool) -> AgentModelOption {
    let id = model.get("id").and_then(Value::as_str).unwrap_or_default();
    let parameters = model
        .get("parameters")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let reasoning = parameters
        .iter()
        .find(|parameter| parameter_dimension(parameter) == Some("reasoning"));
    let speed = parameters
        .iter()
        .find(|parameter| parameter_dimension(parameter) == Some("speed"));
    let reasoning_values = parameter_values(reasoning);
    let speed_values = parameter_values(speed);
    let default_params = default_variant_params(model);
    AgentModelOption {
        provider_id: None,
        id: id.to_owned(),
        name: model
            .get("displayName")
            .and_then(Value::as_str)
            .filter(|name| !name.is_empty())
            .unwrap_or(id)
            .to_owned(),
        description: model
            .get("description")
            .and_then(Value::as_str)
            .map(str::to_owned),
        is_default,
        input_modalities: vec!["text".into(), "image".into()],
        image_input: Default::default(),
        default_reasoning_effort: reasoning
            .and_then(|parameter| parameter.get("id").and_then(Value::as_str))
            .and_then(|parameter_id| default_param(&default_params, parameter_id))
            .or_else(|| reasoning_values.first().cloned()),
        supported_reasoning_efforts: reasoning_values,
        default_service_tier: speed
            .and_then(|parameter| parameter.get("id").and_then(Value::as_str))
            .and_then(|parameter_id| default_param(&default_params, parameter_id))
            .or_else(|| speed_values.first().cloned()),
        supported_service_tiers: speed_values,
    }
}

fn parameter_dimension(parameter: &Value) -> Option<&'static str> {
    let text = format!(
        "{} {}",
        parameter
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default(),
        parameter
            .get("displayName")
            .and_then(Value::as_str)
            .unwrap_or_default()
    )
    .to_lowercase();
    if text.contains("reason") || text.contains("effort") || text.contains("thinking") {
        Some("reasoning")
    } else if text.contains("speed") || text.contains("tier") || text.contains("fast") {
        Some("speed")
    } else {
        None
    }
}

fn parameter_values(parameter: Option<&Value>) -> Vec<String> {
    parameter
        .and_then(|parameter| parameter.get("values"))
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(|value| value.get("value").and_then(Value::as_str))
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn default_variant_params(model: &Value) -> Vec<(String, String)> {
    let variants = model
        .get("variants")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let variant = variants
        .iter()
        .find(|variant| variant.get("isDefault").and_then(Value::as_bool) == Some(true))
        .or_else(|| variants.first());
    variant
        .and_then(|variant| variant.get("params"))
        .and_then(Value::as_array)
        .map(|params| {
            params
                .iter()
                .filter_map(|param| {
                    Some((
                        param.get("id").and_then(Value::as_str)?.to_owned(),
                        param.get("value").and_then(Value::as_str)?.to_owned(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn default_param(params: &[(String, String)], parameter_id: &str) -> Option<String> {
    params
        .iter()
        .find(|(id, _)| id == parameter_id)
        .map(|(_, value)| value.clone())
}

fn observed_now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod bridge_tests;
#[cfg(test)]
mod tests;
