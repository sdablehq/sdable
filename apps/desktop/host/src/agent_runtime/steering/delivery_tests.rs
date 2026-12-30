#![cfg(test)]
use super::*;
use sdable_core::session::{QueueMessageState, QueuedMessageInput, SessionMessageSource, TurnId};

pub(super) fn fixture() -> (
    tempfile::TempDir,
    Arc<SessionController>,
    SessionTurnGuard,
    SessionId,
) {
    fixture_for("codex")
}

pub(super) fn fixture_for(
    adapter: &str,
) -> (
    tempfile::TempDir,
    Arc<SessionController>,
    SessionTurnGuard,
    SessionId,
) {
    let directory = tempfile::tempdir().unwrap();
    let project = ProjectId::from("project:steering-history".to_owned());
    let mut store = SessionStore::default();
    let id = store
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            adapter.into(),
            "open".into(),
        )
        .unwrap()
        .id;
    let path = directory.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, path).unwrap();
    let (cancel, _) = mpsc::channel();
    let guard = controller
        .register_turn(
            "stream:input".into(),
            project,
            id.clone(),
            "model".into(),
            None,
            None,
            None,
            TurnId::from("turn:input".to_owned()),
            "fingerprint".into(),
            "assistant:input".into(),
            cancel,
        )
        .unwrap();
    (directory, controller, guard, id)
}

fn input(content: &str) -> QueuedMessageInput {
    QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: content.into(),
        images: vec!["data:image/png;base64,aGVsbG8=".to_owned()],
        output_locale: "zh-CN".into(),
        permission_mode: "requestApproval".into(),
    }
}

pub(super) fn claim(controller: &SessionController, id: &SessionId, message: &TurnId) {
    let mut store = controller.lock_session(id).unwrap();
    let mut next = store.clone();
    let input = input("请保留这条引导输入\n及其完整正文");
    let turn = next.active_turn_for_session(id).unwrap().id.clone();
    next.enqueue_message(id, message.clone(), input).unwrap();
    store.persist(next).unwrap();
    let mut next = store.clone();
    next.claim_steering_message(id, message, 0, &turn).unwrap();
    store.persist(next).unwrap();
}

#[test]
fn confirmed_steering_is_readable_once_without_starting_another_turn() {
    let (_directory, controller, guard, id) = fixture();
    guard.mark_running().unwrap();
    controller
        .set_final_history_assistant(id.as_str(), "assistant:input", "正在处理".into(), vec![])
        .unwrap();
    let message = TurnId::from("turn:steered".to_owned());
    claim(&controller, &id, &message);
    assert_eq!(
        controller
            .history_page(id.as_str(), None, 50)
            .unwrap()
            .messages
            .len(),
        1
    );

    let position = sdable_core::session::AgentSteeringPosition {
        run_id: "run-1".to_owned(),
        seq: 2,
        offset: "offset-2".to_owned(),
    };
    controller
        .settle_steering_at(
            &id,
            &message,
            guard.turn_id(),
            SteeringSettlement::Injected,
            None,
            Some(position.clone()),
        )
        .unwrap();
    let page = controller.history_page(id.as_str(), None, 50).unwrap();
    assert_eq!(page.messages.len(), 2);
    assert_eq!(page.steering_boundaries.len(), 1);
    assert_eq!(page.steering_boundaries[0].position, Some(position.clone()));
    assert_eq!(
        page.steering_boundaries[0].assistant_event_id,
        "assistant:input"
    );
    let visible = &page.messages[1];
    assert_eq!(visible.event_id, "user:turn:steered");
    assert_eq!(visible.kind, SessionEventKind::UserMessage);
    assert_eq!(visible.images, ["data:image/png;base64,aGVsbG8="]);
    assert_eq!(visible.source, Some(SessionMessageSource::Composer));
    assert_eq!(visible.content, "请保留这条引导输入\n及其完整正文");
    assert!(visible.sequence > page.messages[0].sequence);
    assert!(
        controller
            .settle_steering_delivery(
                &id,
                &message,
                guard.turn_id(),
                SteeringSettlement::Injected,
                None
            )
            .is_err()
    );
    assert_eq!(
        controller
            .history_page(id.as_str(), None, 50)
            .unwrap()
            .messages,
        page.messages
    );

    let store = controller.lock_session(&id).unwrap();
    assert_eq!(store.turns_for_session(&id).len(), 1);
    assert_eq!(
        store.active_turn_for_session(&id).unwrap().id,
        *guard.turn_id()
    );
    assert_eq!(
        store.message_queue(&id).unwrap().messages[0].state,
        QueueMessageState::Dispatched
    );
    assert!(store.anchor(&id, &visible.event_id).is_some());
    drop(store);
    drop(guard);
    drop(controller);
    let cold = SessionController::new();
    cold.register(
        &ProjectId::from("project:steering-history".to_owned()),
        _directory.path().join("sessions.sqlite3"),
    )
    .unwrap();
    let read_back = cold.history_page(id.as_str(), None, 50).unwrap();
    assert_eq!(read_back.steering_boundaries[0].position, Some(position));
}

