use super::*;
use crate::config_store::{ConfigurationRead, ConfigurationStore};
use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard};

// A failed SQL update leaves the old row readable. Keep the retired keys
// out of every consumer until a filtered snapshot has been committed.
pub(crate) struct RuntimeEntryStore {
    storage: ConfigurationStore<RuntimeEntries>,
    retired: Mutex<BTreeSet<String>>,
}

impl RuntimeEntryStore {
    pub(crate) fn new(storage: ConfigurationStore<RuntimeEntries>) -> Self {
        Self {
            storage,
            retired: Mutex::default(),
        }
    }
    pub(crate) fn is_available(&self) -> bool {
        self.storage.is_available()
    }

    pub(crate) fn verified(&self) -> Result<RuntimeEntryRead<'_>, ErrorInput> {
        let raw = self.storage.verified()?;
        let retired = self
            .retired
            .lock()
            .map_err(|_| "Agent entry retirement lock poisoned")?;
        let mut value = raw.clone();
        value.entries.retain(|key, _| !retired.contains(key));
        Ok(RuntimeEntryRead {
            raw,
            retired,
            value,
        })
    }
}

pub(crate) struct RuntimeEntryRead<'a> {
    raw: ConfigurationRead<'a, RuntimeEntries>,
    retired: MutexGuard<'a, BTreeSet<String>>,
    value: RuntimeEntries,
}
impl std::ops::Deref for RuntimeEntryRead<'_> {
    type Target = RuntimeEntries;
    fn deref(&self) -> &Self::Target {
        &self.value
    }
}
impl RuntimeEntryRead<'_> {
    pub(super) fn retire(&mut self, next: RuntimeEntries) {
        self.retired.extend(
            self.value
                .entries
                .keys()
                .filter(|key| !next.entries.contains_key(*key))
                .cloned(),
        );
        self.value = next;
    }
    pub(super) fn flush_retired(&mut self) -> Result<(), ErrorInput> {
        if !self.retired.is_empty() {
            self.commit(self.value.clone())?;
        }
        Ok(())
    }
    pub(crate) fn commit(&mut self, next: RuntimeEntries) -> Result<(), ErrorInput> {
        self.raw.commit(next)?;
        self.retired.clear();
        self.value = self.raw.clone();
        Ok(())
    }
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RuntimeEntries {
    pub(crate) entries: BTreeMap<String, RuntimeEntry>,
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RuntimeEntry {
    pub(crate) command: PathBuf,
    pub(crate) version: Option<String>,
}
fn entry_key(configuration: &agents::AgentConfiguration, adapter: &str, option: &str) -> String {
    if configuration
        .cli_settings(adapter, option)
        .program
        .is_some()
    {
        format!("{adapter}:{option}:override")
    } else {
        format!("{adapter}:{option}")
    }
}

impl RuntimeEntries {
    fn selected_entry(
        &self,
        configuration: &agents::AgentConfiguration,
        adapter: &str,
        option: &str,
    ) -> Option<RuntimeEntry> {
        let recorded = self.entries.get(&entry_key(configuration, adapter, option));
        if let Some(command) = configuration.cli_settings(adapter, option).program {
            let version = recorded
                .filter(|entry| entry.command == command)
                .and_then(|entry| entry.version.clone());
            return Some(RuntimeEntry { command, version });
        }
        recorded.cloned()
    }

    pub(crate) fn storage_identity() -> sdable_core::configuration_storage::ConfigurationIdentity {
        sdable_core::configuration_storage::ConfigurationIdentity::application(
            "app.agent-entrypoints",
        )
    }
    pub(in crate::commands) fn record(
        &mut self,
        observation: &AgentAvailabilityObservation,
        configuration: &agents::AgentConfiguration,
    ) {
        for (adapter, options) in &observation.options {
            if configuration
                .custom_agents
                .iter()
                .any(|custom| &custom.id == adapter)
            {
                continue;
            }
            for option in options {
                if let Some(command) = &option.executable_path {
                    let key = entry_key(configuration, adapter, &option.id);
                    let version = option.version.clone().or_else(|| {
                        self.entries
                            .get(&key)
                            .filter(|previous| previous.command == *command)
                            .and_then(|previous| previous.version.clone())
                    });
                    self.entries.insert(
                        key,
                        RuntimeEntry {
                            command: command.clone(),
                            version,
                        },
                    );
                }
            }
        }
    }
    pub(in crate::commands) fn record_identity(
        &mut self,
        configuration: &agents::AgentConfiguration,
        adapter: &str,
        identity: &agents::AgentRuntimeIdentity,
    ) -> Result<(), ErrorInput> {
        let option = effective_runtime_selection(configuration, adapter)?;
        let mut entry = self
            .selected_entry(configuration, adapter, &option)
            .ok_or("Agent entry is no longer configured")?;
        if entry.command != identity.executable_path {
            return Err("Agent runtime entry changed during refresh".into());
        }
        entry.version = Some(identity.version.clone());
        self.entries
            .insert(entry_key(configuration, adapter, &option), entry);
        Ok(())
    }
    pub(super) fn options(
        &self,
        configuration: &agents::AgentConfiguration,
    ) -> BTreeMap<String, Vec<agents::AgentRuntimeOptionProbe>> {
        agents::integration_definitions_for(configuration)
            .into_iter()
            .map(|definition| {
                let options = definition
                    .runtime_options
                    .into_iter()
                    .filter_map(|option| {
                        if let Some(custom) = configuration
                            .custom_agents
                            .iter()
                            .find(|custom| custom.id == definition.adapter)
                        {
                            return Some(agents::AgentRuntimeOptionProbe {
                                id: option.id,
                                label: option.label,
                                available: true,
                                checked: true,
                                version: None,
                                executable_path: Some(custom.program.clone()),
                                detail: None,
                                diagnostic: None,
                            });
                        }
                        let entry =
                            self.selected_entry(configuration, &definition.adapter, &option.id)?;
                        let checked = self
                            .entries
                            .get(&entry_key(configuration, &definition.adapter, &option.id))
                            .is_some_and(|saved| saved.command == entry.command);
                        Some(agents::AgentRuntimeOptionProbe {
                            id: option.id,
                            label: option.label,
                            available: true,
                            checked,
                            version: entry.version.clone(),
                            executable_path: Some(entry.command.clone()),
                            detail: None,
                            diagnostic: None,
                        })
                    })
                    .collect();
                (definition.adapter, options)
            })
            .collect()
    }
    pub(crate) fn runtime_identity(
        &self,
        configuration: &agents::AgentConfiguration,
        adapter: &str,
    ) -> Result<agents::AgentRuntimeIdentity, ErrorInput> {
        let option = effective_runtime_selection(configuration, adapter)?;
        if let Some(custom) = configuration
            .custom_agents
            .iter()
            .find(|custom| custom.id == adapter)
        {
            return Ok(agents::AgentRuntimeIdentity {
                executable_path: custom.program.clone(),
                version: String::new(),
                version_major: None,
            });
        }
        let entry = self
            .selected_entry(configuration, adapter, &option)
            .ok_or("Agent executable is not configured; discover its entry in Settings")?;
        Ok(agents::AgentRuntimeIdentity {
            executable_path: entry.command.clone(),
            version: entry.version.clone().unwrap_or_default(),
            version_major: agents::agent_version_major(
                adapter,
                entry.version.as_deref().unwrap_or_default(),
            ),
        })
    }
}

fn effective_runtime_selection(
    configuration: &agents::AgentConfiguration,
    adapter: &str,
) -> Result<String, ErrorInput> {
    let selected = configuration
        .runtime_selection(adapter)
        .ok_or("Agent runtime is not configured")?;
    let definition = agents::integration_definitions_for(configuration)
        .into_iter()
        .find(|definition| definition.adapter == adapter)
        .ok_or("Unknown Agent runtime owner")?;
    if !definition
        .runtime_options
        .iter()
        .any(|option| option.id == selected)
    {
        return Err(sdable_core::error::ErrorScope::named("prepare_agent_target")
            .message(format!("Invalid runtime selection for {adapter}: {selected}; select a current runtime in Settings")).into());
    }
    Ok(selected)
}
