#![cfg(test)]
use super::*;
use crate::error::ErrorScope;

#[test]
fn lost_dispatch_worker_preserves_unknown_result_and_stops_pending_messages() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("p".to_owned()),
            SessionSpace::Changes,
            "agent".into(),
            "open".into(),
        )
        .unwrap();
    let first = TurnId::from("first".to_owned());
    let second = TurnId::from("second".to_owned());
    let input = QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: "message".into(),
        images: vec![],
        output_locale: "en-US".into(),
        permission_mode: "requestApproval".into(),
    };
    store
        .enqueue_message(&session.id, first.clone(), input.clone())
        .unwrap();
    store
        .enqueue_message(&session.id, second.clone(), input)
        .unwrap();
    store.claim_queued_message(&session.id).unwrap().unwrap();
    assert!(store.mark_queue_dispatch_uncertain(&session.id, &first, "worker lost".into()));
    let queue = store.message_queue(&session.id).unwrap();
    assert_eq!(queue.pause_reason, Some(QueuePauseReason::Uncertain));
    assert_eq!(queue.messages[0].state, QueueMessageState::Uncertain);
    assert_eq!(queue.messages[1].state, QueueMessageState::Suspended);
    assert!(store.claim_queued_message(&session.id).unwrap().is_none());
    assert!(store.resume_message_queue(&session.id).is_err());
}

#[test]
fn pre_admission_retry_retains_input_and_third_failure_pauses_until_resumed() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("p".to_owned()),
            SessionSpace::Changes,
            "agent".into(),
            "open".into(),
        )
        .unwrap();
    let turn = TurnId::from("retry".to_owned());
    let input = QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: "message".into(),
        images: vec!["image".into()],
        output_locale: "en-US".into(),
        permission_mode: "requestApproval".into(),
    };
    store
        .enqueue_message(&session.id, turn.clone(), input.clone())
        .unwrap();
    assert!(store.record_queue_admission_retry(&session.id, &turn, "first failure".into()));
    let queue = store.message_queue(&session.id).unwrap();
    assert_eq!(queue.messages[0].state, QueueMessageState::Pending);
    assert_eq!(queue.messages[0].input, input);
    assert_eq!(queue.error.as_deref(), Some("first failure"));
    assert!(store.pause_queue_admission_failure(&session.id, &turn, "third failure".into()));
    let queue = store.message_queue(&session.id).unwrap();
    assert_eq!(queue.messages[0].state, QueueMessageState::Suspended);
    assert_eq!(queue.pause_reason, Some(QueuePauseReason::Failed));
    assert_eq!(queue.error.as_deref(), Some("third failure"));
    store.resume_message_queue(&session.id).unwrap();
    assert_eq!(
        store
            .claim_queued_message(&session.id)
            .unwrap()
            .unwrap()
            .turn_id,
        turn
    );
}

#[test]
fn failed_pre_admission_claim_requeues_same_identity_but_admitted_turn_does_not() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("p".to_owned()),
            SessionSpace::Changes,
            "agent".into(),
            "open".into(),
        )
        .unwrap();
    let turn = TurnId::from("queued".to_owned());
    store
        .enqueue_message(
            &session.id,
            turn.clone(),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: "model".into(),
                reasoning_effort: None,
                service_tier: None,
                content: "message".into(),
                images: vec![],
                output_locale: "en-US".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
    store.claim_queued_message(&session.id).unwrap().unwrap();
    assert!(store.requeue_unadmitted_claim(&session.id, &turn, "unavailable".into()));
    assert_eq!(
        store
            .claim_queued_message(&session.id)
            .unwrap()
            .unwrap()
            .turn_id,
        turn
    );
    store
        .begin_turn(
            turn.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "assistant".into(),
            1,
        )
        .unwrap();
    assert!(!store.requeue_unadmitted_claim(&session.id, &turn, "late failure".into()));
}

#[test]
fn failed_turn_leaves_pending_message_available() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("p".to_owned()),
            SessionSpace::Changes,
            "agent".into(),
            "open".into(),
        )
        .unwrap();
    let active = TurnId::from("active".to_owned());
    store
        .begin_turn(
            active.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "assistant".into(),
            1,
        )
        .unwrap();
    let pending = TurnId::from("pending".to_owned());
    store
        .enqueue_message(
            &session.id,
            pending.clone(),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: "model".into(),
                reasoning_effort: None,
                service_tier: None,
                content: "next".into(),
                images: vec![],
                output_locale: "en-US".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
    store
        .finish_turn(
            &active,
            AgentTurnStatus::Failed,
            None,
            Some("failed".into()),
            2,
        )
        .unwrap();
    assert_eq!(
        store
            .claim_queued_message(&session.id)
            .unwrap()
            .unwrap()
            .turn_id,
        pending
    );
}

