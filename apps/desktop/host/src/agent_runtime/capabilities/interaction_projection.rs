use super::InteractionPayload;
use sdable_core::error::ErrorInput;
use sdable_core::session::{
    InteractionResponseFact, InteractionResponseValue, SessionEvent, SessionEventKind,
    SessionMessageSource, SessionStore, predefined_message_parts,
};
use serde_json::Value;

pub(crate) fn interaction_kind(payload: &InteractionPayload) -> &'static str {
    match payload {
        InteractionPayload::Questions(_) => "questions",
        InteractionPayload::Form(_) => "form",
        InteractionPayload::Url(_) => "url",
        InteractionPayload::Permission(_) => "permission",
        InteractionPayload::DefinitionRevision(_) => "definitionRevision",
    }
}

pub(crate) fn interaction_event(
    store: &SessionStore,
    fact: &InteractionResponseFact,
) -> Result<SessionEvent, ErrorInput> {
    let mut metadata = serde_json::Map::new();
    let (body, answers) = match &fact.value {
        InteractionResponseValue::Validated { request, response } => {
            let payload: InteractionPayload =
                serde_json::from_value(request.clone()).map_err(ErrorInput::from)?;
            payload.validate()?;
            if !matches!(payload, InteractionPayload::DefinitionRevision(_)) {
                payload.validate_response(response)?;
            }
            if interaction_kind(&payload) != fact.kind {
                return Err("Interaction response kind conflicts with its admitted request".into());
            }
            if matches!(payload, InteractionPayload::Permission(_)) {
                metadata.insert("permissionOutcome".into(), response["outcome"].clone());
            }
            payload.history(response)
        }
        InteractionResponseValue::LegacyPermission { history_text, .. } => {
            (history_text.clone(), None)
        }
        InteractionResponseValue::LegacyRendered {
            history_text,
            question_answers,
        } => (history_text.clone(), question_answers.clone()),
    };
    let body = if fact.kind == "permission"
        && !matches!(fact.value, InteractionResponseValue::Validated { .. })
    {
        format!(
            "Historical permission response. Native option and grant scope are unknown; this record cannot grant permission or confirm execution.\nOriginal historical text:\n{body}"
        )
    } else {
        body
    };
    let mut parts = predefined_message_parts(&fact.event_id, &body);
    if let Some(source) = store.interaction_source_anchor(&fact.request_id) {
        metadata.insert(
            "assistantEventId".into(),
            Value::String(source.assistant_event_id),
        );
        metadata.insert("afterPartId".into(), Value::String(source.after_part_id));
    }
    if let Some(answers) = answers {
        metadata.insert("questionAnswers".into(), answers);
    }
    if !metadata.is_empty() {
        parts[0].arguments = Some(Value::Object(metadata).to_string());
    }
    Ok(SessionEvent {
        provider_duration_ms: None,
        provider_turns: Vec::new(),
        images: Vec::new(),
        image_offsets: Vec::new(),
        event_id: fact.event_id.clone(),
        sequence: fact.sequence,
        kind: SessionEventKind::SystemNotice,
        source: Some(SessionMessageSource::Sdable),
        content: match fact.kind.as_str() {
            "questions" => "问题回答",
            "form" => "表单响应",
            "url" => "授权响应",
            "permission" => "权限响应",
            legacy => legacy,
        }
        .into(),
        parts,
        provider_turn_id: None,
        interrupted: false,
        replaces_event_id: None,
    })
}

#[cfg(test)]
#[path = "interaction_projection_tests.rs"]
mod tests;
