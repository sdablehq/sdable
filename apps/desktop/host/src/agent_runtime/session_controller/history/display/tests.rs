#![cfg(test)]
use super::super::tests::stream_part;
use super::*;
use sdable_core::session::{
    SessionEvent, SessionEventKind, SessionMessagePart, SessionMessagePartKind,
    SessionMessagePartStatus,
};

fn event(index: usize, parts: Vec<SessionMessagePart>) -> SessionEvent {
    SessionEvent {
        image_offsets: Vec::new(),
        provider_duration_ms: None,
        provider_turns: Vec::new(),
        images: Vec::new(),
        source: None,
        event_id: format!("assistant:{index}"),
        sequence: index as u64,
        kind: SessionEventKind::AssistantMessage,
        content: parts
            .iter()
            .filter(|part| part.kind == SessionMessagePartKind::Text)
            .map(|part| part.text.as_str())
            .collect(),
        parts,
        provider_turn_id: None,
        interrupted: false,
        replaces_event_id: None,
    }
}

fn large_cache(parts: Vec<SessionMessagePart>) -> HistoryCache {
    let cache = HistoryCache::default();
    cache
        .set_final_assistant("session", "assistant:0", String::new(), parts)
        .unwrap();
    cache
}

#[test]
fn page_parts_and_bytes_are_bounded_and_every_part_remains_reachable() {
    let parts: Vec<SessionMessagePart> = (0..2_000)
        .map(|index| stream_part(index, &format!("活动 {index} 内容")))
        .collect();
    let cache = large_cache(parts.clone());
    let (page, source) = cache.page_with_messages("session", None, 50).unwrap();
    assert_eq!(source.len(), 1);
    assert_eq!(source[0].parts.len(), 2_000);
    assert!(page.messages[0].parts.len() <= crate::DISPLAY_PAGE_MAX_PARTS);
    let serialized = serde_json::to_vec(&page).unwrap();
    assert!(
        serialized.len() <= crate::DISPLAY_PAGE_MAX_BYTES + 8 * 1024,
        "page payload was {} bytes",
        serialized.len()
    );
    let window = page.part_windows.first().expect("suffix window");
    assert_eq!(window.total, 2_000);
    assert!(window.start > 0);
    assert_eq!(page.messages[0].parts[0].id, parts[window.start].id);

    let mut cursor = window.start;
    let mut pages = Vec::new();
    while cursor > 0 {
        let earlier = cache
            .part_page("session", "assistant:0", Some(cursor), 64)
            .unwrap();
        assert!(!earlier.parts.is_empty());
        cursor = earlier.start;
        let more = earlier.has_more_before;
        pages.push(earlier.parts.into_iter().map(|part| part.id));
        if !more {
            break;
        }
    }
    let seen: Vec<String> = pages.into_iter().rev().flatten().collect();
    for (index, id) in seen.into_iter().enumerate() {
        assert_eq!(id, parts[index].id);
    }
}

#[test]
fn huge_unicode_text_is_inline_bounded_and_ranges_reconstruct_the_original() {
    let original = "界🌿".repeat(1_500_000);
    let mut part = stream_part(0, &original);
    part.status = SessionMessagePartStatus::Complete;
    let cache = large_cache(vec![part]);
    let (page, _) = cache.page_with_messages("session", None, 50).unwrap();
    let shown = &page.messages[0].parts[0];
    assert!(shown.text.len() <= crate::DISPLAY_FIELD_INLINE_BYTES);
    assert!(original.starts_with(&shown.text));
    let reference = page
        .content_ranges
        .iter()
        .find(|range| range.field == crate::AgentContentField::Text)
        .expect("text range");
    assert_eq!(reference.total_bytes, original.len());
    assert_eq!(reference.inline_bytes, shown.text.len());
    assert_eq!(
        reference.history_snapshot_generation,
        page.history_snapshot_generation
    );
    assert_eq!(reference.revision, page.message_revisions["assistant:0"]);

    let mut offset = reference.inline_bytes;
    let mut rebuilt = shown.text.clone();
    loop {
        let chunk = cache
            .content_range(
                "session",
                "assistant:0",
                Some("text:0"),
                crate::AgentContentField::Text,
                None,
                offset,
                crate::DISPLAY_RANGE_MAX_BYTES,
            )
            .unwrap();
        rebuilt.push_str(&chunk.value);
        match chunk.next_offset {
            Some(next) => offset = next,
            None => break,
        }
    }
    assert_eq!(rebuilt, original);
    assert!(
        cache
            .content_range(
                "session",
                "assistant:0",
                Some("text:0"),
                crate::AgentContentField::Text,
                None,
                1,
                16
            )
            .is_err(),
        "a non-boundary offset must not split a scalar"
    );
}

