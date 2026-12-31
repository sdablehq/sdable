use super::*;
use crate::agent_runtime::acp_mcp_bridge;

impl CursorSdkHost {
    pub(in crate::agent_runtime) fn require_session_ready(
        &self,
        id: &str,
    ) -> Result<(), ErrorInput> {
        if self
            .sessions
            .lock()
            .map_err(|_| "Cursor SDK Session lock poisoned")?
            .get(id)
            .is_some_and(|session| session.phase != SessionPhase::Open)
        {
            return Err("Cursor SDK Session has not completed opening or release".into());
        }
        Ok(())
    }

    pub(in crate::agent_runtime) fn owned_session_ids(&self) -> Result<Vec<String>, ErrorInput> {
        let mut ids = self
            .sessions
            .lock()
            .map_err(|_| "Cursor SDK Session lock poisoned")?
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        ids.extend(
            self.bridges
                .lock()
                .map_err(|_| "Cursor SDK MCP bridge lock poisoned")?
                .keys()
                .cloned(),
        );
        Ok(ids.into_iter().collect())
    }

    pub(in crate::agent_runtime) fn release_session(
        &self,
        session_id: &str,
    ) -> Result<(), ErrorInput> {
        self.release_session_with_timeout(session_id, REQUEST_TIMEOUT, false)
    }

