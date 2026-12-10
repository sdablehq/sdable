use super::*;
use crate::agent_runtime::acp_profiles::direct_acp_launch_config;

static OPENCODE_PROVIDER: OpenCodeProvider = OpenCodeProvider;
pub(super) static OPENCODE: ProviderDefinition = ProviderDefinition {
    acp: &OPENCODE_PROVIDER,
    shared: SharedProviderExtensions {
        model_selection: ProviderModelSelection::SessionConfig("model"),
        reasoning_config_id: Some("thought_level"),
        model_parameters_from_session: false,
        service_tier_config_id: None,
        session_title_meta_key: Some("sessionTitle"),
        permission_mapping: Some(&OPENCODE_PROVIDER),
    },
    local: &OPENCODE_PROVIDER,
};
pub(super) struct OpenCodeProvider;

impl AcpProviderDefinition for OpenCodeProvider {
    fn expected_agent_name(&self) -> Option<&'static str> {
        Some("OpenCode")
    }
}

impl ProviderLocalHooks for OpenCodeProvider {
    fn launch_config(
        &self,
        material: &ProviderLaunchMaterial<'_>,
    ) -> Result<Option<super::super::acp_host::AcpLaunchConfig>, ErrorInput> {
        Ok(Some(direct_acp_launch_config(
            "opencode",
            "OpenCode",
            AcpProviderId::OpenCode,
            material.node,
            material.executable,
            material.mcp_host_script,
        )))
    }
    fn supplement_delivery(&self) -> SupplementDelivery {
        SupplementDelivery::AssistantBlock
    }
    fn idle_close_retention_reason(&self) -> Option<&'static str> {
        None
    }

    fn supports_full_history_replay(&self) -> bool {
        true
    }

    fn default_reasoning_effort(
        &self,
        option: &Value,
        model_was_set: bool,
    ) -> Result<Value, ErrorInput> {
        if !model_was_set {
            return Err("OpenCode effort default requires a confirmed model reset".into());
        }
        option
            .get("currentValue")
            .cloned()
            .ok_or_else(|| "OpenCode model reset omitted its effort value".into())
    }
}

impl ProviderPermissionMapping for OpenCodeProvider {
    fn supports(&self, mode: crate::agents::AgentPermissionMode) -> bool {
        mode == crate::agents::AgentPermissionMode::RequestApproval
    }
    fn uses_session_mode(&self) -> bool {
        false
    }
    fn session_mode_config_id(&self) -> &'static str {
        "mode"
    }
    fn session_mode(&self, _mode: crate::agents::AgentPermissionMode) -> Option<&'static str> {
        None
    }
    fn launch_environment(
        &self,
        _mode: crate::agents::AgentPermissionMode,
    ) -> std::collections::BTreeMap<String, std::ffi::OsString> {
        std::collections::BTreeMap::new()
    }
}
