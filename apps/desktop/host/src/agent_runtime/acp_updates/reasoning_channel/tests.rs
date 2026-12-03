#![cfg(test)]
use super::*;
use crate::agent_runtime::acp_history_replay::ReplayMessages;
use serde_json::json;

fn chunk(id: &str, text: &str, metadata: Value) -> Value {
    json!({"method":"session/update","params":{"sessionId":"session","update":{
        "sessionUpdate":"agent_thought_chunk", "messageId":id,
        "content":{"type":"text","text":text},
        "_meta":{"sdable":{"reasoning":metadata}}
    }}})
}

fn channel(kind: &str) -> Value {
    json!({"version":1,"kind":kind})
}

fn assert_empty_late_channel_refines_existing_reasoning(kind: &str) {
    let mut snapshot = AgentTurnSnapshot::default();
    apply_acp_session_update(
        &mut snapshot,
        &chunk("item", "A", Value::Null),
        AcpProviderId::Custom,
    )
    .unwrap();
    let original = snapshot.parts[0].clone();
    let effect = apply_acp_session_update(
        &mut snapshot,
        &chunk("item", "", channel(kind)),
        AcpProviderId::Custom,
    )
    .unwrap();
    assert_eq!(
        snapshot.parts[0].activity_kind,
        Some(if kind == "summary" {
            SessionActivityKind::ReasoningSummary
        } else {
            SessionActivityKind::Thinking
        }),
        "{kind}: a valid metadata-only update must refine the existing Part"
    );
    assert!(effect.is_visible(), "{kind}: metadata must reach consumers");
    apply_acp_session_update(
        &mut snapshot,
        &chunk("item", "C", Value::Null),
        AcpProviderId::Custom,
    )
    .unwrap();
    assert_eq!(snapshot.parts.len(), 1);
    assert_eq!(snapshot.parts[0].id, original.id);
    assert_eq!(snapshot.parts[0].status, original.status);
    assert_eq!(snapshot.parts[0].text, "AC");
    assert_eq!(snapshot.assistant_text(), "");
}

#[test]
fn empty_late_summary_refines_existing_reasoning_before_omitted_continuation() {
    assert_empty_late_channel_refines_existing_reasoning("summary");
}

#[test]
fn empty_late_raw_refines_existing_reasoning_before_omitted_continuation() {
    assert_empty_late_channel_refines_existing_reasoning("raw");
}

#[test]
fn shared_channels_do_not_require_native_history_time_or_governance_facts() {
    for provider in [
        AcpProviderId::Codex,
        AcpProviderId::Claude,
        AcpProviderId::Custom,
    ] {
        let mut capabilities = connection_capabilities::ConnectionCapabilities::negotiate(
            &json!({"agentCapabilities":{}}),
            provider_definition(provider),
        );
        let before = capabilities.facts.clone();
        let mut snapshot = AgentTurnSnapshot::default();
        for kind in ["summary", "raw"] {
            apply_acp_session_update_with_capabilities(
                &mut snapshot,
                &chunk("item", kind, channel(kind)),
                provider,
                &mut capabilities,
            )
            .unwrap();
        }
        assert_eq!(snapshot.parts.len(), 2);
        assert_eq!(
            snapshot.parts[0].activity_kind,
            Some(SessionActivityKind::ReasoningSummary)
        );
        assert_eq!(
            snapshot.parts[1].activity_kind,
            Some(SessionActivityKind::Thinking)
        );
        assert!(
            snapshot
                .parts
                .iter()
                .all(|part| part.provider_item_id.is_none() && part.provider_turn_id.is_none())
        );
        assert!(snapshot.provider_turns.is_empty());
        assert!(snapshot.native_tool_bindings.is_empty());
        assert!(snapshot.tool_invocation_bindings.is_empty());
        assert_eq!(capabilities.facts, before);
    }
}