#[test]
fn failed_tool_values_keep_their_original_body_and_truncation_is_distinct() {
    let arguments = "参数".repeat(30_000);
    let result = "失败输出".repeat(40_000);
    let mut part = stream_part(0, "");
    part.kind = SessionMessagePartKind::ToolCall;
    part.status = SessionMessagePartStatus::Incomplete;
    part.arguments = Some(arguments.clone());
    part.result = Some(result.clone());
    let cache = large_cache(vec![part]);
    let (page, source) = cache.page_with_messages("session", None, 50).unwrap();
    let shown = &page.messages[0].parts[0];
    assert!(shown.arguments.as_deref().unwrap().len() <= crate::DISPLAY_FIELD_INLINE_BYTES);
    assert!(shown.result.as_deref().unwrap().len() <= crate::DISPLAY_FIELD_INLINE_BYTES);
    assert_eq!(
        source[0].parts[0].arguments.as_deref(),
        Some(arguments.as_str())
    );
    assert_eq!(source[0].parts[0].result.as_deref(), Some(result.as_str()));
    assert!(!shown.arguments_truncated);
    assert_eq!(shown.status, SessionMessagePartStatus::Incomplete);
    let fields: Vec<_> = page
        .content_ranges
        .iter()
        .map(|range| range.field)
        .collect();
    assert!(fields.contains(&crate::AgentContentField::Arguments));
    assert!(fields.contains(&crate::AgentContentField::Result));
    let full = cache
        .content_range(
            "session",
            "assistant:0",
            Some("text:0"),
            crate::AgentContentField::Result,
            None,
            0,
            crate::DISPLAY_RANGE_MAX_BYTES,
        )
        .unwrap();
    assert!(result.starts_with(&full.value));
    assert!(full.next_offset.is_some());
    assert!(!full.upstream_truncated);
}

#[test]
fn a_page_of_long_messages_stays_within_the_volume_budget_and_keeps_identities() {
    let cache = HistoryCache::default();
    for index in 0..50 {
        cache
            .set_final_assistant(
                "session",
                &format!("assistant:{index}"),
                format!("第{index}条正文").repeat(500),
                vec![stream_part(index, "正文")],
            )
            .unwrap();
    }
    let (page, source) = cache.page_with_messages("session", None, 50).unwrap();
    assert_eq!(source.len(), 50);
    assert_eq!(page.messages.len(), 50);
    let serialized = serde_json::to_vec(&page).unwrap();
    assert!(
        serialized.len() <= crate::DISPLAY_PAGE_MAX_BYTES + 16 * 1024,
        "50-message page was {} bytes",
        serialized.len()
    );
    assert_eq!(page.messages[49].event_id, "assistant:49");
    assert!(!page.messages[49].content.is_empty());
    assert!(
        page.content_ranges.len() > 1,
        "older bodies must be referenced instead of silently omitted"
    );
    assert!(
        page.part_windows.iter().any(|window| window.start > 0),
        "older messages expose their not-yet-read Part range"
    );
}

#[test]
fn many_inline_images_cannot_exceed_the_page_volume_budget() {
    let cache = HistoryCache::default();
    for index in 0..20 {
        let mut message = event(index, vec![stream_part(0, "image")]);
        message.images = vec!["i".repeat(20_000), "j".repeat(20_000)];
        cache.append_input("session", message).unwrap();
    }
    let (page, source) = cache.page_with_messages("session", None, 50).unwrap();
    assert_eq!(source.len(), 20);
    let serialized = serde_json::to_vec(&page).unwrap();
    assert!(
        serialized.len() <= crate::DISPLAY_PAGE_MAX_BYTES + 16 * 1024,
        "image-heavy page was {} bytes",
        serialized.len()
    );
    assert!(
        page.content_ranges
            .iter()
            .filter(|range| range.field == crate::AgentContentField::Image)
            .count()
            >= 20
    );
}

#[test]
fn images_over_the_inline_budget_are_referenced_not_embedded() {
    let mut message = event(0, vec![stream_part(0, "image")]);
    message.images = vec!["x".repeat(2_000_000), "small".into()];
    let cache = HistoryCache::default();
    cache.append_input("session", message).unwrap();
    let (page, _) = cache.page_with_messages("session", None, 50).unwrap();
    assert_eq!(page.messages[0].images, vec!["small".to_string()]);
    let reference = page
        .content_ranges
        .iter()
        .find(|range| range.field == crate::AgentContentField::Image)
        .expect("image range");
    assert_eq!(reference.index, Some(0));
    assert_eq!(reference.total_bytes, 2_000_000);
    let range = cache
        .content_range(
            "session",
            "assistant:0",
            None,
            crate::AgentContentField::Image,
            Some(0),
            1_999_990,
            64,
        )
        .unwrap();
    assert_eq!(range.value, "xxxxxxxxxx");
}

