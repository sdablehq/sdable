#![cfg(test)]
use super::*;

fn user(text: &str) -> Value {
    json!({"method":"session/update","params":{"update":{"sessionUpdate":"user_message_chunk","content":{"type":"text","text":text}}}})
}

fn identified_user(text: &str, id: &str) -> Value {
    let mut value = user(text);
    value["params"]["update"]["messageId"] = json!(id);
    value
}

#[test]
fn agent_message_content_blocks_replay_in_original_order() {
    let mut replay = ReplayMessages::default();
    for content in [
        json!({"type":"text","text":"before"}),
        json!({"type":"image","data":"aGVsbG8=","mimeType":"image/png"}),
        json!({"type":"text","text":"after"}),
        json!({"type":"resource_link","name":"Spec","uri":"https://example.com/spec.md"}),
        json!({"type":"resource","resource":{
            "uri":"file:///spec.md","mimeType":"text/markdown","text":"# Spec"
        }}),
        json!({"type":"audio","data":"c291bmQ=","mimeType":"audio/wav"}),
    ] {
        replay
            .update(
                &json!({"method":"session/update","params":{"update":{
                    "sessionUpdate":"agent_message_chunk","messageId":"msg-1","content":content
                }}}),
                AcpProviderId::OpenCode,
            )
            .unwrap();
    }
    let events = replay.finish().unwrap();
    assert_eq!(events.len(), 1);
    let event = &events[0].event;
    assert_eq!(event.content, "beforeafter");
    assert_eq!(
        event.parts.iter().map(|part| part.kind).collect::<Vec<_>>(),
        [
            SessionMessagePartKind::Text,
            SessionMessagePartKind::Content,
            SessionMessagePartKind::Text,
            SessionMessagePartKind::Content,
            SessionMessagePartKind::Content,
            SessionMessagePartKind::Content,
        ]
    );
    assert_eq!(
        event.parts[1].content,
        Some(sdable_core::session::SessionContentBlock::Image {
            source: "data:image/png;base64,aGVsbG8=".into()
        })
    );
    assert_eq!(
        event.parts[5].content,
        Some(sdable_core::session::SessionContentBlock::Audio)
    );
}

#[test]
fn message_boundary_distinct_ids_keep_consecutive_inputs_separate() {
    let mut replay = ReplayMessages::default();
    replay
        .update(&identified_user("first", "a"), AcpProviderId::Codex)
        .unwrap();
    replay
        .update(&identified_user("second", "b"), AcpProviderId::Codex)
        .unwrap();
    let events = replay.finish().unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].event.content, "first");
    assert_eq!(events[1].event.content, "second");
}

#[test]
fn message_boundary_same_id_keeps_text_and_image_link_together() {
    let mut replay = ReplayMessages::default();
    replay
        .update(&identified_user("look", "a"), AcpProviderId::Codex)
        .unwrap();
    replay.update(&json!({"method":"session/update","params":{"update":{"sessionUpdate":"current_mode_update","currentModeId":"build"}}}), AcpProviderId::Codex).unwrap();
    replay
        .update(
            &identified_user("![image](file:///tmp/example.png)", "a"),
            AcpProviderId::Codex,
        )
        .unwrap();
    let events = replay.finish().unwrap();
    assert_eq!(events.len(), 1);
    assert!(
        events[0]
            .event
            .content
            .ends_with("![image](file:///tmp/example.png)")
    );
}

#[test]
fn returned_frame_looking_text_stays_literal() {
    let raw = "example: {\"sdableAgentInputVersion\":1} stays literal";
    let mut replay = ReplayMessages::default();
    replay.update(&user(raw), AcpProviderId::Codex).unwrap();
    assert_eq!(replay.finish().unwrap()[0].event.content, raw);
}

#[test]
fn assistant_only_content_does_not_enter_the_user_message() {
    let mut replay = ReplayMessages::default();
    replay
        .update(
            &json!({"method":"session/update","params":{"update":{
                "sessionUpdate":"user_message_chunk","messageId":"a",
                "content":{"type":"text","text":"hidden context",
                    "annotations":{"audience":["assistant"]}}
            }}}),
            AcpProviderId::OpenCode,
        )
        .unwrap();
    replay
        .update(&identified_user("user body", "a"), AcpProviderId::OpenCode)
        .unwrap();
    let events = replay.finish().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].event.content, "user body");
    assert_eq!(events[0].user_content.len(), 1);
}

#[test]
fn absent_ids_keep_observed_blocks_without_inventing_boundaries() {
    let mut replay = ReplayMessages::default();
    for text in ["first", "second"] {
        replay.update(&user(text), AcpProviderId::OpenCode).unwrap();
    }
    let events = replay.finish().unwrap();
    assert_eq!(events.len(), 1);
    assert!(events[0].message_id.is_none());
    assert_eq!(events[0].event.content, "firstsecond");
    assert_eq!(events[0].user_content.len(), 2);
}

#[test]
fn returned_image_block_is_preserved_with_its_message() {
    let mut replay = ReplayMessages::default();
    replay
        .update(&identified_user("look", "a"), AcpProviderId::Codex)
        .unwrap();
    let image = json!({"type":"image","data":"aGVsbG8=","mimeType":"image/png"});
    replay.update(&json!({"params":{"update":{"sessionUpdate":"user_message_chunk","messageId":"a","content":image}}}), AcpProviderId::Codex).unwrap();
    let events = replay.finish().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].user_content[1], image);
    assert_eq!(events[0].event.content, "look");
    assert_eq!(events[0].event.images, ["data:image/png;base64,aGVsbG8="]);
}
