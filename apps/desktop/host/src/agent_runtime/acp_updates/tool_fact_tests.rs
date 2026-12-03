#![cfg(test)]
use super::*;
use sdable_core::session::{SessionToolContent, SessionToolKind};

fn apply(
    snapshot: &mut AgentTurnSnapshot,
    provider: AcpProviderId,
    update: Value,
) -> Result<(), sdable_core::error::ErrorInput> {
    apply_acp_session_update(
        snapshot,
        &json!({"method":"session/update","params":{"update":update}}),
        provider,
    )
    .map(|_| ())
}

#[test]
fn standard_partial_updates_keep_identity_and_replace_typed_arrays() {
    let mut snapshot = AgentTurnSnapshot::default();
    apply(
        &mut snapshot,
        AcpProviderId::Codex,
        json!({
            "sessionUpdate":"tool_call","toolCallId":"call-1","title":"Reading source",
            "name":"functions.read_file","kind":"read","status":"in_progress",
            "content":[{"type":"content","content":{"type":"text","text":"file body"}},
                       {"type":"diff","path":"/tmp/a","oldText":null,"newText":"new"}],
            "locations":[{"path":"/tmp/a","line":3}]
        }),
    )
    .unwrap();
    let part = &snapshot.parts[0];
    assert_eq!(part.tool_name.as_deref(), Some("Reading source"));
    assert_eq!(
        part.tool_data.as_ref().unwrap().name.as_deref(),
        Some("functions.read_file")
    );
    assert_eq!(
        part.tool_data.as_ref().unwrap().kind,
        Some(SessionToolKind::Read)
    );
    assert_eq!(
        part.tool_data
            .as_ref()
            .unwrap()
            .content
            .as_ref()
            .unwrap()
            .len(),
        2
    );
    assert!(matches!(
        part.tool_data.as_ref().unwrap().content.as_ref().unwrap()[0],
        SessionToolContent::Text { .. }
    ));
    assert_eq!(
        part.tool_data.as_ref().unwrap().locations.as_ref().unwrap()[0].line,
        Some(3)
    );
    assert!(part.result.is_none());
    apply(
        &mut snapshot,
        AcpProviderId::Codex,
        json!({
            "sessionUpdate":"tool_call_update","toolCallId":"call-1",
            "name":null,"kind":"search","content":null,"locations":null,
            "rawOutput":{"ok":true},"status":"completed"
        }),
    )
    .unwrap();
    let part = &snapshot.parts[0];
    assert_eq!(
        part.tool_data.as_ref().unwrap().name.as_deref(),
        Some("functions.read_file")
    );
    assert_eq!(
        part.tool_data.as_ref().unwrap().kind,
        Some(SessionToolKind::Search)
    );
    assert_eq!(
        part.tool_data
            .as_ref()
            .unwrap()
            .content
            .as_ref()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        part.tool_data
            .as_ref()
            .unwrap()
            .locations
            .as_ref()
            .unwrap()
            .len(),
        1
    );
    assert!(part.result.as_ref().unwrap().contains("ok"));
    apply(
        &mut snapshot,
        AcpProviderId::Codex,
        json!({
            "sessionUpdate":"tool_call_update","toolCallId":"call-1",
            "content":[],"locations":[]
        }),
    )
    .unwrap();
    assert_eq!(
        snapshot.parts[0]
            .tool_data
            .as_ref()
            .unwrap()
            .content
            .as_ref()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        snapshot.parts[0]
            .tool_data
            .as_ref()
            .unwrap()
            .locations
            .as_ref()
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn claude_metadata_is_scoped_and_identity_conflicts_are_rejected() {
    let update = json!({"sessionUpdate":"tool_call_update","toolCallId":"child",
        "_meta":{"claudeCode":{"toolName":"Bash","parentToolUseId":"parent"}}});
    let mut claude = AgentTurnSnapshot::default();
    apply(&mut claude, AcpProviderId::Claude, update.clone()).unwrap();
    let data = claude.parts[0].tool_data.as_ref().unwrap();
    assert_eq!(data.name.as_deref(), Some("Bash"));
    assert_eq!(data.parent_tool_call_id.as_deref(), Some("parent"));
    apply(
        &mut claude,
        AcpProviderId::Claude,
        json!({
            "sessionUpdate":"tool_call_update","toolCallId":"child",
            "_meta":{"claudeCode":{"toolName":null,"parentToolUseId":null}}
        }),
    )
    .unwrap();
    assert_eq!(
        claude.parts[0].tool_data.as_ref().unwrap().name.as_deref(),
        Some("Bash")
    );
    let before = claude.parts[0].clone();
    assert!(
        apply(
            &mut claude,
            AcpProviderId::Claude,
            json!({
                "sessionUpdate":"tool_call_update","toolCallId":"child",
                "_meta":{"claudeCode":{"parentToolUseId":"other"}}
            })
        )
        .is_err()
    );
    assert_eq!(claude.parts[0], before);
    let mut foreign = AgentTurnSnapshot::default();
    apply(&mut foreign, AcpProviderId::Codex, update).unwrap();
    assert!(foreign.parts[0].tool_data.is_none());
}

#[test]
fn think_is_a_tool_and_large_content_keeps_valid_bounded_json() {
    let mut snapshot = AgentTurnSnapshot::default();
    apply(&mut snapshot, AcpProviderId::OpenCode, json!({
        "sessionUpdate":"tool_call","toolCallId":"task","kind":"think",
        "content":(0..1000).map(|_| json!({"type":"content","content":{"type":"text","text":""}})).collect::<Vec<_>>(),
        "status":"completed"
    })).unwrap();
    let part = &snapshot.parts[0];
    assert_eq!(part.kind, SessionMessagePartKind::ToolCall);
    assert_eq!(part.activity_kind, None);
    let data = part.tool_data.as_ref().unwrap();
    assert_eq!(data.kind, Some(SessionToolKind::Think));
    assert!(data.content_truncated);
    assert!(data.content.as_ref().unwrap().len() <= 128);
    let encoded = serde_json::to_vec(data.content.as_ref().unwrap()).unwrap();
    assert!(encoded.len() <= agents::TOOL_RESULT_BYTES);
    assert_eq!(
        serde_json::from_slice::<Value>(&encoded)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        data.content.as_ref().unwrap().len()
    );
}

#[test]
fn structured_json_text_and_raw_output_share_redaction_policy() {
    let mut snapshot = AgentTurnSnapshot::default();
    apply(&mut snapshot, AcpProviderId::Codex, json!({
        "sessionUpdate":"tool_call","toolCallId":"secret","status":"completed",
        "content":[{"type":"content","content":{"type":"text","text":"{\"token\":\"private-secret\",\"safe\":\"visible\"}"}}],
        "rawOutput":{"token":"private-secret","safe":"visible"}
    })).unwrap();
    let part = &snapshot.parts[0];
    let encoded = serde_json::to_string(part).unwrap();
    assert!(!encoded.contains("private-secret"));
    assert!(encoded.contains("visible"));
    assert!(part.tool_data.as_ref().unwrap().content.is_some());
    assert!(part.result.is_some());
}

#[test]
fn benign_formatted_json_tool_text_stays_verbatim() {
    let mut snapshot = AgentTurnSnapshot::default();
    let formatted = "{\n  \"amount\": 1.00,\n  \"safe\": \"visible\"\n}";
    apply(
        &mut snapshot,
        AcpProviderId::Codex,
        json!({
            "sessionUpdate":"tool_call","toolCallId":"formatted",
            "content":[{"type":"content","content":{"type":"text","text":formatted}}],
            "status":"completed"
        }),
    )
    .unwrap();
    assert!(matches!(
        &snapshot.parts[0].tool_data.as_ref().unwrap().content.as_ref().unwrap()[0],
        SessionToolContent::Text { text } if text == formatted
    ));
}

#[test]
fn failed_tool_keeps_late_content_diagnostic_without_resend() {
    let mut snapshot = AgentTurnSnapshot::default();
    let mut content = (0..128)
        .map(|_| {
            json!({
                "type":"content","content":{"type":"text","text":"progress"}
            })
        })
        .collect::<Vec<_>>();
    content.push(json!({"type":"content","content":{"type":"text","text":"FINAL_ERROR"}}));
    apply(
        &mut snapshot,
        AcpProviderId::Codex,
        json!({
            "sessionUpdate":"tool_call","toolCallId":"fail",
            "status":"in_progress","content":content
        }),
    )
    .unwrap();
    apply(
        &mut snapshot,
        AcpProviderId::Codex,
        json!({
            "sessionUpdate":"tool_call_update","toolCallId":"fail","status":"failed"
        }),
    )
    .unwrap();
    let part = &snapshot.parts[0];
    let data = part.tool_data.as_ref().unwrap();
    assert_eq!(part.status, SessionMessagePartStatus::Failed);
    assert!(!data.content_truncated);
    assert_eq!(data.content.as_ref().unwrap().len(), 129);
    assert!(
        matches!(data.content.as_ref().unwrap().last(), Some(SessionToolContent::Text { text }) if text == "FINAL_ERROR")
    );
    let restored: sdable_core::session::SessionMessagePart =
        serde_json::from_str(&serde_json::to_string(part).unwrap()).unwrap();
    assert_eq!(restored, *part);
    apply(
        &mut snapshot,
        AcpProviderId::Codex,
        json!({
            "sessionUpdate":"tool_call_update","toolCallId":"fail","status":"unrecognized"
        }),
    )
    .unwrap();
    assert_eq!(snapshot.parts[0].status, SessionMessagePartStatus::Failed);
    assert!(
        serde_json::to_string(&snapshot.parts[0]).unwrap().contains("FINAL_ERROR"),
        "the failure diagnostic remains available after an unknown status"
    );
}
