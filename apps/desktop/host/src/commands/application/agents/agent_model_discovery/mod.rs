use super::*;
use crate::control_plane::task_supervisor::TaskOutcome;
use crate::control_plane::task_supervisor::{TaskLifetime, report, report_component, supervisor};
use sdable_core::error::{ErrorInput, ErrorScope, ScopedError};
use std::sync::atomic::Ordering;

mod parameters;
pub use parameters::{
    __cmd__load_agent_draft_model_parameters, __cmd__load_agent_intent_model_parameters,
    __tauri_command_name_load_agent_draft_model_parameters,
    __tauri_command_name_load_agent_intent_model_parameters, load_agent_draft_model_parameters,
    load_agent_intent_model_parameters,
};

pub(super) const CHANGED: &str = "sdable-agent-catalog-changed";
const SCOPE: ErrorScope = ErrorScope::named("refresh_agent_models");
type DiscoveryReply = tokio::sync::oneshot::Receiver<Result<(), ScopedError>>;

#[derive(Clone, Copy)]
enum DiscoveryRequest {
    Ensure,
    Refresh,
}

impl DiscoveryRequest {
    fn begin(
        self,
        metadata: &mut agents::AgentMetadataCache,
        adapter: &str,
    ) -> Result<Option<u64>, ErrorInput> {
        match self {
            Self::Ensure => metadata.ensure_model_discovery(adapter),
            Self::Refresh => metadata.begin_model_refresh(adapter),
        }
    }
}

enum DiscoveryResult {
    Catalog(Vec<agents::AgentModelOption>),
    Stopped,
}

impl DiscoveryResult {
    fn catalog(self) -> Result<Option<Vec<agents::AgentModelOption>>, ScopedError> {
        match self {
            Self::Catalog(models) => Ok(Some(models)),
            Self::Stopped => Ok(None),
        }
    }
}

fn discovery_outcome(
    result: Result<DiscoveryResult, ScopedError>,
) -> Result<DiscoveryResult, ScopedError> {
    match result {
        Err(error)
            if crate::control_plane::resource_closing::ResourceClosing::in_scoped(&error) =>
        {
            Ok(DiscoveryResult::Stopped)
        }
        result => result,
    }
}

fn configured_adapters(app: &tauri::AppHandle) -> Vec<String> {
    {
        let state = app.state::<RegistryState>();
        let configuration = state
            .agent_configuration
            .lock()
            .expect("Agent configuration lock")
            .clone();
        let metadata = state.agent_metadata.lock().expect("Agent metadata lock");
        agents::agent_ids_for(&configuration)
            .into_iter()
            .filter(|adapter| metadata.configured_entry(adapter).is_ok())
            .collect::<Vec<_>>()
    }
}

fn startup_adapters(app: &tauri::AppHandle) -> Vec<String> {
    configured_adapters(app)
        .into_iter()
        .filter(|adapter| !agents::uses_on_demand_model_discovery(adapter))
        .collect()
}

pub(super) fn resume_pending(app: &tauri::AppHandle) {
    if !app
        .state::<RegistryState>()
        .workspace_agent_discovery_started
        .load(Ordering::Acquire)
    {
        return;
    }
    for adapter in startup_adapters(app) {
        ensure_discovery(app.clone(), adapter);
    }
}

#[tauri::command(async, root = "crate")]
pub fn start_workspace_agent_discovery(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("start_workspace_agent_discovery", {
        if state
            .workspace_agent_discovery_started
            .load(Ordering::Acquire)
        {
            return Ok(());
        }
        drop(state.agent_configuration.verified()?);
        drop(state.node_runtime_configuration.verified()?);
        drop(state.agent_availability_confirmations.verified()?);
        start_connections(app);
        Ok(())
    })
}

