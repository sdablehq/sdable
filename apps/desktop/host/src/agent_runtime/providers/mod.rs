use sdable_core::error::ErrorInput;
mod claude;
mod claude_native_observation;
mod claude_residue;
mod claude_tools;
mod codex;
mod codex_context_observation;
mod codex_delegation;
pub(super) mod codex_mcp;
pub(super) mod codex_native_facts;
mod codex_residue;
mod codex_session_access;
mod codex_user_history;
mod context_compaction;
mod cursor;
mod custom;
mod instruction_hook;
mod internal_retry;
pub(super) mod model_discovery;
pub(super) mod native_boundary;
mod opencode;

pub(in crate::agent_runtime) use claude::claude_acp_launch_config;
pub(in crate::agent_runtime) use codex::codex_acp_launch_config;

use super::acp_contract::{
    ProviderModelSelection, ProviderPermissionMapping, SharedProviderExtensions,
};
use super::connection_capabilities::{ConnectionCapabilities, ConnectionCapability};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AcpProviderId {
    Codex,
    Claude,
    Cursor,
    OpenCode,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SupplementDelivery {
    Meta,
    AssistantBlock,
    SdableFrame,
    Unsupported,
}

pub(super) struct ProviderLaunchMaterial<'a> {
    pub node: Option<&'a std::path::Path>,
    pub executable: &'a std::path::Path,
    pub script: Option<&'a std::path::Path>,
    pub mcp_host_script: &'a std::path::Path,
    pub api_key: Option<&'a str>,
    pub sessions_root: &'a std::path::Path,
}

pub(super) struct WarmupResidue {
    pub home: std::path::PathBuf,
    pub global_config: Option<std::path::PathBuf>,
}

pub(super) trait AcpProviderDefinition: Sync {
    fn expected_agent_name(&self) -> Option<&'static str>;

    fn accepts_agent_name(&self, name: Option<&str>) -> bool {
        self.expected_agent_name()
            .is_none_or(|expected| name == Some(expected))
    }

    fn client_capabilities(&self) -> Value {
        base_client_capabilities()
    }
}

