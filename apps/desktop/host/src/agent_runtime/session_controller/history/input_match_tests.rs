#![cfg(test)]
use super::*;
use crate::agent_runtime::{
    acp_history_replay::ReplayMessages, input_replay::project_replayed_inputs,
    providers::AcpProviderId,
};
use sdable_core::{
    ProjectId,
    session::{
        AgentTurnStatus, SessionAnchorKind, SessionMessageSource, SessionSpace, SessionStore,
        TurnId,
    },
};
use serde_json::json;

fn input(id: &str) -> SessionEvent {
    SessionEvent {
        image_offsets: Vec::new(),
        provider_duration_ms: None,
        provider_turns: Vec::new(),
        images: Vec::new(),
        event_id: id.into(),
        sequence: 0,
        kind: SessionEventKind::UserMessage,
        source: Some(sdable_core::session::SessionMessageSource::Composer),
        content: id.into(),
        parts: vec![],
        provider_turn_id: None,
        interrupted: false,
        replaces_event_id: None,
    }
}

fn projected() -> crate::agent_runtime::input_replay::ProjectedHistory {
    crate::agent_runtime::input_replay::ProjectedHistory {
        steering_boundaries: BTreeMap::new(),
        unverified_input_position_ids: BTreeSet::new(),
        messages: vec![input("user:first"), input("user:second")],
        matched_input_turn_ids: BTreeSet::from(["first".to_owned()]),
        tool_observations: Vec::new(),
        verified_event_ids: BTreeSet::new(),
    }
}

#[test]
fn attributed_assistant_owner_survives_cold_history_page() {
    let cache = HistoryCache::default();
    let mut history = projected();
    history.messages.push(SessionEvent {
        image_offsets: Vec::new(),
        provider_duration_ms: Some(4321),
        provider_turns: Vec::new(),
        images: Vec::new(),
        event_id: "assistant:first".into(),
        sequence: 0,
        kind: SessionEventKind::AssistantMessage,
        source: None,
        content: "answer".into(),
        parts: vec![],
        provider_turn_id: None,
        interrupted: false,
        replaces_event_id: None,
    });
    history
        .verified_event_ids
        .insert("assistant:first".to_owned());
    cache.finish_projected_load("session", history).unwrap();
    let page = cache.page("session", None, 50).unwrap();
    assert_eq!(page.messages[2].event_id, "assistant:first");
    assert_eq!(page.messages[2].provider_duration_ms, Some(4321));
}

#[test]
fn appended_verified_input_boundary_survives_finish_and_page() {
    let mut store = SessionStore::default();
    let id = store
        .open_global_session(
            &ProjectId::from("project".to_owned()),
            SessionSpace::Changes,
            "opencode".into(),
            "same-turn".into(),
        )
        .unwrap()
        .id;
    let turn_id = TurnId::from("same".to_owned());
    store
        .begin_turn(
            turn_id.clone(),
            &id,
            "model".into(),
            None,
            None,
            None,
            "sha256:same".into(),
            "assistant:same".into(),
            1,
        )
        .unwrap();
    for event_id in ["user:first", "user:appended"] {
        store
            .admit_human_anchor(
                &id,
                &turn_id,
                event_id,
                SessionAnchorKind::UserMessage,
                SessionMessageSource::Composer,
                event_id,
            )
            .unwrap();
    }
    store
        .finish_turn(&turn_id, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    let mut replay = ReplayMessages::default();
    for update in [
        json!({"sessionUpdate":"user_message_chunk","messageId":"uuid-1",
            "content":{"type":"text","text":"first"},
            "_meta":{"sdable.com/input-match":{"version":1,"sessionId":id.as_str(),
                "turnId":"same","eventId":"user:first"}}}),
        json!({"sessionUpdate":"agent_message_chunk","messageId":"a",
            "content":{"type":"text","text":"before"}}),
        json!({"sessionUpdate":"user_message_chunk","messageId":"uuid-2",
            "content":{"type":"text","text":"appended"},
            "_meta":{"sdable.com/input-match":{"version":1,"sessionId":id.as_str(),
                "turnId":"same","eventId":"user:appended"}}}),
        json!({"sessionUpdate":"agent_message_chunk","messageId":"b",
            "content":{"type":"text","text":"after"}}),
    ] {
        replay
            .update(
                &json!({"method":"session/update","params":{"update":update}}),
                AcpProviderId::Claude,
            )
            .unwrap();
    }
    let projected = project_replayed_inputs(&id, replay.finish().unwrap(), &store).unwrap();
    let cache = HistoryCache::default();
    cache.finish_projected_load("session", projected).unwrap();
    let page = cache.page("session", None, 50).unwrap();
    let appended = page
        .messages
        .iter()
        .find(|message| message.content == "appended")
        .expect("the appended input remains visible");
    assert_eq!(
        appended.event_id,
        format!("provider-history:{}:2", page.history_snapshot_generation),
        "the unverified display identity is generation-scoped"
    );
    let boundary = page
        .steering_boundaries
        .iter()
        .find(|boundary| boundary.user_event_id == appended.event_id)
        .expect("the appended input keeps its observed boundary after cache rename");
    assert_eq!(boundary.assistant_event_id, "assistant:same");
    assert_eq!(boundary.parts.len(), 1);
    assert_eq!(boundary.parts[0].part_id, "acp-message:a");
}

#[test]
fn matched_input_turns_survive_cold_reload_duplicate_snapshot_and_earlier_pages() {
    let cache = HistoryCache::default();
    cache.finish_projected_load("session", projected()).unwrap();
    let cold = cache.page("session", None, 50).unwrap();
    assert_eq!(cold.matched_input_turn_ids, vec!["first".to_owned()]);

    cache.finish_projected_load("session", projected()).unwrap();
    let reread = cache.page("session", None, 50).unwrap();
    assert_eq!(reread.matched_input_turn_ids, vec!["first".to_owned()]);

    let earlier = cache
        .page(
            "session",
            Some(&format!("{}:1", reread.history_snapshot_generation)),
            1,
        )
        .unwrap();
    assert_eq!(earlier.messages.len(), 1);
    assert_eq!(earlier.matched_input_turn_ids, vec!["first".to_owned()]);
}
