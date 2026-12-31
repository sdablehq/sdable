use super::*;
use sdable_core::error::{ErrorScope, ScopedError};

impl AcpServer {
    pub(in crate::agent_runtime) fn add_context(
        error: &mut ScopedError,
        key: &str,
        context: Value,
    ) {
        if !error.context.is_object() {
            error.context = json!({"sourceContext": error.context});
        }
        error.context[key] = context;
    }

    pub(in crate::agent_runtime) fn correlated_request(
        &self,
        method: &str,
        params: Value,
    ) -> Result<(i64, Value), ErrorInput> {
        self.request_with_budget(method, params, self.discovery_budget)
    }

    pub(in crate::agent_runtime) fn request_failure(
        &self,
        error: ErrorInput,
        method: &str,
        request_id: Option<i64>,
        phase: &str,
        provider_session_id: Option<&str>,
    ) -> ErrorInput {
        let input =
            classify_provider_response(self.provider, error, method, phase, provider_session_id);
        let access_reason = agents::session_access_reason(&input);
        let rpc_error = input
            .find_source::<agents::RpcResponseError>()
            .map(|error| error.error.clone());
        let scope = if matches!(method, "session/set_config_option" | "session/set_model") {
            ErrorScope::named("agentSessionConfigFailed")
        } else {
            ErrorScope::named("agentTurnFailed")
        };
        let mut error = scope.capture(input);
        if let Some(reason) = access_reason {
            if error.context.get("agentSessionAccess").is_none() {
                Self::add_context(&mut error, "agentSessionAccess", json!({"reason": reason}));
            }
        }
        if error.context.get("acp").is_none() {
            let mut context = json!({
                "provider": format!("{:?}", self.provider),
                "sdableSessionId": self.sdable_session_id,
                "phase": phase,
            });
            if !method.is_empty() {
                context["method"] = json!(method);
            }
            if let Some(id) = request_id {
                context["requestId"] = json!(id);
            }
            if let Some(id) = provider_session_id {
                context["providerSessionId"] = json!(id);
            }
            if let Some(rpc_error) = rpc_error {
                context["rpcError"] = rpc_error;
            }
            Self::add_context(&mut error, "acp", context);
        }
        error.into()
    }
}

fn classify_provider_response(
    provider: super::super::providers::AcpProviderId,
    error: ErrorInput,
    method: &str,
    phase: &str,
    provider_session_id: Option<&str>,
) -> ErrorInput {
    if error.find_source::<ScopedError>().is_some() {
        return error;
    }
    let error = classify_acp_response(error, method, phase);
    if phase != "response" || agents::authentication_requirement(&error).is_some() {
        return error;
    }
    let reason = error
        .find_source::<agents::RpcResponseError>()
        .and_then(|rpc| {
            super::super::providers::provider_definition(provider)
                .local
                .session_access_block_reason(method, provider_session_id?, rpc)
        });
    match reason {
        Some(reason) if agents::session_access_reason(&error).is_none() => {
            agents::session_access_blocked(error, reason)
        }
        _ => error,
    }
}

fn classify_acp_response(error: ErrorInput, method: &str, phase: &str) -> ErrorInput {
    let authentication_required = method != "initialize"
        && phase == "response"
        && error
            .find_source::<agents::RpcResponseError>()
            .and_then(|rpc| rpc.error.get("code"))
            .and_then(Value::as_i64)
            == Some(-32000);
    if authentication_required && agents::authentication_requirement(&error).is_none() {
        agents::authentication_required(error)
    } else {
        error
    }
}
