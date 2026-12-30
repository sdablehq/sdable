#![cfg(test)]
use super::*;
use sdable_core::session::{SessionMessagePartStatus, SessionToolContent, SessionToolData};

fn tool(id: &str, arguments: Option<String>, result: Option<String>) -> SessionMessagePart {
    SessionMessagePart {
        provider_turn_id: None,
        provider_item_id: None,
        activity_kind: None,
        message_phase: None,
        id: id.to_string(),
        kind: SessionMessagePartKind::ToolCall,
        text: String::new(),
        content: None,
        tool_name: Some("Tool".to_string()),
        tool_data: None,
        arguments,
        arguments_truncated: false,
        result,
        result_truncated: false,
        action_execution_id: None,
        status: SessionMessagePartStatus::Complete,
    }
}

#[test]
fn image_payloads_do_not_consume_tool_text_budget_or_change_originals() {
    let encoded = "A".repeat(TOOL_RESULT_BYTES * 2);
    let original = serde_json::json!({
        "observationRevision":12, "content":[{"type":"image","mimeType":"image/png","data":encoded}],
        "uri":format!("data:image/png;base64,{encoded}"), "text":"ordinary result"
    });
    let before = original.clone();
    let (projected, truncated) = project_tool_value(&original, TOOL_RESULT_BYTES);
    assert!(!truncated);
    assert!(projected.contains("observationRevision"));
    assert!(projected.contains("ordinary result"));
    assert!(projected.contains(IMAGE_ATTACHMENT));
    assert!(!projected.contains(&encoded));
    assert_eq!(original, before);
}

#[test]
fn structured_tool_text_omits_plain_image_data_url() {
    let data_url = "data:image/png;base64,private-bytes";
    assert_eq!(project_structured_tool_text(data_url), IMAGE_ATTACHMENT);
    assert_eq!(
        project_structured_tool_text("ordinary result"),
        "ordinary result"
    );
}

#[test]
fn redacts_known_structured_secrets_before_serialization() {
    let (projected, truncated) = project_tool_value(
        &serde_json::json!({"nested": {"api_key": "secret", "OPENAI_API_KEY": "provider-secret", "safe": "value"}}),
        TOOL_ARGUMENT_BYTES,
    );
    assert!(!truncated);
    assert!(!projected.contains("secret"));
    assert!(projected.contains(REDACTED));
    assert!(projected.contains("value"));
}

#[test]
fn preserves_utf8_boundaries_and_marks_field_truncation() {
    let (projected, truncated) = project_tool_text(&"界".repeat(10), 10);
    assert!(truncated);
    assert!(projected.is_char_boundary(projected.len()));
    assert!(projected.len() <= 10);
}

#[test]
fn enforces_one_budget_across_tool_parts() {
    let mut parts = vec![
        tool(
            "one",
            Some("a".repeat(TOOL_ARGUMENT_BYTES)),
            Some("b".repeat(TOOL_RESULT_BYTES)),
        ),
        tool(
            "two",
            Some("c".repeat(TOOL_ARGUMENT_BYTES)),
            Some("d".repeat(TURN_TOOL_BYTES)),
        ),
        tool("three", None, Some("e".repeat(TOOL_RESULT_BYTES))),
        tool("four", None, Some("f".repeat(TOOL_RESULT_BYTES))),
        tool("five", None, Some("g".repeat(TOOL_RESULT_BYTES))),
    ];
    enforce_turn_tool_budget(&mut parts);
    let stored = parts
        .iter()
        .flat_map(|part| [part.arguments.as_deref(), part.result.as_deref()])
        .flatten()
        .map(str::len)
        .sum::<usize>();
    assert!(stored <= TURN_TOOL_BYTES);
    assert!(parts.iter().any(|part| part.result_truncated));
    assert_eq!(
        parts[4].result.as_deref(),
        Some("g".repeat(TOOL_RESULT_BYTES).as_str())
    );
    assert!(parts[0].result_truncated);
}
#[test]
fn standard_image_blocks_survive_the_tool_text_budget() {
    let source = format!(
        "data:image/png;base64,{}",
        "A".repeat(TOOL_RESULT_BYTES * 2)
    );
    let mut part = tool("image", None, None);
    part.tool_data = Some(SessionToolData {
        content: Some(vec![
            SessionToolContent::Image {
                source: source.clone(),
            },
            SessionToolContent::Text {
                text: "t".repeat(TOOL_RESULT_BYTES * 2),
            },
        ]),
        ..SessionToolData::default()
    });
    let mut parts = vec![part];
    enforce_turn_tool_budget(&mut parts);
    let part = parts.pop().expect("tool part");
    let data = part.tool_data.expect("tool data");
    let content = data.content.expect("structured content");
    assert_eq!(
        content[0],
        SessionToolContent::Image {
            source: source.clone()
        }
    );
    let SessionToolContent::Text { text } = &content[1] else {
        panic!("text content");
    };
    assert!(text.len() < source.len());
    assert!(data.content_truncated);
}

#[test]
fn bounded_output_retains_the_final_failure_and_unicode_boundary() {
    let output = format!(
        "start\n{}\nFINAL ERROR: launch failed",
        "前期输出".repeat(10_000)
    );
    let (text, truncated) = project_tool_text(&output, 512);
    assert!(truncated && text.len() <= 512);
    assert!(text.starts_with("start\n"));
    assert!(text.ends_with("FINAL ERROR: launch failed"));
}
