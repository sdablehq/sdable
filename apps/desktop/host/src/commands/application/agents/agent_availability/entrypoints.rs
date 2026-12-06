use super::*;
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
impl RuntimeEntries {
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
                    let key = format!("{adapter}:{}", option.id);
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
        let entry = self
            .entries
            .get_mut(&format!("{adapter}:{option}"))
            .ok_or("Agent entry is no longer configured")?;
        if entry.command != identity.executable_path {
            return Err("Agent runtime entry changed during refresh".into());
        }
        entry.version = Some(identity.version.clone());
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
                        let entry = self
                            .entries
                            .get(&format!("{}:{}", definition.adapter, option.id))?;
                        Some(agents::AgentRuntimeOptionProbe {
                            id: option.id,
                            label: option.label,
                            available: true,
                            checked: true,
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
            .entries
            .get(&format!("{adapter}:{option}"))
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
