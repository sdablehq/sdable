use super::*;
use crate::agents;
use serde_json::json;
use std::{collections::BTreeMap, ffi::OsString};

static CLAUDE_PROVIDER: ClaudeProvider = ClaudeProvider;
pub(super) static CLAUDE: ProviderDefinition = ProviderDefinition {
    acp: &CLAUDE_PROVIDER,
    shared: SharedProviderExtensions {
        model_selection: ProviderModelSelection::SessionConfig("model"),
        reasoning_config_id: Some("effort"),
        model_parameters_from_session: false,
        service_tier_config_id: Some("fast"),
        session_title_meta_key: Some("sessionTitle"),
        permission_mapping: Some(&CLAUDE_PROVIDER),
    },
    local: &CLAUDE_PROVIDER,
};
pub(super) struct ClaudeProvider;

impl AcpProviderDefinition for ClaudeProvider {
    fn client_capabilities(&self) -> Value {
        let mut capabilities = base_client_capabilities();
        capabilities["elicitation"] = json!({"form": {}, "url": {}});
        capabilities
    }

    fn expected_agent_name(&self) -> Option<&'static str> {
        Some("@agentclientprotocol/claude-agent-acp")
    }
}

impl ProviderPermissionMapping for ClaudeProvider {
    fn supports(&self, _mode: agents::AgentPermissionMode) -> bool {
        true
    }

    fn session_mode_config_id(&self) -> &'static str {
        "mode"
    }

    fn session_mode(&self, permission_mode: agents::AgentPermissionMode) -> Option<&'static str> {
        Some(match permission_mode {
            agents::AgentPermissionMode::FullAccess => "bypassPermissions",
            agents::AgentPermissionMode::ApproveForMe => "auto",
            agents::AgentPermissionMode::RequestApproval => "default",
        })
    }
    fn launch_environment(
        &self,
        _permission_mode: agents::AgentPermissionMode,
    ) -> BTreeMap<String, OsString> {
        BTreeMap::new()
    }
}

impl ProviderLocalHooks for ClaudeProvider {
    fn supplement_delivery(&self) -> SupplementDelivery {
        SupplementDelivery::Meta
    }
    fn idle_close_retention_reason(&self) -> Option<&'static str> {
        None
    }

    fn elicitation_supported(&self, client: &Value) -> bool {
        client.pointer("/elicitation/form").is_some()
            && client.pointer("/elicitation/url").is_some()
    }
    fn connection_capabilities(
        &self,
        _capabilities: &Value,
        version: Option<&str>,
    ) -> Vec<(
        crate::agent_runtime::connection_capabilities::ConnectionCapability,
        crate::agent_runtime::connection_capabilities::CapabilityFact,
    )> {
        use crate::agent_runtime::connection_capabilities::{
            CapabilityFact as F, ConnectionCapability as C,
        };
        let verified = super::internal_retry::claude_retry_release(version);
        let contract = |source| {
            if verified {
                F::supported(source)
            } else {
                F::unknown("Connector version has no verified adapter contract", source)
            }
        };
        vec![
            (
                C::NativeDuration,
                contract("Verified Claude SDK result.duration_ms; no native Turn identity"),
            ),
            (
                C::NativeTurnFacts,
                F::unknown(
                    "SDK result has duration but no native Turn identity",
                    "Claude SDK result schema",
                ),
            ),
            (
                C::ContextCompaction,
                contract("Verified Claude normalized compaction updates"),
            ),
            (
                C::InternalRetry,
                contract("Verified Claude SDK api_retry contract"),
            ),
            (
                C::Elicitation,
                contract("Verified Claude ACP client elicitation form/url contract"),
            ),
            (
                C::McpIdentity,
                contract("Verified Claude MCP tool naming contract"),
            ),
        ]
    }
    fn begin_native_observation(
        &self,
        _capabilities: &ConnectionCapabilities,
        session_id: &str,
        _request_id: &str,
    ) -> Option<Box<dyn ProviderNativeObservation>> {
        Some(Box::new(
            super::claude_native_observation::ClaudeNativeObservation::new(session_id),
        ))
    }
    fn tool_metadata<'a>(&self, update: &'a Value) -> (Option<&'a Value>, Option<&'a Value>) {
        super::claude_tools::metadata(update)
    }
    fn permission_tool_identity<'a>(
        &self,
        request: &'a agents::AgentPermissionRequest,
    ) -> Option<&'a str> {
        super::claude_tools::permission_identity(request)
    }
    fn mcp_tool_identity<'a>(&self, update: &'a Value) -> Option<(&'a str, &'a str)> {
        super::claude_tools::tool_identity(update)
    }
    fn notification_session_id<'a>(
        &self,
        method: &str,
        notification: &'a Value,
    ) -> Option<&'a str> {
        (method == "_claude/sdkMessage")
            .then(|| notification.pointer("/params/sessionId")?.as_str())
            .flatten()
    }
    fn supports_full_history_replay(&self) -> bool {
        true
    }

    fn default_reasoning_effort(
        &self,
        _option: &Value,
        _model_was_set: bool,
    ) -> Result<Value, ErrorInput> {
        Ok(json!("default"))
    }

    fn tool_activity_kind(
        &self,
        update: &Value,
    ) -> Option<sdable_core::session::SessionActivityKind> {
        super::context_compaction::activity_kind(update)
    }

    fn augment_client_capabilities(&self, capabilities: &mut Value) {
        capabilities["_meta"]["subagent-transcript"] = Value::Bool(true);
        capabilities["_meta"]["jetbrains"]["air"] =
            json!({"version": 1, "capabilities": ["sessionFailure"]});
    }
    fn augment_new_session_meta(&self, metadata: &mut Value) {
        metadata["claudeCode"] = json!({
            "emitRawSDKMessages": [
                { "type": "result" },
                { "type": "system", "subtype": "task_started" },
                { "type": "system", "subtype": "task_notification" },
                { "type": "system", "subtype": "api_retry" }
            ]
        });
    }

    fn begin_retry_observation(
        &self,
        capabilities: &ConnectionCapabilities,
        provider_session_id: &str,
    ) -> Option<Box<dyn super::ProviderRetryObservation>> {
        capabilities
            .supports(ConnectionCapability::InternalRetry)
            .then(|| super::internal_retry::claude_observation(provider_session_id))
    }

    fn terminal_failure_from_response(&self, result: &Value) -> Option<ErrorInput> {
        super::internal_retry::terminal_failure(result)
    }

    fn native_tool_policy_tracks_catalog(&self) -> bool {
        true
    }

    fn confirm_turn_surface_projection(
        &self,
        agent_version: Option<&str>,
    ) -> Result<(), ErrorInput> {
        let version = agent_version
            .and_then(|value| semver::Version::parse(value).ok())
            .ok_or_else(|| {
                ErrorInput::message(
                    "Claude ACP did not advertise a parseable version; cannot confirm native tool-policy projection",
                )
            })?;
        if version < semver::Version::new(0, 79, 0) {
            return Err(ErrorInput::message(format!(
                "Claude ACP version {version} does not support the verified native tool-policy projection; 0.79.0 or newer is required"
            )));
        }
        Ok(())
    }

    fn project_turn_surface(
        &self,
        metadata: &mut Value,
        surface: Option<&super::super::capabilities::TurnSurface>,
    ) -> Result<(), ErrorInput> {
        let Some(surface) = surface else {
            return Ok(());
        };
        let allowed: Vec<String> = surface
            .published_tools
            .iter()
            .map(|tool| format!("mcp__sdable__{tool}"))
            .collect();
        if allowed.is_empty() {
            return Ok(());
        }
        let claude = metadata
            .get_mut("claudeCode")
            .and_then(Value::as_object_mut)
            .ok_or_else(|| ErrorInput::message("Claude session metadata is not an object"))?;
        let options = claude.entry("options").or_insert_with(|| json!({}));
        let options = options
            .as_object_mut()
            .ok_or_else(|| ErrorInput::message("Claude session options are not an object"))?;
        options.insert("allowedTools".into(), json!(allowed));
        Ok(())
    }
}

