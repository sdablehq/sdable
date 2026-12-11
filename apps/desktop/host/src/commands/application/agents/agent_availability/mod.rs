use super::*;
mod entrypoints;
mod first_discovery;
use crate::control_plane::task_supervisor::TaskOutcome;
pub(crate) use entrypoints::RuntimeEntries;
pub(crate) use first_discovery::FirstDiscoveryRecord;
use sdable_core::error::{ErrorInput, ScopedError};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AgentNodeAvailability {
    #[serde(skip)]
    pub(super) diagnostic: Option<ErrorInput>,
    pub(super) ready: bool,
    pub(super) version: Option<String>,
    pub(super) command: Option<String>,
    pub(super) detail: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct AgentAvailabilityObservation {
    pub(super) node: AgentNodeAvailability,
    pub(super) options: BTreeMap<String, Vec<agents::AgentRuntimeOptionProbe>>,
    pub(super) checking: std::collections::BTreeSet<String>,
}

impl AgentAvailabilityObservation {
    pub(super) fn unknown() -> Self {
        Self {
            node: AgentNodeAvailability::default(),
            options: BTreeMap::new(),
            checking: std::collections::BTreeSet::new(),
        }
    }

    pub(super) fn checking_source(&self, adapter: &str, option: &str) -> bool {
        self.checking.contains(&format!("{adapter}:{option}"))
    }

    pub(super) fn checking_options(&self, adapter: &str) -> Vec<String> {
        self.checking
            .iter()
            .filter_map(|key| {
                key.strip_prefix(adapter)
                    .and_then(|rest| rest.strip_prefix(':'))
                    .map(str::to_string)
            })
            .collect()
    }
}

pub(super) fn runtime_inputs_changed(
    previous: &agents::AgentConfiguration,
    next: &agents::AgentConfiguration,
) -> bool {
    let inputs = |configuration: &agents::AgentConfiguration| {
        configuration
            .custom_agents
            .iter()
            .map(|custom| {
                (
                    custom.id.clone(),
                    custom.program.clone(),
                    custom.args.clone(),
                    custom.env.clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    inputs(previous) != inputs(next)
}

impl Default for AgentAvailabilityObservation {
    fn default() -> Self {
        Self::unknown()
    }
}

fn observe_with_inventory(
    configuration: &agents::AgentConfiguration,
    runtime: Result<sdable_core::node_runtime::NodeRuntimeStatus, ErrorInput>,
    resource_dir: &Path,
    inventory: impl FnOnce(
        &[agents::AgentIntegrationDefinition],
        &agents::AgentConfiguration,
        Option<&Path>,
        &Path,
    ) -> BTreeMap<String, Vec<agents::AgentRuntimeOptionProbe>>,
) -> AgentAvailabilityObservation {
    let node = checked_node_availability(runtime);
    let node_command = node
        .ready
        .then(|| node.command.clone())
        .flatten()
        .map(PathBuf::from);
    let definitions = agents::integration_definitions_for(configuration);
    let options = inventory(
        &definitions,
        configuration,
        node_command.as_deref(),
        resource_dir,
    );
    AgentAvailabilityObservation {
        node,
        options,
        checking: std::collections::BTreeSet::new(),
    }
}

fn checked_node_availability(
    runtime: Result<sdable_core::node_runtime::NodeRuntimeStatus, ErrorInput>,
) -> AgentNodeAvailability {
    match runtime {
        Ok(node) => node_availability(Some(&node)),
        Err(error) => AgentNodeAvailability {
            detail: Some(error.as_error().to_string()),
            diagnostic: Some(error),
            ..AgentNodeAvailability::default()
        },
    }
}

fn node_availability(
    runtime: Option<&sdable_core::node_runtime::NodeRuntimeStatus>,
) -> AgentNodeAvailability {
    let Some(node) = runtime else {
        return AgentNodeAvailability {
            detail: Some("the Node runtime could not be inspected".to_string()),
            ..AgentNodeAvailability::default()
        };
    };
    let ready = node.executable_ready();
    AgentNodeAvailability {
        diagnostic: None,
        ready,
        version: node.version.clone(),
        command: node.command.clone(),
        detail: (!ready).then(|| {
            if node.command.is_none() {
                "Node executable is not configured"
            } else {
                "Node executable is unavailable"
            }
            .into()
        }),
    }
}

fn project_options(
    entries: &RuntimeEntries,
    configuration: &agents::AgentConfiguration,
    current: &AgentAvailabilityObservation,
) -> BTreeMap<String, Vec<agents::AgentRuntimeOptionProbe>> {
    let mut options = entries.options(configuration);
    for (adapter, observed) in &current.options {
        let projected = options.entry(adapter.clone()).or_default();
        for option in observed {
            if let Some(previous) = projected
                .iter_mut()
                .find(|previous| previous.id == option.id)
            {
                *previous = option.clone();
            } else {
                projected.push(option.clone());
            }
        }
    }
    options
}

impl AgentAvailabilityObservation {
    pub(super) fn record(&mut self, candidate: &Self) {
        for (adapter, options) in &candidate.options {
            let saved = self.options.entry(adapter.clone()).or_default();
            for option in options {
                if let Some(previous) = saved.iter_mut().find(|previous| previous.id == option.id) {
                    *previous = option.clone();
                } else {
                    saved.push(option.clone());
                }
            }
        }
    }
}

pub(super) fn record_runtime_success(
    state: &RegistryState,
    configuration: &agents::AgentConfiguration,
    entries: &RuntimeEntries,
    adapter: &str,
) -> Result<(), ErrorInput> {
    let mut candidate = AgentAvailabilityObservation::unknown();
    let mut options = entries
        .options(configuration)
        .remove(adapter)
        .unwrap_or_default();
    options.retain(|option| {
        Some(option.id.as_str()) == configuration.runtime_selection(adapter).as_deref()
    });
    candidate.options.insert(adapter.into(), options);
    state
        .agent_availability_observation
        .lock()
        .map_err(|_| "Agent availability observation lock poisoned")?
        .record(&candidate);
    Ok(())
}

pub(super) async fn observed(state: &RegistryState) -> AgentAvailabilityObservation {
    let mut observation = AgentAvailabilityObservation::unknown();
    let read = || -> Result<_, ErrorInput> {
        let configuration = state.agent_configuration.verified()?;
        let node = state.node_runtime_configuration.verified()?;
        let confirmations = state.agent_availability_confirmations.verified()?;
        let current = state
            .agent_availability_observation
            .lock()
            .map_err(|_| "Agent availability observation lock poisoned")?;
        Ok((
            checked_node_availability(node.execution_status()),
            project_options(&confirmations, &configuration, &current),
            current.checking.clone(),
        ))
    };
    match read() {
        Ok((node, options, checking)) => {
            observation.node = node;
            observation.options = options;
            observation.checking = checking;
        }
        Err(error) => {
            observation.node.detail = Some(error.as_error().to_string());
            observation.node.diagnostic = Some(error);
        }
    }
    observation
}

pub(super) fn configured_runtime(
    state: &RegistryState,
    adapter: &str,
    configuration: &agents::AgentConfiguration,
) -> Result<agents::AgentRuntimeIdentity, ErrorInput> {
    let confirmations = state.agent_availability_confirmations.verified()?;
    confirmations.runtime_identity(configuration, adapter)
}

struct RefreshInput {
    configuration: agents::AgentConfiguration,
    node: sdable_core::node_runtime::NodeRuntimeConfiguration,
    generation: u64,
    discovery_generation: Option<u64>,
}

impl RefreshInput {
    fn begin(
        configuration: &agents::AgentConfiguration,
        node: &sdable_core::node_runtime::NodeRuntimeConfiguration,
    ) -> Result<Self, ErrorInput> {
        Ok(Self {
            configuration: configuration.clone(),
            node: node.clone(),
            generation: 0,
            discovery_generation: None,
        })
    }
}

struct RefreshLatch<'a> {
    value: &'a AtomicBool,
    release: bool,
}

impl Drop for RefreshLatch<'_> {
    fn drop(&mut self) {
        if self.release {
            self.value.store(false, Ordering::SeqCst);
        }
    }
}

fn start_refresh<I>(
    refreshing: &AtomicBool,
    begin: impl FnOnce() -> Result<I, ErrorInput>,
    submit: impl FnOnce(I) -> Result<(), ErrorInput>,
) -> Result<(), ErrorInput> {
    if refreshing.swap(true, Ordering::SeqCst) {
        return Err(sdable_core::error::ErrorScope::named("refresh_agent_availability").message("An Agent environment check is already running; wait for it to settle before checking again").into());
    }
    let mut latch = RefreshLatch {
        value: refreshing,
        release: true,
    };
    let submitted = begin().and_then(submit);
    if submitted.is_ok() {
        latch.release = false;
    }
    submitted
}

fn finish_refresh(
    refreshing: &AtomicBool,
    publish: impl FnOnce() -> Result<(), ScopedError>,
) -> Result<(), ScopedError> {
    let _latch = RefreshLatch {
        value: refreshing,
        release: true,
    };
    publish()
}

fn set_checking(state: &RegistryState, adapter: &str, option: &str, checking: bool) {
    if let Ok(mut observation) = state.agent_availability_observation.lock() {
        let key = format!("{adapter}:{option}");
        if checking {
            observation.checking.insert(key);
        } else {
            observation.checking.remove(&key);
        }
    }
}

fn refresh(state: &RegistryState, adapter: String, option_id: String) -> Result<(), ErrorInput> {
    use crate::control_plane::task_supervisor::{TaskLifetime, supervisor};
    use sdable_core::error::ErrorScope;
    let scope = ErrorScope::named("refresh_agent_availability");
    let app = state.app_handle.clone();
    state.exit_coordinator.admit(|| {
        let receiver = supervisor(&app).map_err(ErrorInput::from)?;
        start_refresh(
            &state.agent_availability_refreshing,
            || {
                let configuration = state.agent_configuration.verified()?;
                let node_configuration = state.node_runtime_configuration.verified()?;
                selected_runtime_definition(&configuration, &adapter, &option_id)?;
                let mut metadata = state
                    .agent_metadata
                    .lock()
                    .map_err(|_| "Agent metadata lock poisoned")?;
                let mut input = RefreshInput::begin(&configuration, &node_configuration)?;
                if configuration.runtime_selection(&adapter).as_deref() == Some(option_id.as_str())
                {
                    if metadata.configured_entry(&adapter).is_ok() {
                        input.discovery_generation = metadata.begin_model_refresh(&adapter)?;
                        if input.discovery_generation.is_none() {
                            return Ok(None);
                        }
                    } else {
                        metadata.invalidate_models(&adapter);
                    }
                }
                input.generation = state
                    .agent_availability_generation
                    .fetch_add(1, Ordering::SeqCst)
                    + 1;
                Ok(Some(input))
            },
            |input| {
                let Some(input) = input else {
                    state
                        .agent_availability_refreshing
                        .store(false, Ordering::SeqCst);
                    return Ok(());
                };
                let configuration = input.configuration.clone();
                let node_configuration = input.node.clone();
                let adapter = adapter.clone();
                let option_id = option_id.clone();
                set_checking(state, &adapter, &option_id, true);
                let resource_dir = state.resource_dir.clone();
                let settlement_app = app.clone();
                let settlement_adapter = adapter.clone();
                let settlement_option = option_id.clone();
                receiver
                    .submit(
                        "agentAvailabilityRefresh",
                        TaskLifetime::Work,
                        async move {
                            let result = crate::control_plane::blocking::run(
                                "Agent availability observation",
                                move || {
                                    let runtime = node_configuration.execution_status();
                                    let definition = selected_runtime_definition(
                                        &configuration,
                                        &adapter,
                                        &option_id,
                                    )?;
                                    Ok(observe_with_inventory(
                                        &configuration,
                                        runtime,
                                        &resource_dir,
                                        |_, configuration, node, resource_dir| {
                                            agents::runtime_option_probes_for_blocking(
                                                &[definition],
                                                configuration,
                                                node,
                                                resource_dir,
                                            )
                                        },
                                    ))
                                },
                            )
                            .await
                            .map_err(|error| scope.capture(error));
                            TaskOutcome::from_scoped_result(result)
                        },
                        move |outcome| async move {
                            let app = settlement_app;
                            let state = app.state::<RegistryState>();
                            set_checking(&state, &settlement_adapter, &settlement_option, false);
                            let outcome = outcome.and_then(|result| result);
                            let settled =
                                finish_refresh(&state.agent_availability_refreshing, || {
                                    settle_check(outcome, |candidate| {
                                        let configuration = state.agent_configuration.verified()?;
                                        let mut store =
                                            state.agent_availability_confirmations.lock()?;
                                        state.sessions.publish_preparation_input(
                                            &settlement_adapter,
                                            |path_changed| {
                                                let mut metadata = state
                                                    .agent_metadata
                                                    .lock()
                                                    .map_err(|_| "Agent metadata lock poisoned")?;
                                                if state
                                                    .agent_availability_generation
                                                    .load(Ordering::SeqCst)
                                                    != input.generation
                                                {
                                                    return Ok(());
                                                }
                                                if input.discovery_generation.is_some_and(
                                                    |generation| {
                                                        !metadata.model_discovery_is_current(
                                                            &settlement_adapter,
                                                            generation,
                                                        )
                                                    },
                                                ) {
                                                    return Ok(());
                                                }
                                                if candidate.options.keys().any(|adapter| {
                                                    configuration.runtime_selection(adapter)
                                                        != input
                                                            .configuration
                                                            .runtime_selection(adapter)
                                                }) {
                                                    return Ok(());
                                                }
                                                if input.discovery_generation.is_none()
                                                    && candidate
                                                        .options
                                                        .get(&settlement_adapter)
                                                        .is_some_and(|options| {
                                                            options.iter().any(|option| {
                                                                Some(option.id.as_str())
                                                                    == configuration
                                                                        .runtime_selection(
                                                                            &settlement_adapter,
                                                                        )
                                                                        .as_deref()
                                                            })
                                                        })
                                                {
                                                    metadata.invalidate_models(&settlement_adapter);
                                                }
                                                state
                                            .agent_availability_observation
                                            .lock()
                                            .map_err(
                                                |_| "Agent availability observation lock poisoned",
                                            )?
                                            .record(candidate);
                                                let mut next = store.clone();
                                                next.record(candidate, &input.configuration);
                                                let changed = entry_path_changed(
                                                    &store,
                                                    &next,
                                                    &configuration,
                                                    &settlement_adapter,
                                                );
                                                store.commit(next)?;
                                                *path_changed = changed;
                                                for adapter in candidate.options.keys() {
                                                    if let Ok(identity) = store
                                                        .runtime_identity(&configuration, adapter)
                                                    {
                                                        if metadata
                                                            .entries
                                                            .get(adapter)
                                                            .is_some_and(|entry| {
                                                                entry.executable_path
                                                                    != identity.executable_path
                                                            })
                                                        {
                                                            metadata.invalidate_configuration(
                                                                adapter,
                                                            )?;
                                                        }
                                                        if let Some(entry) =
                                                            metadata.entries.get_mut(adapter)
                                                        {
                                                            if entry.executable_path
                                                                == identity.executable_path
                                                            {
                                                                entry.version = identity.version;
                                                                entry.version_major =
                                                                    identity.version_major;
                                                                entry.probe.version = (!entry
                                                                    .version
                                                                    .is_empty())
                                                                .then(|| entry.version.clone());
                                                            }
                                                        }
                                                    }
                                                }
                                                if let Some(generation) = input.discovery_generation
                                                {
                                                    let diagnostic = candidate
                                                        .options
                                                        .values()
                                                        .flatten()
                                                        .find_map(|option| {
                                                            option.diagnostic.clone()
                                                        });
                                                    if let Some(error) = diagnostic {
                                                        metadata.finish_model_discovery(
                                                            &settlement_adapter,
                                                            generation,
                                                            Err(error),
                                                        );
                                                    } else {
                                                        metadata.stop_model_discovery(
                                                            &settlement_adapter,
                                                            generation,
                                                        );
                                                    }
                                                }
                                                metadata.persist(&state.agent_metadata_path)
                                            },
                                        )
                                    })
                                });
                            let _ = app.emit(super::agent_model_discovery::CHANGED, ());
                            if settled.is_ok() {
                                super::agent_model_discovery::ensure_discovery(
                                    app.clone(),
                                    settlement_adapter,
                                );
                            }
                            settled
                        },
                    )
                    .map_err(ErrorInput::from)
            },
        )
    })
}

pub(super) fn entry_path_changed(
    previous: &RuntimeEntries,
    next: &RuntimeEntries,
    configuration: &agents::AgentConfiguration,
    adapter: &str,
) -> bool {
    let path = |entries: &RuntimeEntries| {
        entries
            .runtime_identity(configuration, adapter)
            .ok()
            .map(|identity| identity.executable_path)
    };
    path(previous) != path(next)
}

fn settle_check(
    outcome: Result<AgentAvailabilityObservation, ScopedError>,
    commit: impl FnOnce(&AgentAvailabilityObservation) -> Result<(), ErrorInput>,
) -> Result<(), ScopedError> {
    let observation = outcome?;
    let scope = sdable_core::error::ErrorScope::named("refresh_agent_availability");
    let diagnostic = observation
        .options
        .values()
        .flatten()
        .find_map(|option| option.diagnostic.clone())
        .map(|error| scope.capture(error));
    if let Err(error) = commit(&observation) {
        let handling = scope.capture(error);
        return Err(match diagnostic {
            Some(mut primary) => {
                primary.handling_failed(handling);
                primary
            }
            None => handling,
        });
    }
    diagnostic.map_or(Ok(()), Err)
}

pub(crate) async fn wait_settled(
    state: &RegistryState,
    generation: u64,
    deadline: std::time::Instant,
) -> crate::control_plane::shutdown::CloseReport {
    crate::control_plane::shutdown::wait_generation_settled(
        &state.agent_availability_refreshing,
        &state.agent_availability_generation,
        generation,
        deadline,
    )
    .await
}

fn selected_runtime_definition(
    configuration: &agents::AgentConfiguration,
    adapter: &str,
    option_id: &str,
) -> Result<agents::AgentIntegrationDefinition, ErrorInput> {
    let mut definition = agents::integration_definitions_for(configuration)
        .into_iter()
        .find(|definition| definition.adapter == adapter)
        .ok_or("Unknown Agent runtime owner")?;
    definition
        .runtime_options
        .retain(|option| option.id == option_id);
    if definition.runtime_options.len() != 1 {
        return Err(
            "Unknown Agent runtime option; keep the configured selection and inspect Settings"
                .into(),
        );
    }
    Ok(definition)
}

#[tauri::command(root = "crate")]
pub async fn discover_agent_connection_sources(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("discover_agent_connection_sources", {
        first_discovery::begin(&app, &state)
    })
}

#[tauri::command(root = "crate")]
pub async fn check_agent_runtime(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
    adapter: String,
    option_id: Option<String>,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("refresh_agent_availability", {
        let configuration = state.agent_configuration.verified()?;
        node_runtime_configuration(&state)?;
        let option_id = option_id
            .or_else(|| configuration.runtime_selection(&adapter))
            .ok_or_else(|| ErrorInput::message("Agent has no selected runtime"))?;
        drop(configuration);
        refresh(&state, adapter, option_id)?;
        let _ = app.emit(super::agent_model_discovery::CHANGED, ());
        Ok(())
    })
}

pub(super) fn invalidate(state: &RegistryState) {
    if let Ok(mut observation) = state.agent_availability_observation.lock() {
        *observation = AgentAvailabilityObservation::unknown();
    }
    state
        .agent_availability_generation
        .fetch_add(1, Ordering::SeqCst);
}

#[cfg(test)]
mod tests;