fn assert_late_channel_continues_unknown_part(kind: &str) {
    let mut snapshot = AgentTurnSnapshot::default();
    apply_acp_session_update(
        &mut snapshot,
        &chunk("item", "A", Value::Null),
        AcpProviderId::Custom,
    )
    .unwrap();
    let original = snapshot.parts[0].clone();
    apply_acp_session_update(
        &mut snapshot,
        &chunk("item", "B", channel(kind)),
        AcpProviderId::Custom,
    )
    .unwrap();
    let continuation = apply_acp_session_update(
        &mut snapshot,
        &chunk("item", "C", Value::Null),
        AcpProviderId::Custom,
    );
    assert!(
        continuation.is_ok(),
        "{kind}: {continuation:?}; parts={:?}",
        snapshot.parts
    );
    assert_eq!(snapshot.parts.len(), 1);
    let part = &snapshot.parts[0];
    assert_eq!(part.id, original.id);
    assert_eq!(part.status, original.status);
    assert_eq!(part.text, "ABC");
    assert_eq!(
        part.activity_kind,
        Some(if kind == "summary" {
            SessionActivityKind::ReasoningSummary
        } else {
            SessionActivityKind::Thinking
        })
    );
    assert_eq!(snapshot.assistant_text(), "");
}

#[test]
fn late_summary_channel_continues_unknown_part() {
    assert_late_channel_continues_unknown_part("summary");
}

#[test]
fn late_raw_channel_continues_unknown_part() {
    assert_late_channel_continues_unknown_part("raw");
}

fn late_channel_chunks_with_middle(kind: &str, middle: &str) -> Vec<Value> {
    let mut omitted = chunk("item", "C", Value::Null);
    omitted["params"]["update"]
        .as_object_mut()
        .unwrap()
        .remove("_meta");
    vec![
        chunk("item", "A", Value::Null),
        chunk("item", middle, channel(kind)),
        omitted,
    ]
}

fn late_channel_chunks(kind: &str) -> Vec<Value> {
    late_channel_chunks_with_middle(kind, "B")
}

#[test]
fn late_channel_preserves_native_identity_and_history_replay() {
    for kind in ["summary", "raw"] {
        for middle in ["", "B"] {
            let mut snapshot = AgentTurnSnapshot::default();
            let mut replay = ReplayMessages::default();
            for mut update in late_channel_chunks_with_middle(kind, middle) {
                update["params"]["update"]["_meta"]["sdable.com/native-facts"] = json!({
                    "version":1,"sessionId":"session","turn":{"id":"turn"},"itemId":"item"
                });
                apply_acp_session_update(&mut snapshot, &update, AcpProviderId::Codex).unwrap();
                native_facts::apply(&mut snapshot, &update, AcpProviderId::Codex).unwrap();
                replay.update(&update, AcpProviderId::Codex).unwrap();
                assert_eq!(snapshot.parts.len(), 1);
                assert_eq!(snapshot.parts[0].id, "acp-reasoning:item");
                assert_eq!(snapshot.parts[0].provider_item_id.as_deref(), Some("item"));
                assert_eq!(snapshot.parts[0].provider_turn_id.as_deref(), Some("turn"));
            }
            assert_eq!(snapshot.parts[0].text, format!("A{middle}C"));
            assert_eq!(
                snapshot.parts[0].activity_kind,
                Some(if kind == "summary" {
                    SessionActivityKind::ReasoningSummary
                } else {
                    SessionActivityKind::Thinking
                })
            );
            let events = replay.finish().unwrap();
            assert_eq!(events.len(), 1);
            assert_eq!(events[0].event.content, "");
            let mut expected = snapshot.parts;
            expected[0].status = SessionMessagePartStatus::Incomplete;
            assert_eq!(events[0].event.parts, expected);
        }
    }
}

