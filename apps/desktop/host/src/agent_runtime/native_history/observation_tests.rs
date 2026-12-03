#![cfg(test)]
use super::*;
use connection_capabilities::{
    CapabilityFact, CapabilityStatus, ConnectionCapabilities, ConnectionCapability as C,
};

fn matrix() -> Arc<Mutex<ConnectionCapabilities>> {
    Arc::new(Mutex::new(ConnectionCapabilities::negotiate(
        &json!({"agentCapabilities":{"loadSession":true,"_meta":{
            HISTORY_READ_KEY:{"version":1,"pagination":{"version":1,"method":HISTORY_READ_METHOD}}
        }}}),
        provider_definition(AcpProviderId::Codex),
    )))
}
fn update(session: &str) -> Value {
    json!({"sessionUpdate":"tool_call","toolCallId":"item","title":"Read","status":"completed",
        "_meta":{"sdable.com/native-facts":{"version":1,"sessionId":session,
            "turn":{"id":"turn","durationMs":17},"itemId":"item",
            "invocationId":"invocation","mcpServer":"sdable","mcpTool":"sdable_read_context"}}})
}
fn read(
    matrix: Arc<Mutex<ConnectionCapabilities>>,
    updates: Vec<Value>,
    paginated: bool,
) -> Result<Vec<ReplayedMessage>, ErrorInput> {
    if paginated {
        PageResponse {
            version: 1,
            session_id: "native-session".into(),
            scope: AgentNativeHistoryScope::Messages,
            turn_id: None,
            next_cursor: None,
            backwards_cursor: None,
            has_earlier: false,
            range_complete: true,
            updates,
        }
        .project(
            AgentNativeHistoryRequest::latest("native-session", 2),
            AcpProviderId::Codex,
            matrix,
        )
        .map(|page| page.messages)
    } else {
        let mut replay = acp_history_replay::ReplayMessages::new(matrix);
        for update in updates {
            replay.update(&json!({"method":"session/update","params":{"sessionId":"native-session","update":update}}), AcpProviderId::Codex)?;
        }
        replay.finish()
    }
}
#[test]
fn history_native_observation_updates_same_matrix_after_validation_and_recovers() {
    for paginated in [false, true] {
        let matrix = matrix();
        let unrelated = self::matrix();
        let before = matrix.lock().unwrap().facts.clone();
        for invalid in [
            {
                let mut value = update("native-session");
                value["_meta"]["sdable.com/native-facts"]["version"] = json!(2);
                value
            },
            update("wrong-session"),
            {
                let mut value = update("native-session");
                value["_meta"]["sdable.com/native-facts"]["mcpServer"] = json!("wrong-server");
                value
            },
        ] {
            assert!(read(Arc::clone(&matrix), vec![invalid], paginated).is_err());
            assert_eq!(matrix.lock().unwrap().facts, before);
        }
        let messages = read(
            Arc::clone(&matrix),
            vec![update("native-session")],
            paginated,
        )
        .unwrap();
        assert_eq!(messages[0].event.provider_turn_id.as_deref(), Some("turn"));
        assert_eq!(messages[0].event.provider_turns[0].duration_ms, Some(17));
        assert_eq!(
            messages[0].event.parts[0].provider_item_id.as_deref(),
            Some("item")
        );
        let facts = &matrix.lock().unwrap().facts;
        for capability in [C::NativeTurnFacts, C::NativeDuration, C::McpIdentity] {
            assert_eq!(facts[&capability].status, CapabilityStatus::Supported);
            assert!(
                facts[&capability]
                    .source
                    .contains("validated native history observation")
            );
        }
        for (key, value) in &before {
            if ![C::NativeTurnFacts, C::NativeDuration, C::McpIdentity].contains(key) {
                assert_eq!(&facts[key], value);
            }
        }
        assert_eq!(unrelated.lock().unwrap().facts, before);
    }
}
#[test]
fn history_unknown_absence_failed_transport_and_unsupported_facts_do_not_leak() {
    for paginated in [false, true] {
        let matrix = matrix();
        let absent = json!({"sessionUpdate":"agent_message_chunk","messageId":"ordinary","content":{"type":"text","text":"ordinary"}});
        let ordinary = read(Arc::clone(&matrix), vec![absent.clone()], paginated).unwrap();
        assert!(ordinary[0].event.provider_turn_id.is_none());
        assert_eq!(
            matrix.lock().unwrap().facts[&C::NativeTurnFacts].status,
            CapabilityStatus::Unknown
        );
        read(
            Arc::clone(&matrix),
            vec![update("native-session")],
            paginated,
        )
        .unwrap();
        matrix.lock().unwrap().transport_failed("disconnected");
        let failed = read(
            Arc::clone(&matrix),
            vec![update("native-session")],
            paginated,
        )
        .unwrap();
        assert!(failed[0].event.provider_turn_id.is_none());
        assert!(failed[0].event.provider_turns.is_empty());
        assert_eq!(
            matrix.lock().unwrap().facts[&C::NativeTurnFacts].status,
            CapabilityStatus::Failed
        );
        let replacement = self::matrix();
        assert_eq!(
            replacement.lock().unwrap().facts[&C::NativeTurnFacts].status,
            CapabilityStatus::Unknown
        );
        let recovered = read(
            Arc::clone(&replacement),
            vec![update("native-session"), absent],
            paginated,
        )
        .unwrap();
        assert!(recovered.last().unwrap().event.provider_turn_id.is_none());
        replacement.lock().unwrap().facts.insert(
            C::NativeDuration,
            CapabilityFact::unsupported("no duration contract", "test declaration"),
        );
        let no_duration = read(
            Arc::clone(&replacement),
            vec![update("native-session")],
            paginated,
        )
        .unwrap();
        assert_eq!(
            no_duration[0].event.provider_turn_id.as_deref(),
            Some("turn")
        );
        assert!(no_duration[0].event.provider_turns[0].duration_ms.is_none());
        assert!(replacement.lock().unwrap().supports(C::PaginatedHistory));
    }
}

