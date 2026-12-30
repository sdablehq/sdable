#![cfg(test)]
use super::*;
use sdable_core::session::{SessionActivityKind, SessionMessagePhase};

fn apply(
    cache: &HistoryCache,
    snapshot: &mut AgentTurnSnapshot,
    update: Value,
) -> Option<crate::AgentMessageUpdatePayload> {
    let effect = apply_acp_session_update(
        snapshot,
        &json!({
            "method": "session/update", "params": {"update": update}
        }),
        AcpProviderId::Codex,
    )
    .unwrap();
    effect
        .is_visible()
        .then(|| {
            cache
                .apply_update("session", "assistant:turn", snapshot, effect)
                .unwrap()
        })
        .flatten()
}

fn chunk(kind: &str, id: &str, text: &str) -> Value {
    json!({"sessionUpdate": kind, "messageId": id, "content": {"type": "text", "text": text}})
}

fn assert_readback(cache: &HistoryCache, snapshot: &AgentTurnSnapshot, revision: u64) {
    let (page, messages) = cache.page_with_messages("session", None, 50).unwrap();
    let full = cache.messages("session").unwrap().0;
    assert_eq!(page.message_revisions["assistant:turn"], revision);
    assert_eq!(full[0].parts, snapshot.parts);
    assert_eq!(full[0].content, snapshot.assistant_text());
    assert_eq!(messages.as_slice(), full.as_slice());
    assert!(
        page.messages[0].parts.len() <= snapshot.parts.len(),
        "a display page never invents Parts"
    );
    assert!(
        page.messages[0].content.len() <= crate::DISPLAY_FIELD_INLINE_BYTES,
        "display content stays within the inline budget"
    );
    assert!(
        snapshot
            .assistant_text()
            .starts_with(&page.messages[0].content)
    );
}

#[test]
fn acp_chunks_append_exactly_to_long_and_earlier_parts_without_replacing_other_content() {
    let cache = HistoryCache::default();
    let mut snapshot = AgentTurnSnapshot::default();
    let prefix = "既有内容🌿".repeat(16_000);
    let mut revision = 0;
    let updates = [
        chunk("agent_message_chunk", "a", &prefix),
        chunk("agent_thought_chunk", "a", "reasoning"),
        chunk("agent_message_chunk", "b", "later message"),
    ]
    .into_iter()
    .chain((0..1000).map(|index| {
        chunk(
            if index % 3 == 0 {
                "agent_thought_chunk"
            } else {
                "agent_message_chunk"
            },
            "a",
            "新增🌿",
        )
    }));
    for raw in updates {
        let text = raw["content"]["text"].as_str().unwrap().to_owned();
        let update = apply(&cache, &mut snapshot, raw).unwrap();
        assert_eq!(update.revision, revision + 1);
        revision = update.revision;
        assert_eq!(update.parts.len(), 1);
        let change = &update.parts[0];
        if change.append_text {
            assert_eq!(change.part.text, text);
        } else {
            assert!(change.part.text.len() <= crate::DISPLAY_FIELD_INLINE_BYTES);
        }
    }
    assert_eq!(
        cache.messages("session").unwrap().0[0].parts,
        snapshot.parts
    );
    assert_readback(&cache, &snapshot, revision);
    assert!(snapshot.assistant_text().ends_with("later message"));
}

#[test]
fn metadata_only_chunk_and_control_observation_preserve_text_and_duplicate_silence() {
    let cache = HistoryCache::default();
    let mut snapshot = AgentTurnSnapshot::default();
    apply(
        &cache,
        &mut snapshot,
        chunk("agent_message_chunk", "a", "答复🌿"),
    )
    .unwrap();
    let mut metadata = chunk("agent_message_chunk", "a", "");
    metadata["_meta"] = json!({"codex":{"phase":"final_answer"}});
    let update = apply(&cache, &mut snapshot, metadata.clone()).unwrap();
    assert!(update.parts[0].append_text);
    assert!(update.parts[0].part.text.is_empty());
    assert_eq!(
        update.parts[0].part.message_phase,
        Some(SessionMessagePhase::FinalAnswer)
    );
    assert!(apply(&cache, &mut snapshot, metadata).is_none());
    assert!(apply(&cache, &mut snapshot, chunk("agent_message_chunk", "a", "")).is_none());
    assert_readback(&cache, &snapshot, update.revision);
    snapshot.context_preparation = Some(agents::ContextPreparation::ContextCompaction);
    let hint = cache
        .apply_update(
            "session",
            "assistant:turn",
            &snapshot,
            AcpSessionUpdateEffect::ControlOnly,
        )
        .unwrap()
        .unwrap();
    assert!(hint.parts.is_empty());
    assert_readback(&cache, &snapshot, hint.revision);
    assert!(
        cache
            .apply_update(
                "session",
                "assistant:turn",
                &snapshot,
                AcpSessionUpdateEffect::ControlOnly
            )
            .unwrap()
            .is_none()
    );
}

