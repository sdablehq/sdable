use super::{
    claude::ClaudeProvider, codex::CodexProvider, cursor::CursorProvider, custom::CustomProvider,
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
    }

    fn verify_access(&self, config: AcpLaunchConfig) -> Result<(), ErrorInput> {
        let server = AcpServer::start_discovery(
            &config,
            config.default_model.as_str(),
            agents::AgentPermissionMode::RequestApproval,
            self.budget,
            &self.sessions.runtime.owners,
        )?;
        server.verify_catalog_access(self.cwd())
    }
}

pub(in crate::agent_runtime) trait ProviderModelDiscovery {
    fn discover_models(
        &self,
        context: &ModelDiscoveryContext<'_>,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        context.standalone()
    }

    fn verify_native_catalog_access(
        &self,
        _context: &ModelDiscoveryContext<'_>,
    ) -> Result<(), ErrorInput> {
        Err(ErrorInput::message(
            "unsupported native catalog access check",
        ))
    }
}

impl ProviderModelDiscovery for CodexProvider {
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
        let mut config = codex_acp_launch_config(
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
        context.sessions.discover_claude_models_with_budget(
            context
                .node
                .ok_or("Claude model discovery requires a configured Node executable")?,
            connector,
            &context.entry.executable_path,
            context.cwd(),
            context.api_key,
            context.budget,
        )
    }
}

impl ProviderModelDiscovery for CursorProvider {
    fn discover_models(
        &self,
        context: &ModelDiscoveryContext<'_>,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        context.sessions.discover_cursor_models_with_budget(
            context.node,
            &context.entry.executable_path,
            context.cwd(),
            context.budget,
        )
    }
}

impl ProviderModelDiscovery for CustomProvider {
    fn discover_models(
        &self,
        context: &ModelDiscoveryContext<'_>,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        context.sessions.discover_custom_models_with_budget(
            context
                .custom
                .ok_or("Custom Agent definition is unavailable")?,
            &context.entry.executable_path,
            context.node,
            context.budget,
        )
    }
}

#[cfg(all(test, unix))]
mod tests;
