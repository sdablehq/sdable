use super::*;
use sdable_core::error::ErrorInput;

mod request_lifecycle;
pub(super) use request_lifecycle::HistoryRequests;

impl AcpHost {
    #[cfg(test)]
    pub(super) fn read_full_history(
        &self,
        session_id: &str,
        provider_session_id: &str,
        cwd: &Path,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
    ) -> Result<AgentHistoryReadResult, ErrorInput> {
        self.read_full_history_with_roots(
            session_id,
            provider_session_id,
            cwd,
            model,
            permission_mode,
            None,
        )
    }

    pub(super) fn read_full_history_with_roots(
        &self,
        session_id: &str,
        provider_session_id: &str,
        cwd: &Path,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
        roots: Option<&[PathBuf]>,
    ) -> Result<AgentHistoryReadResult, ErrorInput> {
        let existing = self
            .sessions
            .lock()
            .map_err(|_| "ACP Session lock poisoned")?
            .get(session_id)
            .cloned();
        if let Some(record) = existing.as_ref()
            && (record.provider_session_id != provider_session_id || record.cwd != cwd)
        {
            return Err("Bound Provider Session identity changed before history replay".into());
        }
        let retained = self
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?
            .get(session_id)
            .cloned()
            .filter(|server| server.is_alive() && server.process.accepts_work());
        let permission_mode = retained
            .as_ref()
            .and_then(|_| existing.as_ref())
            .map_or(permission_mode, |record| record.permission_mode);
        let (server, _) = match retained {
            Some(server) if server.process.mcp_bridge_is_running() => (server, false),
            _ => self.acquire_session_server(session_id, model, permission_mode)?,
        };
        server.require_history_request_idle()?;
        match server.initialized_capabilities.protocol.restore {
            Some(acp_contract::AcpSessionRestoreMethod::Load) => {}
            Some(acp_contract::AcpSessionRestoreMethod::Resume) => {
                return Ok(AgentHistoryReadResult::ResumeOnly);
            }
            None => return Ok(AgentHistoryReadResult::Unsupported),
        }
        let launcher = existing
            .as_ref()
            .and_then(|record| record.mcp_launcher.as_ref())
            .and_then(|_| self.current_mcp_launcher());
        let bridge = launcher
            .as_ref()
            .map(|_| self.ensure_bridge(session_id))
            .transpose()?;
        let mcp_servers = server.mcp_servers(launcher.as_ref(), bridge.as_deref())?;
        let writable_roots = roots
            .unwrap_or_else(|| {
                existing
                    .as_ref()
                    .map_or(&[][..], |record| record.writable_roots.as_slice())
            })
            .to_vec();
        let (_, messages) = server.load_history(
            session_id,
            provider_session_id,
            cwd,
            mcp_servers,
            &writable_roots,
        )?;
        let mut record = existing.unwrap_or(AcpSessionRecord {
            cwd: cwd.to_path_buf(),
            permission_mode,
            writable_roots: Vec::new(),
            provider_session_id: provider_session_id.to_owned(),
            mcp_launcher: None,
            projection_digest: None,
            material_receipt: Default::default(),
        });
        record.writable_roots = writable_roots;
        record.mcp_launcher = launcher;
        record.permission_mode = permission_mode;
        record.material_receipt = Default::default();
        self.sessions
            .lock()
            .map_err(|_| "ACP Session lock poisoned")?
            .insert(session_id.to_owned(), record);
        Ok(AgentHistoryReadResult::Replay(messages))
    }
}

impl AcpServer {
    pub(super) fn restore_for_turn(
        &self,
        method: &str,
        provider_session_id: &str,
        params: Value,
    ) -> Result<(i64, Value, bool), ErrorInput> {
        self.restore_for_turn_inner(method, provider_session_id, params)
            .map_err(|error| {
                self.request_failure(error, method, None, "prepare", Some(provider_session_id))
            })
    }

    fn restore_for_turn_inner(
        &self,
        method: &str,
        provider_session_id: &str,
        params: Value,
    ) -> Result<(i64, Value, bool), ErrorInput> {
        self.history_request(
            &self.sdable_session_id,
            provider_session_id,
            method,
            params,
            ACP_STARTUP_TIMEOUT,
            false,
        )
        .map(|(id, value, _, acquired)| (id, value, acquired))
    }