#[test]
fn queue_publication_keeps_session_producer_through_host_capture() {
    let mut store = SessionStore::default();
    let project = ProjectId::from("project".to_string());
    let first = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "agent".into(),
            "first".into(),
        )
        .unwrap();
    let second = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "agent".into(),
            "second".into(),
        )
        .unwrap();
    store.seed_test_anchor(
        &first.id,
        "user:collision",
        SessionAnchorKind::HumanCommand,
        Some(SessionMessageSource::Composer),
    );
    let failure = store
        .enqueue_message(
            &second.id,
            TurnId::from("collision".to_string()),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: "model".into(),
                reasoning_effort: None,
                service_tier: None,
                content: "hello".into(),
                images: Vec::new(),
                output_locale: "en".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap_err();
    assert!(matches!(
        failure
            .find_source::<SessionError>()
            .map(SessionError::root_failure),
        Some(SessionError::EventPayloadMismatch(_))
    ));
    let diagnostics = ErrorScope::named("send_agent_message")
        .capture(failure)
        .diagnostic_data();
    assert!(
        diagnostics["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|source| source["message"]
                .as_str()
                .is_some_and(|message| message.contains("agent event payload changed")))
    );
}
#[test]
fn stop_cancels_unadmitted_claim_and_new_send_does_not_resume_old_backlog() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("p".to_owned()),
            SessionSpace::Changes,
            "agent".into(),
            "open".into(),
        )
        .unwrap();
    let input = QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: "old".into(),
        images: vec![],
        output_locale: "en-US".into(),
        permission_mode: "requestApproval".into(),
    };
    let old = TurnId::from("old".to_owned());
    store
        .enqueue_message(&session.id, old.clone(), input.clone())
        .unwrap();
    assert_eq!(
        store
            .claim_queued_message(&session.id)
            .unwrap()
            .unwrap()
            .turn_id,
        old
    );
    store.pause_message_queue(&session.id, None);
    assert!(
        store
            .begin_turn(
                old.clone(),
                &session.id,
                "model".into(),
                None,
                None,
                None,
                "old-input".into(),
                "old-assistant".into(),
                1
            )
            .is_err()
    );
    let new = TurnId::from("new".to_owned());
    store
        .enqueue_message(
            &session.id,
            new.clone(),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                content: "new".into(),
                ..input
            },
        )
        .unwrap();
    assert_eq!(
        store
            .claim_queued_message(&session.id)
            .unwrap()
            .unwrap()
            .turn_id,
        new
    );
    store
        .begin_turn(
            new.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "new-input".into(),
            "new-assistant".into(),
            2,
        )
        .unwrap();
    store
        .finish_turn(&new, AgentTurnStatus::Completed, None, None, 3)
        .unwrap();
    assert!(store.claim_queued_message(&session.id).unwrap().is_none());
    assert_eq!(
        store
            .message_queue(&session.id)
            .unwrap()
            .messages
            .iter()
            .find(|item| item.turn_id == old)
            .unwrap()
            .state,
        QueueMessageState::Suspended
    );
    store.resume_message_queue(&session.id).unwrap();
    assert_eq!(
        store
            .claim_queued_message(&session.id)
            .unwrap()
            .unwrap()
            .turn_id,
        old
    );
}

#[test]
fn cancelling_turn_completion_does_not_stop_a_later_explicit_message() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("p".to_owned()),
            SessionSpace::Changes,
            "agent".into(),
            "open".into(),
        )
        .unwrap();
    let input = QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: "old".into(),
        images: vec![],
        output_locale: "en-US".into(),
        permission_mode: "requestApproval".into(),
    };
    let active = TurnId::from("active".to_owned());
    store
        .begin_turn(
            active.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "assistant".into(),
            1,
        )
        .unwrap();
    let old = TurnId::from("old".to_owned());
    store
        .enqueue_message(&session.id, old.clone(), input.clone())
        .unwrap();
    store.mark_turn_cancelling(&active).unwrap();
    let new = TurnId::from("new".to_owned());
    store
        .enqueue_message(
            &session.id,
            new.clone(),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                content: "new".into(),
                ..input
            },
        )
        .unwrap();
    store
        .finish_turn(&active, AgentTurnStatus::Interrupted, None, None, 2)
        .unwrap();
    assert_eq!(
        store
            .claim_queued_message(&session.id)
            .unwrap()
            .unwrap()
            .turn_id,
        new
    );
    assert_eq!(
        store
            .message_queue(&session.id)
            .unwrap()
            .messages
            .iter()
            .find(|item| item.turn_id == old)
            .unwrap()
            .state,
        QueueMessageState::Suspended
    );
}

