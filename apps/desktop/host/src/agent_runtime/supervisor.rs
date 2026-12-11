use super::preparation::require_generation;
use super::*;
use sdable_core::error::ErrorInput;

mod idle_closes;
mod recent_sessions;
pub(super) use idle_closes::IdleSessionClose;
#[cfg(test)]
pub(super) use recent_sessions::RECENT_SESSION_TTL;
pub(super) use recent_sessions::RecentSessionWindow;

pub(super) struct AgentRuntimeSupervisor {
    pub(super) acp: Mutex<BTreeMap<String, Arc<AcpHost>>>,
    pub(super) sdk: Mutex<BTreeMap<String, Arc<super::SdkHost>>>,
    pub(super) preparation_generations: Mutex<BTreeMap<String, u64>>,
    pub(super) connector_maintenance: Mutex<std::collections::BTreeSet<String>>,
    target_logins: Mutex<BTreeMap<String, usize>>,
    recent_sessions: Mutex<RecentSessionWindow>,
    idle_closes: Mutex<BTreeMap<(String, String), IdleSessionClose>>,
    pub(super) owners: Arc<AcpProcessOwners>,
    pub(super) warmup: super::warmup::WarmupOwner,
}

impl Default for AgentRuntimeSupervisor {
    fn default() -> Self {
        Self {
            owners: Arc::new(AcpProcessOwners::default()),
            warmup: super::warmup::WarmupOwner::default(),
            acp: Mutex::new(BTreeMap::new()),
            sdk: Mutex::new(BTreeMap::new()),
            preparation_generations: Mutex::new(BTreeMap::new()),
            connector_maintenance: Mutex::new(std::collections::BTreeSet::new()),
            target_logins: Mutex::new(BTreeMap::new()),
            recent_sessions: Mutex::new(RecentSessionWindow::default()),
            idle_closes: Mutex::new(BTreeMap::new()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ConnectorOccupancy {
    Idle,
    Probe,
    InUse(String),
}

impl AgentRuntimeSupervisor {
    pub(super) fn owned_session_ids(&self) -> Result<Vec<String>, ErrorInput> {
        let mut ids = self
            .owners
            .owned_session_ids()?
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();
        ids.extend(
            self.recent_sessions
                .lock()
                .map_err(|_| "recent Session work ownership lock poisoned")?
                .active_session_ids(),
        );
        for host in self.runtime_hosts()? {
            ids.extend(host.owned_session_ids()?);
        }
        for host in self.sdk_hosts()? {
            ids.extend(host.owned_session_ids()?);
        }
        ids.extend(self.idle_closes()?.into_iter().map(|close| close.session));
        Ok(ids.into_iter().collect())
    }
    pub(super) fn read_native_history_page(
        &self,
        adapter: &str,
        session_id: &str,
        cwd: &Path,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
        request: AgentNativeHistoryRequest,
    ) -> Result<AgentHistoryReadResult, ErrorInput> {
        if let Some(host) = self.sdk_host(adapter)? {
            return host.read_history();
        }
        let host = self
            .acp
            .lock()
            .map_err(|_| "ACP Host map lock poisoned")?
            .get(adapter)
            .cloned()
            .ok_or("ACP Host was not prepared")?;
        host.read_native_history_page(session_id, cwd, model, permission_mode, request)
    }
    pub(super) fn history_read_mode(
        &self,
        adapter: &str,
        session_id: &str,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
    ) -> Result<AgentHistoryReadMode, ErrorInput> {
        if let Some(host) = self.sdk_host(adapter)? {
            return Ok(host.history_read_mode());
        }
        let host = self
            .acp
            .lock()
            .map_err(|_| "ACP Host map lock poisoned")?
            .get(adapter)
            .cloned()
            .ok_or("ACP Host was not prepared")?;
        host.history_read_mode(session_id, model, permission_mode)
    }
    pub(super) fn read_full_history(
        &self,
        adapter: &str,
        session_id: &str,
        provider_session_id: &str,
        cwd: &Path,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
    ) -> Result<AgentHistoryReadResult, ErrorInput> {
        if let Some(host) = self.sdk_host(adapter)? {
            return host.read_history();
        }
        let host = self
            .acp
            .lock()
            .map_err(|_| "ACP Host map lock poisoned")?
            .get(adapter)
            .cloned()
            .ok_or("ACP Host was not prepared")?;
        host.read_full_history(session_id, provider_session_id, cwd, model, permission_mode)
    }
    #[cfg(test)]
    pub(super) fn run_turn<F, G>(
        &self,
        session_id: &str,
        adapter: &str,
        request: AgentTurnRequest<'_, impl AcpPrompt>,
        mut on_dispatched: G,
        mut on_delta: F,
    ) -> Result<AgentTurnOutput, agents::AgentTurnFailure>
    where
        F: FnMut(&AgentTurnSnapshot),
        G: FnMut() -> Result<(), ErrorInput>,
    {
        if let Some(host) = self.sdk_host(adapter)? {
            return host.run_turn_bound(
                session_id,
                request,
                &mut |_, _| Ok(()),
                &mut on_dispatched,
                &mut |snapshot, effect| {
                    let _ = effect;
                    on_delta(snapshot);
                },
            );
        }
        let host = self
            .acp
            .lock()
            .map_err(|_| "ACP Host map lock poisoned")?
            .get(adapter)
            .cloned();
        if let Some(host) = host {
            return host.run_turn(session_id, request, &mut on_dispatched, &mut on_delta);
        }
        Err(
            ErrorInput::message(if agents::adapter_chat_capability_implemented(adapter) {
                format!("{adapter} ACP Host was not prepared")
            } else {
                format!("{adapter} does not provide an ACP runtime profile")
            })
            .into(),
        )
    }

    pub(super) fn run_turn_bound<F, G, H>(
        &self,
        session_id: &str,
        adapter: &str,
        request: AgentTurnRequest<'_, impl AcpPrompt>,
        rework: Option<ReworkPrompt>,
        mut on_opened: H,
        mut on_dispatched: G,
        mut on_delta: F,
    ) -> Result<AgentTurnOutput, agents::AgentTurnFailure>
    where
        F: FnMut(&AgentTurnSnapshot, AcpStreamUpdate),
        G: FnMut() -> Result<(), ErrorInput>,
        H: FnMut(&str, &Path) -> Result<(), ErrorInput>,
    {
        self.warmup.cancel(adapter);
        if let Some(host) = self.sdk_host(adapter)? {
            if rework.is_some() {
                return Err(ErrorInput::message(format!(
                    "{adapter} execution binding has no Rework handoff contract"
                ))
                .into());
            }
            return host.run_turn_bound(
                session_id,
                request,
                &mut on_opened,
                &mut on_dispatched,
                &mut on_delta,
            );
        }
        let host = self
            .acp
            .lock()
            .map_err(|_| "ACP Host map lock poisoned")?
            .get(adapter)
            .cloned();
        if let Some(host) = host {
            return host.run_turn_bound_with_rework(
                session_id,
                request,
                rework,
                &mut on_opened,
                &mut on_dispatched,
                &mut on_delta,
            );
        }
        Err(ErrorInput::message(format!("{adapter} ACP Host was not prepared")).into())
    }

    pub(super) fn with_unoccupied_connector<T>(
        &self,
        adapter: &str,
        publish: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let hosts = self.acp.lock().map_err(|_| "ACP Host map lock poisoned")?;
        if let Some(host) = hosts.get(adapter) {
            let servers = host
                .servers
                .lock()
                .map_err(|_| "ACP server map lock poisoned")?;
            if Arc::strong_count(host) > 1
                || servers.values().any(|server| !server.process.is_settled())
            {
                return Err(sdable_core::error::ErrorInput::message(format!(
                    "{adapter} connector is in use by a Session or connection attempt; retry after it disconnects"
                )));
            }
        }
        let result = publish();
        drop(hosts);
        result
    }

    pub(super) fn begin_connector_maintenance(&self, adapter: &str) -> Result<(), ErrorInput> {
        let mut active = self
            .connector_maintenance
            .lock()
            .map_err(|_| "Connector maintenance lock poisoned")?;
        if !active.insert(adapter.to_owned()) {
            return Err(ErrorInput::message(format!(
                "{adapter} Connector maintenance is already in progress"
            )));
        }
        Ok(())
    }

    pub(super) fn end_connector_maintenance(&self, adapter: &str) {
        if let Ok(mut active) = self.connector_maintenance.lock() {
            active.remove(adapter);
        }
    }

    pub(super) fn connector_maintenance_active(&self, adapter: &str) -> bool {
        self.connector_maintenance
            .lock()
            .is_ok_and(|active| active.contains(adapter))
    }

    pub(super) fn begin_target_login(&self, adapter: &str) -> Result<(), ErrorInput> {
        *self
            .target_logins
            .lock()
            .map_err(|_| "Agent login ownership lock poisoned")?
            .entry(adapter.to_owned())
            .or_default() += 1;
        Ok(())
    }

    pub(super) fn end_target_login(&self, adapter: &str) {
        if let Ok(mut logins) = self.target_logins.lock() {
            if let Some(count) = logins.get_mut(adapter) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    logins.remove(adapter);
                }
            }
        }
    }

    fn target_login_active(&self, adapter: &str) -> bool {
        self.target_logins
            .lock()
            .is_ok_and(|logins| logins.get(adapter).is_some_and(|count| *count > 0))
    }

    pub(super) fn connector_occupancy(
        &self,
        adapter: &str,
    ) -> Result<ConnectorOccupancy, ErrorInput> {
        if self.target_login_active(adapter) {
            return Ok(ConnectorOccupancy::InUse(
                "an interactive login is using the installed Connector".into(),
            ));
        }
        let host = {
            let hosts = self.acp.lock().map_err(|_| "ACP Host map lock poisoned")?;
            let Some(host) = hosts.get(adapter) else {
                return Ok(ConnectorOccupancy::Idle);
            };
            if Arc::strong_count(host) > 1 {
                return Ok(ConnectorOccupancy::InUse(
                    "a connection attempt is still using the Connector".into(),
                ));
            }
            Arc::clone(host)
        };
        let servers = host
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?;
        let unsettled = servers
            .iter()
            .filter(|(_, server)| !server.process.is_settled())
            .map(|(session, server)| (session.clone(), server.clone()))
            .collect::<Vec<_>>();
        if unsettled.is_empty() {
            return Ok(ConnectorOccupancy::Idle);
        }
        if unsettled.iter().all(|(session, _)| session.is_empty()) {
            return Ok(ConnectorOccupancy::Probe);
        }
        Ok(ConnectorOccupancy::InUse(format!(
            "{} Session connection(s) are still open",
            unsettled.len()
        )))
    }

    pub(super) fn release_adapter_transport(
        &self,
        adapter: &str,
        deadline: Instant,
    ) -> Result<bool, ErrorInput> {
        let host = {
            let hosts = self.acp.lock().map_err(|_| "ACP Host map lock poisoned")?;
            let Some(host) = hosts.get(adapter) else {
                return Ok(false);
            };
            if Arc::strong_count(host) > 1 {
                return Ok(false);
            }
            Arc::clone(host)
        };
        let mut probe_owner = host.lock_probe_transport_generation()?;
        let servers = host
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?;
        if servers
            .iter()
            .any(|(session, server)| !session.is_empty() && !server.process.is_settled())
        {
            return Ok(false);
        }
        let server = servers
            .get("")
            .cloned()
            .filter(|server| !server.process.is_settled());
        let Some(server) = server else {
            *probe_owner = None;
            return Ok(false);
        };
        drop(servers);
        let released = host.close_probe_transport(&server, deadline)?;
        *probe_owner = None;
        Ok(released)
    }

    pub(super) fn is_connected(&self, adapter: &str) -> bool {
        if self
            .sdk
            .lock()
            .ok()
            .and_then(|hosts| hosts.get(adapter).cloned())
            .is_some_and(|host| host.is_initialized())
        {
            return true;
        }
        self.acp
            .lock()
            .ok()
            .and_then(|hosts| hosts.get(adapter).cloned())
            .is_some_and(|host| host.is_initialized())
    }

    pub(super) fn advertised_auth_methods(
        &self,
        adapter: &str,
    ) -> Vec<crate::agent_runtime::AgentAdvertisedAuthMethod> {
        self.acp
            .lock()
            .ok()
            .and_then(|hosts| hosts.get(adapter).cloned())
            .map(|host| {
                host.advertised_auth_methods()
                    .into_iter()
                    .map(Into::into)
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(super) fn begin_turn(&self, session_id: &str) -> Result<(), ErrorInput> {
        let mut recent = self
            .recent_sessions
            .lock()
            .map_err(|_| "recent Session work ownership lock poisoned")?;
        recent.begin_turn(session_id);
        Ok(())
    }

    pub(super) fn try_begin_session_use(
        &self,
        session_id: &str,
        is_closing: impl FnOnce() -> Result<bool, ErrorInput>,
    ) -> Result<bool, ErrorInput> {
        let mut recent = self
            .recent_sessions
            .lock()
            .map_err(|_| "recent Session work ownership lock poisoned")?;
        if is_closing()? {
            return Ok(false);
        }
        recent.begin_turn(session_id);
        Ok(true)
    }

    pub(super) fn has_session_turn_work(&self, session_id: &str) -> Result<bool, ErrorInput> {
        let recent = self
            .recent_sessions
            .lock()
            .map_err(|_| "recent Session work ownership lock poisoned")?;
        Ok(recent
            .sessions
            .get(session_id)
            .is_some_and(|entry| entry.active_turns > 0))
    }

    pub(super) fn end_turn(&self, session_id: &str) {
        if let Ok(mut recent) = self.recent_sessions.lock() {
            recent.end_turn(session_id);
        }
    }

    pub(super) fn drop_session(&self, session_id: &str) -> bool {
        for host in self.sdk_hosts().unwrap_or_default() {
            let _ = host.release_session(session_id);
        }
        let acp_hosts = self
            .acp
            .lock()
            .map(|hosts| hosts.values().cloned().collect::<Vec<_>>())
            .unwrap_or_default();
        for host in acp_hosts {
            let _ = host.close_session(session_id);
        }
        if let Ok(mut recent) = self.recent_sessions.lock() {
            return recent.remove(session_id);
        }
        false
    }

    pub(super) fn release_closed_sessions(&self, session_ids: &[String]) -> Result<(), ErrorInput> {
        let hosts = self
            .acp
            .lock()
            .map_err(|_| "ACP host map lock poisoned")?
            .values()
            .cloned()
            .collect::<Vec<_>>();
        let mut failures = Vec::new();
        for host in self.sdk_hosts()? {
            for session in session_ids {
                if let Err(error) = host.release_session(session) {
                    failures.push(error);
                }
            }
        }
        for host in hosts {
            if let Err(error) = host.release_closed_sessions(session_ids) {
                failures.push(error);
            }
        }
        for session in session_ids {
            if let Ok(mut recent) = self.recent_sessions.lock() {
                recent.remove(session);
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(ErrorInput::combined(
                "ACP closed index release failed",
                failures,
            ))
        }
    }

    pub(super) fn runtime_hosts(&self) -> Result<Vec<Arc<AcpHost>>, ErrorInput> {
        Ok(self
            .acp
            .lock()
            .map_err(|_| "ACP Host map lock poisoned")?
            .values()
            .cloned()
            .collect())
    }

    pub(super) fn sdk_host(
        &self,
        adapter: &str,
    ) -> Result<Option<Arc<super::SdkHost>>, ErrorInput> {
        Ok(self
            .sdk
            .lock()
            .map_err(|_| "SDK Host map lock poisoned")?
            .get(adapter)
            .cloned())
    }

    pub(super) fn sdk_hosts(&self) -> Result<Vec<Arc<super::SdkHost>>, ErrorInput> {
        Ok(self
            .sdk
            .lock()
            .map_err(|_| "SDK Host map lock poisoned")?
            .values()
            .cloned()
            .collect())
    }

    #[cfg(test)]
    pub(super) fn sdk_contract_host(
        &self,
        adapter: &str,
    ) -> Result<Option<Arc<super::sdk_contract::SdkContractHost>>, ErrorInput> {
        Ok(self.sdk_host(adapter)?.and_then(|host| host.contract()))
    }

    #[cfg(test)]
    pub(super) fn prepare_sdk_contract(
        &self,
        adapter: &str,
        config: super::sdk_contract::SdkContractConfig,
    ) -> Result<(), ErrorInput> {
        let generations = self
            .preparation_generations
            .lock()
            .map_err(|_| "Agent preparation generation lock poisoned")?;
        let generation = generations.get(adapter).copied().unwrap_or_default();
        drop(generations);
        self.prepare_sdk_contract_at_generation(adapter, generation, config)
            .map(|_| ())
    }

    pub(super) fn prepare_sdk_contract_at_generation(
        &self,
        adapter: &str,
        generation: u64,
        config: super::sdk_contract::SdkContractConfig,
    ) -> Result<super::preparation::PreparedAgentConnection, ErrorInput> {
        let generations = self
            .preparation_generations
            .lock()
            .map_err(|_| "Agent preparation generation lock poisoned")?;
        require_generation(&generations, adapter, generation)?;
        let mut hosts = self.sdk.lock().map_err(|_| "SDK Host map lock poisoned")?;
        if let Some(existing) = hosts.get(adapter) {
            if let Some(contract) = existing.contract() {
                if contract.capabilities() == &config.capabilities
                    && contract.adapter_id() == config.adapter_id
                {
                    return Ok(super::preparation::PreparedAgentConnection::sdk(
                        std::sync::Arc::downgrade(existing),
                        generation,
                    ));
                }
            }
            existing.release_all();
        }
        let host = Arc::new(super::SdkHost::Contract(Arc::new(
            super::sdk_contract::SdkContractHost::start(config),
        )));
        hosts.insert(adapter.to_owned(), Arc::clone(&host));
        drop(hosts);
        drop(generations);
        Ok(super::preparation::PreparedAgentConnection::sdk(
            std::sync::Arc::downgrade(&host),
            generation,
        ))
    }

    pub(super) fn prepare_cursor_sdk_at_generation(
        &self,
        adapter: &str,
        generation: u64,
        config: super::cursor_sdk::CursorSdkConfig,
    ) -> Result<super::preparation::PreparedAgentConnection, ErrorInput> {
        let generations = self
            .preparation_generations
            .lock()
            .map_err(|_| "Agent preparation generation lock poisoned")?;
        require_generation(&generations, adapter, generation)?;
        let mut hosts = self.sdk.lock().map_err(|_| "SDK Host map lock poisoned")?;
        if let Some(existing) = hosts.get(adapter) {
            if let Some(cursor) = existing.cursor()
                && cursor.matches(&config)
            {
                return Ok(super::preparation::PreparedAgentConnection::sdk(
                    std::sync::Arc::downgrade(existing),
                    generation,
                ));
            }
            existing.release_all();
            hosts.remove(adapter);
        }
        let host = Arc::new(super::SdkHost::Cursor(Arc::new(
            super::cursor_sdk::CursorSdkHost::start(config)?,
        )));
        hosts.insert(adapter.to_owned(), Arc::clone(&host));
        drop(hosts);
        drop(generations);
        Ok(super::preparation::PreparedAgentConnection::sdk(
            std::sync::Arc::downgrade(&host),
            generation,
        ))
    }

    pub(super) fn steering_supported(&self, adapter: &str) -> Result<bool, ErrorInput> {
        if let Some(host) = self.sdk_host(adapter)? {
            return Ok(host.supports_steering());
        }
        Ok(self
            .owners
            .initialized_agent_capabilities(adapter)?
            .is_some_and(|profile| {
                profile
                    .support
                    .supports(super::connection_capabilities::ConnectionCapability::Steering)
            }))
    }

    pub(super) fn idle_session_ids(&self) -> Result<Vec<String>, ErrorInput> {
        Ok(self
            .recent_sessions
            .lock()
            .map_err(|_| "recent Session work ownership lock poisoned")?
            .sessions
            .keys()
            .cloned()
            .collect())
    }

    pub(super) fn idle_candidates(
        &self,
        eligible: &BTreeMap<String, Option<Instant>>,
        now: Instant,
    ) -> Result<Vec<(String, Instant)>, ErrorInput> {
        Ok(self
            .recent_sessions
            .lock()
            .map_err(|_| "recent Session work ownership lock poisoned")?
            .candidates(eligible, now))
    }

    pub(super) fn with_idle_candidate<T>(
        &self,
        session: &str,
        selected_at: Instant,
        admit: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<Option<T>, ErrorInput> {
        let recent = self
            .recent_sessions
            .lock()
            .map_err(|_| "recent Session work ownership lock poisoned")?;
        if !recent.is_idle_at(session, selected_at) {
            return Ok(None);
        }
        admit().map(Some)
    }

    pub(super) fn register_history_session(&self, session: &str) -> Result<(), ErrorInput> {
        let mut recent = self
            .recent_sessions
            .lock()
            .map_err(|_| "recent Session work ownership lock poisoned")?;
        if !recent.sessions.contains_key(session) {
            recent.begin_turn(session);
            recent.end_turn(session);
        }
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn set_last_use_for_test(&self, session: &str, last_use: Instant) {
        self.recent_sessions
            .lock()
            .unwrap()
            .sessions
            .get_mut(session)
            .unwrap()
            .last_touched = last_use;
    }

    pub(super) fn retain_idle_reason(
        &self,
        session: &str,
        instance: &str,
        reason: Option<&str>,
    ) -> Result<(), ErrorInput> {
        let mut recent = self
            .recent_sessions
            .lock()
            .map_err(|_| "recent Session work ownership lock poisoned")?;
        if let Some(entry) = recent.sessions.get_mut(session) {
            let reason = reason.map(str::to_owned);
            if entry.retention_reason != reason {
                entry.retention_reason = reason;
                eprintln!(
                    "{}",
                    json!({"operation":"sessionIdleRetention","sessionId":session,"instanceId":instance,"reason":entry.retention_reason})
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod connector_publication_tests;
