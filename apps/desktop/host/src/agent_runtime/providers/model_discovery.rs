use super::{
    claude::ClaudeProvider, codex::CodexProvider, custom::CustomProvider,
    opencode::OpenCodeProvider,
};
use crate::agent_runtime::*;

pub(in crate::agent_runtime) struct ModelDiscoveryContext<'a> {
    pub sessions: &'a SessionController,
    pub entry: &'a agents::AgentMetadataEntry,
    pub custom: Option<&'a agents::CustomAgentDefinition>,
    pub node: Option<&'a Path>,
    pub connector: Option<&'a Path>,
    pub api_key: Option<&'a str>,
    pub budget: agents::ModelDiscoveryBudget,
}

impl ModelDiscoveryContext<'_> {
    fn cwd(&self) -> &Path {
        self.entry
            .executable_path
            .parent()
            .unwrap_or(Path::new("."))
    }

    fn standalone(&self) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        agents::discover_models_with_metadata(
            &self.entry.adapter,
            &self.entry.executable_path,
            self.node,
            Some(self.entry),
            Some(self.cwd()),
            self.budget,
        )
        .and_then(|models| {
            if models.is_empty() {
                Err(ErrorInput::message(
                    "Provider returned an empty model catalog",
                ))
            } else {
                Ok(models)
            }
        })
        .map_err(Self::catalog_error)
    }

    fn verify_access(&self, config: AcpLaunchConfig) -> Result<(), ErrorInput> {
        let server = AcpServer::start_discovery(
            &config,
            config.default_model.as_str(),
            agents::AgentPermissionMode::RequestApproval,
            self.budget,
            &self.sessions.runtime.owners,
        )
        .map_err(Self::access_error)?;
        server
            .verify_catalog_access(self.cwd())
            .map_err(Self::access_error)
    }

    fn access_error(input: ErrorInput) -> ErrorInput {
        let Some(error) = input.find_source::<sdable_core::error::ScopedError>() else {
            return input;
        };
        if !matches!(
            error.context["acp"]["method"].as_str(),
            Some("initialize" | "session/new" | "session/set_config_option")
        ) {
            return input;
        }
        Self::catalog_error(input)
    }

    pub(in crate::agent_runtime) fn catalog_error(input: ErrorInput) -> ErrorInput {
        model_discovery_error(input, "protocol")
    }
}

pub(in crate::agent_runtime) struct DraftModelParameters {
    pub provider_session_id: Option<String>,
    pub option: agents::AgentModelOption,
    pub read_only: bool,
}

pub(in crate::agent_runtime) trait ProviderModelDiscovery {
    fn discover_models(
        &self,
        context: &ModelDiscoveryContext<'_>,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        context.standalone()
    }

    fn catalog_models(
        &self,
        server: &AcpServer,
        session_id: &str,
        session: acp_catalog::CatalogSession,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        server.discover_models_from_session(session_id, session)
    }

    fn discover_model_parameters(
        &self,
        context: &ModelDiscoveryContext<'_>,
        _model: &str,
        _name: String,
        _description: Option<String>,
        _is_default: bool,
    ) -> Result<(agents::AgentModelOption, bool), ErrorInput> {
        Err(ErrorInput::message(format!(
            "{} does not expose on-demand model parameters",
            context.entry.adapter
        )))
    }

    fn verify_native_catalog_access(
        &self,
        _context: &ModelDiscoveryContext<'_>,
    ) -> Result<(), ErrorInput> {
        Err(ErrorInput::message(
            "unsupported native catalog access check",
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn read_draft_model_parameters(
        &self,
        server: &AcpServer,
        existing_session: Option<&str>,
        cwd: &Path,
        writable_roots: &[PathBuf],
        mcp_launcher: Option<&AcpMcpLauncher>,
        bridge: Option<&AcpMcpBridge>,
        _default_model: &str,
        model: &str,
        name: String,
        description: Option<String>,
        is_default: bool,
    ) -> Result<DraftModelParameters, ErrorInput> {
        let (provider_session_id, opened) = match existing_session {
            Some(existing) => {
                server.configure_session(existing, model, None, None)?;
                (existing.to_string(), false)
            }
            None => {
                let opened = server.new_session(
                    cwd,
                    model,
                    None,
                    None,
                    None,
                    writable_roots,
                    mcp_launcher,
                    bridge,
                    &mut |_, _| Ok(()),
                )?;
                (opened, true)
            }
        };
        let configuration = server.session_configuration(&provider_session_id)?;
        Ok(DraftModelParameters {
            provider_session_id: opened.then(|| provider_session_id.clone()),
            option: server.model_option_from_session_configuration(
                model,
                name,
                description,
                is_default,
                &configuration,
            ),
            read_only: false,
        })
    }
}

impl ProviderModelDiscovery for CodexProvider {
    fn discover_models(
        &self,
        context: &ModelDiscoveryContext<'_>,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        self.verify_native_catalog_access(context)?;
        agents::list_codex_models_for_auth(
            &context.entry.executable_path,
            context.node,
            context.budget,
            context.api_key,
        )
        .and_then(|models| {
            if models.is_empty() {
                Err(ErrorInput::message(
                    "Provider returned an empty model catalog",
                ))
            } else {
                Ok(models)
            }
        })
        .map_err(ModelDiscoveryContext::catalog_error)
    }

    fn verify_native_catalog_access(
        &self,
        context: &ModelDiscoveryContext<'_>,
    ) -> Result<(), ErrorInput> {
        let mut config = super::codex::codex_acp_launch_config(
            context.node.ok_or("Codex ACP discovery requires Node")?,
            context
                .connector
                .ok_or("Codex ACP connector is unavailable")?,
            &context.entry.executable_path,
            &context.cwd().join("unused-sdable-mcp-host.mjs"),
            context.api_key,
        );
        config.args = vec![
            context
                .connector
                .expect("validated connector")
                .as_os_str()
                .to_owned(),
        ];
        context.verify_access(config)
    }
}

impl ProviderModelDiscovery for OpenCodeProvider {
    fn discover_models(
        &self,
        context: &ModelDiscoveryContext<'_>,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        self.verify_native_catalog_access(context)?;
        context.standalone()
    }

    fn verify_native_catalog_access(
        &self,
        context: &ModelDiscoveryContext<'_>,
    ) -> Result<(), ErrorInput> {
        context.verify_access(direct_acp_launch_config(
            "opencode",
            "OpenCode",
            AcpProviderId::OpenCode,
            context.node,
            &context.entry.executable_path,
            &context.cwd().join("unused-sdable-mcp-host.mjs"),
        ))
    }
}

impl ProviderModelDiscovery for ClaudeProvider {
    fn discover_models(
        &self,
        context: &ModelDiscoveryContext<'_>,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        let connector = context
            .connector
            .ok_or("Claude ACP connector is unavailable")?;
        context
            .sessions
            .discover_claude_models_with_budget(
                context
                    .node
                    .ok_or("Claude model discovery requires a configured Node executable")?,
                connector,
                &context.entry.executable_path,
                context.cwd(),
                context.api_key,
                context.budget,
            )
            .map_err(ModelDiscoveryContext::access_error)
    }
}

impl ProviderModelDiscovery for CustomProvider {
    fn discover_models(
        &self,
        context: &ModelDiscoveryContext<'_>,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        context
            .sessions
            .discover_custom_models_with_budget(
                context
                    .custom
                    .ok_or("Custom Agent definition is unavailable")?,
                &context.entry.executable_path,
                context.node,
                context.budget,
            )
            .map_err(ModelDiscoveryContext::access_error)
    }
}

#[cfg(all(test, unix))]
mod tests;