#[test]
fn late_reasoning_channels_reach_live_payload_and_paginated_cache() {
    for (kind, category, wire_category) in [
        (
            "summary",
            SessionActivityKind::ReasoningSummary,
            "reasoningSummary",
        ),
        ("raw", SessionActivityKind::Thinking, "thinking"),
    ] {
        for middle in ["", "B"] {
            let cache = HistoryCache::default();
            let mut snapshot = AgentTurnSnapshot::default();
            let first = apply(
                &cache,
                &mut snapshot,
                chunk("agent_thought_chunk", "item", "A"),
            )
            .unwrap();
            let original = first.parts[0].part.clone();
            assert_eq!(original.activity_kind, None);

            let mut metadata = chunk("agent_thought_chunk", "item", middle);
            metadata["_meta"] = json!({"sdable":{"reasoning":{"version":1,"kind":kind}}});
            let update = apply(&cache, &mut snapshot, metadata).unwrap();
            assert_eq!(update.revision, first.revision + 1);
            assert_eq!(update.parts.len(), 1);
            let change = &update.parts[0];
            assert_eq!(change.part.id, original.id);
            assert_eq!(change.part.status, original.status);
            assert_eq!(change.part.activity_kind, Some(category));
            assert_eq!(
                serde_json::to_value(&update).unwrap()["parts"][0]["part"]["activityKind"],
                wire_category
            );
            let visible_text = if change.append_text {
                format!("{}{}", original.text, change.part.text)
            } else {
                change.part.text.clone()
            };
            assert_eq!(visible_text, format!("A{middle}"));
            assert_readback(&cache, &snapshot, update.revision);
            assert_eq!(
                cache.page("session", None, 50).unwrap().messages[0].parts,
                snapshot.parts
            );

            let mut repeated = chunk("agent_thought_chunk", "item", "");
            repeated["_meta"] = json!({"sdable":{"reasoning":{"version":1,"kind":kind}}});
            assert!(apply(&cache, &mut snapshot, repeated).is_none());
            assert_readback(&cache, &snapshot, update.revision);

            let tail = apply(
                &cache,
                &mut snapshot,
                chunk("agent_thought_chunk", "item", "C"),
            )
            .unwrap();
            assert_eq!(tail.parts.len(), 1);
            assert!(tail.parts[0].append_text);
            assert_eq!(tail.parts[0].part.text, "C");
            assert_eq!(tail.parts[0].part.activity_kind, Some(category));
            assert_eq!(snapshot.parts.len(), 1);
            assert_eq!(snapshot.parts[0].id, original.id);
            assert_eq!(snapshot.parts[0].text, format!("A{middle}C"));
            assert_eq!(snapshot.parts[0].status, original.status);
            assert_readback(&cache, &snapshot, tail.revision);
            let page = cache.page("session", None, 50).unwrap();
            assert_eq!(page.messages[0].parts, snapshot.parts);
            assert_eq!(page.messages[0].content, "");

            cache
                .finish_assistant("session", "assistant:turn", false, Some("turn".into()))
                .unwrap();
            let page = cache.page("session", None, 50).unwrap();
            assert_eq!(page.messages[0].parts[0].activity_kind, Some(category));
            assert_eq!(page.messages[0].parts[0].text, format!("A{middle}C"));
            assert_eq!(
                page.messages[0].parts[0].status,
                SessionMessagePartStatus::Complete
            );
        }
    }
}

