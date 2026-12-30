use super::*;
use std::sync::Weak;

pub(crate) const PROBE_TRANSPORT_CLOSE_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PreparationIntent {
    Probe,
    Business,
}

#[derive(Clone)]
pub(crate) struct PreparedAgentConnection {
    host: Weak<AcpHost>,
    sdk: Option<Weak<super::SdkHost>>,
    transport: Option<Weak<AcpServer>>,
    generation: u64,
}

impl PreparedAgentConnection {
    #[cfg(test)]
    pub(crate) fn test_placeholder(generation: u64) -> Self {
        Self {
            host: Weak::new(),
            sdk: None,
            transport: None,
            generation,
        }
    }

    pub(super) fn sdk(host: Weak<super::SdkHost>, generation: u64) -> Self {
        Self {
            host: Weak::new(),
            sdk: Some(host),
            transport: None,
            generation,
        }
    }

    fn owns_transport(&self) -> bool {
        self.transport.is_some()
    }

    pub(crate) fn into_borrowed(mut self) -> Self {
        self.transport = None;
        self
    }
}

pub(crate) fn stale_preparation() -> ErrorInput {
    agents::tool_rejection("Agent preparation inputs or connection changed; retry explicitly")
}

pub(super) fn require_generation(
    generations: &BTreeMap<String, u64>,
    adapter: &str,
    expected: u64,
) -> Result<(), ErrorInput> {
    if generations.get(adapter).copied().unwrap_or_default() != expected {
        return Err(stale_preparation());
    }
    Ok(())
}

impl AgentRuntimeSupervisor {
    fn preparation_generation(&self, adapter: &str) -> Result<u64, ErrorInput> {
        Ok(self
            .preparation_generations
            .lock()
            .map_err(|_| "Agent preparation generation lock poisoned")?
            .get(adapter)
            .copied()
            .unwrap_or_default())
    }

    fn with_preparation_generation<T>(
        &self,
        adapter: &str,
        generation: u64,
        work: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let generations = self
            .preparation_generations
            .lock()
            .map_err(|_| "Agent preparation generation lock poisoned")?;
        require_generation(&generations, adapter, generation)?;
        work()
    }

    fn publish_preparation_input<T>(
        &self,
        adapter: &str,
        retire_attempt: impl FnOnce(),
        work: impl FnOnce(&mut bool) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let mut generations = self
            .preparation_generations
            .lock()
            .map_err(|_| "Agent preparation generation lock poisoned")?;
        let mut changed = false;
        let result = work(&mut changed);
        if changed {
            self.warmup.cancel(adapter);
            *generations.entry(adapter.into()).or_default() += 1;
            let retired = self.retire_driver(adapter);
            retire_attempt();
            if let Err(handling) = retired {
                return Err(match result {
                    Err(primary) => {
                        let scope = sdable_core::error::ErrorScope::named("prepare_agent_target");
                        let mut primary = scope.capture(primary);
                        primary.handling_failed(scope.capture(handling));
                        primary.into()
                    }
                    Ok(_) => handling,
                });
            }
        }
        result
    }

    pub(super) fn invalidate(&self, adapter: &str, retire_attempt: impl FnOnce()) {
        if let Ok(mut generations) = self.preparation_generations.lock() {
            self.warmup.cancel(adapter);
            *generations.entry(adapter.into()).or_default() += 1;
            let _ = self.retire_driver(adapter);
            retire_attempt();
        }
    }

    pub(super) fn invalidate_if_generation(
        &self,
        adapter: &str,
        expected: u64,
        retire_attempt: impl FnOnce(),
        invalidate_catalog: impl FnOnce() -> Result<(), ErrorInput>,
    ) -> Result<bool, ErrorInput> {
        let mut generations = self
            .preparation_generations
            .lock()
            .map_err(|_| "Agent preparation generation lock poisoned")?;
        if generations.get(adapter).copied().unwrap_or_default() != expected {
            return Ok(false);
        }
        self.warmup.cancel(adapter);
        *generations.entry(adapter.into()).or_default() += 1;
        self.retire_driver(adapter)?;
        retire_attempt();
        invalidate_catalog()?;
        Ok(true)
    }

