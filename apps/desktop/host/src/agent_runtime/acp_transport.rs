use super::acp_permission::{AcpPermissionRegistry, AcpPermissionRoute};
use super::*;
use sdable_core::error::ErrorInput;
mod diagnostics;
mod lifecycle;
pub(super) mod native_steering;
pub(super) mod readers;

pub(super) const ACP_SUPPORTED_PROTOCOL_VERSION: u64 = 1;

pub(super) fn sdable_mcp_tool_identity(
    update: &Value,
    provider: AcpProviderId,
) -> Option<(&str, &str)> {
    provider_definition(provider)
        .local
        .mcp_tool_identity(update)
}

pub(super) fn sdable_mcp_permission_key(session_id: &str, tool_call_id: &str) -> String {
    format!("{session_id}\0{tool_call_id}")
}

pub(super) fn take_sdable_mcp_permission(
    request: &Value,
    provider: AcpProviderId,
    pending_sdable_mcp_calls: &mut BTreeMap<String, String>,
) -> Option<String> {
    if !provider_definition(provider).local.mcp_approval(request) {
        return None;
    }
    let session_id = request
        .pointer("/params/sessionId")
        .and_then(Value::as_str)?;
    let tool_call_id = request
        .pointer("/params/toolCall/toolCallId")
        .and_then(Value::as_str)?;
    pending_sdable_mcp_calls.remove(&sdable_mcp_permission_key(session_id, tool_call_id))
}

pub(super) fn acp_image_content(data_url: &str) -> Result<Value, ErrorInput> {
    let payload = data_url
        .strip_prefix("data:")
        .ok_or_else(|| "ACP image input was not a data URL")?;
    let (metadata, data) = payload
        .split_once(',')
        .ok_or_else(|| "ACP image data URL omitted its payload")?;
    let (mime_type, encoding) = metadata
        .split_once(';')
        .ok_or_else(|| "ACP image data URL omitted its encoding")?;
    if encoding != "base64" || !mime_type.starts_with("image/") || data.is_empty() {
        return Err("ACP image input must be a base64 image data URL".into());
    }
    Ok(json!({ "type": "image", "mimeType": mime_type, "data": data }))
}

pub(super) struct AcpServer {
    pub(super) sdable_session_id: String,
    pub(super) process: Arc<super::acp_process::AcpProcess>,
    pub(super) alive: Arc<AtomicBool>,
    pub(super) stdin: Arc<Mutex<Option<ChildStdin>>>,
    pub(super) pending: Arc<Mutex<BTreeMap<i64, mpsc::Sender<Value>>>>,
    pub(super) by_session: Arc<Mutex<BTreeMap<String, mpsc::Sender<Value>>>>,
    pub(super) steering_output: Arc<Mutex<BTreeMap<String, native_steering::SteeringOutputState>>>,
    pub(super) replaying: Arc<Mutex<BTreeSet<String>>>,
    pub(super) history_requests: Arc<super::acp_history::HistoryRequests>,
    pub(super) configurations: Arc<Mutex<super::acp_session_config::AcpSessionConfigurations>>,
    pub(super) permission_handlers: Arc<Mutex<BTreeMap<String, AcpPermissionRoute>>>,
    pub(super) permissions: AcpPermissionRegistry,
    pub(super) elicitations: super::acp_elicitation::AcpElicitationRegistry,
    pub(super) next_id: Arc<AtomicU64>,
    pub(super) display_name: String,
    pub(super) initialized_capabilities:
        Arc<super::connection_capabilities::AgentCapabilityProfile>,
    pub(super) connection_capabilities:
        Arc<Mutex<super::connection_capabilities::ConnectionCapabilities>>,
    pub(super) auth_methods: Vec<AcpAuthMethod>,
    pub(super) steering_transport_error: Option<ErrorInput>,
    pub(super) provider: AcpProviderId,
    pub(super) permission_mode: agents::AgentPermissionMode,
    pub(super) discovery_budget: Option<agents::ModelDiscoveryBudget>,
}

