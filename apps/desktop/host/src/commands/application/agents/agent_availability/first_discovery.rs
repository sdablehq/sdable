use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::Ordering;

const SCOPE: &str = "discover_agent_connection_sources";

/// Scheduling record for the first aggregate source discovery. It records only
/// which sources have settled so an interrupted sweep resumes the rest; it is
/// never a connection admission or a failure history.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct FirstDiscoveryRecord {
    pub(crate) settled: BTreeSet<String>,
    pub(crate) completed: bool,
}

impl FirstDiscoveryRecord {
    pub(crate) fn load(path: &Path) -> Result<Self, ErrorInput> {
        match std::fs::read_to_string(path) {
            Ok(contents) => serde_json::from_str(&contents).map_err(ErrorInput::from),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(ErrorInput::from(error)),
        }
    }

    pub(crate) fn persist(&self, path: &Path) -> Result<(), ErrorInput> {
        crate::file_publication::publish_cache(path, self)
    }
}

fn source_key(adapter: &str, option: &str) -> String {
    format!("{adapter}:{option}")
}

/// Built-in sources that support a connection and can be discovered by Host.
/// Configuration-only entries and Custom ACP programs are not part of the
/// aggregate sweep.
pub(super) fn eligible_sources(
    configuration: &agents::AgentConfiguration,
) -> Vec<(String, String)> {
    agents::integration_definitions_for(configuration)
        .into_iter()
        .filter(|definition| definition.mode == agents::AgentIntegrationMode::Conversational)
        .filter(|definition| definition.connection_protocol.is_some())
        .filter(|definition| agents::agent_ids().any(|id| id == definition.adapter))
        .flat_map(|definition| {
            definition
                .runtime_options
                .into_iter()
                .map(move |option| (definition.adapter.clone(), option.id))
        })
        .collect()
}

/// Sources with no saved entry and no settled first-sweep result.
pub(super) fn pending_sources(
    record: &FirstDiscoveryRecord,
    eligible: &[(String, String)],
    resolved: &BTreeSet<String>,
) -> Vec<(String, String)> {
    eligible
        .iter()
        .filter(|(adapter, option)| {
            let key = source_key(adapter, option);
            !record.settled.contains(&key) && !resolved.contains(&key)
        })
        .cloned()
        .collect()
}

fn definitions_for_targets(
    configuration: &agents::AgentConfiguration,
    targets: &[(String, String)],
) -> Vec<agents::AgentIntegrationDefinition> {
    let mut by_adapter: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (adapter, option) in targets {
        by_adapter
            .entry(adapter)
            .or_default()
            .insert(option.as_str());
    }
    agents::integration_definitions_for(configuration)
        .into_iter()
        .filter_map(|mut definition| {
            let options = by_adapter.get(definition.adapter.as_str())?;
            definition
                .runtime_options
                .retain(|option| options.contains(option.id.as_str()));
            (!definition.runtime_options.is_empty()).then_some(definition)
        })
        .collect()
}

fn clear_checking(state: &RegistryState, targets: &[(String, String)]) {
    if let Ok(mut observation) = state.agent_availability_observation.lock() {
        for (adapter, option) in targets {
            observation.checking.remove(&source_key(adapter, option));
        }
    }
}

fn mark_checking(state: &RegistryState, targets: &[(String, String)]) {
    if let Ok(mut observation) = state.agent_availability_observation.lock() {
        for (adapter, option) in targets {
            observation.checking.insert(source_key(adapter, option));
        }
    }
}

fn settle_first(
    state: &RegistryState,
    targets: &[(String, String)],
    observation: &AgentAvailabilityObservation,
) -> Result<(), ErrorInput> {
    let configuration = state.agent_configuration.verified()?;
    state
        .agent_availability_observation
        .lock()
        .map_err(|_| "Agent availability observation lock poisoned")?
        .record(observation);
    let mut store = state.agent_availability_confirmations.lock()?;
    let mut next = store.clone();
    next.record(observation, &configuration);
    store.commit(next)?;
    let mut record = state
        .agent_connection_first_discovery
        .lock()
        .map_err(|_| "Agent first discovery schedule lock poisoned")?;
    for (adapter, option) in targets {
        record.settled.insert(source_key(adapter, option));
    }
    record.completed = eligible_sources(&configuration)
        .iter()
        .all(|(adapter, option)| record.settled.contains(&source_key(adapter, option)));
    record.persist(&state.agent_connection_first_discovery_path)
}

pub(super) fn begin(app: &tauri::AppHandle, state: &RegistryState) -> Result<(), ErrorInput> {
    use crate::control_plane::task_supervisor::{supervisor, TaskLifetime};
    use sdable_core::error::ErrorScope;

    if state
        .agent_availability_refreshing
        .swap(true, Ordering::SeqCst)
    {
        // A repeated mount shares the request that is already in flight.
        return Ok(());
    }
    let mut latch = RefreshLatch {
        value: &state.agent_availability_refreshing,
        release: true,
    };
    let receiver = supervisor(app).map_err(ErrorInput::from)?;
    let configuration = state.agent_configuration.verified()?.clone();
    let node_configuration = state.node_runtime_configuration.verified()?.clone();
    let eligible = eligible_sources(&configuration);
    let resolved: BTreeSet<String> = state
        .agent_availability_confirmations
        .verified()?
        .entries
        .keys()
        .cloned()
        .collect();
    let targets = {
        let mut record = state
            .agent_connection_first_discovery
            .lock()
            .map_err(|_| "Agent first discovery schedule lock poisoned")?;
        if record.completed {
            return Ok(());
        }
        let mut next = record.clone();
        for (adapter, option) in &eligible {
            let key = source_key(adapter, option);
            if resolved.contains(&key) {
                next.settled.insert(key);
            }
        }
        let targets = pending_sources(&next, &eligible, &resolved);
        if targets.is_empty() {
            next.completed = true;
            next.persist(&state.agent_connection_first_discovery_path)?;
            *record = next;
            return Ok(());
        }
        next.persist(&state.agent_connection_first_discovery_path)?;
        *record = next;
        targets
    };
    mark_checking(state, &targets);
    let _ = app.emit(crate::commands::agent_model_discovery::CHANGED, ());

    let definitions = definitions_for_targets(&configuration, &targets);
    let settlement_targets = targets.clone();
    let settlement_app = app.clone();
    let scope = ErrorScope::named(SCOPE);
    let submitted = receiver
        .submit(
            "agentConnectionFirstDiscovery",
            TaskLifetime::Work,
            async move {
                let result = crate::control_plane::blocking::run(
                    "Agent connection first discovery",
                    move || {
                        let runtime = node_configuration.execution_status();
                        Ok(observe_with_inventory(
                            &configuration,
                            runtime,
                            |_, configuration, node| {
                                agents::runtime_option_probes_for_blocking(
                                    &definitions,
                                    configuration,
                                    node,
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
                clear_checking(&state, &settlement_targets);
                let settled = finish_refresh(&state.agent_availability_refreshing, || {
                    let observation = outcome.and_then(|result| result)?;
                    settle_first(&state, &settlement_targets, &observation).map_err(|error| {
                        sdable_core::error::ErrorScope::named(SCOPE).capture(error)
                    })
                });
                let _ = app.emit(crate::commands::agent_model_discovery::CHANGED, ());
                settled
            },
        )
        .map_err(ErrorInput::from);
    if submitted.is_err() {
        clear_checking(state, &targets);
        return submitted;
    }
    latch.release = false;
    Ok(())
}

#[cfg(test)]
mod tests;
