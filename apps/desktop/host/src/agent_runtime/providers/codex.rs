use super::*;
use crate::agents;
use sdable_core::error::ErrorInput;
use serde_json::json;
use std::{collections::BTreeMap, ffi::OsString};

static CODEX_PROVIDER: CodexProvider = CodexProvider;
pub(super) static CODEX: ProviderDefinition = ProviderDefinition {
    acp: &CODEX_PROVIDER,
    shared: SharedProviderExtensions {
        model_selection: ProviderModelSelection::SessionConfig("model"),
        reasoning_config_id: Some("reasoning_effort"),
        model_parameters_from_session: false,
        service_tier_config_id: Some("fast-mode"),
        session_title_meta_key: Some("sessionTitle"),
        permission_mapping: Some(&CODEX_PROVIDER),
    },
    local: &CODEX_PROVIDER,
};
pub(super) struct CodexProvider;

impl AcpProviderDefinition for CodexProvider {
    fn client_capabilities(&self) -> Value {
        let mut capabilities = base_client_capabilities();
        capabilities["elicitation"] = json!({"form": {}, "url": {}});
        capabilities
    }

    fn expected_agent_name(&self) -> Option<&'static str> {
        Some("@agentclientprotocol/codex-acp")
    }
}

impl ProviderPermissionMapping for CodexProvider {
    fn supports(&self, _mode: agents::AgentPermissionMode) -> bool {
        true
    }

    fn session_mode_config_id(&self) -> &'static str {
        "mode"
    }

    fn session_mode(&self, permission_mode: agents::AgentPermissionMode) -> Option<&'static str> {
        Some(match permission_mode {
            agents::AgentPermissionMode::RequestApproval => "read-only",
            agents::AgentPermissionMode::ApproveForMe => "agent",
            agents::AgentPermissionMode::FullAccess => "agent-full-access",
        })
    }
    fn launch_environment(
        &self,
        permission_mode: agents::AgentPermissionMode,
    ) -> BTreeMap<String, OsString> {
        BTreeMap::from([
            ("INITIAL_AGENT_MODE".to_string(), self.session_mode(permission_mode).unwrap().into()),
            ("CODEX_CONFIG".to_string(), json!({
                "approvals_reviewer": if permission_mode == agents::AgentPermissionMode::ApproveForMe { "auto_review" } else { "user" },
                "features": { "multi_agent": false, "multi_agent_v2": false },
                "agents": { "enabled": false }
            }).to_string().into()),
        ])
    }
}

impl ProviderLocalHooks for CodexProvider {
    fn supplement_delivery(&self) -> SupplementDelivery {
        SupplementDelivery::Meta
    }
    fn target_connector_version(&self) -> Option<String> {
        let catalog: Value = serde_json::from_str(include_str!(
            "../../../../../../connectors/catalog/catalog.json"
        ))
        .expect("Repository connector catalog");
        catalog["connectors"]
            .as_array()?
            .iter()
            .find(|entry| entry["adapter"] == "codex")?["version"]
            .as_str()
            .map(str::to_owned)
    }
    fn supports_full_history_replay(&self) -> bool {
        true
    }

    fn expand_replayed_user_text(
        &self,
        text: String,
        images: Vec<String>,
        image_offsets: &[usize],
    ) -> (String, Vec<String>, Vec<usize>) {
        super::codex_user_history::expand(text, images, image_offsets)
    }