pub(super) struct OpenedSession {
    pub(super) session_id: String,
    pub(super) started: std::time::Instant,
}

pub(super) const ACP_TRANSPORT_CLOSED_KEY: &str = "$sdableTransportClosed";

impl AcpServer {
    pub(super) fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire) && self.process.is_open()
    }

    pub(super) fn command_id(&self) -> i64 {
        self.next_id.fetch_add(1, Ordering::Relaxed) as i64
    }

    pub(super) fn authenticate(&self, method_id: &str) -> Result<(), ErrorInput> {
        let method = self
            .auth_methods
            .iter()
            .find(|method| method.id == method_id)
            .ok_or_else(|| {
                format!(
                    "{} did not advertise authentication method {method_id}",
                    self.display_name
                )
            })
            .map_err(sdable_core::error::ErrorInput::message)?;
        if method.requires_terminal() {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "{} requires an interactive terminal login for {method_id}",
                self.display_name
            )));
        }
        self.request("authenticate", json!({ "methodId": method_id }))?;
        Ok(())
    }

    pub(super) fn write(&self, value: Value) -> Result<(), ErrorInput> {
        self.write_with_outcome(value)
            .map_err(agents::AgentTurnFailure::into_error)
    }

    pub(super) fn write_with_outcome(&self, value: Value) -> Result<(), agents::AgentTurnFailure> {
        let acquiring = matches!(
            value.get("method").and_then(Value::as_str),
            Some(
                "session/prompt"
                    | "session/new"
                    | "session/load"
                    | "session/resume"
                    | "session/set_config_option"
                    | "session/set_mode"
            )
        );
        let write = || -> Result<(), agents::AgentTurnFailure> {
            if acquiring {
                self.history_requests
                    .allow_request(value.get("id").and_then(Value::as_i64))?;
            }
            let mut configuration = self
                .configurations
                .lock()
                .map_err(|_| ErrorInput::from("ACP configuration lock poisoned"))?;
            if value.get("method").and_then(Value::as_str) == Some("session/prompt") {
                if !self.is_alive() {
                    return Err(ErrorInput::from(
                        "ACP connection is unavailable before Prompt dispatch",
                    )
                    .into());
                }
                let session = value
                    .pointer("/params/sessionId")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ErrorInput::from("ACP Prompt omitted sessionId"))?;
                configuration.verify_prompt(session)?;
            }
            configuration.sent(&value);
            let mut stdin = self.stdin.lock().map_err(|_| {
                ErrorInput::message(format!("{} ACP stdin lock poisoned", self.display_name))
            })?;
            let Some(stdin) = stdin.as_mut() else {
                drop(stdin);
                let error = self
                    .process
                    .input_close_interruption()?
                    .unwrap_or_else(|| ErrorInput::from("ACP connection is closing"));
                return Err(error.into());
            };
            agents::write_rpc(stdin, value).map_err(agents::AgentTurnFailure::unknown)
        };
        if acquiring {
            self.process.with_admission(|| Ok(write()))?
        } else {
            write()
        }
    }

    pub(super) fn request(&self, method: &str, params: Value) -> Result<Value, ErrorInput> {
        self.request_with_budget(method, params, self.discovery_budget)
            .map(|(_, result)| result)
    }

    #[cfg(test)]
    pub(super) fn cleanup_request(&self, method: &str, params: Value) -> Result<Value, ErrorInput> {
        self.request_with_budget(method, params, None)
            .map(|(_, result)| result)
    }

    fn request_with_budget(
        &self,
        method: &str,
        params: Value,
        budget: Option<agents::ModelDiscoveryBudget>,
    ) -> Result<(i64, Value), ErrorInput> {
        self.request_with_policy(method, params, budget, false)
    }

    pub(super) fn read_only_request(
        &self,
        method: &str,
        params: Value,
    ) -> Result<Value, ErrorInput> {
        self.request_with_policy(method, params, None, true)
            .map(|(_, value)| value)
    }

    fn request_with_policy(
        &self,
        method: &str,
        params: Value,
        budget: Option<agents::ModelDiscoveryBudget>,
        passive: bool,
    ) -> Result<(i64, Value), ErrorInput> {
        let provider_session_id = params
            .get("sessionId")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let failure = |error, id, phase| {
            self.request_failure(error, method, id, phase, provider_session_id.as_deref())
        };
        let timeout = match budget {
            Some(budget) => budget
                .remaining(method)
                .map_err(|error| failure(error, None, "prepare"))?,
            None => ACP_STARTUP_TIMEOUT,
        };
        let started = Instant::now();
        let id = self.command_id();
        let (sender, receiver) = mpsc::channel();
        {
            let mut pending = self.pending.lock().map_err(|_| {
                failure(
                    ErrorInput::message(format!("{} ACP request lock poisoned", self.display_name)),
                    Some(id),
                    "prepare",
                )
            })?;
            if !self.alive.load(Ordering::Acquire) {
                drop(pending);
                let error = self.process.input_close_interruption()?.unwrap_or_else(|| {
                    sdable_core::error::ErrorScope::named("agentTransportFailed")
                        .message("ACP response reader is closed; execution must not be replayed automatically")
                        .into()
                });
                return Err(failure(error, Some(id), "prepare"));
            }
            pending.insert(id, sender);
        }
        if let Err(error) = self.write(json!({
            "jsonrpc": "2.0", "id": id, "method": method, "params": params
        })) {
            if let Ok(mut pending) = self.pending.lock() {
                pending.remove(&id);
            }
            self.alive.store(false, Ordering::Release);
            return Err(failure(error, Some(id), "write"));
        }
        let remaining = match budget {
            Some(budget) => budget.remaining(method),
            None => Ok(timeout.saturating_sub(started.elapsed())),
        };
        let response = remaining.and_then(|timeout| {
            let received = if budget.is_none()
                && provider_definition(self.provider)
                    .local
                    .has_unbounded_request_wait(method)
            {
                receiver
                    .recv()
                    .map_err(|_| mpsc::RecvTimeoutError::Disconnected)
            } else {
                receiver.recv_timeout(timeout)
            };
            received.map_err(|error| {
                if matches!(error, mpsc::RecvTimeoutError::Timeout) {
                    budget.map_or_else(
                        || {
                            ErrorInput::source(error)
                                .context(format!("{} ACP {method} timed out", self.display_name))
                        },
                        |budget| budget.timed_out(method),
                    )
                } else {
                    ErrorInput::source(error)
                        .context(format!("{} ACP server disconnected", self.display_name))
                }
            })
        });
        if let Ok(mut pending) = self.pending.lock() {
            pending.remove(&id);
        }
        let response = response.map_err(|error| {
            if !passive {
                self.alive.store(false, Ordering::Release);
            }
            failure(error, Some(id), "wait")
        })?;
        if response
            .get(ACP_TRANSPORT_CLOSED_KEY)
            .and_then(Value::as_bool)
            == Some(true)
        {
            let error = match readers::closed_error(&response) {
                Some(error) => error.into(),
                None => self
                    .process
                    .input_close_interruption()?
                    .unwrap_or_else(|| "ACP response reader closed".into()),
            };
            return Err(failure(error, Some(id), "wait"));
        }
        match agents::rpc_response(&response, id) {
            Some(Ok(result)) => Ok((id, result.clone())),
            Some(Err(error)) => Err(failure(error, Some(id), "response")),
            None => Err(failure(
                sdable_core::error::ErrorInput::message(format!(
                    "{} ACP {method} did not return a response",
                    self.display_name
                )),
                Some(id),
                "response",
            )),
        }
    }

    pub(super) fn mcp_servers(
        &self,
        launcher: Option<&AcpMcpLauncher>,
        bridge: Option<&AcpMcpBridge>,
    ) -> Result<Vec<Value>, ErrorInput> {
        let Some(bridge) = bridge else {
            return Ok(Vec::new());
        };
        let launcher = AcpMcpLauncher::require(launcher, &self.display_name)?;
        Ok(vec![json!({
            "type": "stdio",
            "name": "sdable",
            "command": launcher.command,
            "args": [launcher.script, bridge.endpoint, bridge.token],
            "env": [],
        })])
    }

    pub(super) fn new_session(
        &self,
        cwd: &Path,
        model: &str,
        reasoning_effort: Option<&str>,
        service_tier: Option<&str>,
        title: Option<&str>,

        writable_roots: &[PathBuf],
        launcher: Option<&AcpMcpLauncher>,
        bridge: Option<&AcpMcpBridge>,
        on_opened: &mut dyn FnMut(&str, bool) -> Result<(), ErrorInput>,
    ) -> Result<String, ErrorInput> {
        let opened =
            self.new_session_unconfigured(cwd, title, writable_roots, launcher, bridge, on_opened)?;
        self.configure_session(&opened.session_id, model, reasoning_effort, service_tier)
            .map_err(|error| {
                self.request_failure(
                    error,
                    "session/new",
                    None,
                    "configure",
                    Some(&opened.session_id),
                )
            })?;
        crate::runtime_log::agent_timing::session_open(
            &self.sdable_session_id,
            "session/new",
            "new",
            opened.started.elapsed().as_millis() as u64,
        );
        Ok(opened.session_id)
    }

    pub(super) fn new_session_unconfigured(
        &self,
        cwd: &Path,
        title: Option<&str>,
        writable_roots: &[PathBuf],
        launcher: Option<&AcpMcpLauncher>,
        bridge: Option<&AcpMcpBridge>,
        on_opened: &mut dyn FnMut(&str, bool) -> Result<(), ErrorInput>,
    ) -> Result<OpenedSession, ErrorInput> {
        let started = std::time::Instant::now();
        let (request_id, result) = self.request_with_budget(
            "session/new",
            json!({
                "cwd": cwd,
                "additionalDirectories": writable_roots,
                "mcpServers": self.mcp_servers(launcher, bridge)?,
                "_meta": self.new_session_meta(title)?,
            }),
            self.discovery_budget,
        )?;
        let session_id = result
            .get("sessionId")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| {
                format!(
                    "{} ACP session/new did not return a sessionId",
                    self.display_name
                )
            })
            .map_err(|error| {
                self.request_failure(
                    ErrorInput::message(error),
                    "session/new",
                    Some(request_id),
                    "response",
                    None,
                )
            })?;
        let acquired = self.process.activate_provider_session(&session_id)?;
        on_opened(&session_id, acquired).map_err(|error| {
            self.request_failure(
                error,
                "session/new",
                Some(request_id),
                "bind",
                Some(&session_id),
            )
        })?;
        Ok(OpenedSession {
            session_id,
            started,
        })
    }

    pub(super) fn new_session_meta(&self, title: Option<&str>) -> Result<Value, ErrorInput> {
        let provider = provider_definition(self.provider);
        let mut metadata = session_title_meta(provider.shared.session_title_meta_key, title);
        provider.local.augment_new_session_meta(&mut metadata);
        let surface = super::mcp_registry::turn_surface(&self.sdable_session_id);
        if surface.is_some()
            && let Some(error) = self.initialized_capabilities.turn_surface_error.as_ref()
        {
            return Err(error.clone());
        }
        provider
            .local
            .project_turn_surface(&mut metadata, surface.as_deref())?;
        Ok(metadata)
    }

    pub(super) fn open_session(
        &self,
        provider_session_id: Option<&str>,
        cwd: &Path,
        model: &str,
        reasoning_effort: Option<&str>,
        service_tier: Option<&str>,
        title: Option<&str>,

        writable_roots: &[PathBuf],
        launcher: Option<&AcpMcpLauncher>,
        bridge: Option<&AcpMcpBridge>,
        on_opened: &mut dyn FnMut(&str, bool) -> Result<(), ErrorInput>,
    ) -> Result<String, ErrorInput> {
        if let Some(session_id) = provider_session_id {
            let open_started = std::time::Instant::now();
            let protocol = self.initialized_capabilities.protocol;
            let restore = provider_definition(self.provider)
                .local
                .restore_method(protocol)
                .ok_or_else(|| {
                    format!(
                        "{} does not advertise ACP conversation restore",
                        self.display_name
                    )
                })
                .map_err(sdable_core::error::ErrorInput::message)?;
            let (request_id, result, acquired) = self.restore_for_turn(
                restore.wire_method(),
                session_id,
                json!({
                    "sessionId": session_id,
                    "cwd": cwd,
                    "additionalDirectories": writable_roots,
                    "mcpServers": self.mcp_servers(launcher, bridge)?,
                    "_meta": self.new_session_meta(title)?,
                }),
            )?;
            if result
                .get("sessionId")
                .and_then(Value::as_str)
                .is_some_and(|returned| returned != session_id)
            {
                return Err(self.request_failure(
                    "ACP conversation restore returned a different sessionId".into(),
                    restore.wire_method(),
                    Some(request_id),
                    "response",
                    Some(session_id),
                ));
            }
            on_opened(session_id, acquired).map_err(|error| {
                self.request_failure(
                    error,
                    restore.wire_method(),
                    Some(request_id),
                    "bind",
                    Some(session_id),
                )
            })?;
            self.configure_session(session_id, model, reasoning_effort, service_tier)
                .map_err(|error| {
                    self.request_failure(
                        error,
                        restore.wire_method(),
                        None,
                        "configure",
                        Some(session_id),
                    )
                })?;
            crate::runtime_log::agent_timing::session_open(
                &self.sdable_session_id,
                restore.wire_method(),
                "restore",
                open_started.elapsed().as_millis() as u64,
            );
            return Ok(session_id.to_string());
        }
        self.new_session(
            cwd,
            model,
            reasoning_effort,
            service_tier,
            title,
            writable_roots,
            launcher,
            bridge,
            on_opened,
        )
    }

    pub(super) fn reopen_session(
        &self,
        provider_session_id: &str,
        cwd: &Path,
        model: &str,
        reasoning_effort: Option<&str>,
        service_tier: Option<&str>,
        title: Option<&str>,

        writable_roots: &[PathBuf],
        launcher: Option<&AcpMcpLauncher>,
        bridge: Option<&AcpMcpBridge>,
        on_opened: &mut dyn FnMut(&str, bool) -> Result<(), ErrorInput>,
    ) -> Result<(String, bool), ErrorInput> {
        if self.initialized_capabilities.protocol.restore.is_some() {
            if bridge.is_some() && self.initialized_capabilities.protocol.close_session {
                self.close_session(provider_session_id)?;
            }
            return self
                .open_session(
                    Some(provider_session_id),
                    cwd,
                    model,
                    reasoning_effort,
                    service_tier,
                    title,
                    writable_roots,
                    launcher,
                    bridge,
                    on_opened,
                )
                .map(|session_id| (session_id, false));
        }
        Err(sdable_core::error::ErrorInput::message(format!(
            "{} cannot restore its bound ACP Provider Session",
            self.display_name
        )))
    }

    pub(super) fn close_session(&self, provider_session_id: &str) -> Result<(), ErrorInput> {
        if !self.initialized_capabilities.protocol.close_session {
            return Ok(());
        }
        self.process
            .register_provider_session(provider_session_id)?;
        self.process
            .close_protocol_until(provider_session_id, Instant::now() + ACP_STARTUP_TIMEOUT)?;
        self.configurations
            .lock()
            .map_err(|_| "ACP configuration lock poisoned")?
            .closed(provider_session_id);
        Ok(())
    }
}

impl Drop for AcpServer {
    fn drop(&mut self) {
        self.permissions.cancel_all();
        self.elicitations.cancel_all();
        self.process.retire();
    }
}
