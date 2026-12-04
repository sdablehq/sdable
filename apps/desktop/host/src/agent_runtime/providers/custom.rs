use super::*;
use crate::agents;
use std::{collections::BTreeMap, ffi::OsString};

static CUSTOM_PROVIDER: CustomProvider = CustomProvider;
pub(super) static CUSTOM: ProviderDefinition = ProviderDefinition {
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
