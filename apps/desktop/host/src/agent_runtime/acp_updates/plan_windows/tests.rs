#![cfg(test)]
use super::*;

fn apply(snapshot: &mut AgentTurnSnapshot, update: Value) {
    apply_acp_session_update(
        snapshot,
        &json!({"method":"session/update","params":{"update":update}}),
        AcpProviderId::Codex,
    )
    .unwrap();
}
fn plan(snapshot: &mut AgentTurnSnapshot, entries: Value) {
    apply(snapshot, json!({"sessionUpdate":"plan","entries":entries}));
}
fn call(snapshot: &mut AgentTurnSnapshot, id: &str, status: &str) {
    apply(
        snapshot,
        json!({"sessionUpdate":"tool_call","toolCallId":id,"title":"mcp.sdable.sdable_read_context","status":status}),
    );
}

#[test]
fn plan_windows_preserve_revision_completion_late_failure_and_replay() {
    let mut snapshot = AgentTurnSnapshot::default();
    call(&mut snapshot, "before", "in_progress");
    plan(&mut snapshot, json!([]));
    assert_eq!(snapshot.parts.len(), 1);
    plan(
        &mut snapshot,
        json!([{"content":"read","priority":"high","status":"in_progress"}]),
    );
    call(&mut snapshot, "inside", "in_progress");
    call(&mut snapshot, "before", "completed");
    plan(
        &mut snapshot,
        json!([{"content":"verify","priority":"low","status":"pending"},{"content":"read","priority":"high","status":"completed"}]),
    );
    plan(&mut snapshot, json!([]));
    assert!(!window(&snapshot.parts[1]).unwrap().closed);
    call(&mut snapshot, "after-empty", "completed");
    plan(
        &mut snapshot,
        json!([{"content":"revised","priority":"high","status":"completed"}]),
    );
    call(&mut snapshot, "outside", "completed");
    plan(
        &mut snapshot,
        json!([{"content":"revised","priority":"high","status":"completed"}]),
    );
    plan(
        &mut snapshot,
        json!([{"content":"new","priority":"high","status":"pending"}]),
    );
    call(&mut snapshot, "new-call", "in_progress");
    apply(
        &mut snapshot,
        json!({"sessionUpdate":"tool_call_update","toolCallId":"inside","status":"failed","rawOutput":{"error":"late diagnostic"}}),
    );
    snapshot.mark_running_incomplete();
    let encoded = serde_json::to_string(&snapshot.parts).unwrap();
    let parts: Vec<sdable_core::session::SessionMessagePart> =
        serde_json::from_str(&encoded).unwrap();
    let windows: Vec<_> = parts.iter().filter_map(window).collect();
    assert_eq!(windows.len(), 2);
    assert_eq!(windows[0].tool_call_ids, ["inside", "after-empty"]);
    assert!(windows[0].closed);
    assert_eq!(windows[1].tool_call_ids, ["new-call"]);
    assert!(!windows[1].closed);
    assert_eq!(windows[1].entries[0]["status"], "pending");
    let failure = parts.iter().find(|part| part.id == "inside").unwrap();
    assert_eq!(failure.status, SessionMessagePartStatus::Failed);
    assert!(failure.result.as_ref().unwrap().contains("late diagnostic"));
}
