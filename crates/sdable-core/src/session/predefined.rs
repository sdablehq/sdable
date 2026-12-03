use super::{SessionMessagePart, SessionMessagePartKind, SessionMessagePartStatus};

pub fn predefined_message_parts(event_id: &str, content: &str) -> Vec<SessionMessagePart> {
    vec![SessionMessagePart {
        provider_turn_id: None,
        provider_item_id: None,
        id: format!("{event_id}:task"),
        activity_kind: None,
        message_phase: None,
        kind: SessionMessagePartKind::Text,
        text: content.to_string(),
        content: None,
        tool_name: None,
        tool_data: None,
        arguments: None,
        arguments_truncated: false,
        result: None,
        result_truncated: false,
        action_execution_id: None,
        status: SessionMessagePartStatus::Complete,
    }]
}
