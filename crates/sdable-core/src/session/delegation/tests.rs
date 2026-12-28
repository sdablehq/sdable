#![cfg(test)]
use super::*;

fn running_parent(store: &mut SessionStore, key: &str) -> (SessionId, TurnId) {
    let parent = store
        .open_global_session(
            &ProjectId::from("project:delegation".to_string()),
            SessionSpace::Changes,
            "agent".into(),
            format!("open:{key}"),
        )
        .unwrap();
    let turn = TurnId::from(format!("turn:{key}"));
    store
        .begin_turn(
            turn.clone(),
            &parent.id,
            "parent-model".into(),
            None,
            None,
            None,
            format!("input:{key}"),
            format!("event:{key}"),
            1,
        )
        .unwrap();
    store.mark_turn_running(&turn).unwrap();
    (parent.id, turn)
}

#[test]
fn admission_is_scoped_ordered_and_exactly_idempotent() {
    let mut store = SessionStore::default();
    let (parent, turn) = running_parent(&mut store, "one");
    let first = store
        .admit_delegated_session(
            &parent,
            &turn,
            "invocation:one",
            "Inspect the build failure",
            "agent",
            "child-model",
            None,
            None,
        )
        .unwrap();
    assert!(first.created);
    assert_eq!(first.session.delegated_order, Some(1));
    assert_eq!(first.session.model.as_deref(), Some("child-model"));
    let replay = store
        .admit_delegated_session(
            &parent,
            &turn,
            "invocation:one",
            "Inspect the build failure",
            "agent",
            "child-model",
            None,
            None,
        )
        .unwrap();
    assert!(!replay.created);
    assert_eq!(first.session.id, replay.session.id);
    assert!(matches!(
        store.admit_delegated_session(
            &parent,
            &turn,
            "invocation:one",
            "Changed task",
            "agent",
            "child-model",
            None,
            None
        ),
        Err(error) if matches!(error.root_failure(), SessionError::CommandPayloadMismatch(_))
            && crate::error::ErrorInput::source(error.clone()).is_rejection()
    ));
    assert_eq!(store.children_of(&parent).len(), 1);
}

#[test]
fn only_running_roots_can_create_and_cross_parent_access_is_rejected() {
    let mut store = SessionStore::default();
    let (parent, turn) = running_parent(&mut store, "root");
    let (other, other_turn) = running_parent(&mut store, "other");
    let child = store
        .admit_delegated_session(&parent, &turn, "one", "work", "agent", "model", None, None)
        .unwrap()
        .session;
    assert!(store.child_for_parent(&other, &child.id).is_err());
    assert!(
        store
            .admit_delegated_session(
                &child.id,
                &other_turn,
                "nested",
                "work",
                "agent",
                "model",
                None,
                None,
            )
            .is_err()
    );
    for key in ["two", "three"] {
        store
            .admit_delegated_session(&parent, &turn, key, key, "agent", "model", None, None)
            .unwrap();
    }
    assert!(
        store
            .admit_delegated_session(&parent, &turn, "four", "work", "agent", "model", None, None,)
            .is_err()
    );
}