pub(super) trait ProviderLocalHooks: Sync + model_discovery::ProviderModelDiscovery {
    fn launch_config(
        &self,
        _material: &ProviderLaunchMaterial<'_>,
    ) -> Result<Option<super::acp_host::AcpLaunchConfig>, ErrorInput> {
        Ok(None)
    }
    fn uses_node_runtime(&self) -> bool {
        false
    }
    fn warmup_supported(&self) -> bool {
        false
    }
    fn warmup_residue(
        &self,
        _config: &super::acp_host::AcpLaunchConfig,
    ) -> Result<WarmupResidue, ErrorInput> {
        Err("Provider has no warmup residue verifier".into())
    }
    fn verify_warmup_residue(
        &self,
        _home: &std::path::Path,
        _global_config: Option<&std::path::Path>,
        _provider_session_id: &str,
    ) -> Result<(), ErrorInput> {
        Err("Provider has no warmup residue verifier".into())
    }
    fn supplement_delivery(&self) -> SupplementDelivery {
        SupplementDelivery::Unsupported
    }
    fn native_facts(
        &self,
        _update: &Value,
    ) -> Result<Option<super::native_facts::NativeFacts>, ErrorInput> {
        Ok(None)
    }
    fn begin_native_observation(
        &self,
        _capabilities: &ConnectionCapabilities,
        _session_id: &str,
        _request_id: &str,
    ) -> Option<Box<dyn ProviderNativeObservation>> {
        None
    }
    fn expand_replayed_user_text(
        &self,
        text: String,
        images: Vec<String>,
        image_offsets: &[usize],
    ) -> (String, Vec<String>, Vec<usize>) {
        (text, images, image_offsets.to_vec())
    }
    fn replayed_user_frame(
        &self,
        _blocks: &[Value],
        _content: String,
        _images: Vec<String>,
        _image_offsets: &[usize],
    ) -> Option<super::sdable_frame::ReplayedUserFrame> {
        None
    }
    fn tool_metadata<'a>(&self, update: &'a Value) -> (Option<&'a Value>, Option<&'a Value>) {
        (update.get("name"), None)
    }
    fn mcp_tool_identity<'a>(&self, _update: &'a Value) -> Option<(&'a str, &'a str)> {
        None
    }
    fn mcp_approval(&self, _request: &Value) -> bool {
        false
    }
    fn permission_options(
        &self,
        _request: &crate::agents::AgentPermissionRequest,
    ) -> Option<Value> {
        None
    }
    fn normalize_permission_options(&self, _options: &mut [crate::agents::AgentPermissionOption]) {}
    fn permission_presentation(
        &self,
        _request: &crate::agents::AgentPermissionRequest,
    ) -> Option<Value> {
        None
    }
    fn permission_tool_identity<'a>(
        &self,
        request: &'a crate::agents::AgentPermissionRequest,
    ) -> Option<&'a str> {
        let _ = request;
        None
    }
    fn notification_session_id<'a>(
        &self,
        _method: &str,
        _notification: &'a Value,
    ) -> Option<&'a str> {
        None
    }
    fn elicitation_supported(&self, _client_capabilities: &Value) -> bool {
        false
    }
    fn connection_capabilities(
        &self,
        _capabilities: &Value,
        _agent_version: Option<&str>,
    ) -> Vec<(
        super::connection_capabilities::ConnectionCapability,
        super::connection_capabilities::CapabilityFact,
    )> {
        Vec::new()
    }
    fn target_capability_declaration(&self) -> Value {
        Value::Null
    }
    fn target_connector_version(&self) -> Option<String> {
        None
    }
    fn idle_close_retention_reason(&self) -> Option<&'static str> {
        Some("Provider has no verified identity-preserving normal-close contract")
    }
    fn session_access_block_reason(
        &self,
        _method: &str,
        _error: &crate::agents::RpcResponseError,
    ) -> Option<crate::agents::AgentSessionAccessReason> {
        None
    }

    fn configure_capability_initialization(
        &self,
        _command: &mut std::process::Command,
        _initialized: Option<&super::connection_capabilities::ConnectionCapabilities>,
    ) {
    }
    fn augment_client_capabilities(&self, _capabilities: &mut Value) {}
    fn augment_new_session_meta(&self, _metadata: &mut Value) {}
    fn project_turn_surface(
        &self,
        _metadata: &mut Value,
        _surface: Option<&super::capabilities::TurnSurface>,
    ) -> Result<(), ErrorInput> {
        Ok(())
    }
    fn confirm_turn_surface_projection(
        &self,
        _agent_version: Option<&str>,
    ) -> Result<(), ErrorInput> {
        Ok(())
    }
    fn native_tool_policy_tracks_catalog(&self) -> bool {
        false
    }
    fn supports_full_history_replay(&self) -> bool {
        false
    }
    fn tool_invocation_meta<'a>(&self, _update: &'a Value) -> Option<&'a Value> {
        None
    }
    fn completes_with_explicit_items(&self) -> bool {
        false
    }
    fn restore_method(
        &self,
        protocol: super::acp_contract::AcpNegotiatedCapabilities,
    ) -> Option<super::acp_contract::AcpSessionRestoreMethod> {
        protocol.restore
    }
    fn instruction_hook_outcome_unknown(&self, _error: &ErrorInput) -> bool {
        false
    }
    fn observe_native_tool_update(&self, _update: &Value) -> Option<(String, Value)> {
        None
    }
    fn apply_observed_native_tool(
        &self,
        _observed: &Value,
        _request: &mut crate::agents::AgentPermissionRequest,
    ) -> bool {
        false
    }
    fn verified_replayed_input_identity(&self) -> bool {
        false
    }
    fn marks_unverified_replayed_position(&self) -> bool {
        true
    }
    fn delivery_steering(
        &self,
        _server: &super::acp_transport::AcpServer,
        _session_id: &str,
        _prompt: Value,
        _meta: Value,
    ) -> Result<super::steering::SteeringResult, ErrorInput> {
        Err("The Agent integration has no verified Steering delivery".into())
    }
    fn await_steering_output(
        &self,
        _server: &super::acp_transport::AcpServer,
        _session_id: &str,
    ) -> Result<(), ErrorInput> {
        Err("The Agent integration has no verified Steering output barrier".into())
    }
    fn release_steering_boundary(
        &self,
        _server: &super::acp_transport::AcpServer,
        _session_id: &str,
        _boundary_id: &str,
        _accepted: bool,
    ) -> Result<(), ErrorInput> {
        Err("The Agent integration has no verified Steering boundary release".into())
    }
    fn intercept_native_message(
        &self,
        _server: &super::acp_transport::AcpServer,
        _value: &Value,
    ) -> Result<bool, ErrorInput> {
        Ok(false)
    }
    fn has_unbounded_request_wait(&self, _method: &str) -> bool {
        false
    }
    fn default_reasoning_effort(
        &self,
        _option: &Value,
        _model_was_set: bool,
    ) -> Result<Value, ErrorInput> {
        Err("Provider did not declare a reasoning effort reset contract".into())
    }
    fn begin_turn_observation(
        &self,
        _capabilities: &ConnectionCapabilities,
        _provider_session_id: &str,
        _request_id: &str,
    ) -> Option<Box<dyn ProviderTurnObservation>> {
        None
    }

    fn begin_retry_observation(
        &self,
        _capabilities: &ConnectionCapabilities,
        _provider_session_id: &str,
    ) -> Option<Box<dyn ProviderRetryObservation>> {
        None
    }

    fn terminal_failure_from_response(&self, _result: &Value) -> Option<ErrorInput> {
        None
    }

    fn validate_permission_request(
        &self,
        _request: &crate::agents::AgentPermissionRequest,
    ) -> Result<(), ErrorInput> {
        Ok(())
    }
    fn request_connection_close(&self, _child: &std::process::Child) -> Result<(), ErrorInput> {
        Ok(())
    }
    fn expected_connection_close(&self, _status: std::process::ExitStatus) -> bool {
        false
    }
    fn required_authentication(&self) -> Option<&'static str> {
        None
    }
    fn message_phase(
        &self,
        _update: &Value,
    ) -> Result<Option<sdable_core::session::SessionMessagePhase>, ErrorInput> {
        Ok(None)
    }
    fn tool_activity_kind(
        &self,
        _update: &Value,
    ) -> Option<sdable_core::session::SessionActivityKind> {
        None
    }
    fn reasoning_channel(
        &self,
        _update: &Value,
    ) -> Result<Option<super::acp_updates::reasoning_channel::ReasoningChannel>, ErrorInput> {
        Ok(None)
    }
    fn supports_durable_correction(&self) -> bool {
        false
    }
    fn managed_delegation_supported(&self) -> bool {
        false
    }
    fn validate_managed_delegation_runtime<'a>(
        &'a self,
        _executable: &'a std::path::Path,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), ErrorInput>> + Send + 'a>>
    {
        Box::pin(async {
            Err("This Agent runtime cannot enforce managed subagent isolation".into())
        })
    }
}

