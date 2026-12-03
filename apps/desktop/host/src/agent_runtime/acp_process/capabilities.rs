use super::*;
use crate::agent_runtime::connection_capabilities::{
    AgentCapabilityProfile, CapabilityFact, ConnectionCapabilities, ConnectionCapability,
    ConnectionCapabilitySnapshot,
};

pub(super) struct InitializedCapabilities {
    adapter: String,
    matrix: Arc<Mutex<ConnectionCapabilities>>,
    alive: Arc<AtomicBool>,
}

impl AcpProcess {
    pub(in crate::agent_runtime) fn publish_capabilities(
        &self,
        adapter: &str,
        matrix: &Arc<Mutex<ConnectionCapabilities>>,
        alive: &Arc<AtomicBool>,
    ) -> Result<(), ErrorInput> {
        *self
            .capabilities
            .lock()
            .map_err(|_| "ACP capability projection lock poisoned")? =
            Some(InitializedCapabilities {
                adapter: adapter.to_owned(),
                matrix: Arc::clone(matrix),
                alive: Arc::clone(alive),
            });
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct AgentCapabilitySlot {
    initialization: Mutex<()>,
    profile: Mutex<Option<FrozenAgentCapabilities>>,
}

struct FrozenAgentCapabilities {
    artifact: Option<crate::agent_connectors::ConnectorArtifactIdentity>,
    profile: Arc<AgentCapabilityProfile>,
}

impl AcpProcessOwners {
    pub(in crate::agent_runtime) fn with_agent_initialization<T>(
        &self,
        adapter: &str,
        artifact: Option<&crate::agent_connectors::ConnectorArtifactIdentity>,
        work: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let entry = self
            .initialized_agents
            .lock()
            .map_err(|_| "Agent capability registry lock poisoned")?
            .entry(adapter.to_owned())
            .or_default()
            .clone();
        let frozen = entry
            .profile
            .lock()
            .map_err(|_| "Agent capability profile lock poisoned")?
            .as_ref()
            .is_some_and(|frozen| frozen.artifact.as_ref() == artifact);
        if frozen {
            return work();
        }
        let _initialization = entry
            .initialization
            .lock()
            .map_err(|_| "Agent capability initialization lock poisoned")?;
        work()
    }

    fn committed_artifact(
        &self,
        adapter: &str,
    ) -> Result<Option<crate::agent_connectors::ConnectorArtifactIdentity>, ErrorInput> {
        Ok(self
            .committed_artifacts
            .lock()
            .map_err(|_| "Agent committed artifact lock poisoned")?
            .get(adapter)
            .cloned())
    }

    pub(in crate::agent_runtime) fn initialize_agent_capabilities(
        &self,
        process: &AcpProcess,
        config: &AcpLaunchConfig,
        result: &Value,
    ) -> Result<Arc<AgentCapabilityProfile>, ErrorInput> {
        self.initialize_capabilities_for(process.connector_artifact.clone(), config, result)
    }

    pub(super) fn initialize_capabilities_for(
        &self,
        artifact: Option<crate::agent_connectors::ConnectorArtifactIdentity>,
        config: &AcpLaunchConfig,
        result: &Value,
    ) -> Result<Arc<AgentCapabilityProfile>, ErrorInput> {
        if let (Some(launch), Some(current)) =
            (&artifact, self.committed_artifact(&config.adapter_id)?)
            && launch != &current
        {
            return Err(Self::replaced_material_error(config));
        }
        self.record_current_prompt_image(&config.adapter_id, artifact.as_ref(), config, result)?;
        let entry = self
            .initialized_agents
            .lock()
            .map_err(|_| "Agent capability registry lock poisoned")?
            .entry(config.adapter_id.clone())
            .or_default()
            .clone();
        if let Some(frozen) = entry
            .profile
            .lock()
            .map_err(|_| "Agent capability profile lock poisoned")?
            .as_ref()
            .filter(|frozen| frozen.artifact == artifact)
        {
            return Ok(Arc::clone(&frozen.profile));
        }
        let profile = Arc::new(AgentCapabilityProfile::initialize(config, result)?);
        let committed = self
            .committed_artifacts
            .lock()
            .map_err(|_| "Agent committed artifact lock poisoned")?;
        let mut frozen = entry
            .profile
            .lock()
            .map_err(|_| "Agent capability profile lock poisoned")?;
        if let (Some(launch), Some(current)) = (&artifact, committed.get(&config.adapter_id))
            && launch != current
        {
            return Ok(profile);
        }
        if let Some(existing) = frozen.as_ref().filter(|frozen| frozen.artifact == artifact) {
            return Ok(Arc::clone(&existing.profile));
        }
        *frozen = Some(FrozenAgentCapabilities {
            artifact,
            profile: Arc::clone(&profile),
        });
        drop(committed);
        Ok(profile)
    }

    fn replaced_material_error(config: &AcpLaunchConfig) -> ErrorInput {
        sdable_core::error::ErrorInput::message(format!(
            "{} ACP connection was launched from replaced Connector material; its late initialization is ignored",
            config.display_name
        ))
    }

    pub(in crate::agent_runtime) fn commit_connector_artifact(
        &self,
        adapter: &str,
        artifact: Option<crate::agent_connectors::ConnectorArtifactIdentity>,
    ) -> Result<(), ErrorInput> {
        let mut committed = self
            .committed_artifacts
            .lock()
            .map_err(|_| "Agent committed artifact lock poisoned")?;
        let entry = self
            .initialized_agents
            .lock()
            .map_err(|_| "Agent capability registry lock poisoned")?
            .entry(adapter.to_owned())
            .or_default()
            .clone();
        let mut frozen = entry
            .profile
            .lock()
            .map_err(|_| "Agent capability profile lock poisoned")?;
        let replaces = match committed.get(adapter) {
            Some(current) => Some(current) != artifact.as_ref(),
            None => frozen
                .as_ref()
                .is_some_and(|frozen| frozen.artifact.as_ref() != artifact.as_ref()),
        };
        match &artifact {
            Some(identity) => {
                committed.insert(adapter.to_owned(), identity.clone());
            }
            None => {
                committed.remove(adapter);
            }
        }
        if replaces {
            *frozen = None;
        }
        drop(frozen);
        drop(committed);
        if replaces {
            self.current_prompt_image
                .lock()
                .map_err(|_| "Agent current capability lock poisoned")?
                .remove(adapter);
        }
        Ok(())
    }

    pub(in crate::agent_runtime) fn initialized_agent_capabilities(
        &self,
        adapter: &str,
    ) -> Result<Option<Arc<AgentCapabilityProfile>>, ErrorInput> {
        let entry = self
            .initialized_agents
            .lock()
            .map_err(|_| "Agent capability registry lock poisoned")?
            .get(adapter)
            .cloned();
        let Some(entry) = entry else {
            return Ok(None);
        };
        let profile = entry
            .profile
            .lock()
            .map_err(|_| "Agent capability profile lock poisoned")?;
        Ok(profile.as_ref().map(|frozen| Arc::clone(&frozen.profile)))
    }

    pub(super) fn record_current_prompt_image(
        &self,
        adapter: &str,
        artifact: Option<&crate::agent_connectors::ConnectorArtifactIdentity>,
        config: &AcpLaunchConfig,
        result: &Value,
    ) -> Result<(), ErrorInput> {
        let committed = self
            .committed_artifacts
            .lock()
            .map_err(|_| "Agent committed artifact lock poisoned")?;
        if let (Some(launch), Some(current)) = (artifact, committed.get(adapter))
            && launch != current
        {
            return Err(Self::replaced_material_error(config));
        }
        let negotiated = ConnectionCapabilities::negotiate(result, config.provider_definition());
        let fact = negotiated
            .facts
            .get(&ConnectionCapability::PromptImage)
            .cloned()
            .ok_or_else(|| {
                ErrorInput::message("ACP initialize omitted its prompt image capability fact")
            })?;
        self.current_prompt_image
            .lock()
            .map_err(|_| "Agent current capability lock poisoned")?
            .insert(adapter.to_owned(), fact);
        Ok(())
    }

    pub(in crate::agent_runtime) fn current_prompt_image(
        &self,
        adapter: &str,
    ) -> Result<Option<CapabilityFact>, ErrorInput> {
        Ok(self
            .current_prompt_image
            .lock()
            .map_err(|_| "Agent current capability lock poisoned")?
            .get(adapter)
            .cloned())
    }

    pub(in crate::agent_runtime) fn connection_capabilities(
        &self,
        adapter: &str,
    ) -> Result<Vec<ConnectionCapabilitySnapshot>, ErrorInput> {
        let processes = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?
            .processes
            .clone();
        let mut snapshots = Vec::new();
        for process in processes {
            let projection = process
                .capabilities
                .lock()
                .map_err(|_| "ACP capability projection lock poisoned")?;
            let Some(projection) = projection.as_ref().filter(|query| query.adapter == adapter)
            else {
                continue;
            };
            let mut capabilities = projection
                .matrix
                .lock()
                .map_err(|_| "Connection capability lock poisoned")?
                .clone();
            if !projection.alive.load(Ordering::Acquire) || !process.is_open() {
                capabilities.transport_failed("ACP connection is closed");
            }
            snapshots.push(ConnectionCapabilitySnapshot {
                instance_id: process.instance_id.clone(),
                session_id: process.session_id.clone(),
                capabilities,
            });
        }
        Ok(snapshots)
    }
}

#[cfg(test)]
mod tests;
