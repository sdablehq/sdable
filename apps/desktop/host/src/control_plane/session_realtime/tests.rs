#![cfg(test)]
use super::*;
use sdable_core::ProjectId;
use sdable_core::authority::ChangeId;
use sdable_core::session::{AgentSession, SessionId};
use std::sync::{Arc, Mutex};
use tauri::Listener;

fn project() -> ProjectId {
    ProjectId::from("project".to_string())
}

#[test]
fn sequence_is_per_project_and_the_marker_precedes_new_events() {
    let realtime = SessionRealtime::default();
    let a = project();
    let b = ProjectId::from("other".to_string());
    assert_eq!(realtime.marker(&a).1, 0);
    assert_eq!(realtime.next(&a), 1);
    assert_eq!(realtime.next(&b), 1, "another Project keeps its own sequence");
    assert_eq!(realtime.next(&a), 2);
    let (epoch, sequence) = realtime.marker(&a);
    assert_eq!(sequence, 2);
    assert_eq!(epoch, realtime.epoch());
    assert!(!epoch.is_empty());
}

#[test]
fn events_carry_scope_identity_and_kind_in_order() {
    let app = tauri::test::mock_builder()
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    let received = Arc::new(Mutex::new(Vec::<SessionRealtimeEvent>::new()));
    let sink = Arc::clone(&received);
    app.listen(SESSION_REALTIME_EVENT, move |event| {
        sink.lock()
            .unwrap()
            .push(serde_json::from_str(event.payload()).unwrap());
    });
    let realtime = SessionRealtime::default();
    let session = SessionId::from("session".to_string());
    let change = ChangeId::from("change".to_string());
    emit(
        app.handle(),
        &realtime,
        SessionRealtimeKind::Queue,
        &project(),
        Some(&session),
        Some(&change),
        Some("turn".to_string()),
        serde_json::json!({"paused": false}),
    );
    emit(
        app.handle(),
        &realtime,
        SessionRealtimeKind::Interaction,
        &project(),
        Some(&session),
        None,
        Some("request".to_string()),
        serde_json::json!({"requestId": "request"}),
    );
    let events = received.lock().unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].sequence, 1);
    assert_eq!(events[0].kind, SessionRealtimeKind::Queue);
    assert_eq!(events[1].sequence, 2);
    assert_eq!(events[1].kind, SessionRealtimeKind::Interaction);
    assert_eq!(events[0].project_id, "project");
    assert_eq!(events[0].session_id.as_deref(), Some("session"));
    assert_eq!(events[0].change_id.as_deref(), Some("change"));
    assert_eq!(events[0].entity_id.as_deref(), Some("turn"));
    assert_eq!(events[1].change_id, None);
    assert_eq!(events[1].payload["requestId"], "request");
    assert_eq!(events[0].epoch, events[1].epoch);
}

#[test]
fn definition_revisions_advance_only_for_their_exact_scope() {
    let realtime = SessionRealtime::default();
    let project = project();
    let other = ProjectId::from("other".to_string());
    let session = SessionId::from("session".to_string());
    let change = ChangeId::from("change".to_string());
    assert_eq!(
        realtime.definition_marker(&project, Some(&session), Some(&change)),
        (0, 0)
    );
    assert_eq!(
        realtime.next_definition(&project, Some(&session), Some(&change)),
        (1, 1)
    );
    assert_eq!(
        realtime.next_definition(&project, Some(&session), None),
        (2, 0)
    );
    assert_eq!(
        realtime.definition_marker(&project, Some(&session), Some(&change)),
        (2, 1)
    );
    assert_eq!(
        realtime.definition_marker(&other, Some(&session), Some(&change)),
        (0, 0),
        "another Project never inherits this material revision"
    );
}

#[test]
fn plan_generation_publishes_to_the_source_session_without_change_scope() {
    let app = tauri::test::mock_builder()
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    let received = Arc::new(Mutex::new(Vec::<SessionRealtimeEvent>::new()));
    let sink = Arc::clone(&received);
    app.listen(SESSION_REALTIME_EVENT, move |event| {
        sink.lock()
            .unwrap()
            .push(serde_json::from_str(event.payload()).unwrap());
    });
    let realtime = SessionRealtime::default();
    let project = project();
    let session = SessionId::from("bound-source".to_string());
    let change = ChangeId::from("bound-change".to_string());
    assert_eq!(
        realtime.next_definition(&project, Some(&session), Some(&change)),
        (1, 1)
    );
    publish_session_plan_generation(
        app.handle(),
        &realtime,
        &project,
        &session,
        DefinitionMaterialCause::PlanGeneration,
    );
    assert_eq!(
        realtime.definition_marker(&project, Some(&session), Some(&change)),
        (2, 1),
        "generation advances only the source Session notification sequence"
    );
    let events = received.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, SessionRealtimeKind::Definition);
    assert_eq!(events[0].session_id.as_deref(), Some("bound-source"));
    assert_eq!(events[0].change_id, None);
    let payload: DefinitionMaterialPublication =
        serde_json::from_value(events[0].payload.clone()).unwrap();
    assert_eq!(payload.cause, DefinitionMaterialCause::PlanGeneration);
    assert_eq!(payload.session_revision, 2);
    assert_eq!(payload.change_revision, 0);
}

#[test]
fn delegated_children_publish_through_their_recorded_parent_entry() {
    let parent = SessionId::from("parent".to_string());
    let child = SessionId::from("child".to_string());
    let mut session: AgentSession = serde_json::from_value(serde_json::json!({
        "id": child.as_str(),
        "parentSessionId": parent.as_str(),
        "projectId": "project",
        "adapter": "codex",
        "status": "connected",
        "revision": 1
    }))
    .unwrap();
    assert_eq!(entry_session(&session), &parent);
    session.parent_session_id = None;
    assert_eq!(entry_session(&session), &child);
}