#[test]
fn late_channel_does_not_reset_observed_settlement() {
    for kind in ["summary", "raw"] {
        for middle in ["", "B"] {
            for completed in [false, true] {
                let mut snapshot = AgentTurnSnapshot::default();
                let updates = late_channel_chunks_with_middle(kind, middle);
                apply_acp_session_update(&mut snapshot, &updates[0], AcpProviderId::Custom)
                    .unwrap();
                if completed {
                    crate::agent_runtime::acp_host::settle_completed_prompt(&mut snapshot, false);
                } else {
                    snapshot.mark_running_incomplete();
                }
                let status = snapshot.parts[0].status;
                for update in &updates[1..] {
                    apply_acp_session_update(&mut snapshot, update, AcpProviderId::Custom).unwrap();
                    assert_eq!(snapshot.parts.len(), 1);
                    assert_eq!(snapshot.parts[0].status, status);
                }
                assert_eq!(snapshot.parts[0].text, format!("A{middle}C"));
            }
        }
    }
}

#[test]
fn empty_channel_without_an_existing_part_does_not_create_or_backfill_reasoning() {
    for kind in ["summary", "raw"] {
        let mut snapshot = AgentTurnSnapshot::default();
        let empty = chunk("item", "", channel(kind));
        let effect =
            apply_acp_session_update(&mut snapshot, &empty, AcpProviderId::Custom).unwrap();
        assert_eq!(effect, AcpSessionUpdateEffect::ControlOnly);
        assert!(snapshot.parts.is_empty());
        let mut replay = ReplayMessages::default();
        replay.update(&empty, AcpProviderId::Custom).unwrap();
        assert!(replay.finish().unwrap().is_empty());
        apply_acp_session_update(
            &mut snapshot,
            &chunk("item", "C", Value::Null),
            AcpProviderId::Custom,
        )
        .unwrap();
        assert_eq!(snapshot.parts.len(), 1);
        assert_eq!(snapshot.parts[0].activity_kind, None);
        assert_eq!(snapshot.parts[0].text, "C");
    }
}

#[test]
fn late_channel_and_an_independent_channel_remain_distinct_and_unambiguous() {
    for (first, second) in [("summary", "raw"), ("raw", "summary")] {
        let mut snapshot = AgentTurnSnapshot::default();
        for update in late_channel_chunks(first) {
            apply_acp_session_update(&mut snapshot, &update, AcpProviderId::Custom).unwrap();
        }
        for (kind, text) in [(second, "other"), (first, "D"), (second, " tail")] {
            apply_acp_session_update(
                &mut snapshot,
                &chunk("item", text, channel(kind)),
                AcpProviderId::Custom,
            )
            .unwrap();
        }
        assert_eq!(snapshot.parts.len(), 2);
        assert_eq!(snapshot.parts[0].id, "acp-reasoning:item");
        assert_eq!(snapshot.parts[0].text, "ABCD");
        assert_eq!(snapshot.parts[1].id, format!("acp-reasoning:item:{second}"));
        assert_eq!(snapshot.parts[1].text, "other tail");
        assert_ne!(
            snapshot.parts[0].activity_kind,
            snapshot.parts[1].activity_kind
        );
        let before = snapshot.parts.clone();
        let error = apply_acp_session_update(
            &mut snapshot,
            &chunk("item", "unassignable", Value::Null),
            AcpProviderId::Custom,
        )
        .unwrap_err();
        assert!(error.as_error().to_string().contains("ambiguous"));
        assert_eq!(snapshot.parts, before);
    }
}

#[test]
fn conflicting_category_on_the_same_part_rejects_text_without_mutation() {
    for (kind, conflicting) in [
        ("summary", SessionActivityKind::Thinking),
        ("raw", SessionActivityKind::ReasoningSummary),
    ] {
        let mut snapshot = AgentTurnSnapshot::default();
        apply_acp_session_update(
            &mut snapshot,
            &chunk("item", "original", channel(kind)),
            AcpProviderId::Custom,
        )
        .unwrap();
        snapshot.parts[0].activity_kind = Some(conflicting);
        let before = snapshot.parts.clone();
        let error = apply_acp_session_update(
            &mut snapshot,
            &chunk("item", "must not publish", channel(kind)),
            AcpProviderId::Custom,
        )
        .unwrap_err();
        assert!(
            error
                .as_error()
                .to_string()
                .contains("conflicts for the same Part")
        );
        assert_eq!(snapshot.parts, before);
    }
}