#[test]
fn large_live_append_becomes_a_capped_replacement_with_a_range() {
    let cache = HistoryCache::default();
    cache
        .append_input(
            "session",
            event(0, vec![stream_part(0, &"a".repeat(40_000))]),
        )
        .unwrap();
    let snapshot = AgentTurnSnapshot {
        acp_message_parts: Default::default(),
        provider_duration_ms: None,
        internal_retry: None,
        provider_turns: Vec::new(),
        native_tool_bindings: Vec::new(),
        tool_invocation_bindings: Vec::new(),
        context_preparation: None,
        parts: vec![stream_part(0, &"a".repeat(40_000 + 70_000))],
    };
    let update = cache
        .update_assistant("session", "assistant:0", &snapshot)
        .unwrap()
        .expect("visible update");
    assert_eq!(update.parts.len(), 1);
    assert!(!update.parts[0].append_text);
    assert!(update.parts[0].part.text.len() <= crate::DISPLAY_FIELD_INLINE_BYTES);
    assert!(
        update
            .content_ranges
            .iter()
            .any(|range| range.field == crate::AgentContentField::Text)
    );
    assert!(update.content_ranges.iter().all(|range| {
        range.history_snapshot_generation == update.history_snapshot_generation
            && range.revision == update.revision
    }));
    let range = cache
        .content_range(
            "session",
            "assistant:0",
            Some("text:0"),
            crate::AgentContentField::Text,
            None,
            update.parts[0].part.text.len(),
            1_024,
        )
        .unwrap();
    assert!(range.value.chars().all(|character| character == 'a'));
}

#[test]
fn upstream_truncation_stays_distinct_from_inline_capping() {
    let mut part = stream_part(0, "");
    part.kind = SessionMessagePartKind::ToolCall;
    part.status = SessionMessagePartStatus::Complete;
    part.arguments = Some("参数".repeat(100));
    part.result = Some("结果".repeat(100));
    part.arguments_truncated = true;
    part.result_truncated = true;
    let cache = large_cache(vec![part]);
    let (page, _) = cache.page_with_messages("session", None, 50).unwrap();
    let shown = &page.messages[0].parts[0];
    assert!(shown.arguments_truncated);
    assert!(shown.result_truncated);
    for field in [
        crate::AgentContentField::Arguments,
        crate::AgentContentField::Result,
    ] {
        let range = cache
            .content_range(
                "session",
                "assistant:0",
                Some("text:0"),
                field,
                None,
                0,
                crate::DISPLAY_RANGE_MAX_BYTES,
            )
            .unwrap();
        assert!(
            range.upstream_truncated,
            "upstream truncation must be reported for {field:?}"
        );
    }
}

#[test]
fn unrelated_part_updates_keep_another_parts_value_revision_valid() {
    let long = "甲".repeat(40_000);
    let first = stream_part(0, &long);
    let cache = large_cache(vec![first.clone(), stream_part(1, "乙")]);
    let (page, _) = cache.page_with_messages("session", None, 50).unwrap();
    let range = page
        .content_ranges
        .iter()
        .find(|range| {
            range.part_id.as_deref() == Some("text:0")
                && range.field == crate::AgentContentField::Text
        })
        .expect("long Part range");
    let original_revision = range.revision;

    let update = cache
        .update_assistant(
            "session",
            "assistant:0",
            &AgentTurnSnapshot {
                acp_message_parts: Default::default(),
                provider_duration_ms: None,
                internal_retry: None,
                provider_turns: Vec::new(),
                native_tool_bindings: Vec::new(),
                tool_invocation_bindings: Vec::new(),
                context_preparation: None,
                parts: vec![first.clone(), stream_part(1, "丙")],
            },
        )
        .unwrap()
        .expect("visible update");
    assert!(update.revision > original_revision);
    let chunk = cache
        .content_range(
            "session",
            "assistant:0",
            Some("text:0"),
            crate::AgentContentField::Text,
            None,
            range.inline_bytes,
            1_024,
        )
        .unwrap();
    assert_eq!(chunk.revision, original_revision);
    assert_eq!(
        chunk.history_snapshot_generation,
        range.history_snapshot_generation
    );
    assert!(long[range.inline_bytes..].starts_with(&chunk.value));

    cache
        .finish_assistant("session", "assistant:0", false, None)
        .unwrap();
    let settled = cache
        .content_range(
            "session",
            "assistant:0",
            Some("text:0"),
            crate::AgentContentField::Text,
            None,
            range.inline_bytes,
            1_024,
        )
        .unwrap();
    assert_eq!(settled.revision, original_revision);

    let replacement = stream_part(0, &"乙".repeat(40_000));
    let changed = cache
        .update_assistant(
            "session",
            "assistant:0",
            &AgentTurnSnapshot {
                acp_message_parts: Default::default(),
                provider_duration_ms: None,
                internal_retry: None,
                provider_turns: Vec::new(),
                native_tool_bindings: Vec::new(),
                tool_invocation_bindings: Vec::new(),
                context_preparation: None,
                parts: vec![replacement, stream_part(1, "丙")],
            },
        )
        .unwrap()
        .expect("visible update");
    let (page, _) = cache.page_with_messages("session", None, 50).unwrap();
    let updated = page
        .content_ranges
        .iter()
        .find(|range| {
            range.part_id.as_deref() == Some("text:0")
                && range.field == crate::AgentContentField::Text
        })
        .expect("updated long Part range");
    assert_eq!(updated.revision, changed.revision);
}