#[test]
fn unconsumed_and_unknown_steering_keep_input_without_a_success_message() {
    for (result, expected) in [
        (SteeringSettlement::Rejected, QueueMessageState::Suspended),
        (SteeringSettlement::Uncertain, QueueMessageState::Uncertain),
    ] {
        let (directory, controller, guard, id) = fixture();
        guard.mark_running().unwrap();
        let message = TurnId::from("turn:steered".to_owned());
        claim(&controller, &id, &message);
        controller
            .settle_steering_delivery(
                &id,
                &message,
                guard.turn_id(),
                result,
                Some("delivery diagnostic".into()),
            )
            .unwrap();
        assert!(
            controller
                .history_page(id.as_str(), None, 50)
                .unwrap()
                .messages
                .is_empty()
        );
        assert!(
            controller
                .history_page(id.as_str(), None, 50)
                .unwrap()
                .steering_boundaries
                .is_empty()
        );
        let store = controller.lock_session(&id).unwrap();
        let queue = store.message_queue(&id).unwrap();
        assert_eq!(queue.messages[0].state, expected);
        assert_eq!(
            queue.messages[0].input.content,
            "请保留这条引导输入\n及其完整正文"
        );
        assert_eq!(queue.error.as_deref(), Some("delivery diagnostic"));
        let project = store.project_id().clone();
        drop(store);
        let mut restored =
            SessionStore::load_project(&directory.path().join("sessions.sqlite3"), &project)
                .unwrap();
        assert!(restored.claim_queued_message(&id).unwrap().is_none());
        assert!(restored.anchor(&id, "user:turn:steered").is_none());
    }
}

#[test]
fn failed_delivery_commit_cannot_publish_a_success_message() {
    let (directory, controller, guard, id) = fixture();
    guard.mark_running().unwrap();
    let message = TurnId::from("turn:steered".to_owned());
    claim(&controller, &id, &message);
    let database = rusqlite::Connection::open(directory.path().join("sessions.sqlite3")).unwrap();
    database.execute_batch("BEGIN IMMEDIATE").unwrap();
    let failure = controller
        .settle_steering_delivery(
            &id,
            &message,
            guard.turn_id(),
            SteeringSettlement::Injected,
            None,
        )
        .unwrap_err();
    assert!(
        matches!(failure.find_source::<rusqlite::Error>(),
            Some(rusqlite::Error::SqliteFailure(error, _)) if error.code == rusqlite::ErrorCode::DatabaseBusy
        ),
        "{failure:?}"
    );
    assert!(
        controller
            .history_page(id.as_str(), None, 50)
            .unwrap()
            .messages
            .is_empty()
    );
    assert!(
        controller
            .history_page(id.as_str(), None, 50)
            .unwrap()
            .steering_boundaries
            .is_empty()
    );
    assert_eq!(
        controller
            .lock_session(&id)
            .unwrap()
            .message_queue(&id)
            .unwrap()
            .messages[0]
            .state,
        QueueMessageState::Steering
    );
    database.execute_batch("ROLLBACK").unwrap();
    controller
        .settle_steering_delivery(
            &id,
            &message,
            guard.turn_id(),
            SteeringSettlement::Injected,
            None,
        )
        .unwrap();
    assert_eq!(
        controller
            .history_page(id.as_str(), None, 50)
            .unwrap()
            .messages
            .len(),
        1
    );
}

#[test]
fn queue_display_preserves_composer_text_and_generated_continuation() {
    let input = input("已保存的回答与继续请求");
    for source in [SessionMessageSource::Composer, SessionMessageSource::Sdable] {
        let event = AgentInputDisplay::for_queued_interaction(&input, source, None)
            .unwrap()
            .to_session_event("user:queued".into(), 0, &input.content, &input.images);
        assert_eq!(event.source, Some(source));
        assert_eq!(event.images, input.images);
        if source == SessionMessageSource::Composer {
            assert_eq!(event.content, input.content);
            assert!(event.parts.is_empty());
        } else {
            assert_eq!(event.content, "处理交互并继续");
            assert!(event.parts.iter().any(|part| part.text == input.content));
        }
    }
}

