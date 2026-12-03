#![cfg(test)]
use super::*;
fn fixture() -> (SessionStore, SessionId) {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("project".to_string()),
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    (store, session.id)
}
fn input(text: &str) -> QueuedMessageInput {
    QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: text.into(),
        images: vec![],
        output_locale: "zh-CN".into(),
        permission_mode: "requestApproval".into(),
    }
}
fn enqueue(store: &mut SessionStore, id: &SessionId, text: &str) -> TurnId {
    let turn = TurnId::from(format!("turn:{text}"));
    store
        .enqueue_message(id, turn.clone(), input(text))
        .unwrap();
    turn
}
fn begin(store: &mut SessionStore, id: &SessionId, turn: &TurnId) {
    store
        .begin_turn(
            turn.clone(),
            id,
            "model".into(),
            None,
            None,
            None,
            "fingerprint".into(),
            format!("assistant:{}", turn.as_str()),
            1,
        )
        .unwrap();
}
#[test]
fn fifo_claim_and_turn_admission_share_one_authority() {
    let (mut store, id) = fixture();
    let one = enqueue(&mut store, &id, "one");
    let two = enqueue(&mut store, &id, "two");
    assert_eq!(
        store.claim_queued_message(&id).unwrap().unwrap().turn_id,
        one
    );
    assert!(store.claim_queued_message(&id).unwrap().is_none());
    assert!(
        store
            .begin_turn(
                TurnId::from("competing".to_string()),
                &id,
                "model".into(),
                None,
                None,
                None,
                "other".into(),
                "other".into(),
                0
            )
            .is_err()
    );
    begin(&mut store, &id, &one);
    assert_eq!(
        store.message_queue(&id).unwrap().messages[0].state,
        QueueMessageState::Dispatched
    );
    assert!(store.claim_queued_message(&id).unwrap().is_none());
    store
        .finish_turn(&one, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    assert_eq!(
        store.claim_queued_message(&id).unwrap().unwrap().turn_id,
        two
    );
}

#[test]
fn queued_intent_snapshot_survives_edit_restart_and_turn_admission() {
    let (mut store, id) = fixture();
    store
        .bind_intent(&id, AgentTrigger::ProjectAssistant)
        .unwrap();
    let mut earlier = input("earlier");
    earlier.intent_snapshot = Some(IntentPromptSnapshot {
        intent: AgentIntent::Discuss,
        configuration_revision: 4,
        prompt: "admitted guidance".into(),
        subagent_model_preference: None,
    });
    let earlier_turn = TurnId::from("earlier".to_string());
    store
        .enqueue_message(&id, earlier_turn.clone(), earlier)
        .unwrap();
    let mut input = input("original message");
    assert!(
        store
            .enqueue_message(&id, TurnId::from("missing".to_string()), input.clone())
            .is_err()
    );
    let snapshot = IntentPromptSnapshot {
        intent: AgentIntent::Discuss,
        configuration_revision: 4,
        prompt: "admitted guidance".into(),
        subagent_model_preference: Some(SubagentModelPreference::Cost),
    };
    input.intent_snapshot = Some(snapshot.clone());
    let turn = TurnId::from("with-intent".to_string());
    store
        .enqueue_message(&id, turn.clone(), input.clone())
        .unwrap();
    let mut changed = input;
    changed
        .intent_snapshot
        .as_mut()
        .unwrap()
        .configuration_revision = 5;
    assert!(store.enqueue_message(&id, turn.clone(), changed).is_err());
    store
        .revise_queued_message(&id, &turn, 0, Some("edited message".into()))
        .unwrap();
    store.claim_queued_message(&id).unwrap().unwrap();
    begin(&mut store, &id, &earlier_turn);
    store
        .finish_turn(&earlier_turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    store.persist(&path).unwrap();
    let mut restored = SessionStore::load(&path).unwrap();
    assert_eq!(
        restored
            .message_queue(&id)
            .unwrap()
            .messages
            .iter()
            .find(|message| message.turn_id == turn)
            .unwrap()
            .input
            .intent_snapshot,
        Some(snapshot.clone())
    );
    restored.resume_message_queue(&id).unwrap();
    restored.claim_queued_message(&id).unwrap().unwrap();
    begin(&mut restored, &id, &turn);
    assert_eq!(
        restored.turn(&turn).unwrap().intent_snapshot,
        Some(snapshot)
    );
}
#[test]
fn revision_checks_removal_and_replay_do_not_resurrect_input() {
    let (mut store, id) = fixture();
    begin(&mut store, &id, &TurnId::from("busy".to_string()));
    let one = enqueue(&mut store, &id, "one");
    store
        .revise_queued_message(&id, &one, 0, Some("edited".into()))
        .unwrap();
    assert!(store.revise_queued_message(&id, &one, 0, None).is_err());
    store
        .enqueue_message(&id, one.clone(), input("one"))
        .unwrap();
    assert_eq!(
        store.message_queue(&id).unwrap().messages[0].input.content,
        "edited"
    );
    store.revise_queued_message(&id, &one, 1, None).unwrap();
    store
        .enqueue_message(&id, one.clone(), input("one"))
        .unwrap();
    assert!(store.claim_queued_message(&id).unwrap().is_none());
    assert!(store.enqueue_message(&id, one, input("different")).is_err());
}
#[test]
fn interruption_and_restart_require_explicit_resume_without_replaying_turns() {
    let (mut store, id) = fixture();
    let one = enqueue(&mut store, &id, "one");
    enqueue(&mut store, &id, "two");
    store.claim_queued_message(&id).unwrap();
    begin(&mut store, &id, &one);
    store
        .finish_turn(&one, AgentTurnStatus::Interrupted, None, None, 2)
        .unwrap();
    assert!(store.claim_queued_message(&id).unwrap().is_none());
    store.resume_message_queue(&id).unwrap();
    assert_eq!(
        store
            .claim_queued_message(&id)
            .unwrap()
            .unwrap()
            .turn_id
            .as_str(),
        "turn:two"
    );
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    store.persist(&path).unwrap();
    let mut restored = SessionStore::load(&path).unwrap();
    assert!(restored.message_queue(&id).unwrap().paused);
    assert!(restored.claim_queued_message(&id).unwrap().is_none());
    restored.resume_message_queue(&id).unwrap();
    assert_eq!(
        restored
            .claim_queued_message(&id)
            .unwrap()
            .unwrap()
            .turn_id
            .as_str(),
        "turn:two"
    );
    assert_eq!(
        restored.message_queue(&id).unwrap().messages[0].state,
        QueueMessageState::Dispatched
    );
}
#[test]
fn failed_admission_retains_payload_and_new_send_after_empty_pause_starts() {
    let (mut store, id) = fixture();
    store.pause_message_queue(&id, None);
    let one = enqueue(&mut store, &id, "one");
    assert!(store.claim_queued_message(&id).unwrap().is_some());
    store.release_queued_message(&id, &one, "provider unavailable".into());
    let queue = store.message_queue(&id).unwrap();
    assert!(queue.paused);
    assert_eq!(queue.messages[0].state, QueueMessageState::Suspended);
    store.resume_message_queue(&id).unwrap();
    store.claim_queued_message(&id).unwrap();
    begin(&mut store, &id, &one);
    store.mark_turn_cancelling(&one).unwrap();
    store
        .finish_turn(&one, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    assert_eq!(
        store.turn(&one).unwrap().outcome,
        Some(AgentTurnOutcome::Interrupted)
    );
    enqueue(&mut store, &id, "after-stop");
    assert!(store.claim_queued_message(&id).unwrap().is_some());
}
#[test]
fn failed_persistence_never_publishes_admission() {
    let (store, id) = fixture();
    let mut next = store.clone();
    enqueue(&mut next, &id, "one");
    let directory = tempfile::tempdir().unwrap();
    assert!(next.persist_delta(directory.path(), &store).is_err());
    assert!(store.message_queue(&id).unwrap().messages.is_empty());
    assert!(store.anchors_for_session(&id).is_empty());
}

#[test]
fn idle_admission_publishes_once_before_provider_and_fifo_publishes_at_claim() {
    let (mut store, id) = fixture();
    let one = enqueue(&mut store, &id, "one");
    let two = enqueue(&mut store, &id, "two");
    assert!(store.turn(&one).is_none());
    assert_eq!(store.anchors_for_session(&id).len(), 1);
    assert_eq!(
        store.message_queue(&id).unwrap().messages[0].transcript_sequence,
        Some(0)
    );
    assert_eq!(
        store.message_queue(&id).unwrap().messages[1].transcript_sequence,
        None
    );
    assert!(
        store
            .revise_queued_message(&id, &one, 0, Some("changed".into()))
            .is_err()
    );
    let mut removed = store.clone();
    removed.revise_queued_message(&id, &one, 0, None).unwrap();
    assert_eq!(
        removed.message_queue(&id).unwrap().messages[0].state,
        QueueMessageState::Removed
    );
    assert_eq!(
        removed.anchors_for_session(&id),
        store.anchors_for_session(&id)
    );
    store
        .enqueue_message(&id, one.clone(), input("one"))
        .unwrap();
    store.claim_queued_message(&id).unwrap();
    assert_eq!(store.anchors_for_session(&id).len(), 1);
    let anchor = store.anchors_for_session(&id)[0].clone();
    assert_eq!(
        store
            .admit_human_anchor(
                &id,
                &one,
                &anchor.event_id,
                SessionAnchorKind::UserMessage,
                SessionMessageSource::Composer,
                "one"
            )
            .unwrap(),
        anchor
    );
    begin(&mut store, &id, &one);
    store
        .finish_turn(&one, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    assert_eq!(
        store.claim_queued_message(&id).unwrap().unwrap().turn_id,
        two
    );
    assert_eq!(store.anchors_for_session(&id).len(), 2);
    assert_eq!(
        store.anchors_for_session(&id)[1].event_id,
        format!("user:{}", two.as_str())
    );
}

#[test]
fn published_input_survives_failed_preparation_and_restart_without_replay() {
    let (mut store, id) = fixture();
    let turn = enqueue(&mut store, &id, "one");
    store.claim_queued_message(&id).unwrap();
    store.release_queued_message(&id, &turn, "preparation failed".into());
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    store.persist(&path).unwrap();
    let mut restored = SessionStore::load(&path).unwrap();
    assert_eq!(
        restored.message_queue(&id).unwrap().messages[0].transcript_sequence,
        Some(0)
    );
    assert!(restored.claim_queued_message(&id).unwrap().is_none());
    restored.resume_message_queue(&id).unwrap();
    restored.claim_queued_message(&id).unwrap();
    assert_eq!(restored.anchors_for_session(&id).len(), 1);
}

#[test]
fn steering_claim_settlement_and_fifo_share_durable_authority() {
    let (mut store, id) = fixture();
    let active = TurnId::from("active".to_string());
    begin(&mut store, &id, &active);
    store.mark_turn_running(&active).unwrap();
    let first = enqueue(&mut store, &id, "first");
    let selected = enqueue(&mut store, &id, "selected");
    assert!(
        store
            .claim_steering_message(&id, &selected, 0, &active)
            .is_err()
    );
    assert!(
        store
            .claim_steering_message(&id, &first, 99, &active)
            .is_err()
    );
    let claimed = store
        .claim_steering_message(&id, &first, 0, &active)
        .unwrap();
    assert!(
        store
            .claim_steering_message(&id, &selected, 0, &active)
            .is_err()
    );
    assert!(
        store
            .revise_queued_message(&id, &first, claimed.revision, None)
            .is_err()
    );
    assert_eq!(
        store
            .settle_steering_message(&id, &first, &active, SteeringSettlement::Injected, None)
            .unwrap(),
        QueueMessageState::Dispatched
    );
    assert!(store.turn(&first).is_none());
    let anchors = store.anchors_for_session(&id);
    assert_eq!(anchors.len(), 1);
    assert_eq!(anchors[0].kind, SessionAnchorKind::UserMessage);
    assert_eq!(anchors[0].event_id, format!("user:{}", first.as_str()));
    store
        .finish_turn(&active, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    assert_eq!(
        store.claim_queued_message(&id).unwrap().unwrap().turn_id,
        selected
    );
}

#[test]
fn steering_idle_race_returns_original_input_to_fifo() {
    let (mut store, id) = fixture();
    let active = TurnId::from("active".to_string());
    begin(&mut store, &id, &active);
    store.mark_turn_running(&active).unwrap();
    let selected = enqueue(&mut store, &id, "selected");
    store
        .claim_steering_message(&id, &selected, 0, &active)
        .unwrap();
    store
        .finish_turn(&active, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    assert!(store.claim_queued_message(&id).unwrap().is_none());
    assert_eq!(
        store
            .settle_steering_message(
                &id,
                &selected,
                &active,
                SteeringSettlement::NoRunningTurn,
                None
            )
            .unwrap(),
        QueueMessageState::Pending
    );
    assert!(store.anchors_for_session(&id).is_empty());
    assert_eq!(
        store.claim_queued_message(&id).unwrap().unwrap().turn_id,
        selected
    );
}

#[test]
fn steering_unknown_and_restart_never_replay_automatically() {
    for settled in [false, true] {
        let (mut store, id) = fixture();
        let active = TurnId::from("active".to_string());
        begin(&mut store, &id, &active);
        store.mark_turn_running(&active).unwrap();
        let selected = enqueue(&mut store, &id, "selected");
        store
            .claim_steering_message(&id, &selected, 0, &active)
            .unwrap();
        if settled {
            store
                .settle_steering_message(
                    &id,
                    &selected,
                    &active,
                    SteeringSettlement::Uncertain,
                    Some("unknown".into()),
                )
                .unwrap();
        }
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("sessions.sqlite3");
        store.persist(&path).unwrap();
        let mut restored = SessionStore::load(&path).unwrap();
        let message = restored.message_queue(&id).unwrap().messages[0].clone();
        assert_eq!(message.state, QueueMessageState::Uncertain);
        assert!(restored.anchors_for_session(&id).is_empty());
        assert_eq!(
            restored.message_queue(&id).unwrap().pause_reason,
            Some(QueuePauseReason::Uncertain)
        );
        assert!(restored.resume_message_queue(&id).is_err());
        assert!(restored.claim_queued_message(&id).unwrap().is_none());
        assert!(
            restored
                .revise_queued_message(&id, &selected, message.revision, Some("retry".into()))
                .is_err()
        );
        restored
            .revise_queued_message(&id, &selected, message.revision, None)
            .unwrap();
        restored.resume_message_queue(&id).unwrap();
        assert!(restored.claim_queued_message(&id).unwrap().is_none());
    }
}

#[test]
fn uncertain_composer_message_resends_once_by_revision_without_resuming_other_held_inputs() {
    let (mut store, id) = fixture();
    let active = TurnId::from("active".to_string());
    begin(&mut store, &id, &active);
    store.mark_turn_running(&active).unwrap();
    let earlier = enqueue(&mut store, &id, "earlier");
    store.pause_message_queue(&id, None);
    let selected = TurnId::from("turn:selected".to_string());
    let selected_input = QueuedMessageInput {
        images: vec!["attachment:one".into()],
        image_offsets: vec![0],
        ..input("selected")
    };
    store
        .enqueue_message(&id, selected.clone(), selected_input.clone())
        .unwrap();
    store
        .claim_steering_message(&id, &selected, 0, &active)
        .unwrap();
    store
        .settle_steering_message(
            &id,
            &selected,
            &active,
            SteeringSettlement::Uncertain,
            Some("unknown".into()),
        )
        .unwrap();
    let queue = store.message_queue(&id).unwrap();
    assert_eq!(queue.messages[0].state, QueueMessageState::Suspended);
    assert_eq!(queue.messages[1].state, QueueMessageState::Uncertain);
    let revision = queue.messages[1].revision;
    assert!(
        store
            .resend_uncertain_steering_message(&id, &selected, revision + 1)
            .is_err()
    );
    store
        .resend_uncertain_steering_message(&id, &selected, revision)
        .unwrap();
    let queue = store.message_queue(&id).unwrap();
    assert_eq!(queue.messages[0].turn_id, earlier);
    assert_eq!(queue.messages[0].state, QueueMessageState::Suspended);
    assert_eq!(queue.messages[1].state, QueueMessageState::Pending);
    assert_eq!(queue.messages[1].revision, revision + 1);
    assert!(queue.paused);
    assert_eq!(queue.pause_reason, Some(QueuePauseReason::TurnEnded));
    store
        .resend_uncertain_steering_message(&id, &selected, revision)
        .unwrap();
    assert_eq!(
        store.message_queue(&id).unwrap().messages[1].revision,
        revision + 1,
        "the same authorization admits the input only once"
    );
    store
        .finish_turn(&active, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    let next = store.claim_queued_message(&id).unwrap().unwrap();
    assert_eq!(next.turn_id, selected);
    assert_eq!(next.input.content, "selected");
    assert_eq!(next.input.images, selected_input.images);
    assert_eq!(next.input.image_offsets, selected_input.image_offsets);
    let queue = store.message_queue(&id).unwrap();
    assert_eq!(queue.messages[0].state, QueueMessageState::Suspended);
    assert_eq!(queue.messages[1].state, QueueMessageState::Dispatching);
    assert!(
        store
            .anchor(&id, &format!("user:{}", selected.as_str()))
            .is_some()
    );
}

#[test]
fn resent_uncertain_message_reuses_normal_steering_for_the_running_turn() {
    let (mut store, id) = fixture();
    let active = TurnId::from("active".to_string());
    begin(&mut store, &id, &active);
    store.mark_turn_running(&active).unwrap();
    let selected = enqueue(&mut store, &id, "selected");
    store
        .claim_steering_message(&id, &selected, 0, &active)
        .unwrap();
    store
        .settle_steering_message(
            &id,
            &selected,
            &active,
            SteeringSettlement::Uncertain,
            Some("unknown".into()),
        )
        .unwrap();
    let revision = store.queued_message(&id, &selected).unwrap().revision;
    store
        .resend_uncertain_steering_message(&id, &selected, revision)
        .unwrap();
    let claimed = store
        .claim_steering_message(&id, &selected, revision + 1, &active)
        .unwrap();
    assert_eq!(claimed.turn_id, selected);
    assert_eq!(claimed.revision, revision + 2);
}

#[test]
fn uncertain_continuation_cannot_be_resent_as_ordinary_input() {
    let (mut store, id) = fixture();
    store
        .submit_interaction(
            "question",
            &id,
            None,
            InteractionKind::Questions,
            serde_json::json!({}),
            true,
        )
        .unwrap();
    store
        .process_interaction(
            "question",
            0,
            InteractionResult::Answered {
                response: serde_json::json!({"content":"retained answer"}),
            },
        )
        .unwrap();
    let continuation = TurnId::from("interaction-continue:question".to_owned());
    store
        .record_interaction_continuation(
            "question",
            InteractionContinuation {
                command_id: continuation.as_str().into(),
                turn_id: Some(continuation.clone()),
                error: None,
            },
        )
        .unwrap();
    let active = TurnId::from("active".to_string());
    begin(&mut store, &id, &active);
    store.mark_turn_running(&active).unwrap();
    store
        .enqueue_message(&id, continuation.clone(), input("continue"))
        .unwrap();
    store
        .claim_steering_message(&id, &continuation, 0, &active)
        .unwrap();
    store
        .settle_steering_message(
            &id,
            &continuation,
            &active,
            SteeringSettlement::Uncertain,
            Some("unknown".into()),
        )
        .unwrap();
    let revision = store.queued_message(&id, &continuation).unwrap().revision;
    assert!(
        store
            .resend_uncertain_steering_message(&id, &continuation, revision)
            .is_err()
    );
    assert_eq!(
        store.queued_message(&id, &continuation).unwrap().state,
        QueueMessageState::Uncertain
    );
}

#[test]
fn queue_pause_cause_tracks_stop_failure_and_recovery_without_relabeling_stop() {
    let (mut store, id) = fixture();
    let active = TurnId::from("active".to_string());
    begin(&mut store, &id, &active);
    enqueue(&mut store, &id, "next");
    store.mark_turn_cancelling(&active).unwrap();
    assert_eq!(
        store.message_queue(&id).unwrap().pause_reason,
        Some(QueuePauseReason::Interrupted)
    );
    store
        .finish_turn(
            &active,
            AgentTurnStatus::Failed,
            None,
            Some("cancel error".into()),
            2,
        )
        .unwrap();
    assert_eq!(
        store.message_queue(&id).unwrap().pause_reason,
        Some(QueuePauseReason::Interrupted)
    );
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    store.persist(&path).unwrap();
    let mut restored = SessionStore::load(&path).unwrap();
    assert_eq!(
        restored.message_queue(&id).unwrap().pause_reason,
        Some(QueuePauseReason::Interrupted)
    );
    restored.resume_message_queue(&id).unwrap();
    assert_eq!(restored.message_queue(&id).unwrap().pause_reason, None);
    let next = restored.claim_queued_message(&id).unwrap().unwrap();
    restored.release_queued_message(&id, &next.turn_id, "failed".into());
    assert_eq!(
        restored.message_queue(&id).unwrap().pause_reason,
        Some(QueuePauseReason::Failed)
    );
    restored.resume_message_queue(&id).unwrap();
    restored.persist(&path).unwrap();
    let restored = SessionStore::load(&path).unwrap();
    assert_eq!(
        restored.message_queue(&id).unwrap().pause_reason,
        Some(QueuePauseReason::Recovered)
    );
}

#[test]
fn historical_unknown_preference_preserves_scrubbed_queue_retry_identity() {
    let (mut store, id) = fixture();
    store
        .bind_intent(&id, AgentTrigger::ProjectAssistant)
        .unwrap();
    store.pause_message_queue(&id, None);
    let turn = TurnId::from("historical".to_string());
    let mut admitted = input("original");
    admitted.intent_snapshot = Some(IntentPromptSnapshot {
        intent: AgentIntent::Discuss,
        configuration_revision: 4,
        prompt: "old".into(),
        subagent_model_preference: None,
    });
    store
        .enqueue_message(&id, turn.clone(), admitted.clone())
        .unwrap();
    let original_digest =
        "session:07895b5d9d3799d99672b81a41cb33dc37736ba3c7b06137644d5e3dd9e8f2d7";
    store.message_queues.get_mut(&id).unwrap().messages[0].original_input_digest =
        original_digest.into();
    store.claim_queued_message(&id).unwrap().unwrap();
    begin(&mut store, &id, &turn);
    store
        .finish_turn(&turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    assert!(
        store.message_queue(&id).unwrap().messages[0]
            .original_input
            .content
            .is_empty()
    );
    assert!(
        store
            .enqueue_message(&id, turn.clone(), admitted.clone())
            .is_ok()
    );
    assert_eq!(
        store.message_queue(&id).unwrap().messages[0].original_input_digest,
        original_digest
    );
    admitted
        .intent_snapshot
        .as_mut()
        .unwrap()
        .subagent_model_preference = Some(SubagentModelPreference::Cost);
    assert!(store.enqueue_message(&id, turn, admitted).is_err());
}