#[test]
fn reasoning_channels_reach_live_cache_pagination_and_existing_turn_settlement() {
    for interrupted in [false, true] {
        let cache = HistoryCache::default();
        let mut snapshot = AgentTurnSnapshot::default();
        let mut first = chunk("agent_thought_chunk", "item", "public summary");
        first["_meta"] = json!({"sdable":{"reasoning":{"version":1,"kind":"summary"}}});
        let first_update = apply(&cache, &mut snapshot, first).unwrap();
        assert_eq!(
            first_update.parts[0].part.activity_kind,
            Some(sdable_core::session::SessionActivityKind::ReasoningSummary)
        );
        let update = apply(
            &cache,
            &mut snapshot,
            chunk("agent_thought_chunk", "item", " tail"),
        )
        .unwrap();
        assert_readback(&cache, &snapshot, update.revision);
        let mut raw = chunk("agent_thought_chunk", "item", "raw detail");
        raw["_meta"] = json!({"sdable":{"reasoning":{"version":1,"kind":"raw"}}});
        let update = apply(&cache, &mut snapshot, raw).unwrap();
        assert_readback(&cache, &snapshot, update.revision);
        cache
            .finish_assistant(
                "session",
                "assistant:turn",
                interrupted,
                Some("turn".into()),
            )
            .unwrap();
        let page = cache.page("session", None, 50).unwrap();
        let event = &page.messages[0];
        assert_eq!(event.interrupted, interrupted);
        assert_eq!(event.content, "");
        assert_eq!(event.parts[0].text, "public summary tail");
        assert_eq!(event.parts[1].text, "raw detail");
        assert_eq!(event.parts[0].id, "acp-reasoning:item:summary");
        assert_eq!(event.parts[1].id, "acp-reasoning:item:raw");
        assert_eq!(
            serde_json::to_value(&event.parts[0]).unwrap()["activityKind"],
            "reasoningSummary"
        );
        assert_eq!(
            serde_json::to_value(&event.parts[1]).unwrap()["activityKind"],
            "thinking"
        );
        let expected_status = if interrupted {
            SessionMessagePartStatus::Incomplete
        } else {
            SessionMessagePartStatus::Complete
        };
        assert!(
            event
                .parts
                .iter()
                .all(|part| part.status == expected_status)
        );
    }
}

#[test]
fn acp_tool_replacements_and_terminal_failure_remain_exact_after_text_append() {
    let cache = HistoryCache::default();
    let mut snapshot = AgentTurnSnapshot::default();
    apply(
        &cache,
        &mut snapshot,
        chunk("agent_message_chunk", "a", "before"),
    )
    .unwrap();
    for raw in [
        json!({"sessionUpdate":"tool_call", "toolCallId":"tool", "title":"run", "status":"in_progress", "rawOutput":"long output"}),
        chunk("agent_message_chunk", "a", " after"),
        json!({"sessionUpdate":"tool_call_update", "toolCallId":"tool", "status":"failed", "rawOutput":"error"}),
    ] {
        let update = apply(&cache, &mut snapshot, raw).unwrap();
        assert_readback(&cache, &snapshot, update.revision);
    }
    assert_eq!(
        serde_json::from_str::<Value>(snapshot.parts[1].result.as_deref().unwrap()).unwrap(),
        json!("error")
    );
    assert_eq!(snapshot.parts[1].status, SessionMessagePartStatus::Failed);
    cache
        .finish_assistant(
            "session",
            "assistant:turn",
            true,
            Some("provider-turn".into()),
        )
        .unwrap();
    let page = cache.page("session", None, 50).unwrap();
    assert_eq!(page.messages[0].content, "before after");
    assert!(page.messages[0].interrupted);
    assert_eq!(
        page.messages[0]
            .parts
            .iter()
            .map(|part| part.status)
            .collect::<Vec<_>>(),
        [
            SessionMessagePartStatus::Incomplete,
            SessionMessagePartStatus::Failed
        ]
    );
}

