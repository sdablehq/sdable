use super::providers::model_discovery::ModelDiscoveryContext;
use super::*;

impl SessionController {
    pub(crate) fn discover_provider_models_with_budget(
        &self,
        entry: &agents::AgentMetadataEntry,
        custom: Option<&agents::CustomAgentDefinition>,
        node: Option<&Path>,
        connector: Option<&Path>,
        api_key: Option<&str>,
        budget: agents::ModelDiscoveryBudget,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        let provider = if custom.is_some() {
            Some(AcpProviderId::Custom)
        } else {
            provider_capabilities::adapter_provider(&entry.adapter)
        }
        .ok_or_else(|| {
            ErrorInput::message(format!("{} has no standalone model query", entry.adapter))
        })?;
        provider_definition(provider)
            .local
            .discover_models(&ModelDiscoveryContext {
                sessions: self,
                entry,
                custom,
                node,
                connector,
                api_key,
                budget,
            })
    }
}
