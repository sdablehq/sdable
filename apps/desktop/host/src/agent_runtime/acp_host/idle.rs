use super::super::acp_process::IdleCloseState;
use super::*;

#[derive(Debug, Clone)]
pub(in crate::agent_runtime) struct AcpSessionRuntimeSnapshot {
    pub(in crate::agent_runtime) instance_id: String,
    pub(in crate::agent_runtime) provider_session_id: Option<String>,
    pub(in crate::agent_runtime) cwd: Option<PathBuf>,
    pub(in crate::agent_runtime) restore: Option<acp_contract::AcpSessionRestoreMethod>,
    pub(in crate::agent_runtime) safe_normal_close: bool,
    pub(in crate::agent_runtime) idle_retention_reason: Option<String>,
    pub(in crate::agent_runtime) pending_provider_requests: usize,
    pub(in crate::agent_runtime) native_permission_route_active: bool,
    pub(in crate::agent_runtime) active_tool_requests: usize,
    pub(in crate::agent_runtime) last_request_finished: Option<Instant>,
    pub(in crate::agent_runtime) idle_closing: bool,
    pub(in crate::agent_runtime) close: IdleCloseState,
}

impl AcpHost {
    pub(in crate::agent_runtime) fn session_runtime_snapshot(
        &self,
        session: &str,
    ) -> Result<Option<AcpSessionRuntimeSnapshot>, ErrorInput> {
        let record = self
            .sessions
            .lock()
            .map_err(|_| "ACP session map lock poisoned")?
            .get(session)
            .cloned();
        let server = self
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?
            .get(session)
            .cloned();
        server
            .map(|server| self.runtime_snapshot(&server, record.as_ref()))
            .transpose()
    }

    fn runtime_snapshot(
        &self,
        server: &AcpServer,
        record: Option<&AcpSessionRecord>,
    ) -> Result<AcpSessionRuntimeSnapshot, ErrorInput> {
        let (active_tool_requests, bridge_finished) = server.process.bridge_activity()?;
        let last_request_finished = bridge_finished.max(server.last_history_request_finished()?);
        let idle_retention_reason = if record.is_none() {
            Some("Original Provider Session binding is unavailable".into())
        } else if server.initialized_capabilities.protocol.restore.is_none() {
            Some("The current connection did not negotiate original Session restore".into())
        } else {
            let matrix = server
                .connection_capabilities
                .lock()
                .map_err(|_| "Connection capability lock poisoned")?;
            let fact = matrix
                .facts
                .get(&super::super::connection_capabilities::ConnectionCapability::IdleClose);
            match fact {
                Some(fact) if fact.status == super::super::connection_capabilities::CapabilityStatus::Supported => None,
                Some(fact) => fact.reason.clone(),
                None => Some("Current connection has no verified identity-preserving normal-close capability".into()),
            }
        };
        Ok(AcpSessionRuntimeSnapshot {
            instance_id: server.process.instance_id.clone(),
            provider_session_id: record.map(|record| record.provider_session_id.clone()),
            cwd: record.map(|record| record.cwd.clone()),
            restore: server.initialized_capabilities.protocol.restore,
            safe_normal_close: idle_retention_reason.is_none(),
            idle_retention_reason,
            pending_provider_requests: server
                .pending
                .lock()
                .map_err(|_| "ACP request lock poisoned")?
                .len(),
            native_permission_route_active: !server
                .permission_handlers
                .lock()
                .map_err(|_| "ACP permission lock poisoned")?
                .is_empty(),
            active_tool_requests,
            last_request_finished,
            idle_closing: server.process.retained_for_commit(),
            close: server.process.idle_close_state()?,
        })
    }

    pub(in crate::agent_runtime) fn exact_server(
        &self,
        session: &str,
        instance: &str,
    ) -> Result<Arc<AcpServer>, ErrorInput> {
        self.servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?
            .get(session)
            .filter(|server| server.process.instance_id == instance)
            .cloned()
            .ok_or_else(|| {
                "ACP Session instance changed; original result cannot affect its replacement".into()
            })
    }

    pub(in crate::agent_runtime) fn begin_idle_close(
        &self,
        session: &str,
        instance: &str,
        selected_at: Instant,
    ) -> Result<IdleCloseState, ErrorInput> {
        let server = self.exact_server(session, instance)?;
        if !server.process.accepts_work() {
            return server.process.idle_close_state();
        }
        let record = self
            .sessions
            .lock()
            .map_err(|_| "ACP session map lock poisoned")?
            .get(session)
            .cloned();
        server.process.with_admission(|| {
            let snapshot = self.runtime_snapshot(&server, record.as_ref())?;
            if !snapshot.safe_normal_close {
                return Err(ErrorInput::message(snapshot.idle_retention_reason.unwrap_or_else(|| "ACP original Session has no safe restore contract; resources retained".into())));
            }
            if snapshot.pending_provider_requests != 0 || snapshot.native_permission_route_active || snapshot.active_tool_requests != 0
                || !server.by_session.lock().map_err(|_| "ACP session routing lock poisoned")?.is_empty()
                || !server.replaying.lock().map_err(|_| "ACP replay lock poisoned")?.is_empty()
            {
                return Err("ACP Provider work or native permission route is still in use; resources retained".into());
            }
            server.process.begin_idle_close_at(selected_at)
        })
    }

    #[cfg(test)]
    pub(in crate::agent_runtime) fn observe_idle_close(
        &self,
        session: &str,
        instance: &str,
    ) -> Result<IdleCloseState, ErrorInput> {
        self.exact_server(session, instance)?
            .process
            .idle_close_state()
    }

    #[cfg(test)]
    pub(in crate::agent_runtime) fn wait_idle_close(
        &self,
        session: &str,
        instance: &str,
        deadline: Instant,
    ) -> Result<IdleCloseState, ErrorInput> {
        self.exact_server(session, instance)?
            .process
            .wait_idle_close(deadline)
    }

    #[cfg(test)]
    pub(in crate::agent_runtime) fn retry_idle_close(
        &self,
        session: &str,
        instance: &str,
    ) -> Result<IdleCloseState, ErrorInput> {
        self.exact_server(session, instance)?
            .process
            .retry_idle_close()
    }

    pub(in crate::agent_runtime) fn complete_idle_close(
        &self,
        session: &str,
        instance: &str,
        commit: impl FnOnce() -> Result<(), ErrorInput>,
    ) -> Result<(), ErrorInput> {
        let mut servers = self
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?;
        let Some(server) = servers.get(session) else {
            if self
                .owners
                .completed_for_sessions(&[session.to_owned()])?
                .iter()
                .any(|item| item.instance_id == instance)
            {
                return Ok(());
            }
            return Err(
                "Original ACP idle completion owner is unavailable; indexes retained".into(),
            );
        };
        if server.process.instance_id != instance {
            return Err(
                "ACP idle completion does not match current instance; indexes retained".into(),
            );
        }
        let mut bridges = self
            .bridges
            .lock()
            .map_err(|_| "ACP bridge map lock poisoned")?;
        self.owners
            .commit_idle_close(session, &server.process, commit)?;
        bridges.remove(session);
        servers.remove(session);
        Ok(())
    }
}