#[test]
fn relation_and_receipt_survive_sqlite_restart_without_relaunch() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    let mut store = SessionStore::default();
    let (parent, turn) = running_parent(&mut store, "persist");
    let child = store
        .admit_delegated_session(
            &parent,
            &turn,
            "invoke:persist",
            "Review files",
            "agent",
            "model",
            None,
            None,
        )
        .unwrap()
        .session;
    let workspace = directory.path().to_string_lossy().into_owned();
    let bound = store
        .bind_delegated_workspace(&child.id, workspace.clone())
        .unwrap();
    assert_eq!(
        bound.delegated_workspace.as_deref(),
        Some(workspace.as_str())
    );
    assert_eq!(
        store
            .bind_delegated_workspace(&child.id, workspace.clone())
            .unwrap()
            .revision,
        bound.revision
    );
    assert!(
        store
            .bind_delegated_workspace(&child.id, "/another/workspace".into())
            .is_err()
    );
    assert!(
        store
            .bind_delegated_workspace(&parent, workspace.clone())
            .is_err()
    );
    store.persist(&path).unwrap();
    let mut restored = SessionStore::load(&path).unwrap();
    assert_eq!(restored.children_of(&parent)[0].id, child.id);
    assert_eq!(
        restored
            .session(&child.id)
            .unwrap()
            .delegated_workspace
            .as_deref(),
        Some(workspace.as_str())
    );
    assert!(
        restored
            .session(&child.id)
            .unwrap()
            .last_error
            .as_deref()
            .is_some_and(|error| error.contains("not registered before restart"))
    );
    assert!(!restored.subagent_is_active(&child.id));
    let replay = restored
        .admit_delegated_session(
            &parent,
            &turn,
            "invoke:persist",
            "Review files",
            "agent",
            "model",
            None,
            None,
        )
        .unwrap();
    assert!(!replay.created);
    assert_eq!(replay.session.id, child.id);
}

#[test]
fn followup_reservation_is_idempotent_and_restart_preserves_unknown() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    let mut store = SessionStore::default();
    let (parent, turn) = running_parent(&mut store, "followup");
    let child = store
        .admit_delegated_session(
            &parent, &turn, "initial", "Inspect", "agent", "model", None, None,
        )
        .unwrap()
        .session;
    store
        .mark_delegation_start_failed(&child.id, "runtime unavailable".into())
        .unwrap();
    let admitted = store
        .admit_delegated_followup(
            &parent,
            &turn,
            &child.id,
            "followup:one",
            "Try a bounded inspection",
        )
        .unwrap();
    assert!(admitted.created);
    assert!(
        !store
            .admit_delegated_followup(
                &parent,
                &turn,
                &child.id,
                "followup:one",
                "Try a bounded inspection",
            )
            .unwrap()
            .created
    );
    assert!(matches!(
        store.admit_delegated_followup(&parent, &turn, &child.id, "followup:one", "Changed",),
        Err(error) if matches!(error.root_failure(), SessionError::CommandPayloadMismatch(_))
            && crate::error::ErrorInput::source(error.clone()).is_rejection()
    ));
    assert!(
        store
            .admit_delegated_followup(
                &parent,
                &turn,
                &child.id,
                "followup:two",
                "Parallel follow-up",
            )
            .is_err()
    );
    store.persist(&path).unwrap();
    let restored = SessionStore::load(&path).unwrap();
    assert!(restored.pending_delegated_followups.is_empty());
    assert!(
        restored
            .session(&child.id)
            .unwrap()
            .last_error
            .unwrap()
            .contains("interrupted")
    );
}