    pub(super) fn release_session_with_timeout(
        &self,
        session_id: &str,
        timeout: Duration,
        for_exit: bool,
    ) -> Result<(), ErrorInput> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "Cursor SDK Session lock poisoned")?;
        if self
            .events
            .lock()
            .map_err(|_| "Cursor SDK event lock poisoned")?
            .contains_key(session_id)
        {
            return Err("Cursor SDK Session is in use".into());
        }
        // Application and project close run concurrently. Join the release
        // already in progress without issuing a second provider request.
        let releasing = |sessions: &mut BTreeMap<String, CursorSdkSession>| {
            sessions
                .get(session_id)
                .is_some_and(|s| s.phase == SessionPhase::Releasing)
        };
        let joining = releasing(&mut sessions);
        if joining {
            (sessions, _) = self
                .release_finished
                .wait_timeout_while(sessions, timeout, releasing)
                .map_err(|_| "Cursor SDK Session lock poisoned")?;
        }
        let Some(session) = sessions.get_mut(session_id) else {
            drop(sessions);
            return if joining {
                Ok(())
            } else {
                self.close_bridge(session_id, false)
            };
        };
        if session.phase == SessionPhase::ReleasedForExit {
            if !for_exit {
                sessions.remove(session_id);
            }
            return Ok(());
        }
        if joining {
            return Err("Cursor SDK Session release is still unconfirmed".into());
        }
        if session.phase == SessionPhase::Opening {
            return Err("Cursor SDK Session is still opening".into());
        }
        let retry_bridge = session.phase == SessionPhase::RetryBridge;
        session.phase = SessionPhase::Releasing;
        drop(sessions);

        self.finish_release(session_id, retry_bridge, None, timeout, for_exit)
    }

    fn finish_release(
        &self,
        session_id: &str,
        retry_bridge: bool,
        revoked: Option<Result<(), ErrorInput>>,
        timeout: Duration,
        for_exit: bool,
    ) -> Result<(), ErrorInput> {
        // Do not hold shared maps during a round trip or worker join.
        let sdk = if retry_bridge {
            Ok(())
        } else if !self.is_initialized() {
            self.confirm_bridge_exit()
        } else if timeout.is_zero() {
            Err("Cursor SDK session release deadline elapsed".into())
        } else {
            self.request("release", json!({"sessionId": session_id}), timeout)
                .and_then(|reply| {
                    if reply == json!({}) {
                        Ok(())
                    } else {
                        Err("Cursor SDK bridge did not confirm release".into())
                    }
                })
        };
        let (retry, result) = match sdk {
            Ok(()) => (
                SessionPhase::RetryBridge,
                revoked.unwrap_or_else(|| self.close_bridge(session_id, retry_bridge)),
            ),
            Err(error) => {
                let error = match revoked {
                    Some(Err(bridge)) => ErrorInput::combined(
                        "Cursor SDK and MCP release failed",
                        vec![error, bridge],
                    ),
                    _ => error,
                };
                (SessionPhase::RetryRelease, Err(error))
            }
        };
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "Cursor SDK Session lock poisoned")?;
        #[cfg(target_os = "macos")]
        let result = result.and_then(|()| self.process.release_writer(session_id));
        if result.is_ok() && !for_exit {
            sessions.remove(session_id);
        } else if let Some(session) = sessions.get_mut(session_id) {
            // Keep a successful app-side receipt visible to the project's
            // reinspection until the original binding consumes it.
            session.phase = if result.is_ok() {
                SessionPhase::ReleasedForExit
            } else {
                retry
            };
        }
        self.release_finished.notify_all();
        result
    }

    // A disconnected reader alone does not settle a local SDK handle.
    // Confirm the owning child exited, then close the MCP route separately.
    fn confirm_bridge_exit(&self) -> Result<(), ErrorInput> {
        if self.process.is_settled() {
            return Ok(());
        }
        // Closing bars new turns, not an explicit retry by the same owner.
        self.process
            .request_normal_close_with_timeout(Duration::from_secs(1))
    }

    fn close_bridge(&self, session_id: &str, retry: bool) -> Result<(), ErrorInput> {
        let bridge = self
            .bridges
            .lock()
            .map_err(|_| "Cursor SDK MCP bridge lock poisoned")?
            .get(session_id)
            .cloned();
        let Some(bridge) = bridge else { return Ok(()) };
        if retry {
            bridge.retry_close()?;
        } else {
            bridge.close()?;
        }
        let mut bridges = self
            .bridges
            .lock()
            .map_err(|_| "Cursor SDK MCP bridge lock poisoned")?;
        if let Some(current) = bridges.get(session_id) {
            if !Arc::ptr_eq(current, &bridge) {
                return Err("Cursor SDK MCP route changed during release".into());
            }
            bridges.remove(session_id);
        }
        Ok(())
    }

    pub(super) fn ensure_bridge(
        &self,
        session_id: &str,
    ) -> Result<Arc<acp_mcp_bridge::AcpMcpBridge>, ErrorInput> {
        let mut bridges = self
            .bridges
            .lock()
            .map_err(|_| "Cursor SDK MCP bridge lock poisoned")?;
        self.process.require_work()?;
        if let Some(bridge) = bridges.get(session_id) {
            return Ok(Arc::clone(bridge));
        }
        let mut listener = self
            .mcp_listener
            .lock()
            .map_err(|_| "Cursor SDK MCP listener lock poisoned")?;
        if listener.as_ref().is_none_or(|owner| !owner.is_running()) {
            *listener = Some(acp_mcp_bridge::ProviderMcpListener::start(
                &self.config.adapter_id,
            )?);
        }
        let bridge = Arc::new(acp_mcp_bridge::AcpMcpBridge::attach(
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

    pub(super) fn mcp_params(&self, session_id: &str) -> Result<Value, ErrorInput> {
        let Some(mcp_host_script) = self.config.mcp_host_script.as_ref() else {
            return Ok(Value::Null);
        };
        let bridge = self.ensure_bridge(session_id)?;
        Ok(json!({
            "command": self.config.node,
            "args": [mcp_host_script, bridge.endpoint, bridge.token],
        }))
    }

    pub(super) fn ensure_session(
        &self,
        session_id: &str,
        request: &AgentTurnRequest<'_, impl AcpPrompt>,
        on_opened: &mut impl FnMut(&str, &Path) -> Result<(), ErrorInput>,
    ) -> Result<String, AgentTurnFailure> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "Cursor SDK Session lock poisoned")?;
        if let Some(existing) = sessions.get(session_id) {
            if existing.phase != SessionPhase::Open {
                return Err("Cursor SDK Session has not completed opening or release".into());
            }
            let requested = request
                .provider_session_id
                .ok_or("Existing Provider Session requires its original identity")?;
            if Some(requested) != existing.provider_session_id.as_deref()
                || request.cwd != existing.cwd
            {
                return Err(
                    "Provider Session identity or Workspace no longer matches this Session".into(),
                );
            }
            return Ok(requested.to_owned());
        }

        self.process.require_work()?;
        #[cfg(target_os = "macos")]
        self.process.claim_writer(session_id)?;
        let mcp = self.mcp_params(session_id).map_err(|error| {
            #[cfg(target_os = "macos")]
            if let Err(cleanup) = self.process.release_writer(session_id) {
                return ErrorInput::combined(
                    "Cursor SDK preparation and writer cleanup failed",
                    vec![error, cleanup],
                );
            }
            error
        })?;
        sessions.insert(
            session_id.to_owned(),
            CursorSdkSession {
                provider_session_id: request.provider_session_id.map(str::to_owned),
                cwd: request.cwd.to_path_buf(),
                phase: SessionPhase::Opening,
                active_run: None,
            },
        );
        drop(sessions);

        let mut params = json!({
            "sessionId": session_id,
            "cwd": request.cwd,
            "model": request.model.unwrap_or_default(),
            "reasoningEffort": request.reasoning_effort,
            "serviceTier": request.service_tier,
            "permissionMode": permission_mode_id(request.permission_mode),
            "mcp": mcp,
        });
        if let Some(agent) = request.provider_session_id {
            params["agentId"] = json!(agent);
        }
        let result = self
            .request("agent", params, REQUEST_TIMEOUT)
            .and_then(|reply| {
                let agent = reply
                    .get("agentId")
                    .and_then(Value::as_str)
                    .filter(|id| !id.trim().is_empty())
                    .ok_or("Cursor SDK omitted its agent identity")?;
                if request
                    .provider_session_id
                    .is_some_and(|expected| expected != agent)
                {
                    return Err(ErrorInput::message(
                        "Cursor SDK resumed a different agent identity",
                    ));
                }
                // Keep the Session provisional until the newly issued identity is durable.
                // A failed checkpoint follows the same pre-send cleanup as a failed open.
                if request.provider_session_id.is_none() {
                    on_opened(agent, request.cwd)?;
                }
                Ok(agent.to_owned())
            });
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "Cursor SDK Session lock poisoned")?;
        let session = sessions
            .get_mut(session_id)
            .ok_or("Cursor SDK closed during Session acquisition")?;
        match result {
            Ok(agent) => {
                session.provider_session_id = Some(agent.clone());
                session.phase = SessionPhase::Open;
                Ok(agent)
            }
            Err(error) => {
                session.phase = SessionPhase::Releasing;
                drop(sessions);
                let mut failure = AgentTurnFailure::from(error);
                // No Turn was dispatched. Revoke the tool route even if remote
                // cleanup fails, and retain any unconfirmed release for retry.
                let revoked = self.close_bridge(session_id, false);
                if let Err(cleanup) =
                    self.finish_release(session_id, false, Some(revoked), REQUEST_TIMEOUT, false)
                {
                    failure = failure.with_handling_error(cleanup);
                }
                Err(failure)
            }
        }
    }
}
