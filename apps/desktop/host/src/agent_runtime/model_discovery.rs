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
        if custom.is_none() && entry.adapter == "cursor" {
            let node = node.ok_or_else(|| {
                ErrorInput::message(
                    "Cursor SDK model discovery requires the configured Node runtime",
                )
            })?;
            let cwd = entry.executable_path.parent().unwrap_or(Path::new("."));
            return cursor_sdk::read_catalog(node, &entry.executable_path, cwd, budget);
        }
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
        _current_dir: &Path,
        model: &str,
        name: String,
        description: Option<String>,
        is_default: bool,
        budget: agents::ModelDiscoveryBudget,
    ) -> Result<(agents::AgentModelOption, bool), ErrorInput> {
        if custom.is_none() && entry.adapter == "cursor" {
            let node = node.ok_or_else(|| {
                ErrorInput::message(
                    "Cursor SDK model discovery requires the configured Node runtime",
                )
            })?;
            let options =
                cursor_sdk::read_catalog(node, &entry.executable_path, _current_dir, budget)?;
            return Ok((
                cursor_sdk::select_model_parameters(options, model, name, description, is_default)?,
                false,
            ));
        }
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
            .discover_model_parameters(
                &ModelDiscoveryContext {
                    sessions: self,
                    entry,
                    custom,
                    node,
                    connector: _connector,
                    api_key: _api_key,
                    budget,
                },
                model,
                name,
                description,
                is_default,
            )
    }
}