    pub(super) fn prepare(
        &self,
        adapter: &str,
        executable: &Path,
        api_key: Option<&str>,
        node: Option<&Path>,
        agent_script: Option<&Path>,
        mcp_host_script: Option<&Path>,
        custom_agent: Option<&agents::CustomAgentDefinition>,
    ) -> Result<(), ErrorInput> {
        self.prepare_at_generation_with_intent(
            adapter,
            self.preparation_generation(adapter)?,
            executable,
            api_key,
            node,
            agent_script,
            mcp_host_script,
            custom_agent,
            PreparationIntent::Business,
        )
        .map(|_| ())
    }

    pub(super) fn prepare_at_generation_with_intent(
        &self,
        adapter: &str,
        generation: u64,
        executable: &Path,
        api_key: Option<&str>,
        node: Option<&Path>,
        agent_script: Option<&Path>,
        mcp_host_script: Option<&Path>,
        custom_agent: Option<&agents::CustomAgentDefinition>,
        intent: PreparationIntent,
    ) -> Result<PreparedAgentConnection, ErrorInput> {
        if !agents::adapter_chat_capability_implemented(adapter) {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "{adapter} does not provide an ACP runtime profile"
            )));
        }
        if super::execution_binding::execution_path(adapter)
            == super::execution_binding::ExecutionPath::OfficialSdk
        {
            if adapter == "cursor" {
                let node = node.ok_or_else(|| {
                    sdable_core::error::ErrorInput::message(
                        "Cursor SDK preparation requires the configured Node runtime",
                    )
                })?;
                return self.prepare_cursor_sdk_at_generation(
                    adapter,
                    generation,
                    super::cursor_sdk::CursorSdkConfig {
                        adapter_id: adapter.to_owned(),
                        node: node.to_path_buf(),
                        script: executable.to_path_buf(),
                        mcp_host_script: mcp_host_script.map(Path::to_path_buf),
                    },
                );
            }
            return self.prepare_sdk_contract_at_generation(
                adapter,
                generation,
                super::sdk_contract::SdkContractConfig::complete(adapter),
            );
        }
        let mcp_host_script =
            mcp_host_script.ok_or_else(|| "Sdable MCP Host resource is unavailable")?;
        let optional_node = !adapter_uses_node_runtime(adapter);
        let required_node = if optional_node { None } else { node };
        let mut launch =
            match crate::agent_runtime::provider_capabilities::adapter_provider(adapter) {
                Some(provider) => {
                    let sessions_root = executable.parent().unwrap_or(Path::new("."));
                    provider_definition(provider)
                        .local
                        .launch_config(&providers::ProviderLaunchMaterial {
                            node: required_node,
                            executable,
                            script: agent_script,
                            mcp_host_script,
                            api_key,
                            sessions_root,
                        })?
                        .ok_or_else(|| {
                            sdable_core::error::ErrorInput::message(format!(
                                "{adapter} does not provide an ACP runtime profile"
                            ))
                        })?
                }
                None => {
                    let custom = custom_agent
                        .ok_or_else(|| format!("{adapter} is not a configured Agent integration"))
                        .map_err(sdable_core::error::ErrorInput::message)?;
                    custom_acp_launch_config(
                        &custom.id,
                        &custom.name,
                        &custom.program,
                        &custom.args,
                        &custom.env,
                        required_node,
                        mcp_host_script,
                    )
                }
            };
        self.owners.cli_launchers.apply_account(
            executable,
            &mut launch.environment,
            &mut launch.removed_environment,
        )?;
        let generations = self
            .preparation_generations
            .lock()
            .map_err(|_| "Agent preparation generation lock poisoned")?;
        require_generation(&generations, adapter, generation)?;
        let previous = {
            let hosts = self.acp.lock()?;
            hosts.check(adapter)?;
            hosts.get(adapter).cloned()
        };
        let host =
            if let Some(existing) = previous.as_ref().filter(|current| current.matches(&launch)) {
                Arc::clone(existing)
            } else {
                let mut host = AcpHost::start_owned(launch, Arc::clone(&self.owners))?;
                if optional_node {
                    host.optional_node = Some(AcpOptionalNode {
                        command: Arc::clone(self.optional_node.get_or_init(|| {
                            Arc::new(parking_lot::RwLock::new(node.map(Path::to_path_buf)))
                        })),
                        script: mcp_host_script.to_path_buf(),
                    });
                }
                let host = Arc::new(host);
                if let Some(existing) = &previous {
                    self.replace_prepared_driver(adapter, existing, Some(&host))?;
                } else {
                    self.acp
                        .lock()?
                        .publish(adapter.to_string(), Arc::clone(&host))?;
                }
                host
            };
        drop(generations);
        drop(previous);
        let mut probe_owner = host.lock_probe_transport_generation()?;
        // A concurrent probe may have retired this host while we waited.
        if !self
            .acp
            .lock()?
            .get(adapter)
            .is_some_and(|current| Arc::ptr_eq(current, &host))
        {
            return Err(stale_preparation());
        }
        let previous_owner = (intent == PreparationIntent::Business)
            .then(|| std::mem::replace(&mut *probe_owner, None));
        let initialized = host.acquire_session_server(
            "",
            &host.config.default_model,
            agents::AgentPermissionMode::RequestApproval,
        );
        let (server, created) = match initialized {
            Ok(transport) => transport,
            Err(error) => {
                if let Some(previous) = previous_owner {
                    *probe_owner = previous;
                }
                // Complete retirement before allowing another probe of this
                // host. A different launch can already own the same generation.
                self.with_preparation_generation(adapter, generation, || {
                    self.replace_prepared_driver(adapter, &host, None)
                })?;
                return Err(error);
            }
        };
        if created && intent == PreparationIntent::Probe {
            *probe_owner = Some(generation);
        }
        drop(probe_owner);
        self.with_preparation_generation(adapter, generation, || {
            let current = self
                .acp
                .lock()?
                .get(adapter)
                .is_some_and(|value| Arc::ptr_eq(value, &host));
            if !current {
                return Err(stale_preparation());
            }
            if created && intent == PreparationIntent::Probe {
                crate::runtime_log::host_diagnostics::record_observation(
                    "agentProbeTransport",
                    json!({
                        "operation": "agentProbeTransport", "phase": "created",
                        "adapter": adapter, "generation": generation,
                        "instanceId": server.process.instance_id, "pid": server.process.pid(),
                    }),
                );
            }
            Ok(PreparedAgentConnection {
                host: Arc::downgrade(&host),
                sdk: None,
                transport: (intent == PreparationIntent::Probe && created)
                    .then(|| Arc::downgrade(&server)),
                generation,
            })
        })
    }
}

