use super::*;
use crate::agent_runtime::{
    PROBE_TRANSPORT_CLOSE_TIMEOUT, PreparationIntent, PreparedAgentConnection, stale_preparation,
};
use crate::control_plane::task_supervisor::{TaskLifetime, TaskOutcome, supervisor};
use sdable_core::error::{ErrorInput, ErrorScope};
use std::time::Instant;
use tokio::sync::watch;

const SCOPE: ErrorScope = ErrorScope::named("prepare_agent_target");

#[derive(Debug, Clone)]
pub(super) enum AgentPreparationError {
    RuntimeUnavailable(ErrorInput),
    AuthenticationRequired(ErrorInput),
    Failed(ErrorInput),
}

impl From<sdable_core::error::ScopedError> for AgentPreparationError {
    fn from(error: sdable_core::error::ScopedError) -> Self {
        Self::Failed(error.into())
    }
}

impl From<ErrorInput> for AgentPreparationError {
    fn from(error: ErrorInput) -> Self {
        Self::Failed(error)
    }
}

impl From<&'static str> for AgentPreparationError {
    fn from(error: &'static str) -> Self {
        Self::Failed(SCOPE.message(error).into())
    }
}

impl AgentPreparationError {
    pub(super) fn into_error(self) -> ErrorInput {
        match self {
            Self::RuntimeUnavailable(error)
            | Self::AuthenticationRequired(error)
            | Self::Failed(error) => error,
        }
    }

    fn scoped(self) -> Self {
        match self {
            Self::RuntimeUnavailable(error) => {
                Self::RuntimeUnavailable(SCOPE.capture(error).into())
            }
            Self::AuthenticationRequired(error) => {
                Self::AuthenticationRequired(SCOPE.capture(error).into())
            }
            Self::Failed(error) if agents::is_expected_authentication(&error) => {
                Self::AuthenticationRequired(SCOPE.capture(error).into())
            }
            Self::Failed(error) => Self::Failed(SCOPE.capture(error).into()),
        }
    }
}

#[derive(Clone, Eq)]
pub(super) struct PreparationInput {
    runtime: Option<String>,
    authentication: Option<String>,
    custom: Option<agents::CustomAgentDefinition>,
    node: sdable_core::node_runtime::NodeRuntimeConfiguration,
    generation: u64,
}

impl PartialEq for PreparationInput {
    fn eq(&self, other: &Self) -> bool {
        let command = |node: &sdable_core::node_runtime::NodeRuntimeConfiguration| {
            node.execution_status()
                .ok()
                .and_then(|status| status.command)
        };
        let same_node = self.node == other.node || command(&self.node) == command(&other.node);
        let launch = |custom: &Option<agents::CustomAgentDefinition>| {
            custom
                .as_ref()
                .map(|entry| (entry.program.clone(), entry.args.clone(), entry.env.clone()))
        };
        self.runtime == other.runtime
            && self.authentication == other.authentication
            && launch(&self.custom) == launch(&other.custom)
            && self.generation == other.generation
            && same_node
    }
}

impl PreparationInput {
    fn from_configuration(
        adapter: &str,
        configuration: &agents::AgentConfiguration,
        node: sdable_core::node_runtime::NodeRuntimeConfiguration,
        generation: u64,
    ) -> Self {
        Self {
            runtime: configuration.runtime_selection(adapter),
            authentication: configuration.authentication_selection(adapter),
            custom: configuration
                .custom_agents
                .iter()
                .find(|entry| entry.id == adapter)
                .cloned(),
            node,
            generation,
        }
    }

    pub(super) fn read(
        state: &RegistryState,
        adapter: &str,
    ) -> Result<(Self, agents::AgentConfiguration), ErrorInput> {
        let configuration = state.agent_configuration.verified()?;
        let node = node_runtime_configuration(state)?;
        let generation = state.sessions.preparation_generation(adapter)?;
        Ok((
            Self::from_configuration(adapter, &configuration, node, generation),
            configuration.clone(),
        ))
    }

