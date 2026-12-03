#![cfg(test)]
use super::*;
use crate::agent_runtime::native_facts::apply;

fn notification(update: Value) -> Value {
    json!({"method":"session/update","params":{"sessionId":"native-session","update":update}})
}
fn update(status: &str) -> Value {
    json!({"sessionUpdate":"tool_call", "toolCallId":"tool", "name":"actual_tool",
        "title":"Readable title", "kind":"execute", "status":status,
        "rawOutput":{"diagnostic":"native failure"},
        "_meta":{(KEY):{"version":1,"sessionId":"native-session","itemId":"tool",
            "turn":{"id":"native-turn","startedAtMs":10000,"completedAtMs":12000,"durationMs":1700}}}})
}

#[test]
fn live_and_history_keep_the_same_native_identity_time_and_explicit_failure() {
    let notification = notification(update("failed"));
    let mut live = AgentTurnSnapshot::default();
    apply_acp_session_update(&mut live, &notification, AcpProviderId::Codex).unwrap();
    apply(&mut live, &notification, AcpProviderId::Codex).unwrap();
    let mut replay = crate::agent_runtime::acp_history_replay::ReplayMessages::default();
    replay.update(&notification, AcpProviderId::Codex).unwrap();
    let messages = replay.finish().unwrap();
    let event = &messages[0].event;
    assert_eq!(event.provider_turn_id.as_deref(), Some("native-turn"));
    assert_eq!(event.provider_turns, live.provider_turns);
    assert_eq!(event.parts, live.parts);
    assert_eq!(event.parts[0].status, SessionMessagePartStatus::Failed);
    assert_eq!(event.parts[0].provider_item_id.as_deref(), Some("tool"));
    assert_eq!(
        event.parts[0].tool_data.as_ref().unwrap().name.as_deref(),
        Some("actual_tool")
    );
    assert_eq!(event.provider_turns[0].duration_ms, Some(1700));
}

#[test]
fn omitted_native_times_retain_earlier_facts_and_another_turn_never_overwrites_them() {
    let mut snapshot = AgentTurnSnapshot::default();
    apply(
        &mut snapshot,
        &notification(update("in_progress")),
        AcpProviderId::Codex,
    )
    .unwrap();
    let info = |turn| {
        notification(json!({"sessionUpdate":"session_info_update", "_meta":{
        (KEY):{"version":1,"sessionId":"native-session", "turn":{"id":turn}}}}))
    };
    apply(&mut snapshot, &info("native-turn"), AcpProviderId::Codex).unwrap();
    apply(&mut snapshot, &info("other-turn"), AcpProviderId::Codex).unwrap();
    assert_eq!(snapshot.provider_turns.len(), 2);
    assert_eq!(snapshot.provider_turns[0].started_at_ms, Some(10000));
    assert_eq!(snapshot.provider_turns[1].started_at_ms, None);
}

#[test]
fn native_facts_cannot_reassign_an_existing_part_or_cross_a_session() {
    let mut snapshot = AgentTurnSnapshot::default();
    let value = notification(update("in_progress"));
    apply_acp_session_update(&mut snapshot, &value, AcpProviderId::Codex).unwrap();
    apply(&mut snapshot, &value, AcpProviderId::Codex).unwrap();
    let mut changed = value.clone();
    changed["params"]["update"]["_meta"][KEY]["turn"]["id"] = json!("other");
    assert!(apply(&mut snapshot, &changed, AcpProviderId::Codex).is_err());
    changed["params"]["sessionId"] = json!("other-session");
    assert!(apply(&mut snapshot, &changed, AcpProviderId::Codex).is_err());
}

#[test]
fn live_turn_binding_requires_the_exact_dispatch_receipt() {
    let mut live = LiveNativeFacts::new("native-session", "prompt-request");
    let mut capabilities = connection_capabilities::ConnectionCapabilities::negotiate(
        &json!({"agentCapabilities":{"_meta":{(KEY):{"version":1}}}}),
        provider_definition(AcpProviderId::Codex),
    );
    let mut snapshot = AgentTurnSnapshot::default();
    let mut observed = notification(update("in_progress"));
    observed["params"]["update"]["_meta"][KEY]["requestId"] = json!("prompt-request");
    live.apply(&mut snapshot, &observed, &mut capabilities)
        .unwrap();
    assert!(
        snapshot.provider_turns.is_empty(),
        "a native string alone cannot establish the dispatch binding"
    );
    let mut bound = notification(json!({"sessionUpdate":"session_info_update","_meta":{
        (KEY):{"version":1,"sessionId":"native-session","requestId":"other-request",
            "binding":true,"turn":{"id":"native-turn"}}}}));
    live.apply(&mut snapshot, &bound, &mut capabilities)
        .unwrap();
    assert!(snapshot.provider_turns.is_empty());
    bound["params"]["update"]["_meta"][KEY]["requestId"] = json!("prompt-request");
    live.apply(&mut snapshot, &bound, &mut capabilities)
        .unwrap();
    assert_eq!(snapshot.provider_turns[0].provider_turn_id, "native-turn");
    assert_eq!(snapshot.provider_turns[0].started_at_ms, Some(10000));
}

#[test]
fn private_facts_are_not_borrowed_by_other_providers_and_invalid_contracts_fail() {
    let wire = update("completed");
    for provider in [
        AcpProviderId::Claude,
        AcpProviderId::Cursor,
        AcpProviderId::OpenCode,
        AcpProviderId::Custom,
    ] {
        assert!(
            crate::agent_runtime::native_facts::NativeFacts::from_update(&wire, provider)
                .unwrap()
                .is_none()
        );
    }
    let mut invalid = wire.clone();
    invalid["_meta"][KEY]["version"] = json!(2);
    assert!(parse(&invalid).is_err());
    invalid = wire;
    invalid["_meta"][KEY]["invocationId"] = json!("incomplete-invocation");
    assert!(parse(&invalid).is_err());
}

mod live_admission_tests;