impl SessionController {
    pub(crate) fn cli_launchers(&self) -> &agents::CliLaunchers {
        &self.runtime.owners.cli_launchers
    }

    pub(crate) fn commit_optional_acp_node(&self, command: Option<&Path>) {
        let node = self.runtime.optional_node.get_or_init(Default::default);
        *node.write() = command.map(Path::to_path_buf);
    }

    pub(crate) fn publish_preparation_input<T>(
        &self,
        adapter: &str,
        work: impl FnOnce(&mut bool) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.runtime.publish_preparation_input(
            adapter,
            || {
                if let Ok(mut attempts) = self.connection_attempts.lock() {
                    attempts.remove(adapter);
                }
            },
            work,
        )
    }

    pub(crate) fn preparation_generation(&self, adapter: &str) -> Result<u64, ErrorInput> {
        self.runtime.preparation_generation(adapter)
    }

    pub(crate) fn with_preparation_generation<T>(
        &self,
        adapter: &str,
        generation: u64,
        work: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.runtime
            .with_preparation_generation(adapter, generation, work)
    }

    pub(crate) fn preparation_is_live(
        &self,
        adapter: &str,
        prepared: &PreparedAgentConnection,
    ) -> bool {
        self.runtime
            .with_preparation_generation(adapter, prepared.generation, || {
                Ok(self.prepared_host_is_live(adapter, prepared))
            })
            .unwrap_or(false)
    }

    pub(crate) fn preparation_is_current(
        &self,
        adapter: &str,
        prepared: &PreparedAgentConnection,
    ) -> bool {
        self.runtime
            .with_preparation_generation(adapter, prepared.generation, || {
                Ok(self.prepared_host_is_current(adapter, prepared))
            })
            .unwrap_or(false)
    }

