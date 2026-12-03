#![cfg(test)]
use super::*;

fn capabilities(version: u64) -> Value {
    json!({"_meta": {(CAPABILITY): {"version": version}}})
}

fn event(session_id: &str, value: Value) -> Value {
    json!({
        "method": "session/update",
        "params": {
            "sessionId": session_id,
            "update": {
                "sessionUpdate": "session_info_update",
                "_meta": {(CAPABILITY): value}
            }
        }
    })
}

fn turn_started(request_id: &str, session_id: &str, turn_id: &str) -> Value {
    json!({
        "version": 1,
        "requestId": request_id,
        "threadId": session_id,
        "turnId": turn_id,
        "type": "turn_started"
    })
}

fn response_item(
    request_id: &str,
    session_id: &str,
    turn_id: &str,
    item_id: &str,
    kinds: &[&str],
) -> Value {
    json!({
        "version": 1,
        "requestId": request_id,
        "threadId": session_id,
        "turnId": turn_id,
        "type": "response_item",
        "itemId": item_id,
        "kinds": kinds
    })
}

fn turn_completed(request_id: &str, session_id: &str, turn_id: &str) -> Value {
    json!({
        "version": 1,
        "requestId": request_id,
        "threadId": session_id,
        "turnId": turn_id,
        "type": "turn_completed"
    })
}

#[test]
fn negotiated_observation_requires_matching_request_session_and_native_turn() {
    assert!(begin(&json!({}), "session", "request").is_none());
    assert!(begin(&capabilities(2), "session", "request").is_none());

    let mut observation = begin(&capabilities(1), "session", "request").unwrap();
    assert_eq!(
        observation.prompt_meta(),
        json!({(CAPABILITY): {"version": 1, "requestId": "request"}})
    );
    let mut snapshot = AgentTurnSnapshot::default();

    assert!(
        !observation
            .apply(
                &mut snapshot,
                &event("other-session", turn_started("request", "session", "turn"))
            )
            .unwrap()
    );
    assert!(
        !observation
            .apply(
                &mut snapshot,
                &event("session", turn_started("other-request", "session", "turn"))
            )
            .unwrap()
    );
    assert!(
        !observation
            .apply(
                &mut snapshot,
                &event(
                    "session",
                    response_item(
                        "request",
                        "session",
                        "turn",
                        "item",
                        &["compaction.auto_fallback_prompt"]
                    )
                )
            )
            .unwrap()
    );
    assert_eq!(snapshot.context_preparation, None);

    assert!(
        !observation
            .apply(
                &mut snapshot,
                &event("session", turn_started("request", "session", "turn"))
            )
            .unwrap()
    );
    assert!(
        !observation
            .apply(
                &mut snapshot,
                &event(
                    "session",
                    response_item(
                        "request",
                        "session",
                        "other-turn",
                        "item",
                        &["compaction.auto_fallback_prompt"]
                    )
                )
            )
            .unwrap()
    );
    assert!(
        !observation
            .apply(
                &mut snapshot,
                &event(
                    "session",
                    response_item(
                        "request",
                        "session",
                        "turn",
                        "budget",
                        &["token_budget.reminder"]
                    )
                )
            )
            .unwrap()
    );
    assert!(
        observation
            .apply(
                &mut snapshot,
                &event(
                    "session",
                    response_item(
                        "request",
                        "session",
                        "turn",
                        "item",
                        &["compaction.auto_fallback_prompt"]
                    )
                )
            )
            .unwrap()
    );
    assert_eq!(
        snapshot.context_preparation,
        Some(ContextPreparation::ContextCompaction)
    );
}

