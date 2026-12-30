use super::*;
mod entrypoints;
mod first_discovery;
mod upgrade;
use crate::control_plane::resource_closing::ResourceClosing;
use crate::control_plane::task_supervisor::TaskOutcome;
pub(crate) use entrypoints::{RuntimeEntries, RuntimeEntryStore};
pub(crate) use first_discovery::FirstDiscoveryRecord;
pub(crate) use first_discovery::after_ready;
use sdable_core::error::{ErrorInput, ScopedError};
use std::path::Path;
use std::sync::atomic::Ordering;
pub(crate) use upgrade::reconcile;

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
    checking: BTreeMap<String, Arc<SourceCheck>>,
}

#[derive(Debug)]
struct SourceCheck {
    node_generation: u64,
}

impl AgentAvailabilityObservation {
    pub(super) fn unknown() -> Self {
        Self {
            node: AgentNodeAvailability::default(),
            options: BTreeMap::new(),
            checking: BTreeMap::new(),
        }
    }

    pub(super) fn checking_source(&self, adapter: &str, option: &str) -> bool {
        self.checking.contains_key(&format!("{adapter}:{option}"))
    }

    fn owns_check(&self, key: &str, reservation: &Arc<SourceCheck>) -> bool {
        self.checking
            .get(key)
            .is_some_and(|owner| Arc::ptr_eq(owner, reservation))
    }

    pub(super) fn checking_options(&self, adapter: &str) -> Vec<String> {
        self.checking
            .keys()
            .filter_map(|key| {
                key.strip_prefix(adapter)
                    .and_then(|rest| rest.strip_prefix(':'))
                    .map(str::to_string)
            })
            .collect()
    }
}

pub(super) fn custom_launch<'a>(
    configuration: &'a agents::AgentConfiguration,
    adapter: &str,
) -> Option<(&'a Path, &'a [String], &'a BTreeMap<String, String>)> {
    configuration
        .custom_agents
        .iter()
        .find(|agent| agent.id == adapter)
        .map(|agent| (agent.program.as_path(), agent.args.as_slice(), &agent.env))
}

