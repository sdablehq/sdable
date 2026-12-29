use super::*;
use crate::agents;
use std::{collections::BTreeMap, ffi::OsString};

static CUSTOM_PROVIDER: CustomProvider = CustomProvider;
pub(super) static CUSTOM: ProviderDefinition = ProviderDefinition {
    output: OutputMode::Prompt,
    acp: &CUSTOM_PROVIDER,
    shared: SharedProviderExtensions {
        model_selection: ProviderModelSelection::SessionConfig("model"),
        reasoning_config_id: None,
        model_parameters_from_session: false,
        service_tier_config_id: None,
        session_title_meta_key: Some("sessionTitle"),
        permission_mapping: Some(&CUSTOM_PROVIDER),
    },
    local: &CUSTOM_PROVIDER,
};
pub(super) struct CustomProvider;

impl AcpProviderDefinition for CustomProvider {
    fn expected_agent_name(&self) -> Option<&'static str> {
        None
    }
}

impl ProviderPermissionMapping for CustomProvider {
    fn supports(&self, mode: agents::AgentPermissionMode) -> bool {
        mode == agents::AgentPermissionMode::RequestApproval
    }

    fn uses_session_mode(&self) -> bool {
        false
    }

    fn session_mode_config_id(&self) -> &'static str {
        "mode"
    }

    fn session_mode(&self, _mode: agents::AgentPermissionMode) -> Option<&'static str> {
        None
    }

    fn launch_environment(&self, _mode: agents::AgentPermissionMode) -> BTreeMap<String, OsString> {
        BTreeMap::new()
    }
}

impl ProviderLocalHooks for CustomProvider {
    fn idle_close_retention_reason(&self) -> Option<&'static str> {
        Some("Custom Provider has no verified identity-preserving normal-close contract")
    }
}

impl super::super::SessionController {
    pub(crate) fn discover_custom_models_with_budget(
        &self,
        custom: &agents::CustomAgentDefinition,
        executable: &std::path::Path,
        node: Option<&std::path::Path>,
        budget: agents::ModelDiscoveryBudget,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        let current_dir = executable.parent().unwrap_or(std::path::Path::new("."));
        let config = super::super::acp_profiles::custom_acp_launch_config(
            &custom.id,
            &custom.name,
            executable,
            &custom.args,
            &custom.env,
            node,
            &current_dir.join("unused-sdable-mcp-host.mjs"),
        );
        self.discover_acp_models_with_budget(
            &config,
            current_dir,
            agents::AgentPermissionMode::RequestApproval,
            budget,
        )
    }
}
