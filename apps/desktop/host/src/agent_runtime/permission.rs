use super::provider_capabilities::adapter_provider;
use super::*;
use sdable_core::error::{ErrorInput, ErrorScope};
use serde_json::json;

pub(crate) fn supported_permission_modes(adapter: &str) -> Vec<agents::AgentPermissionMode> {
    if adapter == "cursor" {
        return cursor_supported_permission_modes();
    }
    match adapter_provider(adapter) {
        Some(provider) => supported_provider_permission_modes(provider),
        None => Vec::new(),
    }
}

pub(crate) fn cursor_supported_permission_modes() -> Vec<agents::AgentPermissionMode> {
    vec![agents::AgentPermissionMode::FullAccess]
}

pub(crate) fn validate_cursor_permission(
    mode: agents::AgentPermissionMode,
) -> Result<(), ErrorInput> {
    if cursor_supported_permission_modes().contains(&mode) {
        return Ok(());
    }
    Err(ErrorInput::message(format!(
        "Cursor SDK cannot execute permission mode {mode:?}; it has no interactive approval or verified automatic reviewer"
    )))
}

pub(super) fn supported_provider_permission_modes(
    provider: AcpProviderId,
) -> Vec<agents::AgentPermissionMode> {
    let Some(mapping) = provider_definition(provider).shared.permission_mapping else {
        return Vec::new();
    };
    agents::AgentPermissionMode::ALL
        .into_iter()
        .filter(|mode| mapping.supports(*mode))
        .collect()
}

pub(crate) fn supported_permission_modes_for(
    adapter: &str,
    custom: bool,
) -> Vec<agents::AgentPermissionMode> {
    if custom {
        supported_provider_permission_modes(AcpProviderId::Custom)
    } else {
        supported_permission_modes(adapter)
    }
}

pub(super) fn validate_provider_permission_mode(
    provider: AcpProviderId,
    mode: agents::AgentPermissionMode,
) -> Result<(), ErrorInput> {
    if supported_provider_permission_modes(provider).contains(&mode) {
        Ok(())
    } else {
        Err(sdable_core::error::ErrorInput::message(format!(
            "Agent does not support permission mode {mode:?}; select a supported permission mode"
        )))
    }
}

pub(crate) fn validate_permission_mode_for(
    adapter: &str,
    custom: bool,
    mode: agents::AgentPermissionMode,
) -> Result<(), ErrorInput> {
    if supported_permission_modes_for(adapter, custom).contains(&mode) {
        Ok(())
    } else {
        Err(sdable_core::error::ErrorInput::message(format!(
            "{adapter} does not support permission mode {mode:?}; select a supported permission mode"
        )))
    }
}

impl AcpServer {
    pub(super) fn configure_permission(
        &self,
        session_id: &str,
        current: &mut Value,
    ) -> Result<(), ErrorInput> {
        let mapping = provider_definition(self.provider)
            .shared
            .permission_mapping
            .ok_or_else(|| format!("{} has no permission mapping", self.display_name))
            .map_err(sdable_core::error::ErrorInput::message)?;
        if !mapping.supports(self.permission_mode) {
            return Err("unsupported permission mode".into());
        }
        if mapping.session_mode(self.permission_mode).is_none() {
            return Ok(());
        }
        let mode = mapping
            .session_mode(self.permission_mode)
            .ok_or_else(|| "permission mode has no native mapping")?;
        if mapping.uses_session_mode() {
            let advertised = current
                .pointer("/modes/availableModes")
                .and_then(Value::as_array)
                .is_some_and(|modes| {
                    modes
                        .iter()
                        .any(|candidate| candidate.get("id").and_then(Value::as_str) == Some(mode))
                });
            if !advertised {
                return Err(sdable_core::error::ErrorInput::message(format!(
                    "{} ACP did not advertise session mode {mode}",
                    self.display_name
                )));
            }
            self.request(
                "session/set_mode",
                json!({"sessionId": session_id, "modeId": mode}),
            )?;
        } else {
            self.set_session_config_option(
                session_id,
                current,
                AcpSessionConfigCategory::Mode,
                mapping.session_mode_config_id(),
                Value::String(mode.to_string()),
            )?;
            let confirmed = acp_config_option(
                current,
                AcpSessionConfigCategory::Mode,
                mapping.session_mode_config_id(),
            )
            .and_then(|option| option.get("currentValue"))
            .and_then(Value::as_str);
            if confirmed != Some(mode) {
                return Err(sdable_core::error::ErrorInput::message(format!(
                    "{} ACP did not confirm permission mode {mode}",
                    self.display_name
                )));
            }
        }
        Ok(())
    }
}

pub(crate) fn resolve_permission(
    surface: &capabilities::TurnSurface,
    request: agents::AgentPermissionRequest,
    respond: agents::AgentPermissionResponder,
    human: impl FnOnce(
        agents::AgentPermissionRequest,
        agents::AgentPermissionResponder,
    ) -> Result<agents::AgentPermissionCancellation, ErrorInput>,
) -> Result<agents::AgentPermissionCancellation, ErrorInput> {
    if let Some(tool) = surface.published_tool_for_request(&request) {
        let Some(option_id) = request
            .options
            .iter()
            .find(|option| option.kind == "allow_once")
            .map(|option| option.option_id.clone())
        else {
            record_permission_decision(
                Some(surface),
                &request,
                Some(tool),
                "publishedWithoutAllowOnce",
            );
            let error: ErrorInput = ErrorScope::named("agentPermissionProjection")
                .message(format!(
                    "Published tool {tool} was offered no allow-once permission option"
                ))
                .into();
            return Err(error.context(format!(
                "turnId={} surfaceDigest={}",
                surface.turn_id.as_str(),
                surface.digest
            )));
        };
        respond(agents::AgentPermissionResponse::Selected { option_id })?;
        record_permission_decision(Some(surface), &request, Some(tool), "satisfiedPublished");
        return Ok(Box::new(|| {}));
    }
    match surface.approval.residual {
        capabilities::ResidualApproval::Deny => {
            respond(agents::AgentPermissionResponse::Cancelled)?;
            record_permission_decision(Some(surface), &request, None, "deniedResidual");
            Ok(Box::new(|| {}))
        }
        capabilities::ResidualApproval::Human => {
            record_permission_decision(Some(surface), &request, None, "humanResidual");
            human(request, respond)
        }
    }
}

pub(super) fn record_permission_decision(
    surface: Option<&capabilities::TurnSurface>,
    request: &agents::AgentPermissionRequest,
    tool: Option<&str>,
    decision: &str,
) {
    let (role_identity, role_contract_revision, turn_surface_digest, turn_id) =
        surface.map_or((None, None, None, None), |surface| {
            (
                Some(format!("{:?}", surface.role_identity)),
                Some(surface.role_contract_revision),
                Some(surface.digest.clone()),
                Some(surface.turn_id.as_str().to_owned()),
            )
        });
    crate::runtime_log::host_diagnostics::record_observation(
        "permissionDecision",
        json!({
            "roleIdentity": role_identity,
            "roleContractRevision": role_contract_revision,
            "turnSurfaceDigest": turn_surface_digest,
            "turnId": turn_id,
            "toolIdentity": tool,
            "toolCallId": request.tool_call.get("toolCallId"),
            "decision": decision,
        }),
    );
}
