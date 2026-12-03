#![cfg(test)]
use super::*;

fn continuation(kind: InteractionKind, old_publication: bool) -> (SessionStore, SessionId, TurnId) {
    let mut store = SessionStore::default();
    let source = store
        .open_global_session(
            &ProjectId::from("project".to_owned()),
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap()
        .id;
    store
        .submit_interaction("question", &source, None, kind, serde_json::json!({}), true)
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
    let turn = TurnId::from("interaction-continue:question".to_owned());
    let input = QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: "Continue after the Human processed interaction question".into(),
        images: vec![],
        output_locale: "en-US".into(),
        permission_mode: "requestApproval".into(),
    };
    if old_publication {
        store
            .enqueue_message(&source, turn.clone(), input.clone())
            .unwrap();
    }
    store
        .record_interaction_continuation(
            "question",
            InteractionContinuation {
                command_id: turn.as_str().into(),
                turn_id: Some(turn.clone()),
                error: None,
            },
        )
        .unwrap();
    if !old_publication {
        store.enqueue_message(&source, turn.clone(), input).unwrap();
    }
    (store, source, turn)
}

#[test]
fn every_durable_interaction_reuses_sdable_queue_provenance() {
    for kind in [
        InteractionKind::Questions,
        InteractionKind::Form,
        InteractionKind::Url,
        InteractionKind::DefinitionRevision,
    ] {
        let (mut store, source, turn) = continuation(kind, false);
        let anchor = store
            .anchor(&source, &format!("user:{}", turn.as_str()))
            .unwrap();
        assert_eq!(anchor.source, Some(SessionMessageSource::Sdable));
        let claimed = store.claim_queued_message(&source).unwrap().unwrap();
        assert_eq!(claimed.turn_id, turn);
        assert_eq!(
            store.queued_message_source(&source, &turn),
            SessionMessageSource::Sdable
        );
        let ordinary = TurnId::from("interaction-continue:human-text".to_owned());
        store
            .enqueue_message(&source, ordinary.clone(), claimed.input)
            .unwrap();
        assert_eq!(
            store.queued_message_source(&source, &ordinary),
            SessionMessageSource::Composer
        );
    }
}