#[test]
fn fresh_parent_turn_can_explicitly_resume_stopped_child_without_replaying_unknown() {
    let mut store = SessionStore::default();
    let (parent, old_parent_turn) = running_parent(&mut store, "resume-child");
    let child = store
        .admit_delegated_session(
            &parent,
            &old_parent_turn,
            "initial",
            "Inspect",
            "agent",
            "model",
            None,
            None,
        )
        .unwrap()
        .session;
    store
        .bind_delegated_workspace(&child.id, std::env::temp_dir().join("sdable-delegated-resume").to_string_lossy().into_owned())
        .unwrap();
    let old_child_turn = TurnId::from("child:uncertain".to_string());
    store
        .begin_turn(
            old_child_turn.clone(),
            &child.id,
            "model".into(),
            None,
            None,
            None,
            "old input".into(),
            "old event".into(),
            2,
        )
        .unwrap();
    store.mark_turn_running(&old_child_turn).unwrap();
    store.mark_turn_dispatched(&old_child_turn).unwrap();
    let uncertain = store
        .reconcile_turn_after_host_loss(&old_child_turn, 3)
        .unwrap();
    assert_eq!(uncertain.outcome, Some(AgentTurnOutcome::Unknown));
    store.pause_message_queue(&child.id, None);
    store
        .finish_turn(&old_parent_turn, AgentTurnStatus::Completed, None, None, 4)
        .unwrap();
    assert!(
        store
            .admit_delegated_followup(&parent, &old_parent_turn, &child.id, "stale", "Retry",)
            .is_err()
    );

    let current_parent_turn = TurnId::from("turn:resume-current".to_string());
    store
        .begin_turn(
            current_parent_turn.clone(),
            &parent,
            "parent-model".into(),
            None,
            None,
            None,
            "fresh input".into(),
            "fresh event".into(),
            5,
        )
        .unwrap();
    store.mark_turn_running(&current_parent_turn).unwrap();
    store.pause_message_queue(&parent, None);
    assert!(store.message_queue(&child.id).unwrap().paused);
    let admitted = store
        .admit_delegated_followup(
            &parent,
            &current_parent_turn,
            &child.id,
            "fresh",
            "Inspect again",
        )
        .unwrap();
    assert!(admitted.created);
    assert!(store.message_queue(&child.id).unwrap().paused);
    assert_eq!(
        store.turn(&old_child_turn).unwrap().outcome,
        Some(AgentTurnOutcome::Unknown)
    );
    assert!(
        !store
            .admit_delegated_followup(
                &parent,
                &current_parent_turn,
                &child.id,
                "fresh",
                "Inspect again",
            )
            .unwrap()
            .created
    );
}

#[test]
fn stop_boundary_excludes_older_passive_input_from_a_later_child_turn() {
    let mut store = SessionStore::default();
    let (parent, parent_turn) = running_parent(&mut store, "stop-boundary");
    let child = store
        .admit_delegated_session(
            &parent,
            &parent_turn,
            "create:stop-boundary",
            "work",
            "agent",
            "model",
            None,
            None,
        )
        .unwrap()
        .session;
    store
        .bind_delegated_workspace(&child.id, std::env::temp_dir().join("workspace").to_string_lossy().into_owned())
        .unwrap();
    let first_turn = initial_delegated_turn_id(&child.id);
    store
        .begin_turn(
            first_turn.clone(),
            &child.id,
            "model".into(),
            None,
            None,
            None,
            "first".into(),
            "event:first".into(),
            2,
        )
        .unwrap();
    store.mark_turn_running(&first_turn).unwrap();
    let old = store
        .record_delegated_message(&parent, &parent_turn, &child.id, "old", "old body")
        .unwrap()
        .fact;
    assert_eq!(
        store
            .pending_delegated_messages_for_turn(&child.id, &first_turn)
            .len(),
        1
    );

    store.record_delegated_stop_boundary(&child.id).unwrap();
    let stops = store
        .anchors_for_session(&child.id)
        .into_iter()
        .filter(|anchor| anchor.kind == SessionAnchorKind::DelegatedStop)
        .count();
    store.record_delegated_stop_boundary(&child.id).unwrap();
    assert_eq!(
        store
            .anchors_for_session(&child.id)
            .into_iter()
            .filter(|anchor| anchor.kind == SessionAnchorKind::DelegatedStop)
            .count(),
        stops
    );
    store
        .finish_turn(&first_turn, AgentTurnStatus::Interrupted, None, None, 3)
        .unwrap();
    let new = store
        .record_delegated_message(&parent, &parent_turn, &child.id, "new", "new body")
        .unwrap()
        .fact;

    let next_turn = TurnId::from("child-turn:after-stop".to_owned());
    store
        .begin_turn(
            next_turn.clone(),
            &child.id,
            "model".into(),
            None,
            None,
            None,
            "next".into(),
            "event:next".into(),
            4,
        )
        .unwrap();
    let pending = store.pending_delegated_messages_for_turn(&child.id, &next_turn);
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].fact_id, new.id);
    assert!(pending.iter().all(|message| message.fact_id != old.id));
}

