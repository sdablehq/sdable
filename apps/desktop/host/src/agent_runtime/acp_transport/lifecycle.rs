use super::*;
impl AcpServer {
    #[cfg(test)]
    pub(in crate::agent_runtime) fn start(
        config: &AcpLaunchConfig,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
    ) -> Result<Self, ErrorInput> {
        Self::start_owned(
            config,
            model,
            permission_mode,
            "",
            &AcpProcessOwners::default(),
        )
    }

    #[cfg(test)]
    pub(in crate::agent_runtime) fn start_owned(
        config: &AcpLaunchConfig,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
        session_id: &str,
        owners: &AcpProcessOwners,
    ) -> Result<Self, ErrorInput> {
        Self::start_for_owner(config, model, permission_mode, session_id, owners, false)
    }

    pub(in crate::agent_runtime) fn start_for_owner(
        config: &AcpLaunchConfig,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
        session_id: &str,
        owners: &AcpProcessOwners,
        draft: bool,
    ) -> Result<Self, ErrorInput> {
        Self::start_with_budget(
            config,
            model,
            permission_mode,
            session_id,
            owners,
            None,
            None,
            draft,
        )
    }

    pub(in crate::agent_runtime) fn start_discovery(
        config: &AcpLaunchConfig,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
        budget: agents::ModelDiscoveryBudget,
        owners: &AcpProcessOwners,
    ) -> Result<Self, ErrorInput> {
        Self::start_with_budget(
            config,
            model,
            permission_mode,
            "",
            owners,
            Some(budget),
            None,
            false,
        )
    }

    pub(in crate::agent_runtime) fn start_warmup(
        config: &AcpLaunchConfig,
        owners: &AcpProcessOwners,
        on_spawn: &dyn Fn(&Arc<super::super::acp_process::AcpProcess>),
    ) -> Result<Self, ErrorInput> {
        Self::start_with_budget(
            config,
            &config.default_model,
            agents::AgentPermissionMode::RequestApproval,
            "",
            owners,
            None,
            Some(on_spawn),
            false,
        )
    }

    fn start_with_budget(
        config: &AcpLaunchConfig,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
        session_id: &str,
        owners: &AcpProcessOwners,
        discovery_budget: Option<agents::ModelDiscoveryBudget>,
        on_spawn: Option<&dyn Fn(&Arc<super::super::acp_process::AcpProcess>)>,
        draft: bool,
    ) -> Result<Self, ErrorInput> {
        let connector_artifact = config.connector_artifact();
        owners
            .with_agent_initialization(&config.adapter_id, connector_artifact.as_ref(), || {
                Self::start_with_budget_inner(
                    config,
                    model,
                    permission_mode,
                    session_id,
                    owners,
                    discovery_budget,
                    on_spawn,
                    draft,
                    connector_artifact.clone(),
                )
            })
            .map_err(|input| {
                let mut error =
                    sdable_core::error::ErrorScope::named("agentTurnFailed").capture(input);
                if error.context.get("acp").is_none() {
                    Self::add_context(
                        &mut error,
                        "acp",
                        json!({
                            "provider": format!("{:?}", config.provider),
                            "sdableSessionId": session_id,
                            "method": "initialize",
                            "phase": "prepare",
                        }),
                    );
                }
                error.into()
            })
    }