    fn idle_close_retention_reason(&self) -> Option<&'static str> {
        None
    }

    fn permission_presentation(&self, request: &agents::AgentPermissionRequest) -> Option<Value> {
        super::codex_mcp::presentation(request)
    }
    fn normalize_permission_options(&self, options: &mut [agents::AgentPermissionOption]) {
        super::codex_mcp::normalize_options(options)
    }
    fn permission_options(&self, request: &agents::AgentPermissionRequest) -> Option<Value> {
        super::codex_mcp::permission_options(request)
    }
    fn elicitation_supported(&self, client: &Value) -> bool {
        client.pointer("/elicitation/form").is_some()
            && client.pointer("/elicitation/url").is_some()
    }
    fn connection_capabilities(
        &self,
        capabilities: &Value,
        version: Option<&str>,
    ) -> Vec<(
        crate::agent_runtime::connection_capabilities::ConnectionCapability,
        crate::agent_runtime::connection_capabilities::CapabilityFact,
    )> {
        use crate::agent_runtime::connection_capabilities::{
            CapabilityFact as F, ConnectionCapability as C,
        };
        let verified = super::internal_retry::codex_typed_failure_release(version);
        let contract = |supported, source| {
            if supported {
                F::supported(source)
            } else {
                F::unknown(
                    "No applicable current declaration or verified connector contract",
                    source,
                )
            }
        };
        vec![
            (
                C::NativeDuration,
                contract(
                    super::codex_native_facts::supported(capabilities),
                    "initialize sdable.com/native-facts v1 duration",
                ),
            ),
            (
                C::NativeTurnFacts,
                contract(
                    super::codex_native_facts::supported(capabilities),
                    "initialize sdable.com/native-facts v1",
                ),
            ),
            (
                C::MessagePhase,
                contract(
                    super::codex_native_facts::supported(capabilities),
                    "Derived Codex connector native-facts v1 with message phase mapping",
                ),
            ),
            (
                C::ContextCompaction,
                contract(
                    super::codex_context_observation::supported(capabilities),
                    "initialize codex-context-observation v1",
                ),
            ),
            (
                C::InternalRetry,
                contract(verified, "Verified Codex connector typed failure contract"),
            ),
            (
                C::RetryWaitMarkers,
                contract(
                    super::internal_retry::codex_marker_release(version),
                    "Verified Codex connector retrying marker",
                ),
            ),
            (
                C::Elicitation,
                contract(
                    verified && self.elicitation_supported(&self.client_capabilities()),
                    "Verified Codex ACP client elicitation form/url contract",
                ),
            ),
            (
                C::McpIdentity,
                contract(verified, "Verified Codex MCP call and approval markers"),
            ),
            (
                C::ManagedDelegation,
                F::unknown(
                    "Native runtime isolation requires its independent execution-boundary check",
                    "Codex managed delegation adapter contract",
                ),
            ),
        ]
    }
    fn native_facts(
        &self,
        update: &Value,
    ) -> Result<Option<crate::agent_runtime::native_facts::NativeFacts>, ErrorInput> {
        super::codex_native_facts::parse(update)
    }
    fn begin_native_observation(
        &self,
        capabilities: &ConnectionCapabilities,
        session_id: &str,
        request_id: &str,
    ) -> Option<Box<dyn ProviderNativeObservation>> {
        capabilities
            .supports(ConnectionCapability::NativeTurnFacts)
            .then(|| {
                Box::new(super::codex_native_facts::LiveNativeFacts::new(
                    session_id, request_id,
                )) as Box<dyn ProviderNativeObservation>
            })
    }
    fn mcp_tool_identity<'a>(&self, update: &'a Value) -> Option<(&'a str, &'a str)> {
        super::codex_mcp::tool_identity(update)
    }
    fn mcp_approval(&self, request: &Value) -> bool {
        super::codex_mcp::approval(request)
    }
    fn session_access_block_reason(
        &self,
        method: &str,
        error: &agents::RpcResponseError,
    ) -> Option<agents::AgentSessionAccessReason> {
        super::codex_session_access::response_reason(method, error)
    }

    fn augment_client_capabilities(&self, capabilities: &mut Value) {
        capabilities["_meta"]["jetbrains"]["air"] =
            json!({"version": 1, "capabilities": ["recommendedValue", "sessionFailure"]});
    }

    fn begin_retry_observation(
        &self,
        capabilities: &ConnectionCapabilities,
        provider_session_id: &str,
    ) -> Option<Box<dyn ProviderRetryObservation>> {
        capabilities
            .supports(ConnectionCapability::InternalRetry)
            .then(|| {
                super::internal_retry::codex_observation(
                    provider_session_id,
                    capabilities.supports(ConnectionCapability::RetryWaitMarkers),
                )
            })
    }

    fn terminal_failure_from_response(&self, result: &Value) -> Option<ErrorInput> {
        super::internal_retry::terminal_failure(result)
    }

    fn default_reasoning_effort(
        &self,
        option: &Value,
        _model_was_set: bool,
    ) -> Result<Value, ErrorInput> {
        if option
            .pointer("/_meta/jetbrains/air/version")
            .and_then(Value::as_u64)
            != Some(1)
        {
            return Err("Codex did not declare the target model's default reasoning effort".into());
        }
        option
            .pointer("/_meta/jetbrains/air/recommendedValue")
            .cloned()
            .ok_or_else(|| "Codex omitted the target model's default reasoning effort".into())
    }

    fn begin_turn_observation(
        &self,
        capabilities: &ConnectionCapabilities,
        session_id: &str,
        request_id: &str,
    ) -> Option<Box<dyn ProviderTurnObservation>> {
        capabilities
            .supports(ConnectionCapability::ContextCompaction)
            .then(|| super::codex_context_observation::observation(session_id, request_id))
    }

    fn validate_permission_request(
        &self,
        request: &agents::AgentPermissionRequest,
    ) -> Result<(), ErrorInput> {
        let Some(metadata) = request.additional.get("_meta") else {
            return Ok(());
        };
        let Some(permission) = metadata.get("permission") else {
            return Ok(());
        };
        let permission = permission
            .as_object()
            .ok_or("Codex permission metadata must be an object")?;
        if permission.get("version").and_then(Value::as_u64) != Some(1) {
            return Err("Codex permission metadata version is unsupported".into());
        }
        if !permission
            .get("title")
            .and_then(Value::as_str)
            .is_some_and(|value| !value.trim().is_empty())
        {
            return Err("Codex permission metadata title is missing".into());
        }
        if permission
            .get("description")
            .is_some_and(|value| !value.as_str().is_some_and(|text| !text.trim().is_empty()))
        {
            return Err("Codex permission metadata description is invalid".into());
        }
        Ok(())
    }

    fn managed_delegation_supported(&self) -> bool {
        true
    }

    fn validate_managed_delegation_runtime<'a>(
        &'a self,
        executable: &'a std::path::Path,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), ErrorInput>> + Send + 'a>>
    {
        Box::pin(super::codex_delegation::validate(executable))
    }

    fn message_phase(
        &self,
        update: &Value,
    ) -> Result<Option<sdable_core::session::SessionMessagePhase>, ErrorInput> {
        use sdable_core::session::SessionMessagePhase;
        match update.pointer("/_meta/codex/phase") {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(value)) if value == "commentary" => {
                Ok(Some(SessionMessagePhase::Commentary))
            }
            Some(Value::String(value)) if value == "final_answer" => {
                Ok(Some(SessionMessagePhase::FinalAnswer))
            }
            Some(_) => Err("ACP Codex message phase is invalid".into()),
        }
    }

    fn tool_activity_kind(
        &self,
        update: &Value,
    ) -> Option<sdable_core::session::SessionActivityKind> {
        if let Some(kind) = super::context_compaction::activity_kind(update) {
            return Some(kind);
        }
        let id = update
            .get("toolCallId")?
            .as_str()?
            .strip_prefix("guardian_assessment:")?;
        if id.is_empty() {
            return None;
        }
        ["rawInput", "rawOutput"].iter().find_map(|key| {
            let event = update.get(key)?;
            let status = event.pointer("/review/status")?.as_str()?;
            (event.get("reviewId")?.as_str()? == id
                && matches!(
                    event.get("targetItemId"),
                    Some(Value::String(_) | Value::Null)
                )
                && matches!(
                    status,
                    "inProgress" | "approved" | "denied" | "aborted" | "timedOut"
                ))
            .then_some(sdable_core::session::SessionActivityKind::ApprovalReview)
        })
    }
}

