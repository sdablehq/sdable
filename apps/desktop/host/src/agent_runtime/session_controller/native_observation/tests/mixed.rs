#![cfg(test)]
use super::*;
use crate::agent_runtime::{AgentNativeHistoryPage, ReplayedMessage};
use serde_json::Value;

fn replay(updates: &[Value]) -> ReplayedMessage {
    let mut replay = crate::agent_runtime::acp_history_replay::ReplayMessages::default();
    for update in updates {
        replay
            .update(
                &json!({"method":"session/update","params":{
                    "sessionId":"provider-session","update":update
                }}),
                AcpProviderId::Codex,
            )
            .unwrap();
    }
    let mut messages = replay.finish().unwrap();
    assert_eq!(messages.len(), 1);
    let message = messages.remove(0);
    assert_eq!(message.tool_invocation_bindings.len(), 1);
    assert_eq!(
        message.tool_invocation_bindings[0].invocation_id,
        "original-call"
    );
    assert_eq!(message.event.parts.len(), 3);
    assert!(message.event.provider_turns.is_empty());
    message
}

fn assert_restored(
    directory: &tempfile::TempDir,
    controller: &SessionController,
    session: &SessionId,
    interaction: &str,
    published: &Arc<Mutex<Vec<SessionStateChange>>>,
) {
    let persisted = SessionStore::load_project(
        &directory.path().join("sessions.sqlite3"),
        &ProjectId::from("project:input".to_owned()),
    )
    .unwrap();
    let facts = persisted.interactions_for_session(session);
    assert_eq!(facts.len(), 1);
    assert_eq!(facts[0].interaction_id, interaction);
    let anchor = facts[0]
        .source_call
        .as_ref()
        .unwrap()
        .anchor
        .as_ref()
        .unwrap();
    assert_eq!(anchor.assistant_event_id, "assistant:input");
    assert_eq!(anchor.after_part_id, "mixed-part-1");
    assert!(anchor.provider_turn_id.is_none());
    assert!(anchor.provider_session_id.is_none());
    let messages = controller.history_messages(session.as_str()).unwrap().0;
    let assistants = messages
        .iter()
        .filter(|message| message.event_id == anchor.assistant_event_id)
        .collect::<Vec<_>>();
    assert_eq!(assistants.len(), 1);
    assert_eq!(assistants[0].parts.len(), 3);
    for id in ["mixed-part-0", "mixed-part-1", "mixed-part-2"] {
        assert_eq!(
            assistants[0]
                .parts
                .iter()
                .filter(|part| part.id == id)
                .count(),
            1
        );
    }
    let publications = published.lock().unwrap();
    println!(
        "mixed history notification kinds: {:?}",
        publications
            .iter()
            .map(|event| &event.kind)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        publications.len(),
        1,
        "replaying the same receipt must not publish a second anchor"
    );
    assert_eq!(
        publications[0]
            .interaction
            .as_ref()
            .unwrap()
            .source_anchor
            .as_ref(),
        Some(anchor)
    );
}

#[test]
fn mixed_ordinary_and_material_full_history_replays_once_and_sqlite_retains_one_anchor() {
    let (directory, controller, guard, session) = fixture();
    guard.mark_running().unwrap();
    let (id, updates) = wire::host_updates(&controller, &session, "turn:input");
    let published = Arc::new(Mutex::new(Vec::<SessionStateChange>::new()));
    let sink = Arc::clone(&published);
    controller.observe_state_changes(move |change| sink.lock().unwrap().push(change.clone()));
    let message = replay(&updates);
    for _ in 0..2 {
        let projected = controller
            .project_history_inputs(&session, vec![message.clone(), message.clone()])
            .unwrap();
        assert_eq!(projected.messages.len(), 1);
        controller
            .finish_projected_history_load(session.as_str(), projected)
            .unwrap();
        assert_restored(&directory, &controller, &session, &id, &published);
    }
}

#[test]
fn mixed_ordinary_and_material_paginated_history_replays_once_and_sqlite_retains_one_anchor() {
    let (directory, controller, guard, session) = fixture();
    guard.mark_running().unwrap();
    let (id, updates) = wire::host_updates(&controller, &session, "turn:input");
    drop(guard);
    {
        let mut store = controller.lock_session(&session).unwrap();
        let mut next = store.clone();
        next.record_provider_session(&session, "provider-session".into(), "/work".into())
            .unwrap();
        store.persist(next).unwrap();
    }
    let published = Arc::new(Mutex::new(Vec::<SessionStateChange>::new()));
    let sink = Arc::clone(&published);
    controller.observe_state_changes(move |change| sink.lock().unwrap().push(change.clone()));
    let message = replay(&updates);
    for (cursor, retry, next_cursor) in [
        (None, false, Some("earlier")),
        (None, true, Some("earlier")),
        (Some("earlier"), false, None),
    ] {
        let request = controller
            .begin_native_history_page(
                session.as_str(),
                "provider-session",
                "/work",
                cursor,
                2,
                retry,
            )
            .unwrap()
            .unwrap();
        controller
            .finish_native_history_page(
                session.as_str(),
                AgentNativeHistoryPage {
                    request,
                    messages: vec![message.clone(), message.clone()],
                    native_tool_bindings: Vec::new(),
                    next_cursor: next_cursor.map(str::to_owned),
                    backwards_cursor: None,
                    has_earlier: next_cursor.is_some(),
                    range_complete: true,
                },
            )
            .unwrap();
        assert_restored(&directory, &controller, &session, &id, &published);
    }
}
