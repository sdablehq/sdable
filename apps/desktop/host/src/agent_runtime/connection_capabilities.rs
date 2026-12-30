use super::*;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConnectionCapability {
    Steering,
    SessionRestore,
    SessionClose,
    PromptImage,
    NativeTurnFacts,
    NativeDuration,
    PaginatedHistory,
    ExactTurnHistory,
    FullHistoryReplay,
    MessagePhase,
    Elicitation,
    McpIdentity,
    ContextCompaction,
    InternalRetry,
    RetryWaitMarkers,
    NativeToolPolicyProjection,
    ManagedDelegation,
    IdleClose,
    ModelDiscovery,
}

const ALL: &[ConnectionCapability] = &[
    ConnectionCapability::Steering,
    ConnectionCapability::SessionRestore,
    ConnectionCapability::SessionClose,
    ConnectionCapability::PromptImage,
    ConnectionCapability::NativeTurnFacts,
    ConnectionCapability::NativeDuration,
    ConnectionCapability::PaginatedHistory,
    ConnectionCapability::ExactTurnHistory,
    ConnectionCapability::FullHistoryReplay,
    ConnectionCapability::MessagePhase,
    ConnectionCapability::Elicitation,
    ConnectionCapability::McpIdentity,
    ConnectionCapability::ContextCompaction,
    ConnectionCapability::InternalRetry,
    ConnectionCapability::RetryWaitMarkers,
    ConnectionCapability::NativeToolPolicyProjection,
    ConnectionCapability::ManagedDelegation,
    ConnectionCapability::IdleClose,
    ConnectionCapability::ModelDiscovery,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CapabilityStatus {
    Supported,
    Unsupported,
    Unknown,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityFact {
    pub status: CapabilityStatus,
    pub reason: Option<String>,
    pub source: String,
}

impl CapabilityFact {
    pub(super) fn supported(source: impl Into<String>) -> Self {
        Self {
            status: CapabilityStatus::Supported,
            reason: None,
            source: source.into(),
        }
    }
    pub(super) fn unsupported(reason: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            status: CapabilityStatus::Unsupported,
            reason: Some(reason.into()),
            source: source.into(),
        }
    }
    pub(super) fn unknown(reason: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            status: CapabilityStatus::Unknown,
            reason: Some(reason.into()),
            source: source.into(),
        }
    }
    pub(super) fn failed(reason: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            status: CapabilityStatus::Failed,
            reason: Some(reason.into()),
            source: source.into(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionCapabilities {
    pub facts: BTreeMap<ConnectionCapability, CapabilityFact>,
    pub actual_declaration: Value,
    pub agent_version: Option<String>,
    pub target_declaration: Value,
    pub target_connector_version: Option<String>,
    pub delivery_differences: Vec<String>,
    #[serde(skip)]
    transport_closed: bool,
}

#[derive(Default)]
pub(super) struct AgentCapabilityProfile {
    pub(super) protocol: AcpNegotiatedCapabilities,
    pub(super) support: ConnectionCapabilities,
    pub(super) authentication: Vec<AcpAuthMethod>,
    pub(super) turn_surface_error: Option<ErrorInput>,
    installed: Option<Arc<crate::agent_connectors::ConnectorLaunchMaterial>>,
    delegation: Option<Arc<super::delegation::InitializedDelegation>>,
}

impl AgentCapabilityProfile {
    pub(super) fn initialize(config: &AcpLaunchConfig, result: &Value) -> Result<Self, ErrorInput> {
        let installed = if agents::integration_definition(&config.adapter_id)
            .is_some_and(|definition| definition.requires_managed_connector())
        {
            config
                .args
                .last()
                .map(PathBuf::from)
                .map(|entry| crate::agent_connectors::launch_material(&entry, &config.adapter_id))
                .transpose()?
                .flatten()
        } else {
            None
        };
        Ok(Self::from_handshake(
            config,
            result,
            installed.map(Arc::new),
            super::delegation::InitializedDelegation::probe(config).map(Arc::new),
        ))
    }

    pub(super) fn for_connection(
        self: &Arc<Self>,
        config: &AcpLaunchConfig,
        result: &Value,
    ) -> Arc<Self> {
        let current = Self::from_handshake(
            config,
            result,
            self.installed.clone(),
            self.delegation.clone(),
        );
        if current.protocol == self.protocol
            && current.support == self.support
            && current.authentication == self.authentication
        {
            Arc::clone(self)
        } else {
            Arc::new(current)
        }
    }

    fn from_handshake(
        config: &AcpLaunchConfig,
        result: &Value,
        installed: Option<Arc<crate::agent_connectors::ConnectorLaunchMaterial>>,
        delegation: Option<Arc<super::delegation::InitializedDelegation>>,
    ) -> Self {
        let definition = config.provider_definition();
        let mut support = ConnectionCapabilities::negotiate(result, definition);
        support.facts.insert(
            ConnectionCapability::Steering,
            steering_fact(
                config.provider,
                &config.adapter_id,
                result,
                installed.as_deref(),
            ),
        );
        if let Some(delegation) = &delegation {
            let source = "Agent initialization: selected executable isolation probe";
            let fact = match &delegation.error {
                Some(error) => CapabilityFact::failed(error.as_error().to_string(), source),
                None => CapabilityFact::supported(source),
            };
            support.record_probe(ConnectionCapability::ManagedDelegation, fact);
        }
        let turn_surface_error = definition
            .local
            .confirm_turn_surface_projection(support.agent_version.as_deref())
            .err();
        let source = "Adapter native tool policy projection contract";
        let tool_policy = if let Some(error) = &turn_surface_error {
            CapabilityFact::failed(error.as_error().to_string(), source)
        } else if definition.local.native_tool_policy_tracks_catalog() {
            CapabilityFact::supported(source)
        } else {
            CapabilityFact::unsupported("No native tool policy projection", source)
        };
        support.facts.insert(
            ConnectionCapability::NativeToolPolicyProjection,
            tool_policy,
        );
        Self {
            protocol: AcpNegotiatedCapabilities::from_initialize(result),
            support,
            authentication: AcpAuthMethod::from_initialize(result),
            turn_surface_error,
            installed,
            delegation,
        }
    }

    pub(super) fn require_delegation(
        &self,
        executable: &std::path::Path,
    ) -> Result<(), ErrorInput> {
        self.delegation
            .as_ref()
            .ok_or_else(|| {
                crate::agents::tool_rejection("This Agent does not support managed delegation")
            })?
            .require(executable)
    }
}

fn steering_fact(
    provider: providers::AcpProviderId,
    adapter: &str,
    result: &Value,
    installed: Option<&crate::agent_connectors::ConnectorLaunchMaterial>,
) -> CapabilityFact {
    let source = "ACP initialize and managed Connector Steering contract";
    match super::steering::negotiated_steering(provider, adapter, result, installed) {
        Ok(()) => CapabilityFact::supported(source),
        Err(reason) => CapabilityFact::unsupported(reason.to_string(), source),
    }
}

impl ConnectionCapabilities {
    pub(super) fn negotiate(result: &Value, provider: &providers::ProviderDefinition) -> Self {
        let actual = result
            .get("agentCapabilities")
            .cloned()
            .unwrap_or(Value::Null);
        let version = result.pointer("/agentInfo/version").and_then(Value::as_str);
        let mut matrix = Self {
            facts: ALL
                .iter()
                .map(|key| {
                    (
                        *key,
                        CapabilityFact::unknown(
                            "No applicable declaration or verified adapter contract",
                            "initialize",
                        ),
                    )
                })
                .collect(),
            actual_declaration: actual.clone(),
            agent_version: version.map(str::to_owned),
            target_declaration: provider.local.target_capability_declaration(),
            target_connector_version: provider.local.target_connector_version(),
            delivery_differences: Vec::new(),
            transport_closed: false,
        };
        let acp = AcpNegotiatedCapabilities::from_initialize(result);
        for (key, supported, source) in [
            (
                ConnectionCapability::SessionRestore,
                acp.restore.is_some(),
                "agentCapabilities.loadSession/sessionCapabilities.resume",
            ),
            (
                ConnectionCapability::SessionClose,
                acp.close_session,
                "agentCapabilities.sessionCapabilities.close",
            ),
            (
                ConnectionCapability::PromptImage,
                acp.prompt_image,
                "agentCapabilities.promptCapabilities.image",
            ),
        ] {
            matrix.facts.insert(
                key,
                if supported {
                    CapabilityFact::supported(source)
                } else {
                    CapabilityFact::unsupported(
                        "Optional ACP capability was not advertised",
                        source,
                    )
                },
            );
        }
        if acp.restore == Some(acp_contract::AcpSessionRestoreMethod::Load)
            && provider.local.supports_full_history_replay()
        {
            matrix.facts.insert(
                ConnectionCapability::FullHistoryReplay,
                CapabilityFact::supported("ACP session/load and adapter complete replay contract"),
            );
        }
        let idle = provider.local.idle_close_retention_reason();
        matrix.facts.insert(
            ConnectionCapability::IdleClose,
            match idle {
                None => {
                    CapabilityFact::supported("Adapter identity-preserving normal-close contract")
                }
                Some(reason) => CapabilityFact::unknown(reason, "Adapter normal-close contract"),
            },
        );
        matrix
            .facts
            .extend(provider.local.connection_capabilities(&actual, version));
        if !provider.local.managed_delegation_supported() {
            matrix.facts.insert(
                ConnectionCapability::ManagedDelegation,
                CapabilityFact::unsupported(
                    "Host adapter has no enforced managed delegation isolation contract",
                    "Host adapter managed delegation contract",
                ),
            );
        }
        for (key, supported) in [
            (
                ConnectionCapability::PaginatedHistory,
                native_history::paginated_supported(&actual),
            ),
            (
                ConnectionCapability::ExactTurnHistory,
                native_history::exact_turn_supported(&actual),
            ),
        ] {
            if supported {
                matrix.facts.insert(
                    key,
                    CapabilityFact::supported(
                        "initialize agentCapabilities._meta: sdable.com/history-read v1",
                    ),
                );
            }
        }
        for (key, target) in matrix.target_declaration.as_object().into_iter().flatten() {
            if actual.pointer("/_meta").and_then(|meta| meta.get(key)) != Some(target) {
                matrix.delivery_differences.push(format!(
                    "Current initialize declaration differs from repository target: {key}"
                ));
            }
        }
        if let Some(target) = &matrix.target_connector_version
            && version != Some(target.as_str())
        {
            matrix.delivery_differences.push(format!(
                "Current connector version {:?} differs from repository target {target}",
                version
            ));
        }
        matrix
    }

    pub(super) fn supports(&self, capability: ConnectionCapability) -> bool {
        self.facts
            .get(&capability)
            .is_some_and(|fact| fact.status == CapabilityStatus::Supported)
    }

    pub(super) fn can_observe(&self, capability: ConnectionCapability) -> bool {
        !self.transport_closed
            && !matches!(
                self.facts.get(&capability).map(|fact| fact.status),
                Some(CapabilityStatus::Unsupported | CapabilityStatus::Failed)
            )
    }

    pub(super) fn observe(&mut self, capability: ConnectionCapability, source: &str) -> bool {
        if !self.can_observe(capability) {
            return false;
        }
        if !self.supports(capability) {
            self.facts
                .insert(capability, CapabilityFact::supported(source));
        }
        true
    }

    pub(super) fn record_probe(
        &mut self,
        capability: ConnectionCapability,
        fact: CapabilityFact,
    ) -> bool {
        if (self.transport_closed && fact.status != CapabilityStatus::Failed)
            || self
                .facts
                .get(&capability)
                .is_some_and(|current| current.status == CapabilityStatus::Unsupported)
        {
            return false;
        }
        self.facts.insert(capability, fact);
        true
    }

    pub(super) fn transport_failed(&mut self, reason: &str) {
        self.transport_closed = true;
        for fact in self.facts.values_mut() {
            if fact.status == CapabilityStatus::Supported {
                *fact = CapabilityFact::failed(reason, fact.source.clone());
            }
        }
    }
}

pub(crate) fn image_input_eligibility(
    prompt_image: Option<CapabilityStatus>,
    model: &agents::AgentModelOption,
) -> agents::ImageInputEligibility {
    if !model.input_modalities.is_empty()
        && !model
            .input_modalities
            .iter()
            .any(|modality| modality == "image")
    {
        return agents::ImageInputEligibility::rejected(format!(
            "Model {} does not declare image input",
            model.id
        ));
    }
    match prompt_image {
        Some(CapabilityStatus::Supported) => agents::ImageInputEligibility::accepted(),
        Some(CapabilityStatus::Failed) => agents::ImageInputEligibility::rejected(
            "The current ACP connection failed while negotiating image input",
        ),
        Some(CapabilityStatus::Unsupported) => agents::ImageInputEligibility::rejected(
            "The current ACP connection does not advertise image input",
        ),
        Some(CapabilityStatus::Unknown) | None => agents::ImageInputEligibility::rejected(
            "The current ACP connection has not advertised image input",
        ),
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionCapabilitySnapshot {
    pub instance_id: String,
    pub session_id: String,
    pub capabilities: ConnectionCapabilities,
}

impl SessionController {
    pub(crate) fn initialized_agent_capabilities(
        &self,
        adapter: &str,
    ) -> Result<Option<ConnectionCapabilities>, ErrorInput> {
        Ok(self
            .runtime
            .owners
            .initialized_agent_capabilities(adapter)?
            .map(|profile| profile.support.clone()))
    }

    pub fn connection_capabilities(
        &self,
        adapter: &str,
    ) -> Result<Vec<ConnectionCapabilitySnapshot>, ErrorInput> {
        self.runtime.owners.connection_capabilities(adapter)
    }

    pub(crate) fn image_input_connection_status(
        &self,
        adapter: &str,
    ) -> Result<Option<CapabilityStatus>, ErrorInput> {
        match self.runtime.owners.current_prompt_image(adapter)? {
            Some(fact) => Ok(Some(fact.status)),
            None => Ok(self
                .runtime
                .owners
                .initialized_agent_capabilities(adapter)?
                .and_then(|profile| {
                    profile
                        .support
                        .facts
                        .get(&ConnectionCapability::PromptImage)
                        .map(|fact| fact.status)
                })),
        }
    }

    pub(crate) fn image_input_eligibility(
        &self,
        adapter: &str,
        model: Option<&agents::AgentModelOption>,
    ) -> Result<agents::ImageInputEligibility, ErrorInput> {
        let Some(model) = model else {
            return Ok(agents::ImageInputEligibility::rejected(
                "The selected model is not in the current catalog",
            ));
        };
        let status = self.image_input_connection_status(adapter)?;
        Ok(image_input_eligibility(status, model))
    }
}

pub(crate) fn admit_image_input(
    sessions: &SessionController,
    metadata: &agents::AgentMetadataCache,
    adapter: &str,
    model_id: &str,
    images: &[String],
) -> Result<(), ErrorInput> {
    if images.is_empty() {
        return Ok(());
    }
    let model = metadata
        .entries
        .get(adapter)
        .and_then(|entry| entry.models.iter().find(|model| model.id == model_id));
    let eligibility = sessions.image_input_eligibility(adapter, model)?;
    if eligibility.accepted {
        return Ok(());
    }
    Err(ErrorInput::message(eligibility.reason.unwrap_or_else(
        || "Image input is not available for the selected model".to_string(),
    )))
}

impl AcpServer {
    pub(super) fn supports_capability(
        &self,
        capability: ConnectionCapability,
    ) -> Result<bool, ErrorInput> {
        Ok(self.initialized_capabilities.support.supports(capability))
    }
}

#[cfg(test)]
mod tests;
