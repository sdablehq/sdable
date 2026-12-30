use super::*;
use sdable_core::error::ErrorInput;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ModelDiscoveryState {
    #[default]
    Pending,
    Loading,
    Ready,
    AuthenticationRequired,
    Failed,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDiscovery {
    pub state: ModelDiscoveryState,
    pub detail: Option<String>,
    #[serde(skip)]
    pub diagnostic: Option<ErrorInput>,
    #[serde(skip)]
    generation: u64,
    #[serde(skip)]
    refreshing_version: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMetadataCache {
    #[serde(default)]
    pub authentication_observations:
        BTreeMap<String, BTreeMap<String, AgentAuthenticationOptionStatus>>,
    #[serde(default)]
    pub entries: BTreeMap<String, AgentMetadataEntry>,
    #[serde(default = "integration_definitions")]
    pub definitions: Vec<AgentIntegrationDefinition>,
    #[serde(default)]
    #[serde(skip_deserializing)]
    pub model_discovery: BTreeMap<String, ModelDiscovery>,
    #[serde(skip)]
    pub(crate) connection_warnings: BTreeMap<String, sdable_core::error::ScopedError>,
}

impl Default for AgentMetadataCache {
    fn default() -> Self {
        Self {
            authentication_observations: BTreeMap::new(),
            entries: BTreeMap::new(),
            definitions: integration_definitions(),
            model_discovery: BTreeMap::new(),
            connection_warnings: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMetadataEntry {
    pub adapter: String,
    pub runtime_fingerprint: AgentRuntimeFingerprint,
    pub probe: AgentProbe,
    #[serde(skip_deserializing)]
    pub models: Vec<AgentModelOption>,
    pub executable_path: PathBuf,
    pub version: String,
    pub version_major: Option<u64>,
    pub validated_at_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentInitializationState {
    Unconfigured,
    Initializing,
    Ready,
    AuthenticationRequired,
    Failed,
}

impl AgentMetadataCache {
    pub fn initialization_state(&self, adapter: &str) -> AgentInitializationState {
        if self
            .model_discovery
            .get(adapter)
            .is_some_and(|discovery| discovery.state == ModelDiscoveryState::AuthenticationRequired)
        {
            return AgentInitializationState::AuthenticationRequired;
        }
        if self.connection_warnings.contains_key(adapter) {
            return AgentInitializationState::Failed;
        }
        if self.configured_entry(adapter).is_err() {
            return AgentInitializationState::Unconfigured;
        }
        match self
            .model_discovery
            .get(adapter)
            .map(|discovery| &discovery.state)
        {
            Some(ModelDiscoveryState::AuthenticationRequired) => {
                AgentInitializationState::AuthenticationRequired
            }
            Some(ModelDiscoveryState::Failed) => AgentInitializationState::Failed,
            Some(ModelDiscoveryState::Ready) if self.usable_entry(adapter).is_ok() => {
                AgentInitializationState::Ready
            }
            _ if super::uses_on_demand_model_discovery(adapter) => AgentInitializationState::Ready,
            _ => AgentInitializationState::Initializing,
        }
    }

    pub fn authentication_inventory(
        &self,
        adapter: &str,
    ) -> Result<Vec<AgentAuthenticationOptionStatus>, ErrorInput> {
        let definition = self
            .definitions
            .iter()
            .find(|definition| definition.adapter == adapter)
            .ok_or_else(|| ErrorInput::message(format!("unsupported Agent adapter: {adapter}")))?;
        let mut inventory = authentication_inventory_for_definition(
            definition,
            self.entries.get(adapter).map(|entry| &entry.probe),
        );
        if let Some(observed) = self.authentication_observations.get(adapter) {
            for status in &mut inventory {
                if let Some(latest) = observed.get(&status.authentication_id) {
                    *status = latest.clone();
                }
            }
        }
        Ok(inventory)
    }

    pub fn record_authentication(
        &mut self,
        adapter: &str,
        status: AgentAuthenticationOptionStatus,
    ) {
        self.authentication_observations
            .entry(adapter.into())
            .or_default()
            .insert(status.authentication_id.clone(), status);
    }

    pub fn settle_authentication(
        &mut self,
        adapter: &str,
        status: AgentAuthenticationOptionStatus,
    ) {
        let state = status.state;
        self.record_authentication(adapter, status);
        match state {
            AgentAuthenticationPreparationState::Missing
            | AgentAuthenticationPreparationState::Error => self.require_authentication(adapter),
            AgentAuthenticationPreparationState::Ready => self.invalidate_models(adapter),
            AgentAuthenticationPreparationState::Unchecked => {
                if self
                    .model_discovery
                    .get(adapter)
                    .is_some_and(|value| value.state == ModelDiscoveryState::Pending)
                {
                    self.require_authentication(adapter);
                }
            }
        }
    }

    pub fn load(path: &Path) -> Result<Self, ErrorInput> {
        match fs::read_to_string(path) {
            Ok(contents) => {
                let mut cache: Self = serde_json::from_str(&contents).map_err(ErrorInput::from)?;
                cache.definitions = integration_definitions();
                Ok(cache)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(ErrorInput::from(error)),
        }
    }

    pub fn persist(&self, path: &Path) -> Result<(), ErrorInput> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(ErrorInput::from)?;
        }
        let mut durable = serde_json::to_value(self).map_err(ErrorInput::from)?;
        let durable = durable
            .as_object_mut()
            .ok_or_else(|| "Agent metadata cache did not serialize to an object")?;
        durable.remove("modelDiscovery");
        durable.remove("definitions");
        for entry in durable["entries"].as_object_mut().unwrap().values_mut() {
            entry.as_object_mut().unwrap().remove("models");
        }
        crate::file_publication::publish_cache(path, &durable)
    }

    pub fn configured_entry(&self, adapter: &str) -> Result<&AgentMetadataEntry, ErrorInput> {
        let entry = self.entries.get(adapter).ok_or_else(|| {
            crate::agents::tool_rejection(format!(
                "{adapter} has not been connected through Agent Connection"
            ))
        })?;
        if entry.probe.state != AgentProbeState::Ready || !entry.probe.chat_capable {
            return Err(crate::agents::tool_rejection(format!(
                "{adapter} does not have a verified conversational configuration"
            )));
        }
        Ok(entry)
    }
    pub fn usable_entry(&self, adapter: &str) -> Result<&AgentMetadataEntry, ErrorInput> {
        let entry = self.configured_entry(adapter)?;
        match self
            .model_discovery
            .get(adapter)
            .map(|discovery| &discovery.state)
        {
            Some(ModelDiscoveryState::Ready) if !entry.models.is_empty() => Ok(entry),
            Some(ModelDiscoveryState::Failed) => Err(self.model_discovery[adapter]
                .diagnostic
                .clone()
                .unwrap_or_else(|| {
                    ErrorInput::message(
                        self.model_discovery[adapter]
                            .detail
                            .clone()
                            .unwrap_or_else(|| "Model discovery failed".into()),
                    )
                })),
            _ if super::uses_on_demand_model_discovery(adapter)
                && self
                    .model_discovery
                    .get(adapter)
                    .map(|discovery| &discovery.state)
                    != Some(&ModelDiscoveryState::AuthenticationRequired) =>
            {
                Ok(entry)
            }
            _ => Err(crate::agents::tool_rejection(format!(
                "{adapter} model catalog is not ready"
            ))),
        }
    }

    pub fn require_authentication(&mut self, adapter: &str) {
        self.invalidate_models(adapter);
        self.model_discovery.get_mut(adapter).unwrap().state =
            ModelDiscoveryState::AuthenticationRequired;
    }

    pub fn invalidate_models(&mut self, adapter: &str) {
        if let Some(entry) = self.entries.get_mut(adapter) {
            entry.models.clear();
        }
        let discovery = self.model_discovery.entry(adapter.to_string()).or_default();
        discovery.generation += 1;
        discovery.state = ModelDiscoveryState::Pending;
        discovery.refreshing_version = false;
        discovery.detail = None;
        discovery.diagnostic = None;
    }

    pub(crate) fn invalidate_runtime_account(&mut self, adapter: &str) {
        if let Some(statuses) = self.authentication_observations.get_mut(adapter) {
            statuses.remove("account");
            statuses.remove("provider");
        }
        if let Some(entry) = self.entries.get_mut(adapter) {
            entry.probe.account = None;
            entry.probe.account_signed_in = false;
            entry.probe.account_authentication_checked = false;
            entry.probe.account_authentication_detail = None;
        }
    }

    pub fn invalidate_configuration(&mut self, adapter: &str) -> Result<(), ErrorInput> {
        self.connection_warnings.remove(adapter);
        if !super::agent_ids().any(|id| id == adapter) {
            self.authentication_observations.remove(adapter);
        }
        if let Some(entry) = self.entries.get_mut(adapter) {
            entry.probe.state = AgentProbeState::Detected;
            entry.probe.chat_capable = false;
            entry.probe.detail = Some(
                "Agent configuration changed; connect or test the current configuration before discovering models"
                    .into(),
            );
        }
        self.invalidate_models(adapter);
        Ok(())
    }

    pub fn ensure_model_discovery(&mut self, adapter: &str) -> Result<Option<u64>, ErrorInput> {
        self.configured_entry(adapter)?;
        if self
            .model_discovery
            .get(adapter)
            .is_some_and(|value| value.state != ModelDiscoveryState::Pending)
        {
            return Ok(None);
        }
        self.begin_model_discovery(adapter)
    }

    pub fn begin_model_discovery(&mut self, adapter: &str) -> Result<Option<u64>, ErrorInput> {
        self.configured_entry(adapter)?;
        if self
            .model_discovery
            .get(adapter)
            .is_some_and(|value| value.state == ModelDiscoveryState::Loading)
        {
            return Ok(None);
        }
        self.invalidate_models(adapter);
        let discovery = self.model_discovery.get_mut(adapter).unwrap();
        discovery.state = ModelDiscoveryState::Loading;
        Ok(Some(discovery.generation))
    }

    pub fn begin_model_refresh(&mut self, adapter: &str) -> Result<Option<u64>, ErrorInput> {
        self.configured_entry(adapter)?;
        if self.model_discovery.get(adapter).is_some_and(|discovery| {
            discovery.state == ModelDiscoveryState::Loading && discovery.refreshing_version
        }) {
            return Ok(None);
        }
        self.invalidate_models(adapter);
        let generation = self.begin_model_discovery(adapter)?;
        self.model_discovery
            .get_mut(adapter)
            .unwrap()
            .refreshing_version = true;
        Ok(generation)
    }

    pub(crate) fn model_generation(&self, adapter: &str) -> u64 {
        self.model_discovery
            .get(adapter)
            .map_or(0, |value| value.generation)
    }

    pub fn model_discovery_is_current(&self, adapter: &str, generation: u64) -> bool {
        self.model_discovery.get(adapter).is_some_and(|discovery| {
            discovery.generation == generation && discovery.state == ModelDiscoveryState::Loading
        })
    }

    pub fn stop_model_discovery(&mut self, adapter: &str, generation: u64) -> bool {
        if !self.model_discovery_is_current(adapter, generation) {
            return false;
        }
        self.invalidate_models(adapter);
        true
    }

    pub fn finish_model_discovery(
        &mut self,
        adapter: &str,
        generation: u64,
        result: Result<Vec<AgentModelOption>, ErrorInput>,
    ) -> bool {
        let Some(discovery) = self.model_discovery.get_mut(adapter) else {
            return false;
        };
        if discovery.generation != generation || discovery.state != ModelDiscoveryState::Loading {
            return false;
        }
        let Some(entry) = self.entries.get_mut(adapter) else {
            return false;
        };
        match result.and_then(|models| {
            if models.is_empty() {
                Err("Provider returned an empty model catalog".into())
            } else {
                Ok(models)
            }
        }) {
            Ok(models) => {
                entry.models = models;
                discovery.state = ModelDiscoveryState::Ready;
                discovery.detail = None;
                discovery.diagnostic = None;
            }
            Err(error) => {
                entry.models.clear();
                let clean_auth = crate::agents::is_expected_authentication(&error);
                discovery.state = if clean_auth {
                    ModelDiscoveryState::AuthenticationRequired
                } else {
                    ModelDiscoveryState::Failed
                };
                discovery.detail = Some(error.as_error().to_string());
                discovery.diagnostic = if clean_auth { None } else { Some(error) };
            }
        }
        true
    }

    pub fn record_model_parameters(
        &mut self,
        adapter: &str,
        parameters: &AgentModelOption,
    ) -> bool {
        let Some(model) = self.entries.get_mut(adapter).and_then(|entry| {
            entry
                .models
                .iter_mut()
                .find(|model| model.id == parameters.id)
        }) else {
            return false;
        };
        model.description = parameters
            .description
            .clone()
            .or_else(|| model.description.take());
        model.default_reasoning_effort = parameters.default_reasoning_effort.clone();
        model.supported_reasoning_efforts = parameters.supported_reasoning_efforts.clone();
        model.default_service_tier = parameters.default_service_tier.clone();
        model.supported_service_tiers = parameters.supported_service_tiers.clone();
        true
    }
}

#[cfg(test)]
pub fn version_major(version: &str) -> Option<u64> {
    version
        .split(|character: char| !character.is_ascii_digit())
        .find(|part| !part.is_empty())
        .and_then(|part| part.parse().ok())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentRuntimeIdentity {
    pub executable_path: PathBuf,
    pub version: String,
    pub version_major: Option<u64>,
}

impl AgentMetadataCache {
    pub fn record_initialized_runtime(
        &mut self,
        adapter: &str,
        configuration: &AgentConfiguration,
        identity: AgentRuntimeIdentity,
    ) -> Result<bool, ErrorInput> {
        let definition = integration_definitions_for(configuration)
            .into_iter()
            .find(|definition| definition.adapter == adapter)
            .ok_or_else(|| format!("unsupported Agent adapter: {adapter}"))
            .map_err(sdable_core::error::ErrorInput::message)?;
        let selected_runtime = configuration.runtime_selection(adapter);
        let runtime = definition
            .runtime_options
            .iter()
            .find(|runtime| Some(runtime.id.as_str()) == selected_runtime.as_deref())
            .ok_or_else(|| format!("{adapter} has no selected runtime"))
            .map_err(sdable_core::error::ErrorInput::message)?;
        let fingerprint = AgentRuntimeFingerprint {
            agent: adapter.into(),
            runtime: runtime.runtime_contract.clone(),
        };
        let same_identity = self.entries.get(adapter).is_some_and(|entry| {
            entry.runtime_fingerprint == fingerprint
                && entry.executable_path == identity.executable_path
                && entry.version == identity.version
                && entry.version_major == identity.version_major
        });
        if same_identity
            && self.entries.get(adapter).is_some_and(|entry| {
                entry.probe.state == AgentProbeState::Ready
                    && entry.probe.chat_capable
                    && entry.probe.executable_path.as_ref() == Some(&identity.executable_path)
                    && entry.probe.version.as_deref()
                        == (!identity.version.is_empty()).then_some(identity.version.as_str())
            })
        {
            return Ok(false);
        }
        if !same_identity {
            self.invalidate_models(adapter);
        }
        let models = self
            .entries
            .get(adapter)
            .map(|entry| entry.models.clone())
            .unwrap_or_default();
        let probe = AgentProbe {
            id: adapter.into(),
            name: definition.name,
            runtime_contract: runtime.runtime_contract.clone(),
            state: AgentProbeState::Ready,
            executable_path: Some(identity.executable_path.clone()),
            version: (!identity.version.is_empty()).then(|| identity.version.clone()),
            account: None,
            account_signed_in: false,
            account_authentication_checked: false,
            account_authentication_detail: None,
            api_key_stored: false,
            authenticated: false,
            auth_method: None,
            chat_capable: true,
            custom_path: configuration
                .custom_agents
                .iter()
                .any(|agent| agent.id == adapter),
            detail: None,
        };
        let validated_at_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(ErrorInput::from)?
            .as_millis() as u64;
        self.entries.insert(
            adapter.into(),
            AgentMetadataEntry {
                adapter: adapter.into(),
                runtime_fingerprint: fingerprint,
                probe,
                models,
                executable_path: identity.executable_path,
                version: identity.version,
                version_major: identity.version_major,
                validated_at_ms,
            },
        );
        Ok(true)
    }
}

#[cfg(test)]
pub(crate) async fn runtime_identity_for_executable(
    adapter: &str,
    executable: &Path,
    node: &Path,
) -> Result<AgentRuntimeIdentity, ErrorInput> {
    observe_runtime_identity(adapter, executable, Some(node)).await
}

async fn observe_runtime_identity(
    adapter: &str,
    executable: &Path,
    node: Option<&Path>,
) -> Result<AgentRuntimeIdentity, ErrorInput> {
    let observed = async {
        let definition = agent_definition(adapter).ok_or_else(|| "unsupported Agent adapter")?;
        if !executable.is_file() {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "{} executable is unavailable at {}",
                definition.name,
                executable.display()
            )));
        }
        let output = run_probe(executable, &["--version"], node).await?;
        if !output.status.success() {
            return Err(super::super::adapter_process::probe_command_failure(
                "version",
                &output,
                PROBE_TIMEOUT,
            ));
        }
        let version = first_nonempty_line(&output_text(&output))
            .ok_or_else(|| format!("{} did not report a version", definition.name))
            .map_err(sdable_core::error::ErrorInput::message)?;
        Ok(AgentRuntimeIdentity {
            version_major: agent_version_major(adapter, &version),
            executable_path: executable.to_path_buf(),
            version,
        })
    }
    .await;
    observed.map_err(|error: ErrorInput| {
        sdable_core::error::ErrorScope::named("refresh_agent_availability")
            .capture(error)
            .into()
    })
}

#[allow(
    clippy::disallowed_methods,
    reason = "Explicit availability scoped probe threads require a version observation without changing protocol or publication ownership"
)]
#[cfg(test)]
pub(crate) fn runtime_identity_for_executable_blocking(
    adapter: &str,
    executable: &Path,
    node: &Path,
) -> Result<AgentRuntimeIdentity, ErrorInput> {
    tauri::async_runtime::block_on(runtime_identity_for_executable(adapter, executable, node))
}

#[allow(
    clippy::disallowed_methods,
    reason = "Explicit runtime observations reuse the finite process owner from a blocking task"
)]
pub(crate) fn observe_runtime_identity_blocking(
    adapter: &str,
    executable: &Path,
    node: Option<&Path>,
) -> Result<AgentRuntimeIdentity, ErrorInput> {
    tauri::async_runtime::block_on(observe_runtime_identity(adapter, executable, node))
}

#[cfg(test)]
#[path = "../../../../../../quality/cases/rust/desktop/agents/catalog/metadata_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "metadata/discovery_tests.rs"]
mod discovery_tests;