    pub(super) fn publish<T>(
        &self,
        state: &RegistryState,
        adapter: &str,
        work: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let configuration = state.agent_configuration.verified()?;
        let node = node_runtime_configuration(state)?;
        self.publish_to(&configuration, &node, &state.sessions, adapter, work)
    }

    fn publish_runtime<T>(
        &self,
        state: &RegistryState,
        adapter: &str,
        work: impl FnOnce(agents::AgentRuntimeIdentity) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let configuration = state.agent_configuration.verified()?;
        let node = node_runtime_configuration(state)?;
        let entries = state.agent_availability_confirmations.verified()?;
        let identity = entries.runtime_identity(&configuration, adapter)?;
        self.publish_to(&configuration, &node, &state.sessions, adapter, || {
            work(identity)
        })
    }

    fn publish_to<T>(
        &self,
        configuration: &agents::AgentConfiguration,
        node: &sdable_core::node_runtime::NodeRuntimeConfiguration,
        sessions: &crate::agent_runtime::SessionController,
        adapter: &str,
        work: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let current =
            Self::from_configuration(adapter, configuration, node.clone(), self.generation);
        if current != *self {
            return Err(stale_preparation());
        }
        sessions.with_preparation_generation(adapter, self.generation, work)
    }

    pub(super) fn authentication(&self) -> Option<String> {
        self.authentication.clone()
    }

    pub(super) fn invalidate(
        &self,
        state: &RegistryState,
        adapter: &str,
        work: impl FnOnce() -> Result<(), ErrorInput>,
    ) -> Result<Option<Self>, ErrorInput> {
        let configuration = state.agent_configuration.verified()?;
        let node = node_runtime_configuration(state)?;
        let next = self.invalidate_to(&configuration, &node, &state.sessions, adapter, work)?;
        if next.is_some() {
            super::session_realtime::publish_connection(state, adapter);
        }
        Ok(next)
    }

    fn invalidate_to(
        &self,
        configuration: &agents::AgentConfiguration,
        node: &sdable_core::node_runtime::NodeRuntimeConfiguration,
        sessions: &crate::agent_runtime::SessionController,
        adapter: &str,
        work: impl FnOnce() -> Result<(), ErrorInput>,
    ) -> Result<Option<Self>, ErrorInput> {
        let current =
            Self::from_configuration(adapter, configuration, node.clone(), self.generation);
        if current != *self {
            return Ok(None);
        }
        if !sessions.invalidate_if_generation(adapter, self.generation, work)? {
            return Ok(None);
        }
        let mut next = self.clone();
        next.generation += 1;
        Ok(Some(next))
    }

    fn begin_round(
        &self,
        configuration: &agents::AgentConfiguration,
        node: &sdable_core::node_runtime::NodeRuntimeConfiguration,
        sessions: &crate::agent_runtime::SessionController,
        preparations: &Mutex<AgentPreparations>,
        adapter: &str,
        intent: PreparationIntent,
    ) -> Result<(Arc<PreparationRound>, bool), ErrorInput> {
        if sessions.connector_maintenance_active(adapter) {
            return Err(agents::tool_rejection(
                "Connector maintenance is replacing this Agent's installed material; retry after it finishes",
            ));
        }
        self.publish_to(configuration, node, sessions, adapter, || {
            let (round, start) = preparations
                .lock()
                .map_err(|_| "Agent preparation lock poisoned")?
                .join_or_start(adapter, self.clone(), intent, |connection| {
                    sessions.prepared_host_is_live(adapter, connection)
                });
            if start {
                sessions.begin_connection(adapter);
            }
            Ok((round, start))
        })
    }
}

#[derive(Clone)]
struct PreparedAgent {
    connection: PreparedAgentConnection,
    node: Option<sdable_core::node_runtime::NodeExecutionBasis>,
}

type PreparationResult = Result<PreparedAgent, AgentPreparationError>;

struct PreparationRound {
    input: PreparationInput,
    intent: PreparationIntent,
    result: watch::Sender<Option<PreparationResult>>,
    business_joined: std::sync::atomic::AtomicBool,
}

