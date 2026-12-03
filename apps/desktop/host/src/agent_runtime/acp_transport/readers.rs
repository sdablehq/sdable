use super::*;
use sdable_core::error::ScopedError;
use std::process::{ChildStderr, ChildStdout};

pub(super) struct ReaderState {
    pub(super) sdable_session_id: String,
    pub(super) pending: Arc<Mutex<BTreeMap<i64, mpsc::Sender<Value>>>>,
    pub(super) sessions: Arc<Mutex<BTreeMap<String, mpsc::Sender<Value>>>>,
    pub(super) replaying: Arc<Mutex<BTreeSet<String>>>,
    pub(super) history_requests: Arc<super::super::acp_history::HistoryRequests>,
    pub(super) configurations:
        Arc<Mutex<super::super::acp_session_config::AcpSessionConfigurations>>,
    pub(super) permission_handlers: Arc<Mutex<BTreeMap<String, AcpPermissionRoute>>>,
    pub(super) permissions: AcpPermissionRegistry,
    pub(super) elicitations: super::super::acp_elicitation::AcpElicitationRegistry,
    pub(super) provider: AcpProviderId,
    pub(super) connection_capabilities:
        Arc<Mutex<super::super::connection_capabilities::ConnectionCapabilities>>,
    pub(super) stdin: Arc<Mutex<Option<ChildStdin>>>,
    pub(super) alive: Arc<AtomicBool>,
}

