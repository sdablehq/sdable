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
        let input = classify_provider_response(self.provider, error, method, phase);
        let access_reason = agents::session_access_reason(&input);
        let rpc_error = input
            .find_source::<agents::RpcResponseError>()
            .map(|error| error.error.clone());
        let scope = if method == "session/set_config_option" {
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
                .session_access_block_reason(method, rpc)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn occupied_response() -> Value {
        json!({"code": -32603, "message": "Internal error", "data": {
            "details": "thread 01a19fc3-508f-79a0-b7e8-40951f79448d already has an active writer"
        }})
    }

    #[test]
    fn provider_response_contract_is_scoped_to_verified_provider_methods_and_phase() {
        use super::super::super::providers::AcpProviderId;
        for provider in [
            AcpProviderId::Codex,
            AcpProviderId::Claude,
            AcpProviderId::Cursor,
            AcpProviderId::OpenCode,
            AcpProviderId::Custom,
        ] {
            for method in [
                "session/load",
                "session/resume",
                "session/new",
                "session/prompt",
                "initialize",
            ] {
                for phase in ["response", "wait", "write"] {
                    let original = occupied_response();
                    let input = ErrorInput::source(agents::RpcResponseError::from_value(&original));
                    let result = classify_provider_response(provider, input, method, phase);
                    assert_eq!(
                        agents::session_access_reason(&result).is_some(),
                        provider == AcpProviderId::Codex
                            && phase == "response"
                            && matches!(method, "session/load" | "session/resume")
                    );
                    assert_eq!(
                        result
                            .find_source::<agents::RpcResponseError>()
                            .unwrap()
                            .error,
                        original
                    );
                }
            }
        }
        for original in [
            json!({"code": -32603, "message": "busy"}),
            json!({"code": -32603, "message": "Internal error", "data": {"details": "transport lost"}}),
            json!({"code": -32603, "message": "Internal error", "data": {"details": "thread unknown already has an active writer"}}),
            json!({"code": -32600, "message": "Internal error", "data": occupied_response()["data"]}),
            json!({"code": -32000, "message": "Internal error", "data": occupied_response()["data"]}),
        ] {
            let input = ErrorInput::source(agents::RpcResponseError::from_value(&original));
            assert!(
                agents::session_access_reason(&classify_provider_response(
                    AcpProviderId::Codex,
                    input,
                    "session/load",
                    "response"
                ))
                .is_none()
            );
        }
        let captured = ErrorScope::named("agentTurnFailed").capture(ErrorInput::source(
            agents::RpcResponseError::from_value(&occupied_response()),
        ));
        let id = captured.error_id().unwrap().to_string();
        let result = classify_provider_response(
            AcpProviderId::Codex,
            captured.into(),
            "session/load",
            "response",
        );
        assert!(agents::session_access_reason(&result).is_none());
        assert_eq!(
            ErrorScope::named("agentTurnFailed")
                .capture(result)
                .error_id(),
            Some(id.as_str())
        );
    }

    #[test]
    fn acp_authentication_response_preserves_rpc_source_and_other_failures() {
        for code in [-32000, -32603] {
            let original =
                json!({"code": code, "message": "provider detail", "data": {"retryable": false}});
            let input = ErrorInput::source(agents::RpcResponseError::from_value(&original));
            let result = classify_acp_response(input, "session/new", "response");
            assert_eq!(
                agents::authentication_requirement(&result).is_some(),
                code == -32000
            );
            let scoped: ErrorInput = ErrorScope::named("agentTurnFailed").capture(result).into();
            assert_eq!(
                agents::authentication_requirement(&scoped).is_some(),
                code == -32000
            );
            assert_eq!(
                scoped
                    .find_source::<agents::RpcResponseError>()
                    .unwrap()
                    .error,
                original
            );
        }
        let before_negotiation = ErrorInput::source(agents::RpcResponseError::from_value(
            &json!({"code": -32000}),
        ));
        assert!(
            agents::authentication_requirement(&classify_acp_response(
                before_negotiation,
                "initialize",
                "response"
            ))
            .is_none()
        );
        let error = ErrorInput::source(agents::RpcResponseError::from_value(
            &json!({"code": -32000}),
        ));
        assert!(
            agents::authentication_requirement(&classify_acp_response(
                error,
                "session/new",
                "wait"
            ))
            .is_none()
        );
    }
}