impl PreparationRound {
    async fn wait(&self) -> PreparationResult {
        let mut result = self.result.subscribe();
        loop {
            if let Some(result) = result.borrow_and_update().clone() {
                return result;
            }
            result.changed().await.map_err(|_| {
                AgentPreparationError::from("Agent preparation result was unavailable")
            })?;
        }
    }

    fn complete(&self, result: PreparationResult) {
        self.result.send_replace(Some(result));
    }
}

#[derive(Default)]
pub(crate) struct AgentPreparations {
    rounds: BTreeMap<String, Arc<PreparationRound>>,
    ready_for_warmup: Arc<tokio::sync::Notify>,
}

impl AgentPreparations {
    fn join_or_start(
        &mut self,
        adapter: &str,
        input: PreparationInput,
        intent: PreparationIntent,
        is_live: impl FnOnce(&PreparedAgentConnection) -> bool,
    ) -> (Arc<PreparationRound>, bool) {
        if let Some(round) = self.rounds.get(adapter) {
            let observed = round.result.borrow();
            let reusable = match observed.as_ref() {
                None => true,
                Some(Ok(prepared)) => is_live(&prepared.connection),
                Some(Err(_)) => false,
            };
            let incomplete = observed.is_none();
            drop(observed);
            let shares_in_flight_probe = intent == PreparationIntent::Business
                && round.intent == PreparationIntent::Probe
                && incomplete;
            let intent_compatible = round.intent == intent
                || intent == PreparationIntent::Probe
                || shares_in_flight_probe;
            if round.input == input && intent_compatible && reusable {
                if shares_in_flight_probe {
                    round
                        .business_joined
                        .store(true, std::sync::atomic::Ordering::Release);
                }
                return (Arc::clone(round), false);
            }
        }
        let (result, _) = watch::channel(None);
        let round = Arc::new(PreparationRound {
            input,
            intent,
            result,
            business_joined: std::sync::atomic::AtomicBool::new(false),
        });
        self.rounds.insert(adapter.into(), Arc::clone(&round));
        (round, true)
    }

    fn is_current_round(&self, adapter: &str, round: &PreparationRound) -> bool {
        self.rounds
            .get(adapter)
            .is_some_and(|current| std::ptr::eq(current.as_ref(), round))
    }

    fn node_basis(
        &self,
        adapter: &str,
        input: &PreparationInput,
        is_live: impl FnOnce(&PreparedAgentConnection) -> bool,
    ) -> Result<Option<sdable_core::node_runtime::NodeExecutionBasis>, ErrorInput> {
        let round = self.rounds.get(adapter).ok_or_else(stale_preparation)?;
        if round.input != *input {
            return Err(stale_preparation());
        }
        let result = round.result.borrow();
        match result.as_ref() {
            Some(Ok(prepared)) if is_live(&prepared.connection) => Ok(prepared.node.clone()),
            _ => Err(stale_preparation()),
        }
    }
}

pub(super) fn prepared_node_basis(
    state: &RegistryState,
    adapter: &str,
) -> Result<Option<sdable_core::node_runtime::NodeExecutionBasis>, ErrorInput> {
    let configuration = state.agent_configuration.cached()?;
    let node = state.node_runtime_configuration.cached()?;
    let generation = state.sessions.preparation_generation(adapter)?;
    let input =
        PreparationInput::from_configuration(adapter, &configuration, node.clone(), generation);
    input.publish_to(&configuration, &node, &state.sessions, adapter, || {
        state
            .agent_preparations
            .lock()
            .map_err(|_| "Agent preparation lock poisoned")?
            .node_basis(adapter, &input, |connection| {
                state.sessions.prepared_host_is_current(adapter, connection)
            })
    })
}

pub(super) async fn prepare(
    state: &RegistryState,
    adapter: String,
) -> Result<(), AgentPreparationError> {
    prepare_connection(state, adapter, PreparationIntent::Business)
        .await
        .map(|_| ())
}