#[test]
fn child_with_pending_input_cannot_be_resumed_by_followup() {
    let mut store = SessionStore::default();
    let (parent, source) = running_parent(&mut store, "pending-child");
    let child = store
        .admit_delegated_session(
            &parent, &source, "initial", "Inspect", "agent", "model", None, None,
        )
        .unwrap()
        .session;
    store
        .mark_delegation_start_failed(&child.id, "initial failed".into())
        .unwrap();
    store.pause_message_queue(&child.id, None);
    let queue = store.message_queues.get_mut(&child.id).unwrap();
    queue.messages.push(QueuedMessage {
        structured: None,
        turn_id: TurnId::from("pending:child".to_string()),
        transcript_sequence: None,
        input: QueuedMessageInput {
            image_offsets: Vec::new(),
            intent_snapshot: None,
            model: "model".into(),
            reasoning_effort: None,
            service_tier: None,
            content: "old queued input".into(),
            images: Vec::new(),
            output_locale: "en".into(),
            permission_mode: "default".into(),
        },
        original_input: QueuedMessageInput {
            image_offsets: Vec::new(),
            intent_snapshot: None,
            model: "model".into(),
            reasoning_effort: None,
            service_tier: None,
            content: "old queued input".into(),
            images: Vec::new(),
            output_locale: "en".into(),
            permission_mode: "default".into(),
        },
        original_input_digest: SessionStore::queued_input_digest(&QueuedMessageInput {
            image_offsets: Vec::new(),
            intent_snapshot: None,
            model: "model".into(),
            reasoning_effort: None,
            service_tier: None,
            content: "old queued input".into(),
            images: Vec::new(),
            output_locale: "en".into(),
            permission_mode: "default".into(),
        })
        .unwrap(),
        revision: 0,
        state: QueueMessageState::Uncertain,
    });
    assert!(
        store
            .admit_delegated_followup(&parent, &source, &child.id, "fresh", "Inspect again",)
            .is_err()
    );
    assert!(store.message_queue(&child.id).unwrap().paused);
}

#[test]
fn delegated_log_does_not_create_unread_attention() {
    let mut store = SessionStore::default();
    let (parent, turn) = running_parent(&mut store, "unread");
    let child = store
        .admit_delegated_session(
            &parent,
            &turn,
            "unread:create",
            "Inspect",
            "agent",
            "model",
            None,
            None,
        )
        .unwrap()
        .session;
    for (id, event_id, source, kind) in [
        (
            &parent,
            "parent-log",
            Some(SessionMessageSource::Delegated),
            SessionAnchorKind::HistoricalOccurrence,
        ),
        (
            &child.id,
            "child-log",
            Some(SessionMessageSource::Delegated),
            SessionAnchorKind::HistoricalOccurrence,
        ),
        (
            &parent,
            "parent-answer",
            None,
            SessionAnchorKind::AssistantTurn,
        ),
    ] {
        store.seed_test_anchor(id, event_id, kind, source);
    }
    assert_eq!(store.unread_event_count(&child.id), 0);
    assert_eq!(store.unread_event_count(&parent), 1);
}

#[test]
fn original_unspecified_effort_identity_survives_catalog_default_changes() {
    let mut store = SessionStore::default();
    let (parent, turn) = running_parent(&mut store, "effort");
    let child = store
        .admit_delegated_session_with_requested_effort(
            &parent,
            &turn,
            "effort-call",
            "Research",
            "agent",
            "model",
            None,
            Some("medium".into()),
            None,
        )
        .unwrap()
        .session;
    assert_eq!(
        store
            .delegated_session_receipt(
                &parent,
                &turn,
                "effort-call",
                "Research",
                "agent",
                "model",
                None,
                None,
            )
            .unwrap()
            .unwrap()
            .id,
        child.id
    );
    assert!(matches!(
        store.delegated_session_receipt(
            &parent,
            &turn,
            "effort-call",
            "Research",
            "agent",
            "model",
            Some("medium"),
            None,
        ),
        Err(error) if matches!(error.root_failure(), SessionError::CommandPayloadMismatch(_))
            && crate::error::ErrorInput::source(error.clone()).is_rejection()
    ));
}
