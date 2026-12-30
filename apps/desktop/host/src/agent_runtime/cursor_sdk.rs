use super::acp_process::{AcpProcess, AcpProcessOwners};
use super::acp_updates::{AcpSessionUpdateEffect, AcpStreamUpdate};
use super::agent_input::AcpPrompt;
use super::{AgentHistoryReadMode, AgentHistoryReadResult, Dispatch};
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
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod cut;
mod receipts;
mod session;
mod turn;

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
    pub(super) process: Arc<AcpProcess>,
    pending: Arc<Mutex<BTreeMap<u64, mpsc::Sender<Value>>>>,
    receipts: Arc<receipts::Receipts>,
    events: Arc<Mutex<BTreeMap<String, mpsc::Sender<Value>>>>,
    sessions: Mutex<BTreeMap<String, CursorSdkSession>>,
    release_finished: std::sync::Condvar,
    mcp_listener: Mutex<Option<Arc<super::acp_mcp_bridge::ProviderMcpListener>>>,
    bridges: Mutex<BTreeMap<String, Arc<super::acp_mcp_bridge::AcpMcpBridge>>>,
    cuts: cut::Cuts,
    next_id: AtomicU64,
    alive: Arc<AtomicBool>,
}

struct CursorSdkSession {
    provider_session_id: Option<String>,
    cwd: PathBuf,
    phase: SessionPhase,
    active_run: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SessionPhase {
    Opening,
    Open,
    Releasing,
    ReleasedForExit,
    RetryRelease,
    RetryBridge,
}

impl CursorSdkHost {
    #[cfg(test)]
    pub(super) fn start(config: CursorSdkConfig) -> Result<Self, ErrorInput> {
        Self::start_owned(config, &AcpProcessOwners::default())
    }