#[cfg(test)]
mod permission_tests {
    use super::*;

    #[test]
    fn codex_permission_metadata_has_one_verified_shape() {
        let mut wire = json!({
            "toolCall": {"toolCallId":"call-1"},
            "options": [{"optionId":"allow", "name":"Allow", "kind":"allow_once"}],
            "_meta": {"permission":{"version":1,"title":"Run command?","description":"Needs network"}}
        });
        let parse = |value: &Value| {
            serde_json::from_value::<agents::AgentPermissionRequest>(value.clone()).unwrap()
        };
        CODEX_PROVIDER
            .validate_permission_request(&parse(&wire))
            .unwrap();
        wire.pointer_mut("/_meta/permission/version")
            .map(|version| *version = json!(2));
        assert!(
            CODEX_PROVIDER
                .validate_permission_request(&parse(&wire))
                .is_err()
        );
        wire.pointer_mut("/_meta/permission/version")
            .map(|version| *version = json!(1));
        wire.pointer_mut("/_meta/permission/title")
            .map(|title| *title = json!(" "));
        assert!(
            CODEX_PROVIDER
                .validate_permission_request(&parse(&wire))
                .is_err()
        );
        wire.pointer_mut("/_meta/permission/title")
            .map(|title| *title = json!("Run command?"));
        wire.pointer_mut("/_meta/permission/description")
            .map(|description| *description = json!(""));
        assert!(
            CODEX_PROVIDER
                .validate_permission_request(&parse(&wire))
                .is_err()
        );
    }
}
