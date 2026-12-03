use sdable_core::error::ErrorInput;
use sdable_core::session::{
    SessionEvent, SessionEventKind, SessionId, SessionMessageSource, SessionStore,
};

pub(super) fn ordinary_governance_events(
    store: &SessionStore,
    session_id: &SessionId,
) -> Result<Vec<SessionEvent>, ErrorInput> {
    let mut events = Vec::new();
    for response in store.interaction_responses_for_session(session_id) {
        if response.kind == "definitionRevision" {
            continue;
        }
        events.push(crate::agent_runtime::capabilities::interaction_event(
            store, &response,
        )?);
    }
    for fact in store.delegated_facts_for_target(session_id) {
        events.push(SessionEvent {
            provider_duration_ms: None,
            images: Vec::new(),
            image_offsets: Vec::new(),
            event_id: fact.id.clone(),
            sequence: fact.sequence,
            kind: SessionEventKind::SystemNotice,
            source: Some(SessionMessageSource::Delegated),
            content: serde_json::to_string(&fact).map_err(ErrorInput::from)?,
            parts: Vec::new(),
            provider_turn_id: None,
            provider_turns: Vec::new(),
            interrupted: false,
            replaces_event_id: None,
        });
    }
    events.sort_by_key(|event| event.sequence);
    Ok(events)
}

#[cfg(test)]
mod tests;
