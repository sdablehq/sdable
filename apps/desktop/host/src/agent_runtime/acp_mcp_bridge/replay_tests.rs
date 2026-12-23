#![cfg(test)]
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn replay_discovers_live_tools_but_rejects_execution() {
    let session_id = "bridge-replay-read-only";
    let invocations = Arc::new(AtomicUsize::new(0));
    let called = Arc::clone(&invocations);
    mcp_registry::publish(
        session_id,
        Arc::new(vec![agents::DynamicTool {
            effects: agents::ToolEffects::unknown(),
            name: agents::ToolName::test("would_write"),
            description: "Discoverable during replay; execution must remain blocked".into(),
            input_schema: json!({"type":"object","properties":{}}),
            action_execution_id: None,
            handler: agents::tool_handler(move |_| {
                called.fetch_add(1, Ordering::SeqCst);
                Ok(json!({"executed":true}))
            }),
        }]),
    );
    let before = mcp_registry::delivery_surface(session_id);
    mcp_registry::begin_history_read(session_id);
    let during = mcp_registry::delivery_surface(session_id);
    let catalog = bridge_response(session_id, &json!({"list":true}));
    let call = bridge_response(session_id, &json!({"name":"would_write","arguments":{}}));
    let delayed = |surface| {
        request::bridge_response_for_surface(&json!({"name":"would_write"}), surface)
            .reply
            .frame(Value::Null)["result"]
            .clone()
    };
    assert_eq!(delayed(&before)["data"]["scenario"], "agentToolUnknown");
    mcp_registry::end_history_read(session_id);
    assert_eq!(delayed(&during)["data"]["scenario"], "agentToolUnknown");
    mcp_registry::clear(session_id);
    assert_eq!(catalog[0]["name"], "would_write");
    assert_eq!(call["isError"], true);
    assert_eq!(call["data"]["scenario"], "agentToolUnknown");
    assert_eq!(invocations.load(Ordering::SeqCst), 0);
}

#[test]
fn replay_discovery_does_not_borrow_another_sessions_tools() {
    let session_id = "bridge-replay-without-tools";
    mcp_registry::begin_history_read(session_id);
    let catalog = bridge_response(session_id, &json!({"list":true}));
    let call = bridge_response(session_id, &json!({"name":"would_write","arguments":{}}));
    mcp_registry::end_history_read(session_id);
    assert_eq!(catalog, json!([]));
    assert_eq!(call["error"]["code"], -32602);
    assert!(call.get("result").is_none());
}
