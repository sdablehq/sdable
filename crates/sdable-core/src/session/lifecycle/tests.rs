#![cfg(test)]
use super::*;

fn family() -> (SessionStore, SessionId, TurnId, SessionId) {
    let mut store = SessionStore::default();
    let parent = store
        .open_global_session(
            &crate::ProjectId::from("project:family".to_owned()),
            SessionSpace::Changes,
            "agent".into(),
            "open".into(),
        )
        .unwrap();
    let turn = TurnId::from("parent-turn".to_owned());
    store
        .begin_turn(
            turn.clone(),
            &parent.id,
            "parent-model".into(),
            None,
            None,
            None,
            "input".into(),
            "parent-event".into(),
            1,
        )
        .unwrap();
    store.mark_turn_running(&turn).unwrap();
    let child = store
        .admit_delegated_session(
            &parent.id,
            &turn,
            "create",
            "work",
            "agent",
            "child-model",
            None,
            None,
        )
        .unwrap()
        .session;
    (store, parent.id, turn, child.id)
}

#[test]
fn failure_before_prompt_dispatch_releases_child_result_for_a_later_parent_turn() {
    let (mut store, parent, turn, child) = family();
    let child_turn = initial_delegated_turn_id(&child);
    store
        .mark_delegation_start_failed(&child, "launch failed".into())
        .unwrap();
    let result = store
        .record_delegated_result(&parent, &turn, &child, &child_turn, "child could not start")
        .unwrap()
        .fact;
    store
        .claim_parent_delivery_ids(&parent, &turn, std::slice::from_ref(&result.id))
        .unwrap();
    store
        .finish_turn(
            &turn,
            AgentTurnStatus::Failed,
            None,
            Some("connection unavailable".into()),
            2,
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.sqlite3");
    store.persist(&path).unwrap();
    let mut reopened = SessionStore::load(&path).unwrap();
    let continuation = TurnId::from(format!("subagent-result:{}", child_turn.as_str()));
    let delivery = reopened.parent_delivery(&continuation).unwrap();
    assert_eq!(delivery.state, ParentDeliveryState::Pending);
    assert_eq!(delivery.claimed_by_turn_id, None);
    assert_eq!(delivery.content.as_deref(), Some("child could not start"));
    assert!(
        reopened
            .delegated_parent_continuation(&parent, &continuation)
            .is_err()
    );
    let retry: TurnId = "explicit-parent-input".to_owned().into();
    reopened
        .begin_turn(
            retry.clone(),
            &parent,
            "model".into(),
            None,
            None,
            None,
            "new input".into(),
            "new event".into(),
            3,
        )
        .unwrap();
    let claimed = reopened
        .claim_parent_delivery_ids(&parent, &retry, &[result.id])
        .unwrap();
    assert_eq!(claimed[0].claimed_by_turn_id.as_ref(), Some(&retry));
}

#[test]
fn passive_message_reopens_with_its_receiving_turn_after_loss_of_dispatch_receipt() {
    let (mut store, parent, turn, child) = family();
    let body = "Read the recorded child task";
    let message = store
        .record_delegated_message(&parent, &turn, &child, "message", body)
        .unwrap()
        .fact;
    store
        .bind_delegated_workspace(&child, std::env::temp_dir().join("workspace").to_string_lossy().into_owned())
        .unwrap();
    let receiving = initial_delegated_turn_id(&child);
    store
        .begin_turn(
            receiving.clone(),
            &child,
            "model".into(),
            None,
            None,
            None,
            "task".into(),
            "child-event".into(),
            2,
        )
        .unwrap();
    store
        .claim_delegated_message_ids(&child, &receiving, std::slice::from_ref(&message.id))
        .unwrap();
    store.mark_turn_running(&receiving).unwrap();
    store.mark_turn_dispatched(&receiving).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.sqlite3");
    store.persist(&path).unwrap();
    let mut recovered = SessionStore::load(&path).unwrap();
    recovered
        .reconcile_turn_after_host_loss(&receiving, 3)
        .unwrap();
    recovered.persist_delta(&path, &store).unwrap();
    let reopened = SessionStore::load(&path).unwrap();
    let retained = reopened.pending_delegated_message(&message.id).unwrap();
    assert_eq!(retained.content.as_deref(), Some(body));
    assert_eq!(retained.claimed_by_turn_id.as_ref(), Some(&receiving));
    assert_eq!(reopened.turns_for_session(&child).len(), 1);
    let outcome = reopened.turn(&receiving).unwrap();
    assert_eq!(outcome.outcome, Some(AgentTurnOutcome::Unknown));
    assert!(outcome.error.unwrap().contains("after dispatch"));
}

#[test]
fn known_not_dispatched_releases_the_claimed_result_for_the_next_parent_turn() {
    let (mut store, parent, turn, child) = family();
    let child_turn = initial_delegated_turn_id(&child);
    store
        .mark_delegation_start_failed(&child, "launch failed".into())
        .unwrap();
    let result = store
        .record_delegated_result(&parent, &turn, &child, &child_turn, "child could not start")
        .unwrap()
        .fact;
    store
        .claim_parent_delivery_ids(&parent, &turn, std::slice::from_ref(&result.id))
        .unwrap();

    let stopped = store
        .apply_turn_command(TurnLifecycleCommand::NotDispatched {
            turn_id: turn.clone(),
            diagnostic: "stopped before Provider dispatch".into(),
            finished_at_ms: 2,
        })
        .unwrap();
    assert_eq!(stopped.status, AgentTurnStatus::Failed);
    assert_eq!(stopped.outcome, Some(AgentTurnOutcome::Failed));

    let continuation = TurnId::from(format!("subagent-result:{}", child_turn.as_str()));
    let delivery = store.parent_delivery(&continuation).unwrap();
    assert_eq!(delivery.state, ParentDeliveryState::Pending);
    assert_eq!(delivery.claimed_by_turn_id, None);
    assert_eq!(delivery.content.as_deref(), Some("child could not start"));

    let retry: TurnId = "explicit-parent-retry".to_owned().into();
    store
        .begin_turn(
            retry.clone(),
            &parent,
            "model".into(),
            None,
            None,
            None,
            "new input".into(),
            "new event".into(),
            3,
        )
        .unwrap();
    let claimed = store
        .claim_parent_delivery_ids(&parent, &retry, &[result.id])
        .unwrap();
    assert_eq!(claimed[0].claimed_by_turn_id.as_ref(), Some(&retry));
}

#[test]
fn host_loss_while_dispatching_keeps_the_claim_and_input_consistent() {
    let (mut store, parent, turn, child) = family();
    let child_turn = initial_delegated_turn_id(&child);
    store
        .mark_delegation_start_failed(&child, "launch failed".into())
        .unwrap();
    let result = store
        .record_delegated_result(&parent, &turn, &child, &child_turn, "child could not start")
        .unwrap()
        .fact;
    store
        .claim_parent_delivery_ids(&parent, &turn, std::slice::from_ref(&result.id))
        .unwrap();
    assert_eq!(
        store.turn(&turn).unwrap().phase,
        AgentTurnPhase::Dispatching
    );

    let recovered = store.reconcile_turn_after_host_loss(&turn, 3).unwrap();
    assert_eq!(recovered.status, AgentTurnStatus::Interrupted);
    assert_eq!(recovered.outcome, Some(AgentTurnOutcome::Unknown));
    assert!(recovered.error.unwrap().contains("after dispatch"));

    let continuation = TurnId::from(format!("subagent-result:{}", child_turn.as_str()));
    let delivery = store.parent_delivery(&continuation).unwrap();
    assert_eq!(delivery.state, ParentDeliveryState::Uncertain);
    assert_eq!(delivery.claimed_by_turn_id.as_ref(), Some(&turn));
    assert_eq!(delivery.content.as_deref(), Some("child could not start"));
}

#[test]
fn passive_message_written_before_the_dispatch_receipt_is_kept_as_unknown() {
    let (mut store, parent, turn, child) = family();
    let message = store
        .record_delegated_message(&parent, &turn, &child, "message", "read the task")
        .unwrap()
        .fact;
    store
        .bind_delegated_workspace(&child, std::env::temp_dir().join("workspace").to_string_lossy().into_owned())
        .unwrap();
    let receiving = initial_delegated_turn_id(&child);
    store
        .begin_turn(
            receiving.clone(),
            &child,
            "model".into(),
            None,
            None,
            None,
            "task".into(),
            "child-event".into(),
            2,
        )
        .unwrap();
    store
        .claim_delegated_message_ids(&child, &receiving, std::slice::from_ref(&message.id))
        .unwrap();
    store.mark_turn_running(&receiving).unwrap();

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.sqlite3");
    store.persist(&path).unwrap();
    let mut recovered = SessionStore::load(&path).unwrap();
    recovered
        .reconcile_turn_after_host_loss(&receiving, 3)
        .unwrap();
    recovered.persist_delta(&path, &store).unwrap();
    let reopened = SessionStore::load(&path).unwrap();
    let retained = reopened.pending_delegated_message(&message.id).unwrap();
    assert_eq!(retained.content.as_deref(), Some("read the task"));
    assert_eq!(retained.claimed_by_turn_id.as_ref(), Some(&receiving));
    let outcome = reopened.turn(&receiving).unwrap();
    assert_eq!(outcome.status, AgentTurnStatus::Interrupted);
    assert_eq!(outcome.outcome, Some(AgentTurnOutcome::Unknown));
    assert!(outcome.error.unwrap().contains("after dispatch"));
}

#[test]
fn finished_parent_cannot_archive_or_delete_an_active_child_family() {
    let (mut store, parent, turn, child) = family();
    store
        .finish_turn(&turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    let revision = store.session(&parent).unwrap().revision;
    assert!(
        store
            .archive_session(&parent, "archive".into(), revision)
            .is_err()
    );
    assert!(
        store
            .delete_session(&parent, "delete".into(), revision)
            .is_err()
    );
    assert_ne!(
        store.session(&child).unwrap().status,
        SessionStatus::Archived
    );
    assert!(store.subagent_is_active(&child));
}

#[test]
fn idle_child_history_follows_only_the_explicit_parent_lifecycle() {
    let (mut store, parent, turn, child) = family();
    store
        .finish_turn(&turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    store
        .mark_delegation_start_failed(&child, "runtime unavailable".into())
        .unwrap();
    let child_revision = store.session(&child).unwrap().revision;
    assert!(
        store
            .archive_session(&child, "child-archive".into(), child_revision)
            .is_err()
    );
    assert!(
        store
            .delete_session(&child, "child-delete".into(), child_revision)
            .is_err()
    );
    let revision = store.session(&parent).unwrap().revision;
    let archived = store
        .archive_session(&parent, "parent-archive".into(), revision)
        .unwrap();
    assert_eq!(
        store.session(&child).unwrap().status,
        SessionStatus::Archived
    );
    assert_eq!(
        store.session(&child).unwrap().delegated_task.as_deref(),
        Some("work")
    );
    store
        .delete_session(&parent, "parent-delete".into(), archived.revision)
        .unwrap();
    assert!(store.session(&parent).is_none());
    assert!(store.session(&child).is_none());
}

#[test]
fn disconnected_observation_preserves_child_start_failure() {
    let (mut store, _, _, child) = family();
    store
        .mark_delegation_start_failed(&child, "launch failed".into())
        .unwrap();
    let revision = store.session(&child).unwrap().revision;
    let result = store
        .record_connection(
            &child,
            "close".into(),
            revision,
            SessionStatus::Disconnected,
            None,
        )
        .unwrap();
    assert_eq!(result.last_error.as_deref(), Some("launch failed"));
    assert!(!store.subagent_is_active(&child));
    assert!(store.has_child_start_failure(&child));
}

#[test]
fn failed_initial_child_can_start_an_explicitly_admitted_followup() {
    let (mut store, parent, parent_turn, child) = family();
    store
        .bind_delegated_workspace(&child, std::env::temp_dir().join("sdable-followup").to_string_lossy().into_owned())
        .unwrap();
    store
        .mark_delegation_start_failed(&child, "launch failed".into())
        .unwrap();
    let initial = initial_delegated_turn_id(&child);
    assert!(
        store
            .begin_turn(
                initial,
                &child,
                "model".into(),
                None,
                None,
                None,
                "initial".into(),
                "initial-event".into(),
                2
            )
            .is_err()
    );
    let followup = store
        .admit_delegated_followup(&parent, &parent_turn, &child, "followup:explicit", "retry")
        .unwrap();
    assert!(
        store
            .begin_turn(
                followup.turn_id,
                &child,
                "model".into(),
                None,
                None,
                None,
                "followup".into(),
                "followup-event".into(),
                3
            )
            .is_ok()
    );
}