#[test]
fn explicit_retry_after_failed_admission_retries_only_that_intent() {
    let mut store = SessionStore::default();
    let source = store
        .open_global_session(
            &ProjectId::from("p".to_owned()),
            SessionSpace::Changes,
            "agent".into(),
            "source".into(),
        )
        .unwrap();
    let input = QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: "intent".into(),
        images: vec![],
        output_locale: "en-US".into(),
        permission_mode: "requestApproval".into(),
    };
    let old = TurnId::from("old".to_owned());
    store
        .enqueue_message(&source.id, old.clone(), input.clone())
        .unwrap();
    store.pause_message_queue(&source.id, None);
    let target = TurnId::from("continuation".to_owned());
    store
        .enqueue_message(&source.id, target.clone(), input)
        .unwrap();
    store.claim_queued_message(&source.id).unwrap().unwrap();
    store.release_queued_message(&source.id, &target, "injected admission failure".into());
    assert!(store.claim_queued_message(&source.id).unwrap().is_none());
    store.retry_queued_message(&source.id, &target).unwrap();
    assert_eq!(
        store
            .claim_queued_message(&source.id)
            .unwrap()
            .unwrap()
            .turn_id,
        target
    );
    assert_eq!(
        store
            .message_queue(&source.id)
            .unwrap()
            .messages
            .iter()
            .find(|message| message.turn_id == old)
            .unwrap()
            .state,
        QueueMessageState::Suspended
    );
    store
        .begin_turn(
            target.clone(),
            &source.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "assistant".into(),
            1,
        )
        .unwrap();
    assert!(store.retry_queued_message(&source.id, &target).is_err());
}

