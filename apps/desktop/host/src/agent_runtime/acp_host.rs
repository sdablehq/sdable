use super::*;
use sdable_core::error::ErrorInput;
use std::ffi::OsString;
mod idle;
mod lifecycle;
pub(super) use idle::AcpSessionRuntimeSnapshot;

pub(super) const ACP_STARTUP_TIMEOUT: Duration = Duration::from_secs(30);
const ACP_CANCEL_TIMEOUT: Duration = Duration::from_secs(30);

pub(super) fn settle_completed_prompt(snapshot: &mut AgentTurnSnapshot, explicit_items: bool) {
    for part in &mut snapshot.parts {
        if part.status != SessionMessagePartStatus::Running {
            continue;
        }
        part.status = if !explicit_items
            && matches!(
                part.kind,
                SessionMessagePartKind::Text | SessionMessagePartKind::Reasoning
            ) {
            SessionMessagePartStatus::Complete
        } else {
            SessionMessagePartStatus::Incomplete
        };
    }
    agents::enforce_turn_tool_budget(&mut snapshot.parts);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AcpMcpLauncher {
    pub(super) command: PathBuf,
    pub(super) script: PathBuf,
}

impl AcpMcpLauncher {
    pub(super) fn require<'a>(
        launcher: Option<&'a Self>,
        display_name: &str,
    ) -> Result<&'a Self, ErrorInput> {
        launcher.ok_or_else(|| {
            ErrorInput::message(format!("{display_name} ACP runtime has no MCP launcher"))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AcpLaunchConfig {
    pub(super) adapter_id: String,
    pub(super) display_name: String,
    pub(super) provider: AcpProviderId,
    pub(super) profile_executable: PathBuf,
    pub(super) program: PathBuf,
    pub(super) node_runtime: Option<PathBuf>,
    pub(super) args: Vec<OsString>,
    pub(super) current_dir: PathBuf,
    pub(super) environment: BTreeMap<String, OsString>,
    pub(super) removed_environment: BTreeSet<String>,
    pub(super) default_model: String,
    pub(super) mcp_launcher: Option<AcpMcpLauncher>,
}

#[derive(Debug, Clone)]
pub(super) struct AcpSessionRecord {
    pub(super) cwd: PathBuf,
    pub(super) permission_mode: agents::AgentPermissionMode,
    pub(super) writable_roots: Vec<PathBuf>,
    pub(super) provider_session_id: String,
    pub(super) mcp_launcher: Option<AcpMcpLauncher>,
    pub(super) projection_digest: Option<String>,
    pub(super) material_receipt: super::turn_material::MaterialReceipt,
}

mod draft_transport;
mod mcp;

pub(super) struct AcpOptionalNode {
    pub(super) command: Arc<parking_lot::RwLock<Option<PathBuf>>>,
    pub(super) script: PathBuf,
}

pub(super) struct AcpHost {
    pub(super) config: AcpLaunchConfig,
    pub(super) optional_node: Option<AcpOptionalNode>,
    owners: Arc<AcpProcessOwners>,
    pub(super) servers: Mutex<BTreeMap<String, Arc<AcpServer>>>,
    pub(super) sessions: Mutex<BTreeMap<String, AcpSessionRecord>>,
    draft_transports: Mutex<BTreeMap<String, draft_transport::DraftReservation>>,
    draft_preparation: Mutex<()>,
    bridges: Mutex<BTreeMap<String, Arc<AcpMcpBridge>>>,
    mcp_listener: Mutex<Option<Arc<super::acp_mcp_bridge::ProviderMcpListener>>>,
    pub(super) probe_transport_generation: Mutex<Option<u64>>,
    pub(super) native_reads: super::native_history::NativeReads,
}

impl AcpHost {
    pub(super) fn owned_session_ids(&self) -> Result<Vec<String>, ErrorInput> {
        let mut ids = std::collections::BTreeSet::new();
        ids.extend(
            self.servers
                .lock()
                .map_err(|_| "ACP server map lock poisoned")?
                .iter()
                .filter(|(_, server)| server.process.is_session_owned())
                .map(|(session, _)| session.clone()),
        );
        ids.extend(
            self.bridges
                .lock()
                .map_err(|_| "ACP bridge map lock poisoned")?
                .keys()
                .cloned(),
        );
        Ok(ids.into_iter().collect())
    }
    #[cfg(test)]
    pub(super) fn start(config: AcpLaunchConfig) -> Result<Self, ErrorInput> {
        Self::start_owned(config, Arc::new(AcpProcessOwners::default()))
    }

    pub(super) fn start_owned(
        config: AcpLaunchConfig,
        owners: Arc<AcpProcessOwners>,
    ) -> Result<Self, ErrorInput> {
        std::fs::create_dir_all(&config.current_dir).map_err(ErrorInput::from)?;
        let mcp_listener = config
            .mcp_launcher
            .as_ref()
            .map(|_| {
                owners.admit_mcp_listener(None, || {
                    super::acp_mcp_bridge::ProviderMcpListener::start(&config.adapter_id)
                })
            })
            .transpose()?;
        Ok(Self {
            config,
            optional_node: None,
            owners,
            servers: Mutex::new(BTreeMap::new()),
            sessions: Mutex::new(BTreeMap::new()),
            draft_transports: Mutex::new(BTreeMap::new()),
            draft_preparation: Mutex::new(()),
            bridges: Mutex::new(BTreeMap::new()),
            mcp_listener: Mutex::new(mcp_listener),
            probe_transport_generation: Mutex::new(None),
            native_reads: super::native_history::NativeReads::default(),
        })
    }

    pub(super) fn advertised_auth_methods(&self) -> Vec<AcpAuthMethod> {
        self.owners
            .initialized_agent_capabilities(&self.config.adapter_id)
            .ok()
            .flatten()
            .map(|profile| profile.authentication.clone())
            .unwrap_or_default()
    }

    pub(super) fn current_mcp_launcher(&self) -> Option<AcpMcpLauncher> {
        match &self.optional_node {
            Some(node) => node.command.read().as_ref().map(|command| AcpMcpLauncher {
                command: command.clone(),
                script: node.script.clone(),
            }),
            None => self.config.mcp_launcher.clone(),
        }
    }

    pub(super) fn matches(&self, config: &AcpLaunchConfig) -> bool {
        self.config == *config
    }

    #[cfg(test)]
    pub(super) fn ensure_server(
        &self,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
    ) -> Result<Arc<AcpServer>, ErrorInput> {
        self.ensure_session_server("", model, permission_mode)
    }

    #[cfg(test)]
    pub(super) fn ensure_session_server(
        &self,
        session_id: &str,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
    ) -> Result<Arc<AcpServer>, ErrorInput> {
        self.acquire_session_server(session_id, model, permission_mode)
            .map(|(server, _)| server)
    }

    pub(super) fn acquire_session_server(
        &self,
        session_id: &str,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
    ) -> Result<(Arc<AcpServer>, bool), ErrorInput> {
        self.acquire_server_for_owner(session_id, model, permission_mode, false, None)
    }

    pub(super) fn acquire_server_for_owner(
        &self,
        session_id: &str,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
        draft: bool,
        output_schema: Option<&Value>,
    ) -> Result<(Arc<AcpServer>, bool), ErrorInput> {
        Self::require_turn_permission(session_id, permission_mode)?;
        let key = session_id.to_string();
        loop {
            let mut servers = self.servers.lock().map_err(|_| {
                ErrorInput::message(format!(
                    "{} ACP server map lock poisoned",
                    self.config.display_name
                ))
            })?;
            if let Some(server) = servers.get(&key) {
                server.require_acquisition_settled()?;
                if output_schema.is_some() {
                    return Err("Structured turns require an isolated transport".into());
                }
                server.require_history_request_idle()?;
            }
            if let Some(server) = servers.get(&key)
                && server.is_alive()
                && server.process.accepts_work()
                && server.process.mcp_bridge_is_running()
                && server.permission_mode == permission_mode
            {
                return Ok((Arc::clone(server), false));
            }
            if let Some(server) = servers.get(&key).cloned() {
                if server.process.retained_for_commit() {
                    return Err("ACP idle close awaits its original owner or disconnect commit; replacement rejected".into());
                }
                drop(servers);
                server.process.request_normal_close()?;
                servers = self
                    .servers
                    .lock()
                    .map_err(|_| "ACP server map lock poisoned")?;
                if !servers
                    .get(&key)
                    .is_some_and(|current| Arc::ptr_eq(current, &server))
                {
                    continue;
                }
                if !self.release_completed_runtime_indexes(session_id, &server, &mut servers)? {
                    return Err("ACP original connection has unfinished release responsibilities; indexes retained".into());
                }
            }
            let mut launch = std::borrow::Cow::Borrowed(&self.config);
            if let Some(node) = &self.optional_node {
                let command = super::mcp_registry::turn_surface(session_id)
                    .and_then(|surface| {
                        surface
                            .mcp_launcher
                            .as_ref()
                            .map(|launcher| launcher.command.clone())
                    })
                    .or_else(|| node.command.read().clone());
                launch.to_mut().node_runtime = command;
            }
            if let Some(schema) = output_schema {
                launch
                    .to_mut()
                    .environment
                    .insert("SDABLE_ACP_OUTPUT_SCHEMA".into(), schema.to_string().into());
            }
            let server = Arc::new(AcpServer::start_for_owner(
                &launch,
                model,
                permission_mode,
                session_id,
                &self.owners,
                draft,
            )?);
            if let Some(bridge) = self
                .bridges
                .lock()
                .map_err(|_| "ACP bridge map lock poisoned")?
                .get(session_id)
            {
                server.process.install_bridge(Arc::clone(bridge))?;
            }
            if let Err(error) = self.owners.publish(&server.process, || {
                servers.insert(key.clone(), Arc::clone(&server))
            }) {
                server.process.retire();
                return Err(error);
            }
            return Ok((server, true));
        }
    }

    fn require_turn_permission(
        session_id: &str,
        permission_mode: agents::AgentPermissionMode,
    ) -> Result<(), ErrorInput> {
        if let Some(surface) = super::mcp_registry::turn_surface(session_id)
            && surface.permission_mode != permission_mode
        {
            return Err(ErrorInput::message(
                "TurnSurface permission mode differs from the requested ACP policy",
            ));
        }
        Ok(())
    }

    pub(super) fn is_initialized(&self) -> bool {
        self.servers
            .lock()
            .is_ok_and(|servers| servers.values().any(|server| server.is_alive()))
    }

    #[cfg(test)]
    pub(super) fn run_turn<F, G>(
        &self,
        session_id: &str,
        request: AgentTurnRequest<'_, impl AcpPrompt>,
        on_dispatched: &mut G,
        on_delta: &mut F,
    ) -> Result<AgentTurnOutput, agents::AgentTurnFailure>
    where
        F: FnMut(&AgentTurnSnapshot),
        G: FnMut() -> Result<(), ErrorInput>,
    {
        self.run_turn_with_cancel_timeout(
            session_id,
            request,
            on_dispatched,
            on_delta,
            ACP_CANCEL_TIMEOUT,
        )
    }

    #[cfg(test)]
    pub(super) fn run_turn_bound<F, G, H>(
        &self,
        session_id: &str,
        request: AgentTurnRequest<'_, impl AcpPrompt>,
        on_opened: &mut H,
        on_dispatched: &mut G,
        on_delta: &mut F,
    ) -> Result<AgentTurnOutput, agents::AgentTurnFailure>
    where
        F: FnMut(&AgentTurnSnapshot, AcpStreamUpdate),
        G: FnMut() -> Result<(), ErrorInput>,
        H: FnMut(&str, &Path) -> Result<(), ErrorInput>,
    {
        self.run_turn_bound_with_material(
            session_id,
            request,
            None,
            on_opened,
            on_dispatched,
            on_delta,
        )
    }

    pub(super) fn run_turn_bound_with_material<F, G, H>(
        &self,
        session_id: &str,
        request: AgentTurnRequest<'_, impl AcpPrompt>,
        material: Option<super::turn_material::TurnMaterial>,
        on_opened: &mut H,
        on_dispatched: &mut G,
        on_delta: &mut F,
    ) -> Result<AgentTurnOutput, agents::AgentTurnFailure>
    where
        F: FnMut(&AgentTurnSnapshot, AcpStreamUpdate),
        G: FnMut() -> Result<(), ErrorInput>,
        H: FnMut(&str, &Path) -> Result<(), ErrorInput>,
    {
        self.run_turn_with_identity_and_cancel_timeout(
            session_id,
            request,
            material,
            on_opened,
            on_dispatched,
            on_delta,
            ACP_CANCEL_TIMEOUT,
        )
    }

    #[cfg(test)]
    fn run_turn_with_cancel_timeout<F, G>(
        &self,
        session_id: &str,
        request: AgentTurnRequest<'_, impl AcpPrompt>,
        on_dispatched: &mut G,
        on_delta: &mut F,
        cancel_timeout: Duration,
    ) -> Result<AgentTurnOutput, agents::AgentTurnFailure>
    where
        F: FnMut(&AgentTurnSnapshot),
        G: FnMut() -> Result<(), ErrorInput>,
    {
        self.run_turn_with_identity_and_cancel_timeout(
            session_id,
            request,
            None,
            &mut |_, _| Ok(()),
            on_dispatched,
            &mut |snapshot, _| on_delta(snapshot),
            cancel_timeout,
        )
    }
}

mod prompt;

fn project_provider_effect(
    effect: AcpSessionUpdateEffect,
    provider: ProviderObservationChange,
) -> AcpSessionUpdateEffect {
    if provider == ProviderObservationChange::Visible {
        AcpSessionUpdateEffect::VisibleChanged
    } else {
        effect
    }
}

#[cfg(test)]
mod idle_tests;
#[cfg(test)]
mod observation_effect_tests;
#[cfg(test)]
mod timeout_tests;
#[cfg(test)]
mod turn_supplement_tests;