#[test]
fn duplicate_raw_items_are_ignored_and_a_later_cycle_can_show_again() {
    let mut observation = begin(&capabilities(1), "session", "request").unwrap();
    let mut snapshot = AgentTurnSnapshot::default();
    observation
        .apply(
            &mut snapshot,
            &event("session", turn_started("request", "session", "turn")),
        )
        .unwrap();
    let marker = event(
        "session",
        response_item(
            "request",
            "session",
            "turn",
            "item-one",
            &["compaction.auto_fallback_prompt"],
        ),
    );
    assert!(observation.apply(&mut snapshot, &marker).unwrap());
    assert!(!observation.apply(&mut snapshot, &marker).unwrap());

    let mut ordinary_tool = json!({
        "method": "session/update",
        "params": {"sessionId": "session", "update": {
            "sessionUpdate": "tool_call", "toolCallId": "ordinary-tool"
        }}
    });
    assert!(!observation.apply(&mut snapshot, &ordinary_tool).unwrap());
    assert_eq!(
        snapshot.context_preparation,
        Some(ContextPreparation::ContextCompaction)
    );

    let formal = snapshot.part_mut(
        "formal-part",
        sdable_core::session::SessionMessagePartKind::ToolCall,
    );
    formal.activity_kind = Some(SessionActivityKind::ContextCompaction);
    ordinary_tool["params"]["update"]["toolCallId"] = json!("formal-part");
    assert!(observation.apply(&mut snapshot, &ordinary_tool).unwrap());
    assert_eq!(snapshot.context_preparation, None);
    assert_eq!(snapshot.parts[0].id, "formal-part");
    assert!(!observation.apply(&mut snapshot, &marker).unwrap());
    assert_eq!(snapshot.context_preparation, None);

    snapshot.context_preparation = Some(ContextPreparation::ContextCompaction);
    ordinary_tool["params"]["update"]["sessionUpdate"] = json!("tool_call_update");
    ordinary_tool["params"]["update"]["status"] = json!("complete");
    assert!(observation.apply(&mut snapshot, &ordinary_tool).unwrap());
    assert_eq!(snapshot.context_preparation, None);

    let next_marker = event(
        "session",
        response_item(
            "request",
            "session",
            "turn",
            "item-two",
            &["compaction.auto_fallback_prompt"],
        ),
    );
    assert!(observation.apply(&mut snapshot, &next_marker).unwrap());
    assert_eq!(
        snapshot.context_preparation,
        Some(ContextPreparation::ContextCompaction)
    );
}

#[test]
fn a_new_native_turn_rebinds_within_one_request_and_completion_closes_only_it() {
    let mut observation = begin(&capabilities(1), "session", "request").unwrap();
    let mut snapshot = AgentTurnSnapshot::default();
    observation
        .apply(
            &mut snapshot,
            &event("session", turn_started("request", "session", "turn-one")),
        )
        .unwrap();
    let old_marker = event(
        "session",
        response_item(
            "request",
            "session",
            "turn-one",
            "old-item",
            &["compaction.auto_fallback_prompt"],
        ),
    );
    assert!(observation.apply(&mut snapshot, &old_marker).unwrap());
    assert_eq!(
        snapshot.context_preparation,
        Some(ContextPreparation::ContextCompaction)
    );

    assert!(
        observation
            .apply(
                &mut snapshot,
                &event("session", turn_started("request", "session", "turn-two")),
            )
            .unwrap()
    );
    assert_eq!(snapshot.context_preparation, None);
    assert!(!observation.apply(&mut snapshot, &old_marker).unwrap());
    assert_eq!(snapshot.context_preparation, None);

    let current_marker = event(
        "session",
        response_item(
            "request",
            "session",
            "turn-two",
            "current-item",
            &["compaction.auto_fallback_prompt"],
        ),
    );
    assert!(observation.apply(&mut snapshot, &current_marker).unwrap());
    assert!(
        !observation
            .apply(
                &mut snapshot,
                &event("session", turn_started("request", "session", "turn-one")),
            )
            .unwrap()
    );
    assert!(!observation.apply(&mut snapshot, &old_marker).unwrap());
    assert_eq!(
        snapshot.context_preparation,
        Some(ContextPreparation::ContextCompaction)
    );

    assert!(
        observation
            .apply(
                &mut snapshot,
                &event("session", turn_completed("request", "session", "turn-two")),
            )
            .unwrap()
    );
    assert_eq!(snapshot.context_preparation, None);
    assert!(!observation.apply(&mut snapshot, &current_marker).unwrap());
    assert_eq!(snapshot.context_preparation, None);
}