#[test]
fn explicit_retry_corrects_only_the_old_unadmitted_publication_and_survives_restart() {
    let (mut store, source, target) = continuation(InteractionKind::DefinitionRevision, true);
    let event_id = format!("user:{}", target.as_str());
    let original_anchor = store.anchor(&source, &event_id).unwrap();
    assert_eq!(original_anchor.source, Some(SessionMessageSource::Composer));
    let input = store.claim_queued_message(&source).unwrap().unwrap().input;
    store.release_queued_message(&source, &target, "source conflict".into());
    store.record_interaction_dispatch_error(
        &source,
        &target,
        Some(serde_json::json!({"code":30003})),
    );
    let old = TurnId::from("unrelated-old-input".to_owned());
    store
        .enqueue_message(
            &source,
            old.clone(),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                content: "older input".into(),
                ..input.clone()
            },
        )
        .unwrap();
    store.pause_message_queue(&source, None);
    let answer = store.interaction("question").unwrap().result;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    store.persist(&path).unwrap();
    let mut recovered = SessionStore::load(&path).unwrap();
    let previous = recovered.clone();
    recovered.retry_queued_message(&source, &target).unwrap();
    recovered.record_interaction_dispatch_error(&source, &target, None);
    let corrected = SessionAnchor {
        source: Some(SessionMessageSource::Sdable),
        ..original_anchor
    };
    assert_eq!(
        recovered.anchor(&source, &event_id),
        Some(corrected.clone())
    );
    assert_eq!(recovered.interaction("question").unwrap().result, answer);
    let queue = recovered.message_queue(&source).unwrap();
    assert_eq!(
        queue
            .messages
            .iter()
            .find(|item| item.turn_id == old)
            .unwrap()
            .state,
        QueueMessageState::Suspended
    );
    assert_eq!(
        queue
            .messages
            .iter()
            .find(|item| item.turn_id == target)
            .unwrap()
            .input,
        input
    );
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch("CREATE TRIGGER reject_source_update BEFORE UPDATE OF source ON session_anchors
        WHEN OLD.source <> NEW.source BEGIN SELECT RAISE(ABORT, 'injected source write failure'); END;").unwrap();
    assert!(recovered.persist_delta(&path, &previous).is_err());
    let unchanged = SessionStore::load(&path).unwrap();
    assert_eq!(
        unchanged.anchor(&source, &event_id),
        previous.anchor(&source, &event_id)
    );
    assert_eq!(
        unchanged.message_queue(&source).unwrap(),
        previous.message_queue(&source).unwrap()
    );
    assert_eq!(
        unchanged.interaction("question").unwrap(),
        previous.interaction("question").unwrap()
    );
    db.execute_batch("DROP TRIGGER reject_source_update")
        .unwrap();
    recovered.persist_delta(&path, &previous).unwrap();
    let mut restored = SessionStore::load(&path).unwrap();
    assert_eq!(restored.anchor(&source, &event_id), Some(corrected.clone()));
    assert!(restored.claim_queued_message(&source).unwrap().is_none());
    restored.retry_queued_message(&source, &target).unwrap();
    assert_eq!(
        restored
            .claim_queued_message(&source)
            .unwrap()
            .unwrap()
            .turn_id,
        target
    );
    restored
        .begin_turn(
            target.clone(),
            &source,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "assistant:continue".into(),
            1,
        )
        .unwrap();
    restored
        .admit_human_anchor(
            &source,
            &target,
            &event_id,
            SessionAnchorKind::UserMessage,
            SessionMessageSource::Sdable,
            "Continue after interaction",
        )
        .unwrap();
    assert!(
        restored
            .admit_human_anchor(
                &source,
                &target,
                &event_id,
                SessionAnchorKind::UserMessage,
                SessionMessageSource::Composer,
                "changed source"
            )
            .is_err()
    );
    assert!(restored.retry_queued_message(&source, &target).is_err());
    assert!(restored.claim_queued_message(&source).unwrap().is_none());
    assert_eq!(restored.anchor(&source, &event_id), Some(corrected));
    assert_eq!(restored.interaction("question").unwrap().result, answer);
}

#[test]
fn retry_preserves_admitted_uncertain_and_unrecognized_history() {
    for case in [
        "admitted",
        "uncertain",
        "unknown-source",
        "provider-bound",
        "ordinary",
    ] {
        let (mut store, source, target) = continuation(InteractionKind::Questions, true);
        let event_id = format!("user:{}", target.as_str());
        store.claim_queued_message(&source).unwrap().unwrap();
        if case == "admitted" {
            store
                .begin_turn(
                    target.clone(),
                    &source,
                    "model".into(),
                    None,
                    None,
                    None,
                    "input".into(),
                    "assistant".into(),
                    1,
                )
                .unwrap();
        } else {
            store.release_queued_message(&source, &target, "not admitted".into());
        }
        match case {
            "uncertain" => {
                store.message_queues.get_mut(&source).unwrap().messages[0].state =
                    QueueMessageState::Uncertain
            }
            "unknown-source" => {
                store
                    .anchors
                    .get_mut(&source)
                    .unwrap()
                    .iter_mut()
                    .find(|item| item.event_id == event_id)
                    .unwrap()
                    .source = None
            }
            "provider-bound" => {
                store
                    .anchors
                    .get_mut(&source)
                    .unwrap()
                    .iter_mut()
                    .find(|item| item.event_id == event_id)
                    .unwrap()
                    .provider_turn_id = Some("provider-turn".into())
            }
            "ordinary" => store.interactions.get_mut("question").unwrap().continuation = None,
            _ => {}
        }
        let anchor = store.anchor(&source, &event_id);
        let queue = store.message_queue(&source).unwrap();
        let answer = store.interaction("question").unwrap().result;
        let result = store.retry_queued_message(&source, &target);
        if case == "ordinary" {
            result.unwrap();
            assert_eq!(
                store.queued_message_source(&source, &target),
                SessionMessageSource::Composer
            );
        } else {
            assert!(result.is_err(), "{case}");
            assert_eq!(store.message_queue(&source).unwrap(), queue);
        }
        assert_eq!(store.anchor(&source, &event_id), anchor);
        assert_eq!(store.interaction("question").unwrap().result, answer);
    }
}