    pub(crate) fn prepared_host_is_current(
        &self,
        adapter: &str,
        prepared: &PreparedAgentConnection,
    ) -> bool {
        if let Some(bound) = prepared.sdk.as_ref() {
            let Some(host) = bound.upgrade() else {
                return false;
            };
            return self.runtime.sdk.lock().ok().is_some_and(|hosts| {
                hosts
                    .get(adapter)
                    .is_some_and(|value| Arc::ptr_eq(value, &host))
            });
        }
        let Some(host) = prepared.host.upgrade() else {
            return false;
        };
        self.runtime.acp.lock().ok().is_some_and(|hosts| {
            hosts
                .get(adapter)
                .is_some_and(|value| Arc::ptr_eq(value, &host))
        })
    }

    pub(crate) fn prepared_host_is_live(
        &self,
        adapter: &str,
        prepared: &PreparedAgentConnection,
    ) -> bool {
        if prepared.sdk.is_some() {
            return self.prepared_host_is_current(adapter, prepared)
                && prepared
                    .sdk
                    .as_ref()
                    .and_then(|weak| weak.upgrade())
                    .is_some_and(|host| host.is_initialized());
        }
        self.prepared_host_is_current(adapter, prepared)
            && prepared.host.upgrade().is_some_and(|host| {
                host.servers.lock().is_ok_and(|servers| {
                    servers
                        .values()
                        .any(|server| server.is_alive() && server.process.accepts_work())
                })
            })
    }

    pub(crate) fn release_probe_transport(
        &self,
        adapter: &str,
        prepared: &PreparedAgentConnection,
        deadline: Instant,
    ) -> Result<bool, ErrorInput> {
        if !prepared.owns_transport() {
            return Ok(false);
        }
        let Some(host) = prepared.host.upgrade() else {
            return Ok(false);
        };
        self.release_probe_transport_for(
            adapter,
            Some((&host, prepared.generation)),
            prepared.transport.as_ref().and_then(Weak::upgrade),
            deadline,
        )
    }

    pub(crate) fn release_owned_probe_transport(
        &self,
        adapter: &str,
        deadline: Instant,
    ) -> Result<bool, ErrorInput> {
        self.release_probe_transport_for(adapter, None, None, deadline)
    }

    fn release_probe_transport_for(
        &self,
        adapter: &str,
        expected: Option<(&Arc<AcpHost>, u64)>,
        server: Option<Arc<AcpServer>>,
        deadline: Instant,
    ) -> Result<bool, ErrorInput> {
        let host = self
            .runtime
            .acp
            .lock()
            .map_err(|_| "ACP Host map lock poisoned")?
            .get(adapter)
            .cloned();
        let Some(host) = host else {
            return Ok(false);
        };
        let generation = match expected {
            Some((expected_host, generation)) => {
                if !Arc::ptr_eq(&host, expected_host)
                    || self.runtime.preparation_generation(adapter)? != generation
                {
                    return Ok(false);
                }
                generation
            }
            None => self.runtime.preparation_generation(adapter)?,
        };
        let mut probe_owner = host.lock_probe_transport_generation()?;
        if *probe_owner != Some(generation) {
            return Ok(false);
        }
        let server = match server {
            Some(server) => Some(server),
            None => host
                .servers
                .lock()
                .map_err(|_| "ACP server map lock poisoned")?
                .get("")
                .cloned(),
        };
        let Some(server) = server else {
            *probe_owner = None;
            return Ok(false);
        };
        let released = host.close_probe_transport(&server, deadline)?;
        *probe_owner = None;
        Ok(released)
    }