impl Default for AgentAvailabilityObservation {
    fn default() -> Self {
        Self::unknown()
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

pub(super) fn observed(
    state: &RegistryState,
    configuration: &agents::AgentConfiguration,
) -> (AgentAvailabilityObservation, RuntimeEntries) {
    let mut observation = AgentAvailabilityObservation::unknown();
    let read = || -> Result<_, ErrorInput> {
        let node = state.node_runtime_configuration.verified()?;
        let confirmations = state.agent_availability_confirmations.verified()?;
        let current = state
            .agent_availability_observation
            .lock()
            .map_err(|_| "Agent availability observation lock poisoned")?;
        Ok((
            checked_node_availability(node.execution_status()),
            project_options(&confirmations, configuration, &current),
            current.checking.clone(),
            confirmations.clone(),
        ))
    };
    match read() {
        Ok((node, options, checking, entries)) => {
            observation.node = node;
            observation.options = options;
            observation.checking = checking;
            (observation, entries)
        }
        Err(error) => {
            observation.node.detail = Some(error.as_error().to_string());
            observation.node.diagnostic = Some(error);
            (observation, RuntimeEntries::default())
        }
    }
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
}

fn reserve(
    state: &RegistryState,
    reservation: &Arc<SourceCheck>,
    mut targets: Vec<(String, String)>,
) -> Result<Vec<(String, String)>, ErrorInput> {
    let mut observation = state
        .agent_availability_observation
        .lock()
        .map_err(|_| "Agent availability observation lock poisoned")?;
    targets.retain(|(adapter, option)| {
        let key = format!("{adapter}:{option}");
        if let Some(owner) = observation.checking.get(&key)
            && (owner.node_generation == reservation.node_generation || !builtin(adapter))
        {
            return false;
        }
        observation.checking.insert(key, reservation.clone());
        true
    });
    state
        .agent_availability_refreshing
        .store(!observation.checking.is_empty(), Ordering::SeqCst);
    Ok(targets)
}

fn release(state: &RegistryState, reservation: &Arc<SourceCheck>, targets: &[(String, String)]) {
    let mut observation = state
        .agent_availability_observation
        .lock()
        .expect("Agent availability observation lock");
    for (adapter, option) in targets {
        let key = format!("{adapter}:{option}");
        if observation.owns_check(&key, reservation) {
            observation.checking.remove(&key);
        }
    }
    state
        .agent_availability_refreshing
        .store(!observation.checking.is_empty(), Ordering::SeqCst);
}

fn refresh(state: &RegistryState, adapter: String, option: String) -> Result<(), ErrorInput> {
    state.exit_coordinator.admit(|| {
        let configuration = state.agent_configuration.verified()?;
        let node = state.node_runtime_configuration.verified()?.clone();
        selected_runtime_definition(&configuration, &adapter, &option)?;

        let input = RefreshInput {
            configuration: configuration.clone(),
            node,
            generation: state.agent_availability_generation.load(Ordering::SeqCst),
        };
        submit_checks(
            state,
            vec![(adapter, option)],
            input,
            "refresh_agent_availability",
        )
    })
}

fn submit_checks(
    state: &RegistryState,
    targets: Vec<(String, String)>,
    input: RefreshInput,
    operation: &'static str,
) -> Result<(), ErrorInput> {
    use crate::control_plane::task_supervisor::{TaskLifetime, supervisor};
    let reservation = Arc::new(SourceCheck {
        node_generation: input.generation,
    });
    let targets = reserve(state, &reservation, targets)?;
    if targets.is_empty() {
        return Ok(());
    }
    let work_reservation = reservation.clone();
    let settlement_reservation = reservation.clone();
    let scope = sdable_core::error::ErrorScope::named(operation);
    let app = state.app_handle.clone();
    let settlement_app = app.clone();
    let remaining = Arc::new(Mutex::new(targets.clone()));
    let settlement_targets = Arc::clone(&remaining);
    let definitions = first_discovery::definitions_for_targets(&input.configuration, &targets);
    let submitted = supervisor(&app).and_then(|owner| {
        owner.submit(
            "agentAvailabilityRefresh",
            TaskLifetime::Work,
            async move {
                let result = crate::control_plane::blocking::run(
                    "Agent availability observation",
                    move || {
                        let state = app.state::<RegistryState>();
                        let node = checked_node_availability(input.node.execution_status());
                        let command = node
                            .command
                            .as_deref()
                            .filter(|_| node.ready)
                            .map(Path::new);
                        let failures = Mutex::new(Vec::new());
                        agents::runtime_option_probes_for_blocking(
                            &definitions,
                            &input.configuration,
                            command,
                            &state.resource_dir,
                            |adapter, probe| {
                                if let Err(error) = publish_source(
                                    &state,
                                    &input,
                                    &work_reservation,
                                    adapter,
                                    probe,
                                ) {
                                    failures.lock().unwrap().push(error);
                                }
                                let key = (adapter.to_string(), probe.id.clone());
                                remaining.lock().unwrap().retain(|target| target != &key);
                                release(&state, &work_reservation, &[key]);
                                let _ = app.emit(super::agent_model_discovery::CHANGED, ());
                            },
                        );
                        let mut errors = failures.into_inner().unwrap().into_iter();
                        if let Some(primary) = errors.next() {
                            let mut primary = scope.capture(primary);
                            for failure in errors {
                                primary.handling_failed(scope.capture(failure));
                            }
                            return Err(primary.into());
                        }
                        Ok(())
                    },
                )
                .await
                .map_err(|error| scope.capture(error));
                TaskOutcome::from_scoped_result(result)
            },
            move |outcome| async move {
                let state = settlement_app.state::<RegistryState>();
                release(
                    &state,
                    &settlement_reservation,
                    &settlement_targets.lock().unwrap(),
                );
                let _ = settlement_app.emit(super::agent_model_discovery::CHANGED, ());
                outcome.and_then(|result| result)
            },
        )
    });
    if let Err(error) = submitted {
        release(state, &reservation, &targets);
        return Err(error.into());
    }
    Ok(())
}

fn publish_source(
    state: &RegistryState,
    input: &RefreshInput,
    reservation: &Arc<SourceCheck>,
    adapter: &str,
    probe: &agents::AgentRuntimeOptionProbe,
) -> Result<(), ErrorInput> {
    if probe
        .diagnostic
        .as_ref()
        .is_some_and(ResourceClosing::in_input)
    {
        return Ok(());
    }
    let configuration = state.agent_configuration.verified()?;
    let node = state.node_runtime_configuration.verified()?;
    if custom_launch(&configuration, adapter) != custom_launch(&input.configuration, adapter)
        || (uses_node(adapter, probe)
            && (input.generation != state.agent_availability_generation.load(Ordering::SeqCst)
                || node.selected_command() != input.node.selected_command()))
        || !state
            .agent_availability_observation
            .lock()
            .map_err(|_| "Agent availability observation lock poisoned")?
            .owns_check(&format!("{adapter}:{}", probe.id), reservation)
    {
        return Ok(());
    }
    let mut candidate = AgentAvailabilityObservation::unknown();
    candidate
        .options
        .insert(adapter.to_owned(), vec![probe.clone()]);
    let outcome = settle_check(Ok(candidate), |candidate| {
        let mut store = state.agent_availability_confirmations.verified()?;
        state
            .sessions
            .publish_preparation_input(adapter, |path_changed| {
                let mut next = store.clone();
                next.record(candidate, &configuration);
                let changed = entry_path_changed(&store, &next, &configuration, adapter);
                if probe.executable_path.is_some()
                    && !configuration
                        .custom_agents
                        .iter()
                        .any(|custom| custom.id == adapter)
                {
                    store.commit(next)?;
                } else {
                    store.flush_retired()?;
                }
                *path_changed = changed;
                if changed || configuration.runtime_selection(adapter).as_deref() == Some(&probe.id)
                {
                    let mut metadata = state
                        .agent_metadata
                        .lock()
                        .map_err(|_| "Agent metadata lock poisoned")?;
                    if changed {
                        metadata.invalidate_runtime_account(adapter);
                        metadata.invalidate_configuration(adapter)?;
                        metadata.persist(&state.agent_metadata_path)?;
                    } else if let Some(entry) = metadata.entries.get_mut(adapter)
                        && let Ok(identity) = store.runtime_identity(&configuration, adapter)
                    {
                        if entry.executable_path != identity.executable_path {
                            metadata.invalidate_runtime_account(adapter);
                            metadata.invalidate_configuration(adapter)?;
                        } else {
                            entry.version = identity.version;
                            entry.version_major = identity.version_major;
                            entry.probe.version =
                                (!entry.version.is_empty()).then(|| entry.version.clone());
                        }
                        metadata.persist(&state.agent_metadata_path)?;
                    }
                }
                Ok(())
            })?;
        state
            .agent_availability_observation
            .lock()
            .map_err(|_| "Agent availability observation lock poisoned")?
            .record(candidate);
        if let Some(record) = state
            .agent_connection_first_discovery
            .lock()
            .map_err(|_| "Agent first discovery schedule lock poisoned")?
            .as_mut()
        {
            record.settle(
                &state.agent_connection_first_discovery_path,
                &configuration,
                format!("{adapter}:{}", probe.id),
            )?;
        }
        Ok(())
    });
    match outcome {
        Err(error)
            if probe.diagnostic.is_some()
                && !ErrorInput::from(error.clone()).has_handling_failure() =>
        {
            crate::runtime_log::host_diagnostics::record_observation(
                "agentSourceDiscovery",
                serde_json::json!({"agent":adapter,"runtime":probe.id,"diagnostic":error.diagnostic_data()}),
            );
            Ok(())
        }
        other => other.map_err(ErrorInput::from),
    }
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

pub(super) fn invalidate_custom(state: &RegistryState, changed: &[String]) {
    let affected = |adapter: &str| changed.iter().any(|id| id == adapter);
    if let Ok(mut observation) = state.agent_availability_observation.lock() {
        observation.options.retain(|adapter, _| !affected(adapter));
        observation.checking.retain(|key, _| {
            !key.split_once(':')
                .is_some_and(|(adapter, _)| affected(adapter))
        });
    }
}

fn builtin(adapter: &str) -> bool {
    agents::agent_ids().any(|id| id == adapter)
}

fn uses_node(adapter: &str, probe: &agents::AgentRuntimeOptionProbe) -> bool {
    adapter == "cursor" || (probe.executable_path.is_some() && builtin(adapter))
}

pub(super) fn invalidate_node(state: &RegistryState) {
    if let Ok(mut observation) = state.agent_availability_observation.lock() {
        observation.options.retain(|adapter, options| {
            options.retain(|option| !uses_node(adapter, option));
            !options.is_empty()
        });
    }
    state
        .agent_availability_generation
        .fetch_add(1, Ordering::SeqCst);
}

#[cfg(test)]
mod tests;