pub(crate) fn start_connections(app: tauri::AppHandle) {
    if app
        .state::<RegistryState>()
        .workspace_agent_discovery_started
        .swap(true, Ordering::AcqRel)
    {
        return;
    }
    for adapter in configured_adapters(&app) {
        let work_app = app.clone();
        let result = supervisor(&app)
            .map_err(ErrorInput::from)
            .and_then(|owner| {
                let state = app.state::<RegistryState>();
                owner.submit_top_level(
                    &state.exit_coordinator,
                    "agentStartupConnection",
                    async move {
                        let result = async move {
                            let state = work_app.state::<RegistryState>();
                            if agents::adapter_chat_capability_implemented(&adapter) {
                                #[cfg(feature = "native-acceptance-test-support")]
                                if let Some(pause) =
                                    work_app.try_state::<crate::agent_upgrade_probe::StartupPause>()
                                {
                                    pause.wait().await;
                                }
                                super::agent_preparation::probe(
                                    &state,
                                    &adapter,
                                    super::agent_preparation::ProbeOrigin::Startup,
                                )
                                .await
                                .map_err(|error| {
                                    ErrorScope::named("prepare_agent_target").capture(error)
                                })?;
                            }
                            Ok(())
                        }
                        .await;
                        TaskOutcome::from_scoped_result(result)
                    },
                    move |outcome| async move { outcome.and_then(|result| result) },
                )
            });
        if let Err(error) = result {
            if crate::response::NotAdmitted::in_input(&error).is_none() {
                report(&app, crate::response::transport_error(SCOPE, error));
            }
        }
    }
}

pub(super) fn ensure_discovery(app: tauri::AppHandle, adapter: String) {
    if agents::uses_on_demand_model_discovery(&adapter) {
        return;
    }
    if app
        .state::<RegistryState>()
        .workspace_agent_discovery_started
        .load(Ordering::Acquire)
    {
        report_launch(&app, adapter, DiscoveryRequest::Ensure);
    }
}

fn report_launch(app: &tauri::AppHandle, adapter: String, request: DiscoveryRequest) {
    if let Err(error) = launch_discovery(app, adapter, request) {
        if crate::response::NotAdmitted::in_input(&error).is_none() {
            report(app, crate::response::transport_error(SCOPE, error));
        }
    }
}

#[tauri::command(root = "crate")]
pub async fn ensure_agent_models(
    app: tauri::AppHandle,
    _state: State<'_, RegistryState>,
    adapter: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("ensure_agent_models", ErrorInput, async {
        if let Some(reply) = launch_discovery(&app, adapter, DiscoveryRequest::Ensure)? {
            reply
                .await
                .map_err(|_| SCOPE.message("Model discovery settlement reply was unavailable"))??;
        }
        Ok::<(), ErrorInput>(())
    })
}

#[tauri::command(root = "crate")]
pub async fn refresh_agent_models(
    app: tauri::AppHandle,
    _state: State<'_, RegistryState>,
    adapter: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("refresh_agent_models", ErrorInput, async {
        if let Some(reply) = launch_discovery(&app, adapter, DiscoveryRequest::Refresh)? {
            reply
                .await
                .map_err(|_| SCOPE.message("Model discovery settlement reply was unavailable"))??;
        }
        Ok::<(), ErrorInput>(())
    })
}

