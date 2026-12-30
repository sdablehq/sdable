#![cfg(test)]

use super::*;
use SessionMessagePartKind::{Reasoning, Text, ToolCall};

#[test]
fn interleaved_delta_tool_and_thinking_keep_stream_order_and_call_identity() {
    let mut snapshot = AgentTurnSnapshot::default();
    let mut visible = Vec::new();
    for event in [
        json!({"event":"delta","text":"A"}),
        json!({"event":"delta","text":"1"}),
        json!({"event":"tool","callId":"first","status":"running","toolCall":{"name":"read","args":{"path":"a"}}}),
        json!({"event":"delta","text":"B"}),
        json!({"event":"tool","callId":"second","status":"running","toolCall":{"name":"write"}}),
        json!({"event":"thinking","text":"why"}),
        json!({"event":"tool","callId":"second","status":"failed"}),
        json!({"event":"tool","callId":"first","status":"completed","toolCall":{"result":"ok"}}),
        json!({"event":"thinking-completed"}),
        json!({"event":"thinking","text":"next"}),
        json!({"event":"delta","text":"C"}),
        json!({"event":"delta","text":"2"}),
    ] {
        apply_event(&mut snapshot, "run-1", &event, &mut |state, effect| {
            assert!(effect.content.is_visible());
            visible.push(state.parts.len());
        });
    }
    assert_eq!(visible, [1, 1, 2, 3, 4, 5, 5, 5, 5, 6, 7, 7]);
    assert_eq!(snapshot.assistant_text(), "A1BC2");
    let parts = &snapshot.parts;
    assert_eq!(
        parts
            .iter()
            .map(|part| (part.kind, part.text.as_str()))
            .collect::<Vec<_>>(),
        [
            (Text, "A1"),
            (ToolCall, ""),
            (Text, "B"),
            (ToolCall, ""),
            (Reasoning, "why"),
            (Reasoning, "next"),
            (Text, "C2")
        ]
    );
    assert_eq!(parts[0].id, "cursor:run-1:text");
    assert_eq!(parts[1].id, "cursor:run-1:tool:first");
    assert_eq!(parts[1].tool_name.as_deref(), Some("read"));
    assert_eq!(parts[1].arguments.as_deref(), Some(r#"{"path":"a"}"#));
    assert_eq!(parts[1].result.as_deref(), Some(r#""ok""#));
    assert_eq!(parts[1].status, SessionMessagePartStatus::Complete);
    assert_eq!(parts[3].status, SessionMessagePartStatus::Failed);
    assert_eq!(parts[4].status, SessionMessagePartStatus::Complete);
    let mut identities = std::collections::BTreeSet::new();
    for part in parts {
        assert_eq!(part.provider_turn_id.as_deref(), Some("run-1"));
        assert!(identities.insert(part.provider_item_id.as_deref().unwrap()));
    }
}

#[test]
fn missing_tool_ids_never_join_unrelated_events_or_claim_native_identity() {
    let mut snapshot = AgentTurnSnapshot::default();
    for id in [Value::Null, json!(" "), json!("tool")] {
        apply_event(
            &mut snapshot,
            "r",
            &json!({"event":"tool","callId":id,"status":"running"}),
            &mut |_, _| {},
        );
    }
    let parts = &snapshot.parts;
    assert_eq!(parts.len(), 3);
    assert_ne!(parts[0].id, parts[1].id);
    assert!(parts[0].provider_item_id.is_none());
    assert!(parts[1].provider_item_id.is_none());
    assert_eq!(parts[2].provider_item_id.as_deref(), Some("r:tool:tool"));
}

#[test]
fn turn_and_run_usage_are_separate_observations_without_inferred_or_duplicated_totals() {
    let turn = json!({
        "sessionId":"s","runId":"r","event":"usage",
        "usage":{"inputTokens":21,"outputTokens":4,"cacheReadTokens":10,"cacheWriteTokens":0,
            "reasoningTokens":2,"prompt":"private","unknownCounter":99}
    });
    let run = json!({
        "sessionId":"s","runId":"r","event":"turn-completed","text":"private",
        "usage":{"totalTokens":25,"inputTokens":21,"outputTokens":4}
    });
    assert_eq!(
        usage_observation("r", &turn),
        Some(json!({"sessionId":"s","runId":"r","scope":"turn","usage":{
            "inputTokens":21,"outputTokens":4,"cacheReadTokens":10,"cacheWriteTokens":0,
            "reasoningTokens":2
        }}))
    );
    assert_eq!(
        usage_observation("r", &run),
        Some(json!({"sessionId":"s","runId":"r","scope":"run","usage":{
            "totalTokens":25,"inputTokens":21,"outputTokens":4
        }}))
    );
    assert!(usage_observation("other", &run).is_none());
    let mut snapshot = AgentTurnSnapshot::default();
    for event in [turn, run] {
        apply_event(&mut snapshot, "r", &event, &mut |_, _| {
            panic!("usage must not emit visible content")
        });
    }
    assert!(snapshot.parts.is_empty());
    assert!(snapshot.provider_turns.is_empty());
}

#[test]
fn missing_or_malformed_usage_remains_unknown() {
    for usage in [
        Value::Null,
        json!({}),
        json!({"inputTokens":-1,"outputTokens":"4","totalTokens":2.5}),
    ] {
        let event = json!({"sessionId":"s","runId":"r","event":"usage","usage":usage});
        assert!(usage_observation("r", &event).is_none());
    }
}