    pub(crate) fn ensure_business_transport(
        &self,
        adapter: &str,
        prepared: &PreparedAgentConnection,
    ) -> Result<PreparedAgentConnection, ErrorInput> {
        if prepared.sdk.is_some() {
            return self
                .preparation_is_live(adapter, prepared)
                .then(|| prepared.clone())
                .ok_or_else(stale_preparation);
        }
        if self.runtime.preparation_generation(adapter)? != prepared.generation {
            return Err(stale_preparation());
        }
        let Some(host) = prepared.host.upgrade() else {
            return Err(stale_preparation());
        };
        let current = self
            .runtime
            .acp
            .lock()
            .map_err(|_| "ACP Host map lock poisoned")?
            .get(adapter)
            .is_some_and(|value| Arc::ptr_eq(value, &host));
        if !current {
            return Err(stale_preparation());
        }
        let mut probe_owner = host.lock_probe_transport_generation()?;
        let previous_owner = std::mem::replace(&mut *probe_owner, None);
        if let Err(error) = host.acquire_session_server(
            "",
            &host.config.default_model,
            agents::AgentPermissionMode::RequestApproval,
        ) {
            *probe_owner = previous_owner;
            return Err(error);
        }
        drop(probe_owner);
        Ok(PreparedAgentConnection {
            host: prepared.host.clone(),
            sdk: prepared.sdk.clone(),
            transport: None,
            generation: prepared.generation,
        })
    }

    #[cfg(any(test, feature = "definition-command-test-support"))]
    pub(crate) fn prepare_at_generation(
        &self,
        adapter: &str,
        generation: u64,
        executable: &Path,
        api_key: Option<&str>,
        node: Option<&Path>,
        agent_script: Option<&Path>,
        mcp_host_script: Option<&Path>,
        custom_agent: Option<&agents::CustomAgentDefinition>,
    ) -> Result<PreparedAgentConnection, ErrorInput> {
        self.prepare_at_generation_with_intent(
            adapter,
            generation,
            executable,
            api_key,
            node,
            agent_script,
            mcp_host_script,
            custom_agent,
            PreparationIntent::Business,
        )
    }

    pub(crate) fn prepare_at_generation_with_intent(
        &self,
        adapter: &str,
        generation: u64,
        executable: &Path,
        api_key: Option<&str>,
        node: Option<&Path>,
        agent_script: Option<&Path>,
        mcp_host_script: Option<&Path>,
        custom_agent: Option<&agents::CustomAgentDefinition>,
        intent: PreparationIntent,
    ) -> Result<PreparedAgentConnection, ErrorInput> {
        self.runtime.prepare_at_generation_with_intent(
            adapter,
            generation,
            executable,
            api_key,
            node,
            agent_script,
            mcp_host_script,
            custom_agent,
            intent,
        )
    }
}

impl AcpHost {
    pub(in crate::agent_runtime) fn lock_probe_transport_generation(
        &self,
    ) -> Result<std::sync::MutexGuard<'_, Option<u64>>, ErrorInput> {
        self.probe_transport_generation
            .lock()
            .map_err(|_| "ACP probe transport owner lock poisoned".into())
    }

    #[cfg(test)]
    fn set_probe_transport_generation(&self, generation: Option<u64>) -> Result<(), ErrorInput> {
        *self
            .probe_transport_generation
            .lock()
            .map_err(|_| "ACP probe transport owner lock poisoned")? = generation;
        Ok(())
    }

    pub(in crate::agent_runtime) fn close_probe_transport(
        &self,
        server: &Arc<AcpServer>,
        deadline: Instant,
    ) -> Result<bool, ErrorInput> {
        let current = self
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?
            .get("")
            .is_some_and(|value| Arc::ptr_eq(value, server));
        if !current {
            return Ok(false);
        }
        let timeout = deadline.saturating_duration_since(Instant::now());
        server
            .process
            .request_normal_close_with_timeout(timeout)
            .map_err(|error| {
                error.context(format!(
                    "adapter {} probe transport instance {} PID {} did not release within the close deadline",
                    self.config.adapter_id,
                    server.process.instance_id,
                    server.process.pid()
                ))
            })?;
        let mut servers = self
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?;
        if servers
            .get("")
            .is_some_and(|value| Arc::ptr_eq(value, server))
        {
            servers.remove("");
        }
        drop(servers);
        crate::runtime_log::host_diagnostics::record_observation(
            "agentProbeTransport",
            json!({
                "operation": "agentProbeTransport", "phase": "released",
                "adapter": self.config.adapter_id,
                "instanceId": server.process.instance_id, "pid": server.process.pid(),
            }),
        );
        Ok(true)
    }
}

#[cfg(test)]
mod tests;

#[cfg(all(test, unix))]
mod optional_node_tests;
