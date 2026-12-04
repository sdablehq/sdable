use super::*;

static CURSOR_PROVIDER: CursorProvider = CursorProvider;
pub(super) static CURSOR: ProviderDefinition = ProviderDefinition {
    acp: &CURSOR_PROVIDER,
    shared: SharedProviderExtensions {
        model_selection: ProviderModelSelection::SessionConfig("model"),
        reasoning_config_id: None,
        service_tier_config_id: None,
        model_parameters_from_session: true,
        session_title_meta_key: Some("sessionTitle"),
        permission_mapping: Some(&CURSOR_PROVIDER),
    },
    local: &CURSOR_PROVIDER,
};
pub(super) struct CursorProvider;

impl AcpProviderDefinition for CursorProvider {
    fn expected_agent_name(&self) -> Option<&'static str> {
        None
    }

    fn client_capabilities(&self) -> Value {
        let mut capabilities = super::base_client_capabilities();
        capabilities["_meta"]["parameterizedModelPicker"] = serde_json::json!(true);
        capabilities
    }
}

impl ProviderLocalHooks for CursorProvider {
    fn supplement_delivery(&self) -> SupplementDelivery {
        SupplementDelivery::SdableFrame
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
    fn idle_close_retention_reason(&self) -> Option<&'static str> {
        if cfg!(unix) {
            None
        } else {
            Some("Cursor normal close is not supported on this platform")
        }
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
            return Err("Cursor effort default requires a confirmed model reset".into());
        }
        option
            .get("currentValue")
            .cloned()
            .ok_or_else(|| "Cursor model reset omitted its effort value".into())
    }

    fn required_authentication(&self) -> Option<&'static str> {
        Some("cursor_login")
    }

    #[cfg(unix)]
    fn request_connection_close(&self, child: &std::process::Child) -> Result<(), ErrorInput> {
        if unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) } != 0 {
            return Err(ErrorInput::source(std::io::Error::last_os_error())
                .context("Could not notify Cursor ACP to close"));
        }
        Ok(())
    }

    #[cfg(unix)]
    fn expected_connection_close(&self, status: std::process::ExitStatus) -> bool {
        use std::os::unix::process::ExitStatusExt;
        status.signal() == Some(libc::SIGTERM) || status.code() == Some(128 + libc::SIGTERM)
    }
}

impl ProviderPermissionMapping for CursorProvider {
    fn supports(&self, mode: crate::agents::AgentPermissionMode) -> bool {
        mode != crate::agents::AgentPermissionMode::ApproveForMe
    }
    fn uses_session_mode(&self) -> bool {
        true
    }
    fn session_mode_config_id(&self) -> &'static str {
        "mode"
    }
    fn session_mode(&self, mode: crate::agents::AgentPermissionMode) -> Option<&'static str> {
        self.supports(mode).then_some("agent")
    }
    fn launch_environment(
        &self,
        _mode: crate::agents::AgentPermissionMode,
    ) -> std::collections::BTreeMap<String, std::ffi::OsString> {
        std::collections::BTreeMap::new()
    }
}

#[cfg(all(test, target_os = "macos"))]
mod closing_tests;

#[cfg(all(test, target_os = "macos"))]
#[path = "../../../../../../quality/cases/rust/desktop/agent_runtime/cursor_close_live_tests.rs"]
mod live_tests;