pub(super) async fn probe(state: &RegistryState, adapter: &str) -> Result<(), ErrorInput> {
    let prepared = prepare_connection(state, adapter.to_owned(), PreparationIntent::Probe).await;
    let deadline = Instant::now() + PROBE_TRANSPORT_CLOSE_TIMEOUT;
    let sessions = Arc::clone(&state.sessions);
    let release_adapter = adapter.to_owned();
    let release_connection = probe_release_target(&prepared);
    let released =
        crate::control_plane::blocking::run("Agent probe transport release", move || {
            match release_connection {
                Some(connection) => {
                    sessions.release_probe_transport(&release_adapter, &connection, deadline)
                }
                None => sessions.release_owned_probe_transport(&release_adapter, deadline),
            }
        })
        .await;
    match (prepared, released) {
        (Ok(_), Ok(_)) => {
            super::session_realtime::publish_connection(state, adapter);
            Ok(())
        }
        (Ok(_), Err(error)) => {
            record_probe_release_failure(adapter, &error);
            publish_probe_release_failure(&state.sessions, adapter, &error, || {
                super::session_realtime::publish_connection(state, adapter)
            });
            Err(AgentPreparationError::Failed(SCOPE.capture(error).into()).into_error())
        }
        (Err(primary), Ok(_)) => {
            super::session_realtime::publish_connection(state, adapter);
            Err(primary.into_error())
        }
        (Err(primary), Err(cleanup)) => {
            record_probe_release_failure(adapter, &cleanup);
            super::session_realtime::publish_connection(state, adapter);
            let mut primary = SCOPE.capture(primary.into_error());
            primary.handling_failed(SCOPE.capture(cleanup));
            Err(primary.into())
        }
    }
}

pub(crate) fn verify_upgrade(app: tauri::AppHandle, adapter: String) {
    let work_app = app.clone();
    let work_adapter = adapter.clone();
    let submitted = supervisor(&app)
        .map_err(ErrorInput::from)
        .and_then(|owner| {
            let state = app.state::<RegistryState>();
            owner.submit_top_level(
                &state.exit_coordinator,
                "agentUpgradeVerification",
                async move {
                    let state = work_app.state::<RegistryState>();
                    let result = if agents::adapter_chat_capability_implemented(&work_adapter) {
                        probe(&state, &work_adapter).await
                    } else {
                        Ok(())
                    };
                    let result = match result {
                        Err(error)
                            if error.is_rejection()
                                && !agents::is_expected_authentication(&error) =>
                        {
                            Ok(())
                        }
                        other => other,
                    };
                    if let Err(error) = &result {
                        crate::runtime_log::host_diagnostics::record_observation(
                            "agentUpgradeVerification",
                            serde_json::json!({
                                "operation": "agentUpgradeVerification",
                                "adapter": work_adapter,
                                "detail": error.as_error().to_string(),
                            }),
                        );
                    }
                    settle_verification(&work_app, &work_adapter, result);
                    TaskOutcome::infallible(())
                },
                |_| async move { Ok(()) },
            )
        });
    if let Err(error) = submitted {
        settle_verification(&app, &adapter, Err(error.clone()));
        if crate::response::NotAdmitted::in_input(&error).is_none() {
            crate::control_plane::task_supervisor::report(
                &app,
                crate::response::transport_error(SCOPE, error),
            );
        }
    }
}

fn settle_verification(app: &tauri::AppHandle, adapter: &str, result: Result<(), ErrorInput>) {
    let state = app.state::<RegistryState>();
    if let Ok(mut owner) = state.connector_updates.lock() {
        owner.finish_verification(adapter, result);
    }
    let _ = app.emit(super::agent_model_discovery::CHANGED, ());
}

fn probe_release_target(
    prepared: &Result<PreparedAgentConnection, AgentPreparationError>,
) -> Option<PreparedAgentConnection> {
    prepared.as_ref().ok().cloned()
}

fn record_probe_release_failure(adapter: &str, error: &ErrorInput) {
    crate::runtime_log::host_diagnostics::record_observation(
        "agentProbeTransport",
        serde_json::json!({
            "operation": "agentProbeTransport", "phase": "releaseFailed",
            "adapter": adapter, "detail": error.as_error().to_string(),
        }),
    );
}