#[test]
fn summary_and_raw_keep_distinct_parts_native_identity_and_answer_exclusion() {
    for provider in [
        AcpProviderId::Codex,
        AcpProviderId::Claude,
        AcpProviderId::Cursor,
        AcpProviderId::OpenCode,
        AcpProviderId::Custom,
    ] {
        let mut snapshot = AgentTurnSnapshot::default();
        for (kind, text) in [("summary", "公开摘要"), ("raw", "raw text")] {
            let mut update = chunk("item", text, channel(kind));
            update["params"]["update"]["_meta"]["sdable.com/native-facts"] = json!({
                "version":1,"sessionId":"session","turn":{"id":"turn"},"itemId":"item"
            });
            apply_acp_session_update(&mut snapshot, &update, provider).unwrap();
            if provider == AcpProviderId::Codex {
                native_facts::apply(&mut snapshot, &update, provider).unwrap();
            }
        }
        assert_eq!(snapshot.parts.len(), 2);
        assert_eq!(snapshot.parts[0].id, "acp-reasoning:item:summary");
        assert_eq!(
            snapshot.parts[0].activity_kind,
            Some(SessionActivityKind::ReasoningSummary)
        );
        assert_eq!(snapshot.parts[1].id, "acp-reasoning:item:raw");
        assert_eq!(
            snapshot.parts[1].activity_kind,
            Some(SessionActivityKind::Thinking)
        );
        assert_eq!(snapshot.parts[0].text, "公开摘要");
        assert_eq!(snapshot.parts[1].text, "raw text");
        assert_eq!(snapshot.assistant_text(), "");
        if provider == AcpProviderId::Codex {
            assert!(
                snapshot
                    .parts
                    .iter()
                    .all(|part| part.provider_item_id.as_deref() == Some("item")
                        && part.provider_turn_id.as_deref() == Some("turn"))
            );
        }
    }
}

#[test]
fn omitted_channel_continues_the_known_part_and_preserves_category_and_text() {
    for kind in ["summary", "raw"] {
        let mut snapshot = AgentTurnSnapshot::default();
        apply_acp_session_update(
            &mut snapshot,
            &chunk("item", "first", channel(kind)),
            AcpProviderId::Custom,
        )
        .unwrap();
        let tail = chunk("item", " tail", Value::Null);
        apply_acp_session_update(&mut snapshot, &tail, AcpProviderId::Custom).unwrap();
        assert_eq!(snapshot.parts.len(), 1);
        assert_eq!(snapshot.parts[0].text, "first tail");
        assert_eq!(
            snapshot.parts[0].activity_kind,
            Some(if kind == "summary" {
                SessionActivityKind::ReasoningSummary
            } else {
                SessionActivityKind::Thinking
            })
        );
        assert_eq!(snapshot.parts[0].status, SessionMessagePartStatus::Running);
    }
}

#[test]
fn unsupported_chunk_status_does_not_override_existing_reasoning_settlement() {
    let mut snapshot = AgentTurnSnapshot::default();
    let mut update = chunk("item", "complete summary", channel("summary"));
    update["params"]["update"]["status"] = json!("completed");
    apply_acp_session_update(&mut snapshot, &update, AcpProviderId::Custom).unwrap();
    assert_eq!(
        snapshot.parts[0].activity_kind,
        Some(SessionActivityKind::ReasoningSummary)
    );
    assert_eq!(snapshot.parts[0].status, SessionMessagePartStatus::Running);
    assert_eq!(snapshot.parts[0].text, "complete summary");
}

#[test]
fn absent_or_unsupported_channels_remain_unknown_without_inference() {
    for metadata in [
        Value::Null,
        json!({"version":2,"kind":"summary"}),
        channel("future"),
    ] {
        let mut snapshot = AgentTurnSnapshot::default();
        apply_acp_session_update(
            &mut snapshot,
            &chunk("item", "Summary: I am thinking", metadata),
            AcpProviderId::Codex,
        )
        .unwrap();
        assert_eq!(snapshot.parts[0].id, "acp-reasoning:item");
        assert_eq!(snapshot.parts[0].activity_kind, None);
    }
}

