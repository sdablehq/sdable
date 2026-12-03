#![cfg(test)]
use super::*;
use sdable_core::authority::{ChangeId, Stage};
use sdable_core::session::{SessionSpace, SessionStore};
use std::sync::{Arc, Mutex};
use tauri::Listener;

#[test]
fn session_subject_producer_notifies_only_each_session() {
    let project = sdable_core::ProjectId::from("session-projection-project".to_owned());
    let own = ChangeId::from("change:A".to_owned());
    let unrelated = ChangeId::from("change:B".to_owned());
    let mut store = SessionStore::default();
    let session = store
        .open_change_session(
            &project,
            own.clone(),
            vec![unrelated],
            Stage::Running,
            None,
            "codex".to_owned(),
            "open-change".to_owned(),
        )
        .unwrap();
    let global = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".to_owned(),
            "open-global".to_owned(),
        )
        .unwrap();
    let app = tauri::test::mock_builder()
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    let events = Arc::new(Mutex::new(Vec::<ProjectionInvalidation>::new()));
    let received = Arc::clone(&events);
    app.listen("sdable-projection-invalidated", move |event| {
        received
            .lock()
            .unwrap()
            .push(serde_json::from_str(event.payload()).unwrap());
    });
    let counter = AtomicU64::new(0);
    emit_session_subject_projection_invalidation(app.handle(), &counter, &session);
    emit_session_subject_projection_invalidation(app.handle(), &counter, &global);
    let events = events.lock().unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].domain, ActionDomain::Session);
    assert_eq!(events[0].resource_id.as_deref(), Some(session.id.as_str()));
    assert_eq!(events[1].domain, ActionDomain::Session);
    assert_eq!(events[1].resource_id.as_deref(), Some(global.id.as_str()));
    assert!(events.iter().all(|event| event.project_id == project));
    assert_eq!(
        events
            .iter()
            .map(|event| event.revision)
            .collect::<Vec<_>>(),
        vec![1, 2]
    );
}