#[cfg(test)]
mod surface_projection_tests {
    use super::*;
    use crate::agent_runtime::capabilities::{
        ApprovalPolicy, ResidualApproval, RoleIdentity, TurnSurface,
    };
    use sdable_core::session::TurnId;
    use serde_json::json;
    use std::sync::Arc;

    fn surface() -> TurnSurface {
        TurnSurface {
            role_identity: RoleIdentity::Reviewer,
            role_contract_revision: 1,
            turn_id: TurnId::from("turn".to_owned()),
            published_tools: Arc::from(vec![
                "sdable_submit_evidence_review".to_owned(),
                "sdable_list_capabilities".to_owned(),
            ]),
            approval: ApprovalPolicy {
                residual: ResidualApproval::Deny,
            },
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            instructions: "review",
            digest: "digest".into(),
        }
    }

    #[test]
    fn claude_native_allowlist_tracks_the_published_catalog() {
        assert!(CLAUDE_PROVIDER.native_tool_policy_tracks_catalog());
    }

    #[test]
    fn claude_confirms_the_verified_projection_version_before_prompt() {
        CLAUDE_PROVIDER
            .confirm_turn_surface_projection(Some("0.79.0"))
            .unwrap();
        CLAUDE_PROVIDER
            .confirm_turn_surface_projection(Some("2.0.14"))
            .unwrap();
        assert!(
            CLAUDE_PROVIDER
                .confirm_turn_surface_projection(Some("0.78.9"))
                .is_err()
        );
        assert!(
            CLAUDE_PROVIDER
                .confirm_turn_surface_projection(None)
                .is_err()
        );
        assert!(
            CLAUDE_PROVIDER
                .confirm_turn_surface_projection(Some("not-a-version"))
                .is_err()
        );
    }

    #[test]
    fn claude_preapproves_only_the_surface_published_identities() {
        let mut metadata = json!({"claudeCode":{"emitRawSDKMessages":[]}});
        CLAUDE_PROVIDER
            .project_turn_surface(&mut metadata, None)
            .unwrap();
        assert!(
            metadata
                .pointer("/claudeCode/options/allowedTools")
                .is_none()
        );
        CLAUDE_PROVIDER
            .project_turn_surface(&mut metadata, Some(&surface()))
            .unwrap();
        assert_eq!(
            metadata.pointer("/claudeCode/options/allowedTools"),
            Some(&json!([
                "mcp__sdable__sdable_submit_evidence_review",
                "mcp__sdable__sdable_list_capabilities"
            ]))
        );
        assert_eq!(
            metadata.pointer("/claudeCode/emitRawSDKMessages"),
            Some(&json!([]))
        );
    }
}
