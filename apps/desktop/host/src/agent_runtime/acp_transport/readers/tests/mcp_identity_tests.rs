#![cfg(test)]
use super::*;
use crate::agent_runtime::connection_capabilities::{
    CapabilityFact, CapabilityStatus, ConnectionCapabilities, ConnectionCapability,
};

fn unknown_matrix(provider: AcpProviderId) -> ConnectionCapabilities {
    ConnectionCapabilities::negotiate(
        &json!({"agentInfo":{"version":"future-unverified"},"agentCapabilities":{}}),
        provider_definition(provider),
    )
}

fn unknown_state(provider: AcpProviderId) -> Arc<ReaderState> {
    let mut state = state();
    Arc::get_mut(&mut state).unwrap().provider = provider;
    *state.connection_capabilities.lock().unwrap() = unknown_matrix(provider);
    install_permission_route(&state);
    state
}

fn identity_update(provider: AcpProviderId, call: &str) -> Value {
    match provider {
        AcpProviderId::Codex => mcp_update(call),
        AcpProviderId::Claude => json!({"jsonrpc":"2.0","method":"session/update","params":{
            "sessionId":"s","update":{"sessionUpdate":"tool_call","toolCallId":call,
            "_meta":{"claudeCode":{"toolName":"mcp__sdable__sdable_read_context"}}}
        }}),
        _ => unreachable!(),
    }
}

#[test]
fn validated_mcp_identity_observation_updates_matrix_before_call_registration() {
    for provider in [AcpProviderId::Codex, AcpProviderId::Claude] {
        let state = unknown_state(provider);
        let before = state.connection_capabilities.lock().unwrap().facts.clone();
        receive(&state, identity_update(provider, "observed"));
        let matrix = state.connection_capabilities.lock().unwrap();
        let fact = &matrix.facts[&ConnectionCapability::McpIdentity];
        assert_eq!(fact.status, CapabilityStatus::Supported);
        assert_eq!(
            fact.source,
            "session/update: adapter-validated MCP tool identity"
        );
        for (capability, fact) in before {
            if capability != ConnectionCapability::McpIdentity {
                assert_eq!(matrix.facts[&capability], fact);
            }
        }
        let routes = state.permission_handlers.lock().unwrap();
        let admission = routes["s"].admission.lock().unwrap();
        assert_eq!(
            admission.as_ref().unwrap()[&agent_transport::acp::ToolCallKey::new("s", "observed")],
            "sdable_read_context"
        );
    }
}

