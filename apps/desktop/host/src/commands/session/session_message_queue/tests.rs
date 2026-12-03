#![cfg(test)]
use super::*;

#[test]
fn closed_dispatch_receipt_preserves_unknown_and_never_requeues() {
    use sdable_core::session::{QueueMessageState, QueuePauseReason, SessionSpace};
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("lost".to_owned()),
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    let turn = TurnId::from("lost-turn".to_owned());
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
                content: "hello".into(),
                images: vec![],
                output_locale: "en-US".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
    store.claim_queued_message(&session.id).unwrap().unwrap();
    let (sender, receiver) =
        tokio::sync::oneshot::channel::<Result<(), sdable_core::error::ScopedError>>();
    drop(sender);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let receipt = dispatch_receipt(runtime.block_on(receiver), |summary| {
        Ok(store.mark_queue_dispatch_uncertain(&session.id, &turn, summary))
    })
    .unwrap();
    assert!(matches!(
        receipt,
        DispatchReceipt::Lost {
            uncertain: true,
            ..
        }
    ));
    let queue = store.message_queue(&session.id).unwrap();
    assert_eq!(queue.pause_reason, Some(QueuePauseReason::Uncertain));
    assert_eq!(queue.messages[0].state, QueueMessageState::Uncertain);
    assert!(store.claim_queued_message(&session.id).unwrap().is_none());
    assert!(store.resume_message_queue(&session.id).is_err());
}

#[test]
fn dispatcher_retains_new_wakeup_and_retries_per_head_after_ten_seconds() {
    let owner = QueueDispatcher::default();
    let first = SessionId::from("first".to_owned());
    let other = SessionId::from("other".to_owned());
    let turn = TurnId::from("turn".to_owned());
    let now = std::time::Instant::now();
    owner.request(first.clone());
    let generation = owner.pending.lock().unwrap().get(&first).copied();
    owner.request(first.clone());
    owner.retire(&first, generation);
    assert!(owner.pending.lock().unwrap().contains_key(&first));
    assert_eq!(owner.record_failure(&first, &turn, now), Some(1));
    owner.defer_read_failure(&first, now);
    assert!(owner.pending.lock().unwrap().contains_key(&first));
    assert!(!owner.retry_due(&first, now + std::time::Duration::from_secs(9)));
    assert!(owner.retry_due(&other, now));
    assert!(owner.retry_due(&first, now + std::time::Duration::from_secs(10)));
    assert_eq!(owner.record_failure(&first, &turn, now), Some(2));
    assert_eq!(owner.record_failure(&first, &turn, now), Some(3));
    assert_eq!(
        owner.record_failure(&first, &TurnId::from("next".to_owned()), now),
        Some(1)
    );
}

#[test]
fn queue_start_slot_settles_before_stop_and_new_claim_is_rejected() {
    let project = ProjectId::from("queue-stop-test".to_string());
    let mut registry = ExecutionRegistry::default();
    registry.begin_scoped_start(&project, None).unwrap();
    registry.begin_stop(&project).unwrap();
    assert!(registry.has_starts(&project));
    assert!(registry.begin_scoped_start(&project, None).is_err());
    registry.finish_scoped_start(&project, None);
    assert!(!registry.has_starts(&project));
    registry.finish_stop(&project);
    assert!(registry.begin_scoped_start(&project, None).is_ok());
    registry.finish_scoped_start(&project, None);
}

#[test]
fn failed_dispatch_reports_release_failure_as_secondary_evidence() {
    use sdable_core::error::ErrorScope;
    let primary = ErrorScope::named("agentTurnFailed").source(std::io::Error::new(
        std::io::ErrorKind::BrokenPipe,
        "provider closed",
    ));
    let handling = ErrorScope::named("projectPreparation").message("queue persistence failed");
    let projected = release_failed_dispatch(primary.clone().into(), |summary| {
        assert!(summary.contains("provider closed"));
        Err(handling.clone().into())
    })
    .unwrap_err();
    assert_eq!(projected.code, primary.code);
    assert_eq!(
        projected.diagnostic_data()["handlingErrors"][0]["code"],
        handling.code.get()
    );
    assert!(
        projected
            .diagnostic_data()
            .to_string()
            .contains("provider closed")
    );
    let retried = release_failed_dispatch(primary.clone().into(), |_| Ok(())).unwrap();
    assert_eq!(retried.code, primary.code);
    assert_eq!(
        retried.diagnostic_data()["handlingErrors"],
        serde_json::json!([])
    );
}

#[test]
fn panic_release_keeps_claim_identity_and_persists_queue_owner_facts() {
    use sdable_core::session::{AgentTurnStatus, QueueMessageState, SessionSpace};
    for admitted in [false, true] {
        let mut store = SessionStore::default();
        let project = ProjectId::from(format!("queue-unwind-{admitted}"));
        let session = store
            .open_global_session(
                &project,
                SessionSpace::Changes,
                "codex".into(),
                "open".into(),
            )
            .unwrap();
        let turn = TurnId::from("queued-turn".to_owned());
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
                    content: "accepted input".into(),
                    images: vec![],
                    output_locale: "en-US".into(),
                    permission_mode: "default".into(),
                },
            )
            .unwrap();
        store.claim_queued_message(&session.id).unwrap().unwrap();
        if admitted {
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
            store
                .finish_turn(&turn, AgentTurnStatus::Completed, None, None, 2)
                .unwrap();
        }
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("session.sqlite3");
        SessionStore::create_project_database(&path, &project, &store).unwrap();
        let primary =
            crate::response::unwind::sync("queue-test", || panic!("dispatch unwind after claim"))
                .unwrap_err();
        let identity = primary.error_id().unwrap().to_owned();
        let observed = release_failed_dispatch(primary.into(), |summary| {
            let previous = store.clone();
            store.release_queued_message(&session.id, &turn, summary);
            store
                .persist_project_delta(&path, &project, &previous)
                .map_err(ErrorInput::from)
        })
        .unwrap();
        assert_eq!(observed.error_id(), Some(identity.as_str()));
        let reopened = SessionStore::load_project(&path, &project).unwrap();
        let queue = reopened.message_queue(&session.id).unwrap();
        assert_eq!(queue.paused, !admitted);
        if !admitted {
            assert!(queue.error.unwrap().contains("dispatch unwind after claim"));
        }
        assert_eq!(queue.messages[0].turn_id, turn);
        assert_eq!(
            queue.messages[0].state,
            if admitted {
                QueueMessageState::Dispatched
            } else {
                QueueMessageState::Suspended
            }
        );
        assert_eq!(reopened.turn(&turn).is_some(), admitted);
    }
}

#[test]
fn release_unwind_remains_secondary_to_the_dispatch_failure() {
    let primary =
        sdable_core::error::ErrorScope::named("agentTurnFailed").message("original failure");
    let identity = primary.error_id().unwrap().to_owned();
    let returned =
        release_failed_dispatch(primary.into(), |_| panic!("receipt save unwound")).unwrap_err();
    assert_eq!(returned.error_id(), Some(identity.as_str()));
    assert!(
        returned.diagnostic_data()["handlingErrors"]
            .to_string()
            .contains("receipt save unwound")
    );
}
