use super::*;
use crate::agent_runtime::acp_contract::{ProviderModelSelection, SharedProviderExtensions};

// Cursor is registered as an OfficialSdk Provider. The identity remains only so
// the generic Provider map is exhaustive; no ACP launch or session path may use it.
pub(super) static CURSOR: ProviderDefinition = ProviderDefinition {
    output: OutputMode::CursorSdk,
    acp: &CURSOR_PROVIDER,
    shared: SharedProviderExtensions {
        model_selection: ProviderModelSelection::None,
        reasoning_config_id: None,
        service_tier_config_id: None,
        model_parameters_from_session: false,
        session_title_meta_key: None,
        permission_mapping: None,
    },
    local: &CURSOR_PROVIDER,
};

static CURSOR_PROVIDER: CursorProvider = CursorProvider;
pub(super) struct CursorProvider;

impl AcpProviderDefinition for CursorProvider {
    fn expected_agent_name(&self) -> Option<&'static str> {
        None
    }
}

impl model_discovery::ProviderModelDiscovery for CursorProvider {}

impl ProviderLocalHooks for CursorProvider {
    fn launch_config(
        &self,
        _material: &ProviderLaunchMaterial<'_>,
    ) -> Result<Option<super::super::acp_host::AcpLaunchConfig>, ErrorInput> {
        Err("Cursor uses the local official SDK, not an ACP runtime".into())
    }

    fn replayed_user_frame(
        &self,
        blocks: &[Value],
        content: String,
        images: Vec<String>,
        image_offsets: &[usize],
    ) -> Option<super::super::sdable_frame::ReplayedUserFrame> {
        super::super::sdable_frame::decode_replayed_user_frame(
            blocks,
            content,
            images,
            image_offsets,
        )
    }

    fn uses_node_runtime(&self) -> bool {
        true
    }
}
