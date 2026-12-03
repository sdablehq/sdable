#![cfg(test)]

use super::*;
use sdable_core::session::{SessionSpace, TurnId};
use serde_json::json;

#[test]
fn history_excludes_saved_revision_responses_before_and_after_reopening() {
    let mut store = SessionStore::default();
    let project = sdable_core::ProjectId::from("project:history".to_owned());
    let session = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "agent".into(),
            "open".into(),
        )
        .unwrap()
        .id;
    let turn = TurnId::from("history-turn".to_owned());
    store
        .begin_turn(
            turn.clone(),
            &session,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "assistant:history".into(),
            1,
        )
        .unwrap();
    store.mark_turn_running(&turn).unwrap();

    for (id, anchor) in [
        (
            "anchored-revision",
            Some(("assistant:history", "proposal-part")),
        ),
        ("revision-without-anchor", None),
    ] {
        store
            .record_interaction_response(
                id,
                &session,
                Some(&turn),
                "definitionRevision",
                json!({"kind":"definitionRevision","arguments":{
                    "proposalRevision":2,"proposalFingerprint":"proposal",
                    "submissionFingerprint":"submission"
                }}),
                json!({"action":"accept","content":null}),
                anchor,
            )
            .unwrap();
    }
    store
        .record_interaction_response(
            "ordinary-url",
            &session,
            Some(&turn),
            "url",
            json!({"kind":"url","arguments":{"message":"Read","url":"https://example.com"}}),
            json!({"action":"accept","content":null}),
            None,
        )
        .unwrap();

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("session.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let reopened = SessionStore::load_project(&path, &project).unwrap();
    for store in [&store, &reopened] {
        let events = ordinary_governance_events(store, &session).unwrap();
        assert_eq!(
            events
                .iter()
                .map(|event| event.event_id.as_str())
                .collect::<Vec<_>>(),
            ["user-input:ordinary-url"]
        );
        assert_eq!(store.interaction_responses_for_session(&session).len(), 3);
    }
}