pub(super) trait ProviderNativeObservation: Send {
    fn prompt_meta(&self) -> Value;
    fn apply(
        &mut self,
        snapshot: &mut crate::agents::AgentTurnSnapshot,
        notification: &Value,
        capabilities: &mut super::connection_capabilities::ConnectionCapabilities,
    ) -> Result<bool, ErrorInput>;
}

pub(super) trait ProviderTurnObservation: Send {
    fn prompt_meta(&self) -> Value;
    fn apply(
        &mut self,
        snapshot: &mut crate::agents::AgentTurnSnapshot,
        notification: &Value,
    ) -> Result<bool, ErrorInput>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum ProviderObservationChange {
    #[default]
    Unchanged,
    Control,
    Visible,
}

pub(super) trait ProviderRetryObservation: Send {
    fn apply(
        &mut self,
        snapshot: &mut crate::agents::AgentTurnSnapshot,
        notification: &Value,
    ) -> ProviderObservationChange;
}

pub(super) struct ProviderDefinition {
    pub(super) acp: &'static dyn AcpProviderDefinition,
    pub(super) shared: SharedProviderExtensions,
    pub(super) local: &'static dyn ProviderLocalHooks,
}

pub(super) fn provider_definition(provider: AcpProviderId) -> &'static ProviderDefinition {
    match provider {
        AcpProviderId::Codex => &codex::CODEX,
        AcpProviderId::Claude => &claude::CLAUDE,
        AcpProviderId::Cursor => &cursor::CURSOR,
        AcpProviderId::OpenCode => &opencode::OPENCODE,
        AcpProviderId::Custom => &custom::CUSTOM,
    }
}

pub(super) fn base_client_capabilities() -> Value {
    serde_json::json!({
        "fs": { "readTextFile": false, "writeTextFile": false },
        "terminal": false,
        "session": { "configOptions": { "boolean": {} } },
        "plan": {},
        "_meta": {},
    })
}

pub(super) fn session_title_meta(key: Option<&str>, title: Option<&str>) -> Value {
    let mut metadata = serde_json::Map::new();
    if let Some((key, title)) = key.zip(title.filter(|title| !title.trim().is_empty())) {
        metadata.insert(key.to_string(), Value::String(title.to_string()));
    }
    Value::Object(metadata)
}