fn publish_probe_release_failure(
    sessions: &crate::agent_runtime::SessionController,
    adapter: &str,
    error: &ErrorInput,
    publish: impl FnOnce(),
) {
    sessions.finish_connection(adapter, &Err(error.clone()));
    publish();
}

async fn prepare_connection(
    state: &RegistryState,
    adapter: String,
    intent: PreparationIntent,
) -> Result<PreparedAgentConnection, AgentPreparationError> {
    let app = &state.app_handle;
    let owner = supervisor(app).map_err(ErrorInput::from)?;
    let (round, started) = state.exit_coordinator.admit(|| {
        let (round, start, configuration) = {
            let configuration = state.agent_configuration.cached()?;
            let node = state.node_runtime_configuration.cached()?;
            let generation = state.sessions.preparation_generation(&adapter)?;
            let input = PreparationInput::from_configuration(
                &adapter,
                &configuration,
                node.clone(),
                generation,
            );
            let (round, start) = input.begin_round(
                &configuration,
                &node,
                &state.sessions,
                &state.agent_preparations,
                &adapter,
                intent,
            )?;
            (round, start, configuration.clone())
        };
        if start {
            super::session_realtime::publish_connection(state, &adapter);
            let _ = app.emit(super::agent_model_discovery::CHANGED, ());
            let work_app = app.clone();
            let settle_app = app.clone();
            let work_adapter = adapter.clone();
            let settle_adapter = adapter.clone();
            let work_input = round.input.clone();
            let settled_round = Arc::clone(&round);
            let submitted = owner.submit(
                "agentPreparation",
                TaskLifetime::Work,
                async move {
                    let state = work_app.state::<RegistryState>();
                    TaskOutcome::infallible(
                        prepare_work(&state, &work_adapter, &work_input, configuration, intent)
                            .await
                            .map_err(AgentPreparationError::scoped),
                    )
                },
                move |outcome| async move {
                    let result = outcome
                        .unwrap_or_else(|error| Err(AgentPreparationError::Failed(error.into())));
                    settle(&settle_app, &settle_adapter, &settled_round, result)
                },
            );
            if let Err(error) = submitted {
                let _ = settle(
                    app,
                    &adapter,
                    &round,
                    Err(AgentPreparationError::Failed(error.into())),
                );
            }
        }
        Ok((round, start))
    })?;
    let prepared = round.wait().await?;
    round.input.publish(state, &adapter, || Ok(()))?;
    match intent {
        PreparationIntent::Business => {
            let connection = if started {
                prepared.connection
            } else {
                let sessions = Arc::clone(&state.sessions);
                let claim_adapter = adapter.clone();
                let claim_connection = prepared.connection;
                crate::control_plane::blocking::run("Agent business transport claim", move || {
                    sessions.ensure_business_transport(&claim_adapter, &claim_connection)
                })
                .await?
            };
            if !state.sessions.preparation_is_live(&adapter, &connection) {
                return Err(stale_preparation().into());
            }
            Ok(connection)
        }
        PreparationIntent::Probe => {
            let business_joined = round
                .business_joined
                .load(std::sync::atomic::Ordering::Acquire);
            let connection = if started && !business_joined {
                prepared.connection
            } else {
                prepared.connection.into_borrowed()
            };
            let current = if started {
                state.sessions.preparation_is_live(&adapter, &connection)
            } else {
                state.sessions.preparation_is_current(&adapter, &connection)
            };
            if !current {
                return Err(stale_preparation().into());
            }
            Ok(connection)
        }
    }
}

