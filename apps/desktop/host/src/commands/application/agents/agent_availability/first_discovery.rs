use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::Ordering;

const SCOPE: &str = "discover_agent_connection_sources";

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct FirstDiscoveryRecord {
    #[serde(default)]
    version: u8,
    #[serde(default)]
    pub(super) contracts: BTreeMap<String, String>,
    pub(crate) settled: BTreeSet<String>,
    pub(crate) completed: bool,
    #[serde(default)]
    pub(super) active: bool,
}

impl FirstDiscoveryRecord {
    pub(crate) fn load(path: &Path) -> Result<Self, ErrorInput> {
        let mut record: Self = match std::fs::read_to_string(path) {
            Ok(contents) => serde_json::from_str(&contents).map_err(ErrorInput::from)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => return Err(ErrorInput::from(error)),
        };
        match record.version {
            0 if record.contracts.is_empty() => {
                record.active = true;
                for (key, contract) in [
                    ("claude:claude-cli", "claude-code-acp"),
                    ("codex:codex-cli", "codex-app-server-acp"),
                    ("codex:codex-app", "codex-app-server-acp"),
                    ("opencode:opencode-cli", "opencode-acp"),
                    ("cursor:cursor-cli", "cursor-agent-acp"),
                    ("cursor:cursor-sdk", "cursor-sdk"),
                ] {
                    record.contracts.insert(key.into(), contract.into());
                }
            }
            1 => {}
            _ => return Err("Unsupported Agent discovery schedule version".into()),
        }
        record.version = 1;
        Ok(record)
    }

    pub(crate) fn persist(&self, path: &Path) -> Result<(), ErrorInput> {
        crate::file_publication::publish_cache(path, self)
    }

    pub(super) fn reconcile(
        &mut self,
        entries: &mut RuntimeEntries,
        definitions: &[agents::AgentIntegrationDefinition],
    ) {
        for definition in definitions {
            for option in &definition.runtime_options {
                let key = source_key(&definition.adapter, &option.id);
                if self
                    .contracts
                    .get(&key)
                    .is_some_and(|old| old != &option.runtime_contract)
                {
                    entries.entries.remove(&key);
                    self.settled.remove(&key);
                } else if !self.contracts.contains_key(&key) {
                    self.settled.remove(&key);
                }
                self.contracts.insert(key, option.runtime_contract.clone());
            }
        }
        self.version = 1;
    }

    pub(super) fn settle(
        &mut self,
        path: &Path,
        configuration: &agents::AgentConfiguration,
        key: String,
    ) -> Result<(), ErrorInput> {
        if !self.contracts.contains_key(&key) || self.settled.contains(&key) {
            return Ok(());
        }
        let mut next = self.clone();
        next.settled.insert(key);
        next.completed |= eligible_sources(configuration)
            .iter()
            .all(|(adapter, option)| next.settled.contains(&source_key(adapter, option)));
        next.persist(path)?;
        *self = next;
        Ok(())
    }
}

pub(crate) fn after_ready(app: &tauri::AppHandle) -> Result<(), ErrorInput> {
    let state = app.state::<RegistryState>();
    if state
        .agent_connection_first_discovery
        .lock()
        .map_err(|_| "Agent first discovery schedule lock poisoned")?
        .as_ref()
        .is_some_and(|schedule| schedule.active)
    {
        begin(app, &state)?;
    }
    Ok(())
}

fn source_key(adapter: &str, option: &str) -> String {
    format!("{adapter}:{option}")
}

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

pub(super) fn definitions_for_targets(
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

pub(super) fn begin(app: &tauri::AppHandle, state: &RegistryState) -> Result<(), ErrorInput> {
    state.exit_coordinator.admit(|| {
        let configuration = state.agent_configuration.verified()?;
        let node = state.node_runtime_configuration.verified()?.clone();
        let eligible = eligible_sources(&configuration);
        let mut entries = state.agent_availability_confirmations.verified()?;
        // Never settle a new contract while the old command is still on disk.
        entries.flush_retired()?;
        let mut schedule = state
            .agent_connection_first_discovery
            .lock()
            .map_err(|_| "Agent first discovery schedule lock poisoned")?;
        let record = schedule
            .as_mut()
            .ok_or("Agent discovery schedule could not be loaded")?;
        let resolved = entries.entries.keys().cloned().collect();
        let mut next = record.clone();
        next.active = true;
        for (adapter, option) in &eligible {
            let key = source_key(adapter, option);
            if entries.entries.contains_key(&key) {
                next.settled.insert(key);
            }
        }
        let targets = pending_sources(&next, &eligible, &resolved);
        next.completed |= targets.is_empty();
        if next != *record {
            next.persist(&state.agent_connection_first_discovery_path)?;
            *record = next;
        }
        drop(schedule);
        drop(entries);
        let input = RefreshInput {
            generation: state.agent_availability_generation.load(Ordering::SeqCst),
            configuration: configuration.clone(),
            node,
        };
        submit_checks(state, targets, input, SCOPE)?;
        drop(configuration);
        let _ = app.emit(crate::commands::agent_model_discovery::CHANGED, ());
        Ok(())
    })
}

#[cfg(test)]
mod tests;
