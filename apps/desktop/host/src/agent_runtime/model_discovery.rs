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

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn discover_provider_model_parameters_with_budget(
        &self,
        entry: &agents::AgentMetadataEntry,
        custom: Option<&agents::CustomAgentDefinition>,
        node: Option<&Path>,
        _connector: Option<&Path>,
        _api_key: Option<&str>,
        current_dir: &Path,
        model: &str,
        name: String,
        description: Option<String>,
        is_default: bool,
        budget: agents::ModelDiscoveryBudget,
    ) -> Result<agents::AgentModelOption, ErrorInput> {
        let provider = if custom.is_some() {
            Some(AcpProviderId::Custom)
        } else {
            provider_capabilities::adapter_provider(&entry.adapter)
        }
        .ok_or_else(|| {
            ErrorInput::message(format!("{} has no standalone model query", entry.adapter))
        })?;
        match provider {
            AcpProviderId::Cursor => self.read_cursor_model_parameters_with_budget(
                node,
                &entry.executable_path,
                current_dir,
                model,
                name,
                description,
                is_default,
                budget,
            ),
            _ => Err(ErrorInput::message(format!(
                "{} does not expose on-demand model parameters",
                entry.adapter
            ))),
        }
    }
}
