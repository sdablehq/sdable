#![cfg(test)]
use super::*;
use sdable_core::session::{
    SessionContentBlock, SessionMessagePartKind, SessionMessagePartStatus, SessionToolContent,
};

fn message_chunk(message_id: &str, content: Value) -> Value {
    json!({"method":"session/update","params":{"update":{
        "sessionUpdate":"agent_message_chunk","messageId":message_id,"content":content
    }}})
}

#[test]
fn message_content_blocks_keep_standard_shape_and_order() {
    let mut snapshot = AgentTurnSnapshot::default();
    for content in [
        json!({"type":"text","text":"before"}),
        json!({"type":"image","data":"aGVsbG8=","mimeType":"image/png"}),
        json!({"type":"text","text":"after"}),
        json!({"type":"resource_link","name":"Spec","uri":"https://example.com/spec.md"}),
        json!({"type":"resource","resource":{
            "uri":"file:///spec.md","mimeType":"text/markdown","text":"# Spec"
        }}),
        json!({"type":"resource","resource":{
            "uri":"file:///shot.png","mimeType":"image/png","blob":"aGVsbG8="
        }}),
        json!({"type":"resource","resource":{
            "uri":"file:///diagram.pdf","mimeType":"application/pdf","blob":"cGRm"
        }}),
        json!({"type":"audio","data":"c291bmQ=","mimeType":"audio/wav"}),
    ] {
        assert!(
            apply_acp_session_update(
                &mut snapshot,
                &message_chunk("msg-1", content),
                AcpProviderId::OpenCode,
            )
            .unwrap()
            .is_visible()
        );
    }
    let ids = snapshot
        .parts
        .iter()
        .map(|part| part.id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        ids,
        [
            "acp-message:msg-1",
            "acp-message:msg-1:content:1",
            "acp-message:msg-1:text:2",
            "acp-message:msg-1:content:2",
            "acp-message:msg-1:content:3",
            "acp-message:msg-1:content:4",
            "acp-message:msg-1:content:5",
            "acp-message:msg-1:content:6",
        ]
    );
    assert_eq!(snapshot.assistant_text(), "beforeafter");
    assert!(snapshot.parts.iter().all(|part| {
        part.status == SessionMessagePartStatus::Complete
            || part.kind == SessionMessagePartKind::Text
    }));
    assert_eq!(
        snapshot.parts[1].content,
        Some(SessionContentBlock::Image {
            source: "data:image/png;base64,aGVsbG8=".into()
        })
    );
    assert_eq!(
        snapshot.parts[3].content,
        Some(SessionContentBlock::ResourceLink {
            name: "Spec".into(),
            uri: "https://example.com/spec.md".into()
        })
    );
    assert_eq!(
        snapshot.parts[4].content,
        Some(SessionContentBlock::Resource {
            uri: "file:///spec.md".into(),
            mime_type: Some("text/markdown".into()),
            text: Some("# Spec".into()),
            image: None
        })
    );
    assert_eq!(
        snapshot.parts[5].content,
        Some(SessionContentBlock::Resource {
            uri: "file:///shot.png".into(),
            mime_type: Some("image/png".into()),
            text: None,
            image: Some("data:image/png;base64,aGVsbG8=".into())
        })
    );
    assert_eq!(
        snapshot.parts[6].content,
        Some(SessionContentBlock::Resource {
            uri: "file:///diagram.pdf".into(),
            mime_type: Some("application/pdf".into()),
            text: None,
            image: None
        })
    );
    assert_eq!(snapshot.parts[7].content, Some(SessionContentBlock::Audio));
    assert_eq!(
        snapshot.acp_message_parts["msg-1"],
        ids.iter().map(|id| id.to_string()).collect::<Vec<_>>()
    );
}

#[test]
fn malformed_image_block_fails_before_projection() {
    let mut snapshot = AgentTurnSnapshot::default();
    let error = apply_acp_session_update(
        &mut snapshot,
        &message_chunk("msg-1", json!({"type":"image","mimeType":"image/png"})),
        AcpProviderId::OpenCode,
    )
    .expect_err("image without bytes or uri cannot be displayed");
    assert_eq!(
        error.as_error().to_string(),
        "ACP image content omitted data and uri"
    );
    assert!(snapshot.parts.is_empty());
}

#[test]
fn tool_content_keeps_supported_standard_blocks_in_order() {
    let mut snapshot = AgentTurnSnapshot::default();
    apply_acp_session_update(
        &mut snapshot,
        &json!({"method":"session/update","params":{"update":{
            "sessionUpdate":"tool_call","toolCallId":"tool-1","title":"Read output",
            "content":[
                {"type":"content","content":{"type":"text","text":"body"}},
                {"type":"content","content":{"type":"image","data":"aGVsbG8=","mimeType":"image/png"}},
                {"type":"content","content":{"type":"resource_link","name":"Spec","uri":"https://example.com/spec.md"}},
                {"type":"content","content":{"type":"resource","resource":{
                    "uri":"file:///spec.md","mimeType":"text/markdown","text":"# Spec"
                }}},
                {"type":"content","content":{"type":"audio","data":"c291bmQ=","mimeType":"audio/wav"}},
                {"type":"diff","path":"/tmp/a","oldText":null,"newText":"new"}
            ]
        }}}),
        AcpProviderId::OpenCode,
    )
    .unwrap();
    let content = snapshot.parts[0]
        .tool_data
        .as_ref()
        .and_then(|data| data.content.as_ref())
        .expect("tool content");
    assert_eq!(content.len(), 6);
    assert_eq!(
        content[0],
        SessionToolContent::Text {
            text: "body".into()
        }
    );
    assert_eq!(
        content[1],
        SessionToolContent::Image {
            source: "data:image/png;base64,aGVsbG8=".into()
        }
    );
    assert_eq!(
        content[2],
        SessionToolContent::ResourceLink {
            name: "Spec".into(),
            uri: "https://example.com/spec.md".into()
        }
    );
    assert_eq!(
        content[3],
        SessionToolContent::Resource {
            uri: "file:///spec.md".into(),
            mime_type: Some("text/markdown".into()),
            text: Some("# Spec".into()),
            image: None
        }
    );
    assert_eq!(content[4], SessionToolContent::Audio);
    assert!(matches!(
        content[5],
        SessionToolContent::Diff { ref path, .. } if path == "/tmp/a"
    ));
}