    pub(super) fn start_owned(
        config: CursorSdkConfig,
        owners: &AcpProcessOwners,
    ) -> Result<Self, ErrorInput> {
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
        // Only the process, pipes and exit fence are shared with ACP. This
        // bridge owns multiple SDK sessions and has no ACP close protocol.
        let (process, stdout, stderr) = owners.spawn_for_owner(
            &mut command,
            "Cursor SDK bridge",
            "",
            super::providers::provider_definition(super::providers::AcpProviderId::Cursor).local,
            true,
            None,
            None,
        )?;
        let pending: Arc<Mutex<BTreeMap<u64, mpsc::Sender<Value>>>> =
            Arc::new(Mutex::new(BTreeMap::new()));
        let events: Arc<Mutex<BTreeMap<String, mpsc::Sender<Value>>>> =
            Arc::new(Mutex::new(BTreeMap::new()));
        let alive = Arc::new(AtomicBool::new(true));
        let receipts = Arc::new(receipts::Receipts::default());
        let reader_receipts = Arc::clone(&receipts);
        let reader_pending = Arc::clone(&pending);
        let reader_events = Arc::clone(&events);
        let reader_alive = Arc::clone(&alive);
        let finish_pending = Arc::clone(&pending);
        let finish_events = Arc::clone(&events);
        let finish_alive = Arc::clone(&alive);
        let (startup_output, startup_error) = mpsc::channel();
        let initialized = Arc::new(AtomicBool::new(false));
        let ready = Arc::clone(&initialized);
        let readers = process.with_admission(|| {
            process.start_reader(
                "cursor-sdk-reader",
                move || {
                    let routes = agent_transport::Routes {
                        pending: &reader_pending,
                        sessions: &reader_events,
                        alive: &reader_alive,
                    };
                    for frame in agent_transport::json_lines(BufReader::new(stdout)) {
                        let value = frame.map_err(ErrorInput::source)?;
                        if let Some(id) = value.get("id").and_then(Value::as_u64) {
                            if let Some(observation) = reader_receipts.route(&routes, id, value) {
                                crate::runtime_log::host_diagnostics::record_observation(
                                    "cursorSdkBridge",
                                    observation,
                                );
                            }
                        } else if let Some(sender) = value
                            .get("sessionId")
                            .and_then(Value::as_str)
                            .and_then(|id| routes.session(id))
                        {
                            let _ = sender.send(value);
                        }
                    }
                    Ok(())
                },
                move |_| {
                    Routes {
                        pending: &finish_pending,
                        sessions: &finish_events,
                        alive: &finish_alive,
                    }
                    .disconnect(
                        &json!({"error":{"message":"Cursor SDK bridge disconnected"}}),
                        &json!({"event":"disconnected"}),
                    );
                },
            )?;
            process.start_reader(
                "cursor-sdk-stderr",
                move || {
                    let mut detail = String::new();
                    let mut diagnostics = crate::agents::DiagnosticLines::default();
                    for line in BufReader::new(stderr).lines() {
                        let line = line.map_err(ErrorInput::source)?;
                        let line = diagnostics.redact(&line);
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
                    Ok(())
                },
                |_| {},
            )
        });
        if let Err(error) = readers {
            process.retire();
            return Err(error);
        }
        let host = Self {
            config,
            process,
            pending,
            receipts,
            events,
            sessions: Mutex::new(BTreeMap::new()),
            release_finished: std::sync::Condvar::new(),
            mcp_listener: Mutex::new(None),
            bridges: Mutex::new(BTreeMap::new()),
            cuts: cut::Cuts::default(),
            next_id: AtomicU64::new(1),
            alive,
        };
        if let Err(error) = host.request("initialize", json!({}), REQUEST_TIMEOUT) {
            if let Err(handling) = host.process.request_normal_close() {
                return Err(ErrorInput::combined(
                    "Cursor SDK initialization and close failed",
                    vec![error, handling],
                ));
            }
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

    pub(super) fn release_sessions(&self, deadline: Instant) -> Result<(), ErrorInput> {
        let mut failures = Vec::new();
        for session in self.owned_session_ids()? {
            let timeout = deadline
                .saturating_duration_since(Instant::now())
                .min(Duration::from_secs(2));
            if let Err(error) = self.release_session_with_timeout(&session, timeout, true) {
                failures.push(error.context(format!(
                    "Cursor SDK Session {session} on bridge {} failed to release",
                    self.process.instance_id
                )));
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(ErrorInput::combined("Cursor SDK release failed", failures))
        }
    }

    pub(super) fn close_listener(&self, deadline: Instant, retry: bool) -> Result<(), ErrorInput> {
        let mut listener = self
            .mcp_listener
            .lock()
            .map_err(|_| "Cursor SDK listener lock poisoned")?;
        if let Some(owner) = listener.as_ref() {
            owner.close_until(deadline, retry)?;
            *listener = None;
        }
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn release_all(&self) {
        let deadline = Instant::now() + REQUEST_TIMEOUT;
        if let Err(error) = self
            .release_sessions(deadline)
            .and_then(|()| self.process.request_normal_close())
            .and_then(|()| self.close_listener(deadline, false))
        {
            let mut error =
                sdable_core::error::ErrorScope::named("agentTransportFailed").capture(error);
            crate::runtime_log::host_diagnostics::record(&mut error);
        }
    }

    pub(super) fn read_history(&self) -> Result<AgentHistoryReadResult, ErrorInput> {
        Ok(AgentHistoryReadResult::ResumeOnly)
    }

    pub(super) fn history_read_mode(&self) -> AgentHistoryReadMode {
        AgentHistoryReadMode::ResumeOnly
    }

    fn request(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, ErrorInput> {
        match self
            .exchange(method, params, timeout, None, None)
            .map_err(AgentTurnFailure::into_error)?
        {
            Dispatch::Forwarded(reply) => Ok(reply),
            Dispatch::Stopped => Err("Cursor SDK request interrupted".into()),
        }
    }

    fn exchange(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
        cancel: Option<&mpsc::Receiver<()>>,
        admission: Option<&super::supervisor::Admission>,
    ) -> Result<Dispatch<Value>, AgentTurnFailure> {
        if !self.is_initialized() {
            return Err("Cursor SDK bridge is not running".into());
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
        let session_id = params
            .get("sessionId")
            .and_then(Value::as_str)
            .map(str::to_owned);
        match self.write_request(id, method, params, cancel, admission) {
            Ok(Dispatch::Forwarded(())) => {}
            result => {
                let _ = routes.take_response(&id);
                if method == "steer" && result.as_ref().is_err_and(|err| !err.outcome_unknown) {
                    return Ok(Dispatch::Stopped);
                }
                result?;
                return Ok(Dispatch::Stopped);
            }
        }
        let value = receiver.recv_timeout(timeout).map_err(|error| {
            if method == "send" && error == RecvTimeoutError::Timeout {
                let reference = self.receipts.timeout(&routes, id, session_id, &receiver);
                return AgentTurnFailure::unknown(ErrorInput::message(format!(
                    "Cursor SDK bridge did not answer send in time (reference {reference})"
                )))
                .with_delivery(sdable_core::session::PromptDelivery::Admitted);
            }
            let _ = routes.take_response(&id);
            AgentTurnFailure::unknown(match error {
                RecvTimeoutError::Timeout => ErrorInput::message(format!(
                    "Cursor SDK bridge did not answer {method} in time"
                )),
                RecvTimeoutError::Disconnected => {
                    ErrorInput::from("Cursor SDK bridge disconnected")
                }
            })
        })?;
        if value.get("id").and_then(Value::as_u64) != Some(id) {
            return Err(AgentTurnFailure::unknown(
                "Cursor SDK bridge disconnected before reply",
            ));
        }
        if let Some(error) = value.get("error") {
            let cause = ErrorInput::message(crate::agents::redact_diagnostic_text(
                error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("Cursor SDK bridge request failed"),
            ));
            // Only a validated preflight refusal proves that no send was attempted.
            return Err(if method != "send" {
                cause.into()
            } else if receipts::not_sent(&value) {
                AgentTurnFailure::from(cause)
                    .with_delivery(sdable_core::session::PromptDelivery::NotSent)
            } else {
                AgentTurnFailure::unknown(cause)
            });
        }
        Ok(Dispatch::Forwarded(
            value.get("result").cloned().unwrap_or(Value::Null),
        ))
    }

    fn write_request(
        &self,
        id: u64,
        method: &str,
        params: Value,
        cancel: Option<&mpsc::Receiver<()>>,
        admission: Option<&super::supervisor::Admission>,
    ) -> Result<Dispatch<()>, AgentTurnFailure> {
        let line = serde_json::to_vec(&json!({"id": id, "method": method, "params": params}))
            .map_err(ErrorInput::source)?;
        let mut stdin = self
            .process
            .stdin
            .lock()
            .map_err(|_| "Cursor SDK bridge stdin lock poisoned")?;
        let stdin = stdin.as_mut().ok_or("Cursor SDK bridge stdin is closed")?;
        Dispatch::write(cancel, admission, || {
            stdin
                .write_all(&line)
                .and_then(|_| stdin.write_all(b"\n"))
                .and_then(|_| stdin.flush())
                .map_err(|error| {
                    ErrorInput::source(error).context("Could not write to the Cursor SDK bridge")
                })
        })
    }

    pub(super) fn active_run(&self, session_id: &str) -> Result<Option<String>, ErrorInput> {
        self.steering_run(session_id, true)
    }

    pub(super) fn steering_run(
        &self,
        session_id: &str,
        wait: bool,
    ) -> Result<Option<String>, ErrorInput> {
        let Some(sessions) = super::steering::lock_routes(&self.sessions, wait)? else {
            return Ok(None);
        };
        Ok(sessions
            .get(session_id)
            .and_then(|session| session.active_run.clone()))
    }

    pub(super) fn steer(
        &self,
        session_id: &str,
        text: String,
        claim_id: &str,
        run_id: &str,
        admission: Option<&super::supervisor::Admission>,
    ) -> Result<CursorSteerOutcome, ErrorInput> {
        if claim_id.is_empty() {
            return Err("Cursor SDK steering requires an input identity".into());
        }
        if self.active_run(session_id)?.as_deref() != Some(run_id) {
            return Ok(CursorSteerOutcome::NotDelivered);
        }
        let result = match self.exchange(
            "steer",
            json!({"sessionId": session_id, "text": text, "claimId": claim_id, "runId": run_id}),
            STEER_TIMEOUT,
            None,
            admission,
        ) {
            Ok(Dispatch::Forwarded(reply)) => reply,
            Ok(Dispatch::Stopped) => return Ok(CursorSteerOutcome::NotDelivered),
            Err(failure) => return Err(failure.into_error()),
        };
        let position = |receipt: &Value| -> Option<CursorSteerOutcome> {
            if receipt["outcome"] != "complete_delivered"
                || receipt["runId"].as_str() != Some(run_id)
            {
                return None;
            }
            Some(CursorSteerOutcome::Delivered {
                seq: receipt["seq"].as_u64()?,
                offset: receipt["offset"]
                    .as_str()
                    .filter(|value| !value.is_empty())?
                    .to_owned(),
            })
        };
        if let Some(delivery) = position(&result) {
            return Ok(delivery);
        }
        if matches!(
            result["outcome"].as_str(),
            Some("delivered_position_unknown" | "complete_delivered")
        ) && result["runId"].as_str() == Some(run_id)
        {
            let lookup = self.request("steer",json!({
                "sessionId":session_id,"runId":run_id,"claimId":claim_id,"text":text,"lookupOnly":true
            }),STEER_TIMEOUT);
            if let Ok(receipt) = &lookup
                && let Some(delivery) = position(receipt)
            {
                return Ok(delivery);
            }
            crate::runtime_log::host_diagnostics::record_observation(
                "cursorSdkSteering",
                json!({
                    "sessionId":session_id,"runId":run_id,"claimId":claim_id,
                    "outcome":"delivered_position_unknown",
                    "lookupError":lookup.err().map(|e|e.as_error().to_string())
                }),
            );
            return Ok(CursorSteerOutcome::DeliveredWithoutPosition);
        }
        match result.get("outcome").and_then(Value::as_str) {
            Some("queued") => Err(
                "Cursor SDK queued this input outside the original run. Do not resend it.".into(),
            ),
            Some("complete_delivered" | "delivered_position_unknown") => {
                Err("Cursor SDK steering receipt belongs to another run".into())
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
        self.process.retire();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum CursorSteerOutcome {
    Delivered { seq: u64, offset: String },
    DeliveredWithoutPosition,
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
        let error = ErrorInput::message(crate::agents::redact_diagnostic_text(message));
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

#[cfg(test)]
mod bridge_tests;
#[cfg(test)]
mod tests;