pub(super) async fn confirm_missing_version(
    app: &tauri::AppHandle,
    adapter: &str,
) -> Result<(), ErrorInput> {
    if agents::uses_on_demand_model_discovery(adapter) {
        return Ok(());
    }
    let state = app.state::<RegistryState>();
    if state
        .agent_configuration
        .verified()?
        .custom_agents
        .iter()
        .any(|custom| custom.id == adapter)
    {
        return Ok(());
    }
    let missing = state
        .agent_metadata
        .lock()
        .map_err(|_| "Agent metadata lock poisoned")?
        .configured_entry(adapter)?
        .version
        .is_empty();
    if missing {
        report_launch(app, adapter.to_owned(), DiscoveryRequest::Refresh);
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct DiscoveryGeneration {
    models: u64,
    node: u64,
}

impl DiscoveryGeneration {
    fn node_changed(self, state: &RegistryState) -> bool {
        self.node != state.agent_availability_generation.load(Ordering::SeqCst)
    }
}

struct DiscoveryInput {
    cli: agents::LaunchSettings,
    generation: DiscoveryGeneration,
    node: Option<std::path::PathBuf>,
    entry: agents::AgentMetadataEntry,
    runtime: String,
    uses_api_key: bool,
    custom: Option<agents::CustomAgentDefinition>,
    request: DiscoveryRequest,
}

fn independent_failure(error: &ScopedError) -> bool {
    !super::agent_preparation::is_connection_error(error)
}

fn launch_discovery(
    app: &tauri::AppHandle,
    adapter: String,
    request: DiscoveryRequest,
) -> Result<Option<DiscoveryReply>, ErrorInput> {
    let owner = supervisor(app)?;
    let state = app.state::<RegistryState>();
    state.exit_coordinator.admit(|| {
        let input = {
            let configuration = state.agent_configuration.verified()?;
            let node = state.node_runtime_configuration.verified()?
                .execution_command().ok().map(std::path::Path::to_owned);
            let identity = super::agent_availability::configured_runtime(&state, &adapter, &configuration)?;
            let mut metadata = state
                .agent_metadata
                .lock()
                .map_err(|_| "Agent metadata lock poisoned")?;
            if let Some(entry) = metadata.entries.get_mut(&adapter) {
                if entry.executable_path != identity.executable_path {
                    return Err("Agent runtime entry changed; connect the selected runtime before reading models".into());
                }
                entry.version = identity.version;
                entry.version_major = identity.version_major;
                entry.probe.version = (!entry.version.is_empty()).then(|| entry.version.clone());
            }
            if let Some(warning) = metadata.connection_warnings.get(&adapter) {
                return match request {
                    DiscoveryRequest::Ensure => Ok(None),
                    DiscoveryRequest::Refresh => Err(warning.clone().into()),
                };
            }
            let generation = request.begin(&mut metadata, &adapter)?;
            let Some(generation) = generation else {
                return Ok(None);
            };
            DiscoveryInput {
                cli: configuration.selected_cli(&adapter),
                generation: DiscoveryGeneration {
                    models: generation,
                    node: state.agent_availability_generation.load(Ordering::SeqCst),
                },
                node,
                entry: metadata.configured_entry(&adapter)?.clone(),
                runtime: configuration.runtime_selection(&adapter).expect("configured runtime"),
                uses_api_key: configuration.uses_api_key(&adapter),
                custom: configuration
                    .custom_agents
                    .iter()
                    .find(|agent| agent.id == adapter)
                    .cloned(),
                request,
            }
        };
        let generation = input.generation;
        let _ = app.emit(CHANGED, ());
        let work_app = app.clone();
        let settle_app = app.clone();
        let settle_adapter = adapter.clone();
        let (send, reply) = tokio::sync::oneshot::channel();
        let submitted = owner.submit(
            "agentModelDiscovery",
            TaskLifetime::Work,
            async move {
                TaskOutcome::from_scoped_result(discovery_outcome(
                    discover_work(&work_app, input).await,
                ))
            },
            move |outcome| async move {
                let result = outcome.and_then(|result| result).and_then(DiscoveryResult::catalog);
                let observed_error = result.as_ref().err().filter(|error| {
                    !agents::is_expected_authentication(&ErrorInput::from((*error).clone()))
                }).cloned();
                let settled = finish_discovery(&settle_app, &settle_adapter, generation, result);
                let reply = settled.clone().and_then(|applied| {
                    if let Some(error) = observed_error && (applied || independent_failure(&error)) {
                        return Err(report_component(&settle_app, "agentModelDiscovery", error));
                    }
                    Ok(())
                });
                let _ = send.send(reply);
                settled.map(|_| ())
            },
        );
        if let Err(error) = submitted {
            finish_discovery(app, &adapter, generation, Err(error.clone()))
                .map_err(ErrorInput::from)?;
            return Err(error.into());
        }
        Ok(Some(reply))
    })
}

fn finish_discovery(
    app: &tauri::AppHandle,
    adapter: &str,
    generation: DiscoveryGeneration,
    result: Result<Option<Vec<agents::AgentModelOption>>, ScopedError>,
) -> Result<bool, ScopedError> {
    let state = app.state::<RegistryState>();
    let primary = result.as_ref().err().cloned();
    let authentication = primary
        .as_ref()
        .is_some_and(|error| agents::is_expected_authentication(&ErrorInput::from(error.clone())));
    let configuration = state.agent_configuration.verified().map_err(|error| {
        let handling = SCOPE.capture(error);
        match primary.clone() {
            Some(mut primary) => {
                primary.handling_failed(handling);
                primary
            }
            None => handling,
        }
    })?;
    let selected = configuration.authentication_selection(adapter);
    let mut metadata = state.agent_metadata.lock().map_err(|_| {
        let handling = SCOPE.message("Agent metadata lock poisoned");
        match primary.clone() {
            Some(mut error) => {
                error.handling_failed(handling);
                error
            }
            None => handling,
        }
    })?;
    if generation.node_changed(&state) {
        let stopped = metadata.stop_model_discovery(adapter, generation.models);
        drop(metadata);
        drop(configuration);
        if stopped {
            let _ = app.emit(CHANGED, ());
        }
        return Ok(false);
    }
    let stopped = matches!(result, Ok(None));
    let discovered = matches!(result, Ok(Some(_)));
    let applied = settle_catalog(&mut metadata, adapter, generation.models, result);
    if applied && authentication {
        if let Some(authentication_id) = selected.clone() {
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
            metadata
                .persist(&state.agent_metadata_path)
                .map_err(|error| {
                    let handling = SCOPE.capture(error);
                    match primary.clone() {
                        Some(mut primary) => {
                            primary.handling_failed(handling);
                            primary
                        }
                        None => handling,
                    }
                })?;
        }
    }
    if applied && discovered {
        if let Some(authentication_id) = selected {
            if metadata
                .authentication_observations
                .get(adapter)
                .and_then(|values| values.get(&authentication_id))
                .is_some_and(|status| {
                    status.state == agents::AgentAuthenticationPreparationState::Missing
                })
            {
                metadata.record_authentication(
                    adapter,
                    agents::AgentAuthenticationOptionStatus {
                        authentication_id,
                        state: agents::AgentAuthenticationPreparationState::Unchecked,
                        account: None,
                        detail: None,
                        diagnostic: None,
                    },
                );
                metadata
                    .persist(&state.agent_metadata_path)
                    .map_err(|error| SCOPE.capture(error))?;
            }
        }
    }
    drop(metadata);
    drop(configuration);
    if applied {
        let _ = app.emit(CHANGED, ());
        if stopped {
            ensure_discovery(app.clone(), adapter.to_owned());
        }
    }
    Ok(applied)
}

fn settle_catalog(
    metadata: &mut agents::AgentMetadataCache,
    adapter: &str,
    generation: u64,
    result: Result<Option<Vec<agents::AgentModelOption>>, ScopedError>,
) -> bool {
    match result {
        Ok(None) => metadata.stop_model_discovery(adapter, generation),
        Ok(Some(models)) => metadata.finish_model_discovery(adapter, generation, Ok(models)),
        Err(error) => metadata.finish_model_discovery(adapter, generation, Err(error.into())),
    }
}

async fn discover_work(
    app: &tauri::AppHandle,
    input: DiscoveryInput,
) -> Result<DiscoveryResult, ScopedError> {
    let DiscoveryInput {
        cli,
        generation,
        node,
        mut entry,
        runtime,
        uses_api_key,
        custom,
        request,
    } = input;
    let state = app.state::<RegistryState>();
    let adapter = entry.adapter.as_str();
    if generation.node_changed(&state) {
        return Ok(DiscoveryResult::Stopped);
    }
    let command = state
        .sessions
        .cli_launchers()
        .command(adapter, &cli, &entry.executable_path, uses_api_key)
        .map_err(|error| SCOPE.capture(error))?;
    if matches!(request, DiscoveryRequest::Refresh) {
        if custom.is_none() {
            let executable = command.clone();
            let work_adapter = adapter.to_owned();
            let work_runtime = runtime.clone();
            let work_node = node.clone();
            let mut identity =
                crate::control_plane::blocking::run("Agent version refresh", move || {
                    agents::observe_runtime_identity_blocking(
                        &work_adapter,
                        &executable,
                        work_node.as_deref(),
                    )
                    .map_err(|error| {
                        let mut error = SCOPE.capture(crate::agent_runtime::model_discovery_error(
                            error, "runtime",
                        ));
                        error.context["agent"] = work_adapter.into();
                        error.context["runtime"] = work_runtime.into();
                        error.context["discoveryPhase"] = "version".into();
                        ErrorInput::from(error)
                    })
                })
                .await
                .map_err(|error| SCOPE.capture(error))?;
            let configuration = state
                .agent_configuration
                .verified()
                .map_err(|error| SCOPE.capture(error))?;
            if generation.node_changed(&state) {
                return Ok(DiscoveryResult::Stopped);
            }
            let mut confirmations = state
                .agent_availability_confirmations
                .verified()
                .map_err(|error| SCOPE.capture(error))?;
            let mut metadata = state
                .agent_metadata
                .lock()
                .map_err(|_| SCOPE.message("Agent metadata lock poisoned"))?;
            if !metadata.model_discovery_is_current(adapter, generation.models) {
                return Ok(DiscoveryResult::Stopped);
            }
            identity.executable_path = entry.executable_path.clone();
            let mut next = confirmations.clone();
            next.record_identity(&configuration, adapter, &identity)
                .map_err(|error| SCOPE.capture(error))?;
            confirmations
                .commit(next)
                .map_err(|error| SCOPE.capture(error))?;
            super::agent_availability::record_runtime_success(
                &state,
                &configuration,
                &confirmations,
                adapter,
            )
            .map_err(|error| SCOPE.capture(error))?;
            publish_version(&mut metadata, adapter, &identity);
            metadata
                .persist(&state.agent_metadata_path)
                .map_err(|error| SCOPE.capture(error))?;
            entry.version = identity.version;
            entry.version_major = identity.version_major;
        }
    }
    entry.executable_path = command;
    let connector = if agents::integration_definitions()
        .iter()
        .any(|definition| definition.adapter == adapter && definition.requires_managed_connector())
    {
        Some(
            crate::agent_connectors::entry_path(&state.agent_connector_root, adapter)
                .map_err(|error| SCOPE.capture(error))?
                .ok_or_else(|| SCOPE.message("Agent ACP connector is unavailable"))?,
        )
    } else {
        None
    };
    let api_key = if uses_api_key {
        Some(
            super::agent_preparation::selected_api_key(
                adapter,
                agents::load_stored_api_key(adapter)
                    .await
                    .map_err(|error| SCOPE.capture(error))?,
            )
            .map_err(|error| SCOPE.capture(error))?,
        )
    } else {
        None
    };
    let sessions = std::sync::Arc::clone(&state.sessions);
    crate::control_plane::blocking::run("Agent model discovery", move || {
        let budget = agents::ModelDiscoveryBudget::default();
        discover_catalog(
            &sessions,
            &entry,
            custom.as_ref(),
            node.as_deref(),
            connector.as_deref(),
            api_key.as_deref(),
            budget,
        )
    })
    .await
    .map(DiscoveryResult::Catalog)
    .map_err(|error| {
        let mut error = SCOPE.capture(error);
        if error.context["discoveryPhase"] == "modelCatalog" {
            error.context["agent"] = error.context["adapter"].clone();
            error.context["runtime"] = runtime.into();
        }
        error
    })
}

fn discover_catalog(
    sessions: &crate::agent_runtime::SessionController,
    entry: &agents::AgentMetadataEntry,
    custom: Option<&agents::CustomAgentDefinition>,
    node: Option<&std::path::Path>,
    connector: Option<&std::path::Path>,
    api_key: Option<&str>,
    budget: agents::ModelDiscoveryBudget,
) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
    sessions
        .discover_provider_models_with_budget(entry, custom, node, connector, api_key, budget)
        .map_err(|error| {
            let mut error = SCOPE.capture(error);
            error.context["adapter"] = serde_json::json!(entry.adapter);
            error.context["discoveryPhase"] = serde_json::json!("modelCatalog");
            error.context["discoveryTimeoutMs"] =
                serde_json::json!(budget.timeout().as_millis() as u64);
            error.context["discoveryElapsedMs"] =
                serde_json::json!(budget.elapsed().as_millis() as u64);
            ErrorInput::from(error)
        })
}

fn publish_version(
    metadata: &mut agents::AgentMetadataCache,
    adapter: &str,
    identity: &agents::AgentRuntimeIdentity,
) {
    if let Some(entry) = metadata.entries.get_mut(adapter) {
        entry.version = identity.version.clone();
        entry.version_major = identity.version_major;
        entry.probe.version = (!identity.version.is_empty()).then(|| identity.version.clone());
    }
}

#[cfg(test)]
mod tests;