#[test]
fn native_part_identity_survives_bounded_page_and_live_wire_serialization() {
    let cache = HistoryCache::default();
    let mut known = stream_part(0, &"long text".repeat(crate::DISPLAY_FIELD_INLINE_BYTES));
    known.provider_turn_id = Some("native-turn".into());
    known.provider_item_id = Some("native-item".into());
    let unknown = stream_part(1, "unknown source");
    let snapshot = AgentTurnSnapshot {
        parts: vec![known.clone(), unknown.clone()],
        ..Default::default()
    };
    let live = cache
        .update_assistant("session", "assistant:0", &snapshot)
        .unwrap()
        .unwrap();
    let live: serde_json::Value =
        serde_json::from_slice(&serde_json::to_vec(&live).unwrap()).unwrap();
    let page = cache.page("session", None, 50).unwrap();
    let page: serde_json::Value =
        serde_json::from_slice(&serde_json::to_vec(&page).unwrap()).unwrap();
    for (value, path) in [(&page, "/messages/0/parts"), (&live, "/parts")] {
        let parts = value.pointer(path).unwrap().as_array().unwrap();
        for original in [&known, &unknown] {
            let serialized = parts
                .iter()
                .map(|part| part.get("part").unwrap_or(part))
                .find(|part| part["id"] == original.id)
                .unwrap();
            let restored: SessionMessagePart = serde_json::from_value(serialized.clone()).unwrap();
            assert_eq!(restored.provider_turn_id, original.provider_turn_id);
            assert_eq!(restored.provider_item_id, original.provider_item_id);
        }
    }
    assert!(!live["contentRanges"].as_array().unwrap().is_empty());
    assert!(!page["contentRanges"].as_array().unwrap().is_empty());
}

#[test]
fn large_standard_image_keeps_tool_content_inline_without_a_raw_range() {
    use sdable_core::session::{SessionToolContent, SessionToolData};
    let part = SessionMessagePart {
        tool_data: Some(SessionToolData {
            content: Some(vec![SessionToolContent::Image {
                source: format!(
                    "data:image/png;base64,{}",
                    "A".repeat(crate::DISPLAY_FIELD_INLINE_BYTES * 2)
                ),
            }]),
            ..SessionToolData::default()
        }),
        ..stream_part(0, "")
    };
    let mut ranges = Vec::new();
    let bounded = cap_part(&part, "assistant:0", &mut ranges, 1, 1);
    assert!(
        bounded
            .tool_data
            .expect("tool data")
            .content
            .is_some_and(|content| matches!(content[0], SessionToolContent::Image { .. }))
    );
    assert!(
        ranges
            .iter()
            .all(|range| range.field != crate::AgentContentField::ToolData)
    );
}

#[test]
fn large_tool_data_keeps_structured_identity_inline() {
    use sdable_core::session::{SessionToolContent, SessionToolData, SessionToolKind};
    let part = SessionMessagePart {
        tool_data: Some(SessionToolData {
            name: Some("mcp.sdable.read".into()),
            kind: Some(SessionToolKind::Read),
            parent_tool_call_id: Some("parent-call".into()),
            content: Some(vec![SessionToolContent::Text {
                text: "x".repeat(crate::DISPLAY_FIELD_INLINE_BYTES * 2),
            }]),
            ..SessionToolData::default()
        }),
        ..stream_part(0, "")
    };
    let mut ranges = Vec::new();
    let bounded = cap_part(&part, "assistant:0", &mut ranges, 1, 1);
    let data = bounded
        .tool_data
        .expect("structured tool data stays present");
    assert_eq!(data.name.as_deref(), Some("mcp.sdable.read"));
    assert_eq!(data.kind, Some(SessionToolKind::Read));
    assert_eq!(data.parent_tool_call_id.as_deref(), Some("parent-call"));
    assert!(
        data.content.is_none(),
        "bulky content moves to its explicit range"
    );
    assert!(
        ranges
            .iter()
            .any(|range| range.field == crate::AgentContentField::ToolData)
    );
}