#[test]
fn native_receipt_is_durable_before_the_first_visible_assistant_update() {
    let (_directory, controller, guard, session) =
        crate::agent_runtime::session_controller::user_input::tests::fixture();
    guard.mark_running().unwrap();
    controller
        .bind_opened_provider_session(
            session.as_str(),
            "provider-session",
            std::path::Path::new("/work"),
        )
        .unwrap();
    let mut snapshot = AgentTurnSnapshot {
        provider_turns: vec![sdable_core::session::SessionProviderTurn {
            provider_turn_id: "accepted-run".to_owned(),
            started_at_ms: None,
            completed_at_ms: None,
            duration_ms: None,
        }],
        ..Default::default()
    };
    let payload = controller
        .update_stream(
            session.as_str(),
            &snapshot,
            AcpSessionUpdateEffect::NotSessionUpdate.with_native_change(true),
        )
        .unwrap();
    assert!(payload.is_none());
    assert!(
        controller
            .history_messages(session.as_str())
            .unwrap()
            .0
            .is_empty()
    );
    assert_eq!(
        controller
            .read_session(&session)
            .unwrap()
            .turn(guard.turn_id())
            .unwrap()
            .provider_turns,
        snapshot.provider_turns
    );
    snapshot
        .part_mut("text", sdable_core::session::SessionMessagePartKind::Text)
        .text = "first".into();
    let payload = controller
        .update_stream(
            session.as_str(),
            &snapshot,
            AcpSessionUpdateEffect::VisibleChanged.with_native_change(false),
        )
        .unwrap()
        .unwrap();
    assert_eq!(payload.revision, 1);
    assert_eq!(payload.provider_turns[0].provider_turn_id, "accepted-run");
    assert_eq!(
        controller
            .history_messages(session.as_str())
            .unwrap()
            .0
            .len(),
        1
    );
}

#[test]
fn native_only_duration_before_text_is_durable_but_does_not_create_an_event() {
    let (_directory, controller, guard, session) =
        crate::agent_runtime::session_controller::user_input::tests::fixture();
    guard.mark_running().unwrap();
    controller
        .bind_opened_provider_session(session.as_str(), "provider", std::path::Path::new("/work"))
        .unwrap();
    let snapshot = AgentTurnSnapshot {
        provider_duration_ms: Some(1234),
        ..Default::default()
    };
    let update = controller
        .update_stream(
            session.as_str(),
            &snapshot,
            AcpSessionUpdateEffect::NotSessionUpdate.with_native_change(true),
        )
        .unwrap();
    assert!(update.is_none());
    assert!(
        controller
            .history_messages(session.as_str())
            .unwrap()
            .0
            .is_empty()
    );
    let store = controller.read_session(&session).unwrap();
    assert_eq!(
        store.turn(guard.turn_id()).unwrap().provider_duration_ms,
        Some(1234)
    );
}

#[test]
fn native_only_duration_withdrawal_clears_existing_timing_without_changing_text() {
    check_native_duration_change(Some(1234), None);
}

#[test]
fn native_only_duration_after_text_is_visible_without_another_chunk() {
    check_native_duration_change(None, Some(1234));
}

fn check_native_duration_change(previous: Option<u64>, next: Option<u64>) {
    let (_directory, controller, guard, session) =
        crate::agent_runtime::session_controller::user_input::tests::fixture();
    guard.mark_running().unwrap();
    controller
        .bind_opened_provider_session(session.as_str(), "provider", std::path::Path::new("/work"))
        .unwrap();
    let mut snapshot = AgentTurnSnapshot {
        provider_duration_ms: previous,
        ..Default::default()
    };
    snapshot.part_mut("text", SessionMessagePartKind::Text).text = "visible".into();
    let visible = controller
        .update_stream(
            session.as_str(),
            &snapshot,
            AcpSessionUpdateEffect::VisibleChanged.with_native_change(previous.is_some()),
        )
        .unwrap()
        .unwrap();
    let page = || controller.history_page(session.as_str(), None, 50).unwrap();
    let before = page();
    assert_eq!(before.messages.len(), 1);
    assert_eq!(before.messages[0].provider_duration_ms, previous);
    snapshot.provider_duration_ms = next;
    snapshot.parts[0].text = "not a content update".into();
    let update = controller
        .update_stream(
            session.as_str(),
            &snapshot,
            AcpSessionUpdateEffect::NotSessionUpdate.with_native_change(true),
        )
        .unwrap();
    let store = controller.read_session(&session).unwrap();
    assert_eq!(
        store.turn(guard.turn_id()).unwrap().provider_duration_ms,
        next
    );
    drop(store);
    let after = page();
    assert_eq!(after.messages.len(), 1);
    assert_eq!(after.messages[0].content, "visible");
    assert_eq!(after.messages[0].parts, before.messages[0].parts);
    assert_eq!(after.messages[0].provider_duration_ms, next);
    let update = update.expect("Existing assistant timing must reach live consumers");
    assert_eq!(update.event_id, visible.event_id);
    assert_eq!(update.revision, visible.revision + 1);
    assert_eq!(update.provider_duration_ms, next);
    assert!(update.parts.is_empty());
}