fn settle(
    app: &tauri::AppHandle,
    adapter: &str,
    round: &PreparationRound,
    result: PreparationResult,
) -> Result<(), sdable_core::error::ScopedError> {
    let state = app.state::<RegistryState>();
    let current_round = state
        .agent_preparations
        .lock()
        .map_err(|_| SCOPE.message("Agent preparation lock poisoned"))?
        .is_current_round(adapter, round);
    if !current_round {
        round.complete(result);
        return Ok(());
    }
    let published = round.input.publish(&state, adapter, || {
        let connection = match &result {
            Ok(_)
            | Err(AgentPreparationError::RuntimeUnavailable(_))
            | Err(AgentPreparationError::AuthenticationRequired(_)) => Ok(()),
            Err(AgentPreparationError::Failed(error)) => Err(error.clone()),
        };
        state.sessions.finish_connection(adapter, &connection);
        super::session_realtime::publish_connection(&state, adapter);
        let mut metadata = state
            .agent_metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?;
        if settle_preparation_metadata(
            &mut metadata,
            adapter,
            round.input.authentication(),
            &result,
        ) {
            metadata.persist(&state.agent_metadata_path)?;
        }
        Ok(())
    });
    let result = settle_publication(result, published);
    if result.is_ok() {
        super::agent_model_discovery::ensure_discovery(app.clone(), adapter.into());
        if let Ok(preparations) = state.agent_preparations.lock() {
            preparations.ready_for_warmup.notify_one();
        }
    }
    let failure = match &result {
        Err(AgentPreparationError::Failed(error)) => Some(SCOPE.capture(error.clone())),
        _ => None,
    };
    round.complete(result);
    let _ = app.emit(super::agent_model_discovery::CHANGED, ());
    failure.map_or(Ok(()), Err)
}

pub(crate) fn warmup_signal(
    app: &tauri::AppHandle,
) -> Result<Arc<tokio::sync::Notify>, ErrorInput> {
    let state = app.state::<RegistryState>();
    let preparations = state
        .agent_preparations
        .lock()
        .map_err(|_| "Agent preparation lock poisoned")?;
    Ok(Arc::clone(&preparations.ready_for_warmup))
}

pub(crate) fn warmup_adapters(app: &tauri::AppHandle) -> Result<Vec<String>, ErrorInput> {
    let state = app.state::<RegistryState>();
    let configuration = state.agent_configuration.verified()?;
    let metadata = state
        .agent_metadata
        .lock()
        .map_err(|_| "Agent metadata lock poisoned")?;
    Ok(agents::agent_ids_for(&configuration)
        .into_iter()
        .filter(|adapter| metadata.configured_entry(adapter).is_ok())
        .collect())
}

pub(crate) async fn warmup_one(
    sessions: Arc<crate::agent_runtime::SessionController>,
    adapter: String,
) -> Result<(), ErrorInput> {
    let worker = Arc::clone(&sessions);
    let work = crate::control_plane::blocking::run("Agent runtime warmup", move || {
        worker.warmup_adapter(&adapter)
    });
    tokio::pin!(work);
    tokio::select! {
        result = &mut work => result,
        _ = sessions.wait_for_cancelled_warmup() => {
            if let Err(error) = crate::control_plane::blocking::run("Cancel Agent runtime warmup", move || {
                sessions.stop_cancelled_warmup();
                Ok(())
            }).await {
                let mut error = sdable_core::error::ErrorScope::named("agentTransportFailed").capture(error);
                crate::runtime_log::host_diagnostics::record(&mut error);
            }
            work.await
        }
    }
}

fn settle_preparation_metadata(
    metadata: &mut agents::AgentMetadataCache,
    adapter: &str,
    authentication: Option<String>,
    result: &PreparationResult,
) -> bool {
    match result {
        Err(AgentPreparationError::AuthenticationRequired(_)) => {
            metadata.require_authentication(adapter);
            if let Some(authentication_id) = authentication {
                metadata.record_authentication(
                    adapter,
                    agents::AgentAuthenticationOptionStatus {
                        authentication_id,
                        state: agents::AgentAuthenticationPreparationState::Missing,
                        account: None,
                        detail: None,
                        diagnostic: None,
                    },
                );
            }
            true
        }
        Err(AgentPreparationError::Failed(error))
        | Err(AgentPreparationError::RuntimeUnavailable(error)) => {
            metadata.fail_preparation(adapter, error.clone());
            false
        }
        Ok(_) => false,
    }
}