    pub(super) fn load_history(
        &self,
        sdable_session_id: &str,
        provider_session_id: &str,
        cwd: &Path,
        mcp_servers: Vec<Value>,
        writable_roots: &[PathBuf],
    ) -> Result<(Value, Vec<ReplayedMessage>), ErrorInput> {
        self.load_history_inner(
            sdable_session_id,
            provider_session_id,
            cwd,
            mcp_servers,
            writable_roots,
        )
        .map_err(|input| {
            let input = self.request_failure(
                input,
                "session/load",
                None,
                "prepare",
                Some(provider_session_id),
            );
            let mut error =
                sdable_core::error::ErrorScope::named("list_agent_events").capture(input);
            error.context["historyRead"] = json!({
                "sdableSessionId": sdable_session_id,
                "providerSessionId": provider_session_id,
                "mode": "fullReplay",
                "method": "session/load",
            });
            error.into()
        })
    }

    fn load_history_inner(
        &self,
        sdable_session_id: &str,
        provider_session_id: &str,
        cwd: &Path,
        mcp_servers: Vec<Value>,
        writable_roots: &[PathBuf],
    ) -> Result<(Value, Vec<ReplayedMessage>), ErrorInput> {
        if self.initialized_capabilities.protocol.restore
            != Some(acp_contract::AcpSessionRestoreMethod::Load)
        {
            return Err(ErrorInput::message(format!(
                "{} does not advertise ACP session/load",
                self.display_name
            )));
        }
        self.history_request(
            sdable_session_id,
            provider_session_id,
            "session/load",
            json!({
                "sessionId": provider_session_id,
                "cwd": cwd,
                "mcpServers": mcp_servers,
                "additionalDirectories": writable_roots,
            }),
            ACP_STARTUP_TIMEOUT,
            true,
        )
        .map(|(_, result, messages, _)| (result, messages))
    }

    fn history_request(
        &self,
        sdable_session_id: &str,
        provider_session_id: &str,
        method: &str,
        params: Value,
        timeout: Duration,
        collect_history: bool,
    ) -> Result<(i64, Value, Vec<ReplayedMessage>, bool), ErrorInput> {
        let timeout = match self.discovery_budget {
            Some(budget) => timeout.min(budget.remaining(method)?),
            None => timeout,
        };
        let request_id = self.command_id();
        let (mut guard, receiver) =
            self.history_requests
                .begin(request_id, sdable_session_id, provider_session_id)?;
        let failure = |error, phase| {
            self.request_failure(
                error,
                method,
                Some(request_id),
                phase,
                Some(provider_session_id),
            )
        };
        let acquired = self
            .process
            .activate_provider_session(provider_session_id)?;
        guard.dispatch();
        if let Err(error) = self.write_with_outcome(json!({
            "jsonrpc":"2.0", "id":request_id, "method":method, "params":params,
        })) {
            if !error.outcome_unknown {
                guard.unwritten();
            }
            return Err(failure(error.into_error(), "write"));
        }
        let deadline = Instant::now() + timeout;
        let mut replay = super::acp_history_replay::ReplayMessages::new(Arc::clone(
            &self.connection_capabilities,
        ));
        let result = loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break Err(failure(
                    ErrorInput::source(mpsc::RecvTimeoutError::Timeout)
                        .context(format!("{} ACP {method} timed out", self.display_name)),
                    "wait",
                ));
            }
            let value = receiver.recv_timeout(remaining).map_err(|error| {
                failure(
                    ErrorInput::source(error).context(format!(
                        "{} ACP {method} response wait failed",
                        self.display_name
                    )),
                    "wait",
                )
            })?;
            if value.get(ACP_TRANSPORT_CLOSED_KEY).and_then(Value::as_bool) == Some(true) {
                let error = super::acp_transport::readers::closed_error(&value)
                    .map(ErrorInput::from)
                    .unwrap_or_else(|| "ACP response reader closed".into());
                break Err(failure(error, "wait"));
            }
            if let Some(response) = agents::rpc_response(&value, request_id) {
                break response
                    .map(|result| result.clone())
                    .map_err(|error| failure(error, "response"));
            }
            if collect_history
                && value.get("method").and_then(Value::as_str) == Some("session/update")
            {
                replay
                    .update(&value, self.provider)
                    .map_err(|error| failure(error, "response"))?;
            }
        };
        drop(guard);
        let result = result?;
        if result
            .get("sessionId")
            .and_then(Value::as_str)
            .is_some_and(|returned| returned != provider_session_id)
        {
            return Err(failure(
                ErrorInput::message(format!("ACP {method} returned a different sessionId")),
                "response",
            ));
        }
        Ok((
            request_id,
            result,
            replay
                .finish()
                .map_err(|error| failure(error, "response"))?,
            acquired,
        ))
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod permission_tests;

#[cfg(test)]
mod idle_tests;

#[cfg(test)]
mod request_lifecycle_tests;
