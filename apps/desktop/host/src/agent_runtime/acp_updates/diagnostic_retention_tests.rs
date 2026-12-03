#![cfg(test)]
use super::*;

fn apply(snapshot: &mut AgentTurnSnapshot, update: Value) {
    apply_acp_session_update(
        snapshot,
        &json!({"method":"session/update", "params":{"update":update}}),
        AcpProviderId::Codex,
    )
    .unwrap();
}

#[test]
fn failed_and_inflight_tools_survive_success_pressure_and_serialization() {
    let mut snapshot = AgentTurnSnapshot::default();
    let output = format!(
        "Capture target identity missing\n{}\nEND",
        "诊断".repeat(100_000)
    );
    apply(
        &mut snapshot,
        json!({"sessionUpdate":"tool_call", "toolCallId":"failure", "title":"mcp.sdable.sdable_preview_session", "status":"in_progress", "rawInput":{"action":"connect", "context":"x".repeat(20_000), "token":"private-secret"}, "rawOutput":{"message":output}}),
    );
    let before = snapshot.parts[0].clone();
    for index in 0..8 {
        apply(
            &mut snapshot,
            json!({"sessionUpdate":"tool_call", "toolCallId":format!("success-{index}"), "status":"completed", "rawOutput":{"text":"s".repeat(70_000)}}),
        );
    }
    apply(
        &mut snapshot,
        json!({"sessionUpdate":"tool_call_update", "toolCallId":"failure", "status":"failed"}),
    );
    let failed = &snapshot.parts[0];
    assert_eq!(failed.arguments, before.arguments);
    assert_eq!(failed.result, before.result);
    assert!(!failed.arguments_truncated && !failed.result_truncated);
    assert!(
        !failed
            .arguments
            .as_ref()
            .unwrap()
            .contains("private-secret")
    );
    assert_eq!(
        serde_json::from_str::<Value>(failed.result.as_ref().unwrap()).unwrap()["message"],
        output
    );
    let encoded = serde_json::to_string(failed).unwrap();
    let restored: sdable_core::session::SessionMessagePart =
        serde_json::from_str(&encoded).unwrap();
    assert_eq!(restored.result, failed.result);
    let success_bytes: usize = snapshot
        .parts
        .iter()
        .skip(1)
        .map(|part| part.result.as_deref().unwrap_or("").len())
        .sum();
    assert!(success_bytes <= agents::TURN_TOOL_BYTES);
}

#[test]
fn large_running_output_is_bounded_only_when_it_succeeds() {
    let mut snapshot = AgentTurnSnapshot::default();
    apply(
        &mut snapshot,
        json!({"sessionUpdate":"tool_call", "toolCallId":"run", "status":"in_progress", "content":[{"type":"content","content":{"type":"text","text":"界".repeat(100_000)}}]}),
    );
    assert!(
        !snapshot.parts[0]
            .tool_data
            .as_ref()
            .unwrap()
            .content_truncated
    );
    apply(
        &mut snapshot,
        json!({"sessionUpdate":"tool_call_update", "toolCallId":"run", "status":"completed"}),
    );
    let data = snapshot.parts[0].tool_data.as_ref().unwrap();
    assert!(data.content_truncated);
    assert!(
        serde_json::to_vec(data.content.as_ref().unwrap())
            .unwrap()
            .len()
            <= agents::TOOL_RESULT_BYTES
    );
    assert!(snapshot.parts[0].result.is_none());
}

#[test]
fn direct_failed_output_preserves_images_policy_and_full_diagnostic() {
    let mut snapshot = AgentTurnSnapshot::default();
    apply(
        &mut snapshot,
        json!({"sessionUpdate":"tool_call", "toolCallId":"fail", "status":"failed", "rawOutput":{"detail":"x".repeat(100_000), "content":[{"mimeType":"image/png", "data":"image-secret"}], "password":"password-secret"}}),
    );
    let part = &snapshot.parts[0];
    assert!(!part.result_truncated);
    let output: Value = serde_json::from_str(part.result.as_ref().unwrap()).unwrap();
    assert_eq!(output["detail"].as_str().unwrap().len(), 100_000);
    assert!(!part.result.as_ref().unwrap().contains("image-secret"));
    assert!(!part.result.as_ref().unwrap().contains("password-secret"));
}