    fn start_with_budget_inner(
        config: &AcpLaunchConfig,
        _model: &str,
        permission_mode: agents::AgentPermissionMode,
        session_id: &str,
        owners: &AcpProcessOwners,
        discovery_budget: Option<agents::ModelDiscoveryBudget>,
        on_spawn: Option<&dyn Fn(&Arc<super::super::acp_process::AcpProcess>)>,
        draft: bool,
        connector_artifact: Option<crate::agent_connectors::ConnectorArtifactIdentity>,
    ) -> Result<Self, ErrorInput> {
        let startup_started = std::time::Instant::now();
        if let Some(budget) = discovery_budget {
            budget.remaining("initialize")?;
        }
        permission::validate_provider_permission_mode(config.provider, permission_mode)?;

        let mut command = Command::new(&config.program);
        command.args(&config.args);
        crate::configure_managed_agent_command(&mut command);
        if let Some(node) = &config.node_runtime {
            sdable_core::node_runtime::configure_node_runtime_path(&mut command, node)
                .map_err(sdable_core::error::ErrorInput::message)?;
        }
        command
            .current_dir(&config.current_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (name, value) in &config.environment {
            command.env(name, value);
        }
        for name in &config.removed_environment {
            command.env_remove(name);
        }
        if let Some(mapping) = config.provider_definition().shared.permission_mapping {
            for (name, value) in mapping.launch_environment(permission_mode) {
                command.env(name, value);
            }
        }
        let initialized = owners.initialized_agent_capabilities(&config.adapter_id)?;
        config
            .provider_definition()
            .local
            .configure_capability_initialization(
                &mut command,
                initialized.as_ref().map(|profile| &profile.support),
            );
        let (process, stdout, stderr) = owners.spawn_for_owner(
            &mut command,
            &config.display_name,
            session_id,
            config.provider_definition().local,
            draft,
            connector_artifact,
        )?;
        if let Some(on_spawn) = on_spawn {
            on_spawn(&process);
        }
        let spawn_ms = startup_started.elapsed().as_millis() as u64;
        let initialize_started = std::time::Instant::now();
        let stdin = Arc::clone(&process.stdin);
        let pending = Arc::new(Mutex::new(BTreeMap::<i64, mpsc::Sender<Value>>::new()));
        let by_session = Arc::new(Mutex::new(BTreeMap::<String, mpsc::Sender<Value>>::new()));
        let steering_output = Arc::new(Mutex::new(BTreeMap::<
            String,
            super::native_steering::SteeringOutputState,
        >::new()));
        let replaying = Arc::new(Mutex::new(BTreeSet::<String>::new()));
        let configurations = Arc::new(Mutex::new(
            super::super::acp_session_config::AcpSessionConfigurations::default(),
        ));
        let permission_handlers =
            Arc::new(Mutex::new(BTreeMap::<String, AcpPermissionRoute>::new()));
        let permissions =
            AcpPermissionRegistry::new(Arc::clone(&stdin), Arc::clone(&permission_handlers));
        let elicitations =
            super::super::acp_elicitation::AcpElicitationRegistry::new(Arc::clone(&stdin));
        let connection_capabilities = Arc::new(Mutex::new(
            super::super::connection_capabilities::ConnectionCapabilities::default(),
        ));
        let (handshake_sender, handshake_receiver) = mpsc::channel();
        pending
            .lock()
            .map_err(|_| {
                ErrorInput::message(format!("{} ACP request lock poisoned", config.display_name))
            })?
            .insert(1, handshake_sender);
        let alive = Arc::new(AtomicBool::new(true));
        let history_requests = Arc::new(super::super::acp_history::HistoryRequests::new(
            Arc::clone(&pending),
            Arc::clone(&by_session),
            Arc::clone(&replaying),
            Arc::clone(&alive),
        ));
        let reader_state = Arc::new(readers::ReaderState {
            sdable_session_id: session_id.to_owned(),
            pending: Arc::clone(&pending),
            sessions: Arc::clone(&by_session),
            replaying: Arc::clone(&replaying),
            configurations: Arc::clone(&configurations),
            permission_handlers: Arc::clone(&permission_handlers),
            permissions: permissions.clone(),
            elicitations: elicitations.clone(),
            provider: config.provider,
            connection_capabilities: Arc::clone(&connection_capabilities),
            stdin: Arc::clone(&stdin),
            alive: Arc::clone(&alive),
            history_requests: Arc::clone(&history_requests),
        });
        if let Err(error) = readers::start(
            &process,
            reader_state,
            stdout,
            stderr,
            config.display_name.clone(),
        ) {
            process.retire();
            return Err(error);
        }
        let mut server = Self {
            sdable_session_id: session_id.to_owned(),
            process,
            alive,
            stdin,
            pending,
            by_session,
            steering_output,
            replaying,
            history_requests,
            configurations,
            permission_handlers,
            permissions,
            elicitations,
            next_id: Arc::new(AtomicU64::new(2)),
            display_name: config.display_name.clone(),
            initialized_capabilities: Arc::default(),
            connection_capabilities,
            steering_transport_error: None,
            auth_methods: Vec::new(),
            provider: config.provider,
            permission_mode,
            discovery_budget,
        };
        server
            .write(json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": ACP_SUPPORTED_PROTOCOL_VERSION,
                    "clientInfo": { "name": "sdable", "version": "0.1.0" },
                    "clientCapabilities": config.client_capabilities()
                }
            }))
            .map_err(|error| server.request_failure(error, "initialize", Some(1), "write", None))?;
        let initialize_timeout = match discovery_budget {
            Some(budget) => budget.remaining("initialize").map_err(|error| {
                server.request_failure(error, "initialize", Some(1), "wait", None)
            })?,
            None => ACP_STARTUP_TIMEOUT,
        };
        let response = handshake_receiver
            .recv_timeout(initialize_timeout)
            .map_err(|error| {
                let detail = match error {
                    mpsc::RecvTimeoutError::Timeout => {
                        return discovery_budget.map_or_else(
                            || {
                                ErrorInput::source(error).context(format!(
                                    "{} ACP server initialize timed out",
                                    config.display_name
                                ))
                            },
                            |budget| budget.timed_out("initialize"),
                        );
                    }
                    mpsc::RecvTimeoutError::Disconnected => {
                        format!(
                            "{} ACP server exited during initialize",
                            config.display_name
                        )
                    }
                };
                ErrorInput::source(error).context(detail)
            })
            .map_err(|error| server.request_failure(error, "initialize", Some(1), "wait", None))?;
        if response
            .get(ACP_TRANSPORT_CLOSED_KEY)
            .and_then(Value::as_bool)
            == Some(true)
        {
            let error = readers::closed_error(&response)
                .map(ErrorInput::from)
                .unwrap_or_else(|| "ACP response reader closed".into());
            return Err(server.request_failure(error, "initialize", Some(1), "wait", None));
        }
        let initialized = (|| -> Result<(), ErrorInput> {
            let result = match agents::rpc_response(&response, 1) {
                Some(Ok(result)) => result,
                Some(Err(error)) => {
                    return Err(error);
                }
                None => {
                    return Err(sdable_core::error::ErrorInput::message(format!(
                        "{} ACP initialize did not return a response",
                        config.display_name
                    )));
                }
            };
            let negotiated = result
                .get("protocolVersion")
                .and_then(Value::as_i64)
                .ok_or_else(|| {
                    format!(
                        "{} ACP initialize did not report a protocol version: {result}",
                        config.display_name
                    )
                })
                .map_err(sdable_core::error::ErrorInput::message)?;
            if negotiated != ACP_SUPPORTED_PROTOCOL_VERSION as i64 {
                return Err(sdable_core::error::ErrorInput::message(format!(
                    "{} ACP negotiated protocol version {negotiated}, which this Host does not implement; supported version is {}",
                    config.display_name, ACP_SUPPORTED_PROTOCOL_VERSION
                )));
            }
            if !config
                .provider_definition()
                .acp
                .accepts_agent_name(result.pointer("/agentInfo/name").and_then(Value::as_str))
            {
                return Err(sdable_core::error::ErrorInput::message(format!(
                    "{} ACP initialize reported an unexpected agent: {result}",
                    config.display_name
                )));
            }

            server.auth_methods = AcpAuthMethod::from_initialize(&result);
            server.apply_profile_post_initialize(&result)?;
            server.initialized_capabilities =
                owners.initialize_agent_capabilities(&server.process, config, &result)?;
            let mut observed = server.initialized_capabilities.support.clone();
            observed.actual_declaration = result
                .get("agentCapabilities")
                .cloned()
                .unwrap_or(Value::Null);
            observed.agent_version = result
                .pointer("/agentInfo/version")
                .and_then(Value::as_str)
                .map(str::to_owned);
            if server
                .initialized_capabilities
                .support
                .supports(super::super::connection_capabilities::ConnectionCapability::Steering)
            {
                server.steering_transport_error = super::steering::validate_steering_transport(
                    config.provider,
                    &config.adapter_id,
                    &result,
                )
                .err()
                .map(ErrorInput::source);
            }
            *server
                .connection_capabilities
                .lock()
                .map_err(|_| "Connection capability lock poisoned")? = observed;
            owners.publish(&server.process, || {
                server.process.publish_capabilities(
                    &config.adapter_id,
                    &server.connection_capabilities,
                    &server.alive,
                )
            })??;
            Ok(())
        })();
        initialized.map_err(|error| {
            server.request_failure(error, "initialize", Some(1), "response", None)
        })?;
        server.process.install_protocol(
            super::super::acp_process::protocol::CloseProtocol::new(
                server.initialized_capabilities.protocol.close_session,
                Arc::clone(&server.stdin),
                Arc::clone(&server.pending),
                Arc::clone(&server.next_id),
            ),
        )?;
        crate::runtime_log::agent_timing::process_startup(
            session_id,
            session_id.is_empty(),
            spawn_ms,
            initialize_started.elapsed().as_millis() as u64,
        );
        Ok(server)
    }
}