#[test]
fn recovered_child_continuation_keeps_single_retry_and_human_result() {
    use crate::session::{InteractionContinuation, InteractionKind, InteractionResult};
    for claimed in [false, true] {
        let project = ProjectId::from(format!("recover-child-{claimed}"));
        let mut store = SessionStore::default();
        let parent = store
            .open_global_session(
                &project,
                SessionSpace::Changes,
                "agent".into(),
                "parent".into(),
            )
            .unwrap();
        let parent_turn = TurnId::from("parent-turn".to_owned());
        store
            .begin_turn(
                parent_turn.clone(),
                &parent.id,
                "model".into(),
                None,
                None,
                None,
                "input".into(),
                "parent-event".into(),
                1,
            )
            .unwrap();
        store.mark_turn_running(&parent_turn).unwrap();
        let child = store
            .admit_delegated_session(
                &parent.id,
                &parent_turn,
                "child",
                "Inspect",
                "agent",
                "model",
                None,
                None,
            )
            .unwrap()
            .session;
        store
            .bind_delegated_workspace(&child.id, std::env::temp_dir().join("bound/workspace").to_string_lossy().into_owned())
            .unwrap();
        let busy = TurnId::from("busy".to_owned());
        store
            .begin_turn(
                busy.clone(),
                &child.id,
                "model".into(),
                None,
                None,
                None,
                "busy".into(),
                "busy-event".into(),
                2,
            )
            .unwrap();
        store.mark_turn_running(&busy).unwrap();
        store
            .submit_interaction(
                "question",
                &child.id,
                Some(&busy),
                InteractionKind::Form,
                serde_json::json!({}),
                true,
            )
            .unwrap();
        let answer = InteractionResult::Answered {
            response: serde_json::json!({"content":"Human answer"}),
        };
        store
            .process_interaction("question", 0, answer.clone())
            .unwrap();
        let input = QueuedMessageInput {
            image_offsets: Vec::new(),
            intent_snapshot: None,
            model: "model".into(),
            reasoning_effort: None,
            service_tier: None,
            content: "Continue this answered question".into(),
            images: vec![],
            output_locale: "en-US".into(),
            permission_mode: "default".into(),
        };
        let target = TurnId::from("continue-question".to_owned());
        let old = TurnId::from("old".to_owned());
        store
            .enqueue_message(&child.id, target.clone(), input.clone())
            .unwrap();
        store
            .enqueue_message(&child.id, old.clone(), input)
            .unwrap();
        store
            .record_interaction_continuation(
                "question",
                InteractionContinuation {
                    command_id: "continue-question".into(),
                    turn_id: Some(target.clone()),
                    error: None,
                },
            )
            .unwrap();
        if claimed {
            store
                .finish_turn(&busy, AgentTurnStatus::Completed, None, None, 3)
                .unwrap();
            assert_eq!(
                store
                    .claim_queued_message(&child.id)
                    .unwrap()
                    .unwrap()
                    .turn_id,
                target
            );
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sessions.db");
        store.persist(&path).unwrap();
        let mut recovered = SessionStore::load(&path).unwrap();
        let question = recovered.interaction("question").unwrap();
        assert_eq!(question.result, Some(answer.clone()));
        let failure = question.continuation.unwrap().error.unwrap();
        assert_eq!(
            SessionStore::load(&path)
                .unwrap()
                .interaction("question")
                .unwrap()
                .continuation
                .unwrap()
                .error,
            Some(failure)
        );
        recovered.retry_queued_message(&child.id, &target).unwrap();
        recovered.record_interaction_dispatch_error(&child.id, &target, None);
        let queue = recovered.message_queue(&child.id).unwrap();
        assert_eq!(
            queue
                .messages
                .iter()
                .find(|message| message.turn_id == old)
                .unwrap()
                .state,
            QueueMessageState::Suspended
        );
        assert_eq!(
            recovered
                .claim_queued_message(&child.id)
                .unwrap()
                .unwrap()
                .turn_id,
            target
        );
        assert_eq!(
            recovered.interaction("question").unwrap().result,
            Some(answer)
        );
        assert!(
            recovered
                .interaction("question")
                .unwrap()
                .continuation
                .unwrap()
                .error
                .is_none()
        );
        recovered
            .begin_turn(
                target,
                &child.id,
                "model".into(),
                None,
                None,
                None,
                "continued".into(),
                "continued-event".into(),
                4,
            )
            .unwrap();
        assert!(recovered.claim_queued_message(&child.id).unwrap().is_none());
    }
}

#[test]
fn original_input_remains_the_only_replay_identity_after_body_cleanup() {
    let original = QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: String::new(),
        images: vec!["attachment".into()],
        output_locale: "en-US".into(),
        permission_mode: "requestApproval".into(),
    };
    let mut message = QueuedMessage {
        structured: None,
        turn_id: TurnId::from("settled".to_owned()),
        transcript_sequence: None,
        input: original.clone(),
        original_input: original.clone(),
        original_input_digest: SessionStore::queued_input_digest(&original).unwrap(),
        revision: 1,
        state: QueueMessageState::Dispatched,
    };
    message.input.content = "edited draft".into();
    assert!(message.matches_original_input(&original).unwrap());
    assert!(!message.matches_original_input(&message.input).unwrap());
    message.original_input.images.clear();
    assert!(message.matches_original_input(&original).unwrap());
    assert!(
        !message
            .matches_original_input(&message.original_input)
            .unwrap()
    );
}

#[test]
fn revision_accepts_explicit_image_positions_and_rejects_invalid_ones() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("p".to_owned()),
            SessionSpace::Changes,
            "agent".into(),
            "open".into(),
        )
        .unwrap();
    store
        .begin_turn(
            TurnId::from("gate".to_owned()),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "gate-fingerprint".into(),
            "assistant:gate".into(),
            1,
        )
        .unwrap();
    let turn = TurnId::from("ordered-revision".to_owned());
    let input = QueuedMessageInput {
        image_offsets: vec![0, 1],
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: "AB".into(),
        images: vec!["one".into(), "two".into()],
        output_locale: "en-US".into(),
        permission_mode: "requestApproval".into(),
    };
    store
        .enqueue_message(&session.id, turn.clone(), input)
        .unwrap();
    store
        .revise_queued_message_with_image_offsets(
            &session.id,
            &turn,
            0,
            Some("XY".into()),
            Some(vec![1, 2]),
        )
        .unwrap();
    let message = &store.message_queue(&session.id).unwrap().messages[0];
    assert_eq!(message.input.content, "XY");
    assert_eq!(message.input.image_offsets, vec![1, 2]);
    assert!(store
        .revise_queued_message_with_image_offsets(
            &session.id,
            &turn,
            1,
            Some("Z".into()),
            Some(vec![2]),
        )
        .is_err());
}