impl ReaderState {
    fn read(&self, stdout: impl std::io::Read) -> Result<(), ErrorInput> {
        for line in BufReader::new(stdout).lines() {
            let line = line.map_err(ErrorInput::from)?;
            let Ok(value) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            match agents::json_rpc_envelope(&value) {
                agents::JsonRpcEnvelope::Response { id, .. } => {
                    if let Some(id) = id.as_i64() {
                        crate::runtime_log::agent_timing::acp_cancel(
                            "hostResponseRead",
                            &self.sdable_session_id,
                            id,
                            None,
                            Some(&value),
                        );
                        self.configurations
                            .lock()
                            .map_err(|_| "ACP configuration lock poisoned")?
                            .response(id, &value);
                    }
                    if let Some(id) = id.as_i64() {
                        let sender = self
                            .pending
                            .lock()
                            .ok()
                            .and_then(|mut requests| requests.remove(&id));
                        self.history_requests.complete(id);
                        if let Some(sender) = sender {
                            let _ = sender.send(value);
                        }
                    }
                }
                agents::JsonRpcEnvelope::Notification {
                    method: "session/update",
                    ..
                } => {
                    self.configurations
                        .lock()
                        .map_err(|_| "ACP configuration lock poisoned")?
                        .notification(&value);
                    if let Some(session_id) =
                        value.pointer("/params/sessionId").and_then(Value::as_str)
                        && let Some(update) = value.pointer("/params/update")
                        && self
                            .replaying
                            .lock()
                            .is_ok_and(|sessions| !sessions.contains(session_id))
                        && let Ok(routes) = self.permission_handlers.lock()
                        && let Some(route) = routes.get(session_id)
                    {
                        if self.provider == AcpProviderId::Codex {
                            route.observe_codex_mcp(session_id, update);
                        }
                        if let Some((tool_call_id, tool)) = sdable_mcp_tool_identity(update, self.provider)
                            && let Ok(mut matrix) = self.connection_capabilities.lock()
                            && matrix.observe(
                                super::super::connection_capabilities::ConnectionCapability::McpIdentity,
                                "session/update: adapter-validated MCP tool identity",
                            )
                        {
                            route.record_mcp_call(session_id, tool_call_id, tool);
                        }
                    }
                    if let Some(session_id) =
                        value.pointer("/params/sessionId").and_then(Value::as_str)
                        && let Ok(active) = self.sessions.lock()
                        && let Some(sender) = active.get(session_id)
                    {
                        let _ = sender.send(value);
                    }
                }
                agents::JsonRpcEnvelope::Request {
                    method: "session/request_permission",
                    ..
                } => {
                    let replaying = value
                        .pointer("/params/sessionId")
                        .and_then(Value::as_str)
                        .is_some_and(|session_id| {
                            self.replaying
                                .lock()
                                .is_ok_and(|sessions| sessions.contains(session_id))
                        });
                    let route = value
                        .pointer("/params/sessionId")
                        .and_then(Value::as_str)
                        .and_then(|session_id| {
                            self.permission_handlers
                                .lock()
                                .ok()?
                                .get(session_id)
                                .cloned()
                        });
                    self.permissions.dispatch(
                        &value,
                        route,
                        self.provider,
                        replaying,
                        &self.connection_capabilities,
                    );
                }
                agents::JsonRpcEnvelope::Notification {
                    method: "$/cancel_request",
                    ..
                } if self.connection_capabilities.lock().is_ok_and(|matrix| {
                    matrix.supports(
                        super::super::connection_capabilities::ConnectionCapability::Elicitation,
                    )
                }) =>
                {
                    if let Some(id) = value.pointer("/params/requestId") {
                        self.elicitations.cancel_request(id);
                    }
                }
                agents::JsonRpcEnvelope::Notification {
                    method: "elicitation/complete",
                    ..
                } if self.connection_capabilities.lock().is_ok_and(|matrix| {
                    matrix.supports(
                        super::super::connection_capabilities::ConnectionCapability::Elicitation,
                    )
                }) =>
                {
                    if let Some(id) = value
                        .pointer("/params/elicitationId")
                        .and_then(Value::as_str)
                    {
                        self.elicitations.complete_url(id);
                    }
                }
                agents::JsonRpcEnvelope::Request {
                    method: "elicitation/create",
                    ..
                } if self.connection_capabilities.lock().is_ok_and(|matrix| {
                    matrix.supports(
                        super::super::connection_capabilities::ConnectionCapability::Elicitation,
                    )
                }) =>
                {
                    let session = value.pointer("/params/sessionId").and_then(Value::as_str);
                    let replaying = session.is_some_and(|id| {
                        self.replaying
                            .lock()
                            .is_ok_and(|sessions| sessions.contains(id))
                    });
                    let route = session
                        .and_then(|id| self.permission_handlers.lock().ok()?.get(id).cloned());
                    self.elicitations.dispatch(&value, route, replaying);
                }
                agents::JsonRpcEnvelope::Notification { method, .. } => {
                    if let Some(session_id) = provider_definition(self.provider)
                        .local
                        .notification_session_id(method, &value)
                        && let Ok(active) = self.sessions.lock()
                        && let Some(sender) = active.get(session_id)
                    {
                        let _ = sender.send(value);
                    }
                }
                agents::JsonRpcEnvelope::Request { id, .. } => {
                    if let Ok(mut input) = self.stdin.lock()
                        && let Some(stdin) = input.as_mut()
                    {
                        agents::write_rpc(
                            stdin,
                            json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "error": {
                                    "code": -32601,
                                    "message": "Sdable did not advertise this ACP client method"
                                }
                            }),
                        )?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn close(&self, failure: Option<&ScopedError>) {
        self.connection_capabilities
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .transport_failed("ACP transport closed");
        self.history_requests.close();
        let mut waiting = Vec::new();
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.alive.store(false, Ordering::Release);
        waiting.extend(pending.values().cloned());
        pending.clear();
        drop(pending);
        let mut sessions = self
            .sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        waiting.extend(sessions.values().cloned());
        sessions.clear();
        drop(sessions);
        let mut closed = json!({(ACP_TRANSPORT_CLOSED_KEY):true});
        if let Some(error) = failure {
            closed["failure"] = json!(crate::response::native::minimal_failure(error));
        }
        for sender in waiting {
            if sender.send(closed.clone()).is_err() {
                continue;
            }
        }
        self.permissions.cancel_all();
        self.elicitations.cancel_all();
    }
}

pub(super) fn start(
    process: &super::super::acp_process::AcpProcess,
    state: Arc<ReaderState>,
    stdout: ChildStdout,
    stderr: ChildStderr,
    label: String,
) -> Result<(), ErrorInput> {
    let reader = Arc::clone(&state);
    let finish = std::panic::AssertUnwindSafe(Arc::clone(&state));
    process.start_reader(
        "acpStdout",
        std::panic::AssertUnwindSafe(move || reader.read(stdout)),
        move |failure| finish.as_ref().close(failure),
    )?;
    let session_id = state.sdable_session_id.clone();
    process.start_reader(
        "acpStderr",
        move || {
            for line in BufReader::new(stderr).lines() {
                let line = line.map_err(ErrorInput::from)?;
                crate::runtime_log::agent_timing::acp_sidecar_line(&session_id, &line);
                eprintln!("{label} ACP server: {line}");
            }
            Ok(())
        },
        |_| {},
    )?;
    Ok(())
}

pub(in crate::agent_runtime) fn closed_error(value: &Value) -> Option<ScopedError> {
    value
        .get(ACP_TRANSPORT_CLOSED_KEY)
        .and_then(Value::as_bool)
        .filter(|closed| *closed)?;
    crate::response::error_from_response(value.get("failure")?)
}

#[cfg(test)]
mod tests;