fn settle_publication(
    result: PreparationResult,
    published: Result<(), ErrorInput>,
) -> PreparationResult {
    match published {
        Err(error) if error.is_rejection() => match result {
            Err(AgentPreparationError::Failed(primary)) if !primary.is_rejection() => {
                Err(AgentPreparationError::Failed(primary))
            }
            _ => Err(AgentPreparationError::RuntimeUnavailable(error)),
        },
        published => preserve_settlement_failure(result, published),
    }
}

pub(super) fn selected_api_key(adapter: &str, key: Option<String>) -> Result<String, ErrorInput> {
    key.ok_or_else(|| {
        agents::authentication_required(ErrorInput::message(format!(
            "{adapter} selected API key is missing"
        )))
    })
}

fn preserve_settlement_failure(
    result: PreparationResult,
    published: Result<(), ErrorInput>,
) -> PreparationResult {
    match (result, published) {
        (result, Ok(())) => result,
        (Ok(_), Err(error)) => Err(AgentPreparationError::Failed(SCOPE.capture(error).into())),
        (Err(primary), Err(handling)) => {
            let mut primary = SCOPE.capture(primary.into_error());
            primary.handling_failed(SCOPE.capture(handling));
            Err(AgentPreparationError::Failed(primary.into()))
        }
    }
}

async fn prepare_work(
    state: &RegistryState,
    adapter: &str,
    input: &PreparationInput,
    configuration: agents::AgentConfiguration,
    intent: PreparationIntent,
) -> PreparationResult {
    let node = if matches!(adapter, "codex" | "claude") {
        Some(checked_node_basis(&input.node)?)
    } else {
        input
            .node
            .execution_status()
            .ok()
            .and_then(|status| sdable_core::node_runtime::node_execution_basis(&status))
    };
    let identity = input
        .publish_runtime(state, adapter, Ok)
        .map_err(AgentPreparationError::RuntimeUnavailable)?;
    input.publish(state, adapter, || Ok(()))?;
    let script = crate::agent_connectors::entry_path(&state.agent_connector_root, adapter)?;
    let api_key = if configuration.uses_api_key(adapter) {
        Some(selected_api_key(
            adapter,
            agents::load_stored_api_key(adapter).await?,
        )?)
    } else {
        None
    };
    input.publish(state, adapter, || Ok(()))?;
    let node_command = node.as_ref().map(|node| node.command.clone());
    let executable = identity.executable_path.clone();
    let mcp_script = state.resource_dir.join("sdable-mcp-host.mjs");
    let custom = input.custom.clone();
    let supervisor = Arc::clone(&state.sessions);
    let work_adapter = adapter.to_owned();
    let generation = input.generation;
    let connection = crate::control_plane::blocking::run("Agent protocol preparation", move || {
        supervisor.prepare_at_generation_with_intent(
            &work_adapter,
            generation,
            &executable,
            api_key.as_deref(),
            node_command.as_deref(),
            script.as_deref(),
            Some(&mcp_script),
            custom.as_ref(),
            intent,
        )
    })
    .await?;
    if !state.sessions.preparation_is_live(adapter, &connection) {
        return Err(stale_preparation().into());
    }
    input.publish_runtime(state, adapter, |current| {
        if current.executable_path != identity.executable_path {
            return Err(stale_preparation());
        }
        let identity = current;
        let mut metadata = state
            .agent_metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?;
        if metadata.record_initialized_runtime(adapter, &configuration, identity)? {
            metadata.persist(&state.agent_metadata_path)?;
        }
        Ok(())
    })?;
    Ok(PreparedAgent { connection, node })
}

fn checked_node_basis(
    configuration: &sdable_core::node_runtime::NodeRuntimeConfiguration,
) -> Result<sdable_core::node_runtime::NodeExecutionBasis, ErrorInput> {
    let status = configuration.execution_status()?;
    sdable_core::node_runtime::node_execution_basis(&status).ok_or_else(|| {
        SCOPE
            .message("Configured Node Runtime command is unavailable")
            .into()
    })
}

#[cfg(test)]
pub(in crate::commands) mod tests;

#[cfg(test)]
#[path = "entry_change_tests.rs"]
mod entry_change_tests;