#[test]
fn malformed_reasoning_metadata_fails_before_publishing_text() {
    for metadata in [
        json!("summary"),
        json!({"kind":"summary"}),
        json!({"version":"1","kind":"summary"}),
        json!({"version":1}),
        json!({"version":1,"kind":true}),
    ] {
        let mut snapshot = AgentTurnSnapshot::default();
        let error = apply_acp_session_update(
            &mut snapshot,
            &chunk("item", "text", metadata),
            AcpProviderId::Custom,
        )
        .unwrap_err();
        assert!(
            error
                .as_error()
                .to_string()
                .contains("ACP Sdable reasoning")
        );
        assert!(snapshot.parts.is_empty());
    }
}

#[test]
fn shared_and_private_channels_must_agree() {
    use ReasoningChannel::{Raw, Summary};
    assert_eq!(agree(Some(Summary), Some(Summary)).unwrap(), Some(Summary));
    assert_eq!(agree(None, Some(Raw)).unwrap(), Some(Raw));
    assert!(agree(Some(Summary), Some(Raw)).is_err());
}

#[test]
fn omitted_channel_cannot_guess_between_two_observed_streams() {
    let mut snapshot = AgentTurnSnapshot::default();
    for kind in ["summary", "raw"] {
        apply_acp_session_update(
            &mut snapshot,
            &chunk("item", kind, channel(kind)),
            AcpProviderId::Custom,
        )
        .unwrap();
    }
    let before = snapshot.parts.clone();
    let error = apply_acp_session_update(
        &mut snapshot,
        &chunk("item", "unassignable", Value::Null),
        AcpProviderId::Custom,
    )
    .unwrap_err();
    assert!(error.as_error().to_string().contains("ambiguous"));
    assert_eq!(snapshot.parts, before);
}

#[test]
fn reasoning_metadata_never_reclassifies_prose_or_creates_signature_only_parts() {
    let mut snapshot = AgentTurnSnapshot::default();
    apply_acp_session_update(
        &mut snapshot,
        &chunk("empty", "", channel("summary")),
        AcpProviderId::Custom,
    )
    .unwrap();
    assert!(snapshot.parts.is_empty());
    let mut prose = chunk("item", "Answer", channel("summary"));
    prose["params"]["update"]["sessionUpdate"] = json!("agent_message_chunk");
    apply_acp_session_update(&mut snapshot, &prose, AcpProviderId::Custom).unwrap();
    assert_eq!(snapshot.parts[0].kind, SessionMessagePartKind::Text);
    assert_eq!(snapshot.parts[0].activity_kind, None);
    assert_eq!(snapshot.assistant_text(), "Answer");
}

#[test]
fn history_replays_only_supplied_channels_without_local_body_recovery() {
    for _reload in 0..2 {
        let mut replay = ReplayMessages::default();
        for (id, text, metadata) in [
            ("item", "summary", channel("summary")),
            ("item", "raw", channel("raw")),
            ("old", "unknown", Value::Null),
        ] {
            replay
                .update(&chunk(id, text, metadata), AcpProviderId::Custom)
                .unwrap();
        }
        let events = replay.finish().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event.content, "");
        let parts = &events[0].event.parts;
        assert_eq!(parts.len(), 3);
        assert_eq!(
            parts
                .iter()
                .map(|part| part.activity_kind)
                .collect::<Vec<_>>(),
            [
                Some(SessionActivityKind::ReasoningSummary),
                Some(SessionActivityKind::Thinking),
                None
            ]
        );
        assert!(
            parts
                .iter()
                .all(|part| part.status == SessionMessagePartStatus::Incomplete)
        );
        assert_eq!(
            parts
                .iter()
                .map(|part| part.id.as_str())
                .collect::<Vec<_>>(),
            [
                "acp-reasoning:item:summary",
                "acp-reasoning:item:raw",
                "acp-reasoning:old"
            ]
        );
    }
}