#[test]
fn missing_invalid_and_replayed_mcp_identities_do_not_establish_capability() {
    for provider in [AcpProviderId::Codex, AcpProviderId::Claude] {
        let state = unknown_state(provider);
        let mut missing = identity_update(provider, "missing");
        missing["params"]["update"]
            .as_object_mut()
            .unwrap()
            .remove("toolCallId");
        receive(&state, missing);
        let mut invalid = identity_update(provider, "invalid");
        if provider == AcpProviderId::Codex {
            invalid["params"]["update"]["rawInput"]["server"] = json!("another");
        } else {
            invalid["params"]["update"]["_meta"]["claudeCode"]["toolName"] =
                json!("mcp__another__sdable_read_context");
        }
        receive(&state, invalid);
        state.replaying.lock().unwrap().insert("s".into());
        receive(&state, identity_update(provider, "historical"));
        assert_eq!(
            state.connection_capabilities.lock().unwrap().facts[&ConnectionCapability::McpIdentity]
                .status,
            CapabilityStatus::Unknown
        );
        assert!(
            state.permission_handlers.lock().unwrap()["s"]
                .admission
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn unsupported_and_closed_connections_cannot_register_mcp_identity() {
    for provider in [AcpProviderId::Codex, AcpProviderId::Claude] {
        for state_kind in ["unsupported", "closedUnknown", "closedSupported"] {
            let state = unknown_state(provider);
            let expected = if state_kind.starts_with("closed") {
                if state_kind == "closedSupported" {
                    receive(&state, identity_update(provider, "before-close"));
                }
                state.close(None);
                if state_kind == "closedSupported" {
                    CapabilityStatus::Failed
                } else {
                    CapabilityStatus::Unknown
                }
            } else {
                state.connection_capabilities.lock().unwrap().facts.insert(
                    ConnectionCapability::McpIdentity,
                    CapabilityFact::unsupported("Not supported by this contract", "initialize"),
                );
                CapabilityStatus::Unsupported
            };
            receive(&state, identity_update(provider, "denied"));
            assert_eq!(
                state.connection_capabilities.lock().unwrap().facts
                    [&ConnectionCapability::McpIdentity]
                    .status,
                expected
            );
            assert!(
                state.permission_handlers.lock().unwrap()["s"]
                    .admission
                    .lock()
                    .unwrap()
                    .as_ref()
                    .is_none_or(|calls| calls.is_empty())
            );
        }
    }
}

#[test]
fn mcp_approval_needs_current_observation_and_preserves_one_shot_after_renegotiation() {
    let replies = permission_wire(|state| {
        *state.connection_capabilities.lock().unwrap() = unknown_matrix(state.provider);
        install_permission_route(state);
        receive(state, mcp_permission(1, "no-identity"));
        assert_eq!(
            state.connection_capabilities.lock().unwrap().facts[&ConnectionCapability::McpIdentity]
                .status,
            CapabilityStatus::Unknown
        );
        receive(state, mcp_update("fresh"));
        receive(state, mcp_permission(2, "fresh"));
        receive(state, mcp_permission(3, "fresh"));
        receive(state, mcp_update("before-renegotiation"));
        *state.connection_capabilities.lock().unwrap() = unknown_matrix(state.provider);
        receive(state, mcp_permission(4, "before-renegotiation"));
        assert_eq!(
            state.connection_capabilities.lock().unwrap().facts[&ConnectionCapability::McpIdentity]
                .status,
            CapabilityStatus::Unknown
        );
    });
    assert_eq!(replies.len(), 4);
    for (index, reply) in replies.iter().enumerate() {
        assert_eq!(reply["id"], index + 1);
        assert_eq!(
            reply["result"]["outcome"],
            if index == 1 {
                json!({"outcome":"selected","optionId":"allow-original"})
            } else {
                json!({"outcome":"cancelled"})
            }
        );
    }
}

#[test]
fn unsupported_or_failed_mcp_capability_does_not_consume_published_correlation() {
    for failed in [false, true] {
        let replies = permission_wire(|state| {
            install_permission_route(state);
            receive(state, mcp_update("recorded"));
            {
                let mut matrix = state.connection_capabilities.lock().unwrap();
                if failed {
                    matrix.transport_failed("closed");
                } else {
                    matrix.facts.insert(
                        ConnectionCapability::McpIdentity,
                        CapabilityFact::unsupported("Unsupported contract", "initialize"),
                    );
                }
            }
            receive(state, mcp_permission(1, "recorded"));
            assert!(
                state.permission_handlers.lock().unwrap()["s"]
                    .admission
                    .lock()
                    .unwrap()
                    .as_ref()
                    .unwrap()
                    .contains_key(&agent_transport::acp::ToolCallKey::new("s", "recorded"))
            );
        });
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0]["result"]["outcome"]["outcome"], "cancelled");
    }
}

#[test]
fn claude_permission_identity_uses_matrix_before_public_projection() {
    for status in [
        CapabilityStatus::Unknown,
        CapabilityStatus::Unsupported,
        CapabilityStatus::Failed,
    ] {
        let replies = permission_wire_provider(AcpProviderId::Claude, |state| {
            let mut matrix = unknown_matrix(state.provider);
            match status {
                CapabilityStatus::Unsupported => {
                    matrix.facts.insert(
                        ConnectionCapability::McpIdentity,
                        CapabilityFact::unsupported("Unsupported identity contract", "initialize"),
                    );
                }
                CapabilityStatus::Failed => {
                    matrix = state.connection_capabilities.lock().unwrap().clone();
                    matrix.transport_failed("closed");
                }
                _ => {}
            }
            *state.connection_capabilities.lock().unwrap() = matrix;
            let capabilities = Arc::clone(&state.connection_capabilities);
            let (failures, _) = mpsc::channel();
            state.permission_handlers.lock().unwrap().insert(
                "s".into(),
                AcpPermissionRoute::new(
                    Arc::new(move |request, respond| {
                        let matrix = capabilities
                            .try_lock()
                            .expect("permission callbacks run outside the matrix lock");
                        let fact = &matrix.facts[&ConnectionCapability::McpIdentity];
                        if status == CapabilityStatus::Unknown {
                            assert_eq!(fact.status, CapabilityStatus::Supported);
                            assert_eq!(
                                fact.source,
                                "session/request_permission: adapter-validated MCP tool identity"
                            );
                            assert_eq!(request.tool_call["name"], "sdable_read_context");
                        } else {
                            assert_eq!(fact.status, status);
                            assert!(request.tool_call.get("name").is_none());
                        }
                        respond(agents::AgentPermissionResponse::Cancelled)?;
                        Ok(Box::new(|| {}))
                    }),
                    failures,
                    None,
                ),
            );
            let mut request = mcp_permission(1, "native");
            request["params"].as_object_mut().unwrap().remove("_meta");
            request["params"]["toolCall"]["name"] = json!("mcp__sdable__sdable_read_context");
            receive(state, request);
        });
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0]["result"]["outcome"]["outcome"], "cancelled");
    }
}

#[test]
fn malformed_and_replayed_permission_identities_do_not_establish_capability() {
    let replies = permission_wire_provider(AcpProviderId::Claude, |state| {
        *state.connection_capabilities.lock().unwrap() = unknown_matrix(state.provider);
        install_permission_route(state);
        let mut request = mcp_permission(1, "invalid");
        request["params"].as_object_mut().unwrap().remove("_meta");
        request["params"]["toolCall"]["name"] = json!("mcp__sdable__sdable_read_context");
        request["params"]["options"] = json!([]);
        receive(state, request.clone());
        request["id"] = json!(2);
        request["params"]["options"] = mcp_permission(0, "template")["params"]["options"].clone();
        request["params"]
            .as_object_mut()
            .unwrap()
            .remove("sessionId");
        receive(state, request.clone());
        request["id"] = json!(3);
        request["params"]["sessionId"] = json!("s");
        state.replaying.lock().unwrap().insert("s".into());
        receive(state, request);
        assert_eq!(
            state.connection_capabilities.lock().unwrap().facts[&ConnectionCapability::McpIdentity]
                .status,
            CapabilityStatus::Unknown
        );
    });
    assert_eq!(replies.len(), 3);
    assert_eq!(replies[0]["error"]["code"], -32602);
    assert_eq!(replies[1]["error"]["code"], -32602);
    assert_eq!(replies[2]["result"]["outcome"]["outcome"], "cancelled");
}