#[test]
fn native_binding_projection_requires_the_same_connection_mcp_admission() {
    for paginated in [false, true] {
        for admitted in [false, true] {
            let matrix = matrix();
            if !admitted {
                matrix.lock().unwrap().facts.insert(
                    C::McpIdentity,
                    CapabilityFact::unsupported("No MCP identity contract", "initialize"),
                );
            }
            let bindings = if paginated {
                PageResponse {
                    version: 1,
                    session_id: "native-session".into(),
                    scope: AgentNativeHistoryScope::Messages,
                    turn_id: None,
                    next_cursor: None,
                    backwards_cursor: None,
                    has_earlier: false,
                    range_complete: true,
                    updates: vec![update("native-session")],
                }
                .project(
                    AgentNativeHistoryRequest::latest("native-session", 2),
                    AcpProviderId::Codex,
                    Arc::clone(&matrix),
                )
                .unwrap()
                .native_tool_bindings
            } else {
                let mut replay = acp_history_replay::ReplayMessages::new(Arc::clone(&matrix));
                replay
                    .update(
                        &json!({"method":"session/update", "params":{
                    "sessionId":"native-session", "update":update("native-session")}}),
                        AcpProviderId::Codex,
                    )
                    .unwrap();
                replay.native_tool_bindings()
            };
            assert_eq!(matrix.lock().unwrap().supports(C::McpIdentity), admitted);
            if admitted {
                assert_eq!(bindings.len(), 1);
                assert_eq!(bindings[0].invocation_id, "invocation");
                assert_eq!(bindings[0].tool_name, "sdable_read_context");
                assert_eq!(bindings[0].provider_session_id, "native-session");
                assert_eq!(bindings[0].provider_turn_id, "turn");
            } else {
                assert!(bindings.is_empty());
                assert!(matrix.lock().unwrap().supports(C::NativeTurnFacts));
                assert!(matrix.lock().unwrap().supports(C::NativeDuration));
            }
        }
    }
}
