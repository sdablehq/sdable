#![cfg(test)]
use super::*;
fn fixture() -> (SessionStore, SessionId, TurnId) {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("p".to_owned()),
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    let turn = TurnId::from("turn".to_owned());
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
    (store, session.id, turn)
}
#[test]
fn multiple_questions_keep_the_source_after_turn_end_and_reopen() {
    let (mut store, session, turn) = fixture();
    let payload = serde_json::json!({"kind":"questions","arguments":{"questions":[]}});
    for id in ["call:one", "call:two"] {
        store
            .submit_interaction(
                id,
                &session,
                Some(&turn),
                InteractionKind::Questions,
                payload.clone(),
                false,
            )
            .unwrap();
    }
    store
        .finish_turn(&turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    let answer = InteractionResult::Answered {
        response: serde_json::json!({"answer":"yes"}),
    };
    store
        .process_interaction("call:one", 0, answer.clone())
        .unwrap();
    assert_eq!(
        store
            .process_interaction("call:one", 0, answer.clone())
            .unwrap()
            .result,
        Some(answer)
    );
    assert!(store.withdraw_interaction("call:one", &session, 1).is_err());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.db");
    store.persist(&path).unwrap();
    let reopened = SessionStore::load(&path).unwrap();
    assert_eq!(reopened.interactions_for_session(&session).len(), 2);
    assert_eq!(
        reopened.interaction("call:one").unwrap().source_session_id,
        Some(session)
    );
    assert!(reopened.interaction("call:two").unwrap().result.is_none());
}
#[test]
fn ignore_is_unanswered_and_withdraw_is_source_owned() {
    let (mut store, session, turn) = fixture();
    store
        .submit_interaction(
            "call",
            &session,
            Some(&turn),
            InteractionKind::Form,
            serde_json::json!({}),
            true,
        )
        .unwrap();
    assert!(
        store
            .withdraw_interaction("call", &SessionId::from("other".to_owned()), 0)
            .is_err()
    );
    store
        .process_interaction("call", 0, InteractionResult::Ignored)
        .unwrap();
    assert_eq!(
        store.interaction("call").unwrap().result,
        Some(InteractionResult::Ignored)
    );
    assert!(
        store
            .process_interaction(
                "call",
                1,
                InteractionResult::Answered {
                    response: serde_json::json!({})
                }
            )
            .is_err()
    );
    assert!(
        store
            .submit_interaction(
                "call",
                &session,
                Some(&turn),
                InteractionKind::Form,
                serde_json::json!({"different":true}),
                true
            )
            .is_err()
    );
}

#[test]
fn continuation_failure_is_exact_and_stable_across_readback() {
    let (mut store, source, turn) = fixture();
    store
        .submit_interaction(
            "question",
            &source,
            Some(&turn),
            InteractionKind::Form,
            serde_json::json!({}),
            true,
        )
        .unwrap();
    store
        .process_interaction("question", 0, InteractionResult::Ignored)
        .unwrap();
    let target = TurnId::from("continuation".to_owned());
    store
        .record_interaction_continuation(
            "question",
            InteractionContinuation {
                command_id: "command".into(),
                turn_id: Some(target.clone()),
                error: None,
            },
        )
        .unwrap();
    let failure = serde_json::json!({"code":50501,"data":{"errorId":"original-dispatch"},"message":"failure"});
    store.record_interaction_dispatch_error(&source, &target, Some(failure.clone()));
    store.record_interaction_dispatch_error(
        &source,
        &TurnId::from("other".to_owned()),
        Some(serde_json::json!({"other":true})),
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.db");
    store.persist(&path).unwrap();
    for _ in 0..2 {
        let reopened = SessionStore::load(&path).unwrap();
        assert_eq!(
            reopened
                .interaction("question")
                .unwrap()
                .continuation
                .unwrap()
                .error,
            Some(failure.clone())
        );
    }
    store.record_interaction_dispatch_error(&source, &target, None);
    assert!(
        store
            .interaction("question")
            .unwrap()
            .continuation
            .unwrap()
            .error
            .is_none()
    );
    store
        .enqueue_message(
            &source,
            target.clone(),
            crate::session::QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: "model".into(),
                reasoning_effort: None,
                service_tier: None,
                content: "Continue".into(),
                images: vec![],
                output_locale: "en-US".into(),
                permission_mode: "default".into(),
            },
        )
        .unwrap();
    store.pause_message_queue(&source, None);
    let stopped = store
        .interaction("question")
        .unwrap()
        .continuation
        .unwrap()
        .error
        .unwrap();
    store.pause_message_queue(&source, None);
    assert_eq!(
        store
            .interaction("question")
            .unwrap()
            .continuation
            .unwrap()
            .error,
        Some(stopped)
    );
}

#[test]
fn unanswered_withdrawal_succeeds_but_answered_withdrawal_is_a_refusal() {
    let (mut store, session, turn) = fixture();
    for id in ["unanswered", "answered"] {
        store
            .submit_interaction(
                id,
                &session,
                Some(&turn),
                InteractionKind::Form,
                serde_json::json!({}),
                true,
            )
            .unwrap();
    }
    let withdrawn = store
        .withdraw_interaction("unanswered", &session, 0)
        .unwrap();
    assert_eq!(withdrawn.result, Some(InteractionResult::Withdrawn));
    let answered = store
        .process_interaction(
            "answered",
            0,
            InteractionResult::Answered {
                response: serde_json::json!({"action":"cancel","content":null}),
            },
        )
        .unwrap();
    let failure = store
        .withdraw_interaction("answered", &session, answered.revision)
        .unwrap_err();
    assert!(
        matches!(failure.root_failure(), SessionError::EventPayloadMismatch(id) if id == "answered")
    );
    assert!(crate::error::ErrorInput::source(failure).is_rejection());
    assert_eq!(store.interaction("answered"), Some(answered));
}
