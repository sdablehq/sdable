#![cfg(test)]
use super::*;
use sdable_core::session::{AgentTurnStatus, SessionId, SessionSpace, SessionStore, TurnId};

fn admitted() -> (
    SessionStore,
    SessionId,
    TurnId,
    sdable_core::session::AgentSession,
) {
    let mut store = SessionStore::default();
    let parent = store
        .open_global_session(
            &sdable_core::ProjectId::from("project:summary".to_owned()),
            SessionSpace::Changes,
            "agent".into(),
            "open".into(),
        )
        .unwrap()
        .id;
    let source = TurnId::from("parent-turn".to_owned());
    store
        .begin_turn(
            source.clone(),
            &parent,
            "parent-model".into(),
            None,
            None,
            None,
            "input".into(),
            "assistant:parent".into(),
            1,
        )
        .unwrap();
    store.mark_turn_running(&source).unwrap();
    let child = store
        .admit_delegated_session(
            &parent,
            &source,
            "create",
            "first task",
            "agent",
            "child-model",
            None,
            None,
        )
        .unwrap()
        .session;
    store
        .bind_delegated_workspace(&child.id, "/test/workspace".into())
        .unwrap();
    (store, parent, source, child)
}

#[test]
fn creation_receipt_keeps_its_turn_after_the_same_child_is_reused() {
    let (mut store, parent, source, child) = admitted();
    let receipt = creation_receipt(&child, true);
    let initial = sdable_core::session::initial_delegated_turn_id(&child.id);
    assert_eq!(receipt["turnId"], initial.as_str());
    assert_eq!(receipt["accepted"], true);
    assert_eq!(receipt["started"], false);
    store
        .begin_turn(
            initial.clone(),
            &child.id,
            "child-model".into(),
            None,
            None,
            None,
            "first".into(),
            "assistant:first".into(),
            2,
        )
        .unwrap();
    store
        .settle_assistant_anchor(&initial, None, false, None)
        .unwrap();
    store
        .finish_turn(&initial, AgentTurnStatus::Completed, None, None, 3)
        .unwrap();
    let next = store
        .admit_delegated_followup(&parent, &source, &child.id, "followup", "second task")
        .unwrap();
    store
        .begin_turn(
            next.turn_id.clone(),
            &child.id,
            "child-model".into(),
            None,
            None,
            None,
            "second".into(),
            "assistant:second".into(),
            4,
        )
        .unwrap();
    store.mark_turn_running(&next.turn_id).unwrap();
    let retry = store
        .delegated_session_receipt(
            &parent,
            &source,
            "create",
            "first task",
            "agent",
            "child-model",
            None,
            None,
        )
        .unwrap()
        .unwrap();
    let retried_receipt = creation_receipt(&retry, false);
    assert_eq!(retried_receipt["sessionId"], receipt["sessionId"]);
    assert_eq!(retried_receipt["turnId"], receipt["turnId"]);
    assert_eq!(retried_receipt["created"], false);
    assert_ne!(initial, next.turn_id);
    assert_eq!(
        store.turn(&initial).unwrap().status,
        AgentTurnStatus::Completed
    );
    assert_eq!(
        store.turn(&next.turn_id).unwrap().status,
        AgentTurnStatus::Running
    );
}

#[test]
fn failed_initial_dispatch_is_readable_by_receipt_after_reopening() {
    let (mut store, parent, _, child) = admitted();
    let receipt = creation_receipt(&child, true);
    store
        .mark_delegation_start_failed(&child.id, "Provider unavailable".into())
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.sqlite3");
    SessionStore::create_project_database(&path, &child.project_id, &store).unwrap();
    let recovered = SessionStore::load_project(&path, &child.project_id).unwrap();
    let events = super::super::session_governance_projection::ordinary_governance_events(
        &recovered, &parent,
    )
    .unwrap();
    let event = events
        .iter()
        .find(|event| {
            event.event_id == format!("delegation-result:{}", receipt["turnId"].as_str().unwrap())
        })
        .unwrap();
    let fact: Value = serde_json::from_str(&event.content).unwrap();
    assert_eq!(fact["sourceSessionId"], receipt["sessionId"]);
    assert_eq!(fact["targetSessionId"], parent.as_str());
    assert_eq!(fact["kind"]["result"]["child_turn_id"], receipt["turnId"]);
    assert_eq!(fact["kind"]["result"]["status"], Value::Null);
    assert_eq!(fact["kind"]["result"]["error"], "Provider unavailable");
}

#[test]
fn dispatch_failure_only_releases_the_original_unregistered_child_reservation() {
    for followup in [false, true] {
        for registered in [false, true] {
            let (mut store, parent, source, child) = admitted();
            let initial = sdable_core::session::initial_delegated_turn_id(&child.id);
            let target = if followup {
                store
                    .begin_turn(
                        initial.clone(),
                        &child.id,
                        "child-model".into(),
                        None,
                        None,
                        None,
                        "first".into(),
                        "assistant:first".into(),
                        2,
                    )
                    .unwrap();
                store
                    .finish_turn(&initial, AgentTurnStatus::Completed, None, None, 3)
                    .unwrap();
                store
                    .admit_delegated_followup(&parent, &source, &child.id, "next", "second")
                    .unwrap()
                    .turn_id
            } else {
                initial
            };
            if registered {
                store
                    .begin_turn(
                        target.clone(),
                        &child.id,
                        "child-model".into(),
                        None,
                        None,
                        None,
                        "accepted".into(),
                        "assistant:accepted".into(),
                        4,
                    )
                    .unwrap();
                store
                    .finish_turn(&target, AgentTurnStatus::Completed, None, None, 5)
                    .unwrap();
            }
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("session.sqlite3");
            SessionStore::create_project_database(&path, &child.project_id, &store).unwrap();
            let previous = store.clone();
            settle_dispatch_reservation(
                &mut store,
                &child.id,
                &target,
                "captured dispatch panic".into(),
            )
            .unwrap();
            store
                .persist_project_delta(&path, &child.project_id, &previous)
                .unwrap();
            let reopened = SessionStore::load_project(&path, &child.project_id).unwrap();
            if registered {
                assert_eq!(
                    reopened.turn(&target).unwrap().status,
                    AgentTurnStatus::Completed
                );
                assert_eq!(
                    reopened.session(&child.id).unwrap().last_error,
                    previous.session(&child.id).unwrap().last_error
                );
            } else {
                assert!(reopened.turn(&target).is_none());
                assert_eq!(
                    reopened.session(&child.id).unwrap().last_error.as_deref(),
                    Some("captured dispatch panic")
                );
                assert!(
                    reopened
                        .pending_delegated_followup_turn(&child.id)
                        .is_none()
                );
                let events =
                    super::super::session_governance_projection::ordinary_governance_events(
                        &reopened, &parent,
                    )
                    .unwrap();
                assert!(events.iter().any(
                    |event| event.event_id == format!("delegation-result:{}", target.as_str())
                ));
            }
        }
    }
}

#[test]
fn stopped_initial_reservation_is_not_rewritten_by_a_late_failure() {
    let (mut store, _, _, child) = admitted();
    let turn = sdable_core::session::initial_delegated_turn_id(&child.id);
    store
        .mark_delegation_start_failed(&child.id, "Parent stopped before dispatch".into())
        .unwrap();
    store.pause_message_queue(&child.id, None);
    let before = serde_json::to_value(&store).unwrap();
    settle_dispatch_reservation(&mut store, &child.id, &turn, "late panic".into()).unwrap();
    assert_eq!(serde_json::to_value(&store).unwrap(), before);
}