#[test]
fn in_flight_steering_preserves_later_messages_and_checks_their_revisions() {
    let (_directory, controller, guard, id) = fixture();
    guard.mark_running().unwrap();
    let first = TurnId::from("turn:first".to_owned());
    let second = TurnId::from("turn:second".to_owned());
    let third = TurnId::from("turn:third".to_owned());
    claim(&controller, &id, &first);

    let mut store = controller.lock_session(&id).unwrap();
    let mut next = store.clone();
    next.enqueue_message(&id, second.clone(), input("second"))
        .unwrap();
    next.enqueue_message(&id, third.clone(), input("third"))
        .unwrap();
    assert!(
        next.claim_steering_message(&id, &second, 0, guard.turn_id())
            .is_err()
    );
    assert!(next.claim_queued_message(&id).unwrap().is_none());
    store.persist(next).unwrap();
    drop(store);

    controller
        .settle_steering_delivery(
            &id,
            &first,
            guard.turn_id(),
            SteeringSettlement::Injected,
            None,
        )
        .unwrap();
    let store = controller.lock_session(&id).unwrap();
    let mut next = store.clone();
    assert!(
        next.claim_steering_message(&id, &second, 1, guard.turn_id())
            .is_err()
    );
    let pending = next
        .message_queue(&id)
        .unwrap()
        .messages
        .into_iter()
        .filter(|message| message.state == QueueMessageState::Pending)
        .map(|message| message.turn_id)
        .collect::<Vec<_>>();
    assert_eq!(pending, [second.clone(), third]);
    assert_eq!(
        next.claim_steering_message(&id, &second, 0, guard.turn_id())
            .unwrap()
            .turn_id,
        second
    );
}

#[test]
fn confirmed_idle_requeues_the_same_input_in_fifo_after_the_original_turn_settles() {
    let (_directory, controller, mut guard, id) = fixture();
    guard.mark_running().unwrap();
    let earlier = TurnId::from("turn:paused".to_owned());
    let next = TurnId::from("turn:followup".to_owned());
    let later = TurnId::from("turn:later".to_owned());
    let mut store = controller.lock_session(&id).unwrap();
    let mut state = store.clone();
    state
        .enqueue_message(&id, earlier.clone(), input("previously stopped"))
        .unwrap();
    state.pause_message_queue(&id, None);
    store.persist(state).unwrap();
    drop(store);
    claim(&controller, &id, &next);
    let mut store = controller.lock_session(&id).unwrap();
    let mut state = store.clone();
    state
        .enqueue_message(&id, later.clone(), input("queued behind follow-up"))
        .unwrap();
    store.persist(state).unwrap();
    drop(store);

    let target = guard.turn_id().clone();
    assert_eq!(
        controller
            .settle_steering_delivery(&id, &next, &target, SteeringSettlement::NoRunningTurn, None)
            .unwrap(),
        QueueMessageState::Pending,
    );
    let mut store = controller.lock_session(&id).unwrap();
    let mut state = store.clone();
    let queue = state.message_queue(&id).unwrap();
    assert!(!queue.paused);
    assert!(queue.error.is_none());
    assert_eq!(
        queue
            .messages
            .iter()
            .map(|message| (&message.turn_id, message.state))
            .collect::<Vec<_>>(),
        vec![
            (&earlier, QueueMessageState::Suspended),
            (&next, QueueMessageState::Pending),
            (&later, QueueMessageState::Pending),
        ]
    );
    assert!(state.claim_queued_message(&id).unwrap().is_none());
    assert!(
        state
            .claim_steering_message(&id, &later, 0, &target)
            .is_err()
    );
    assert!(state.anchor(&id, "user:turn:followup").is_none());
    state
        .finish_turn(
            &target,
            sdable_core::session::AgentTurnStatus::Completed,
            None,
            None,
            guard.started_at_ms() + 1,
        )
        .unwrap();
    store.persist(state).unwrap();
    drop(store);
    guard.mark_terminal_persisted_for_test();
    drop(guard);

    let mut store = controller.lock_session(&id).unwrap();
    let mut state = store.clone();
    let next_turn = state.claim_queued_message(&id).unwrap().unwrap();
    assert_eq!(next_turn.turn_id, next);
    assert_eq!(next_turn.input.content, "请保留这条引导输入\n及其完整正文");
    assert_eq!(next_turn.input.images, input("").images);
    assert!(state.anchor(&id, "user:turn:followup").is_some());
    assert!(state.claim_queued_message(&id).unwrap().is_none());
    store.persist(state).unwrap();
    drop(store);
    assert!(
        controller
            .settle_steering_delivery(&id, &next, &target, SteeringSettlement::NoRunningTurn, None)
            .is_err()
    );
}

#[test]
fn confirmed_idle_does_not_restart_an_explicitly_stopped_queue() {
    let (_directory, controller, guard, id) = fixture();
    guard.mark_running().unwrap();
    let message = TurnId::from("turn:stopped-followup".to_owned());
    claim(&controller, &id, &message);
    let mut store = controller.lock_session(&id).unwrap();
    let mut state = store.clone();
    state.pause_message_queue(&id, None);
    store.persist(state).unwrap();
    drop(store);
    assert_eq!(
        controller
            .settle_steering_delivery(
                &id,
                &message,
                guard.turn_id(),
                SteeringSettlement::NoRunningTurn,
                None
            )
            .unwrap(),
        QueueMessageState::Suspended,
    );
    let store = controller.lock_session(&id).unwrap();
    let queue = store.message_queue(&id).unwrap();
    assert_eq!(
        queue.pause_reason,
        Some(sdable_core::session::QueuePauseReason::Interrupted)
    );
    assert!(store.anchor(&id, "user:turn:stopped-followup").is_none());
}
