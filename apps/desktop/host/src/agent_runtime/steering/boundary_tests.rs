#![cfg(test)]
use super::delivery_tests::{claim, fixture};
use super::*;
use sdable_core::session::{AgentTurnStatus, SessionMessagePart, TurnId};

fn text(id: &str, body: &str) -> SessionMessagePart {
    SessionMessagePart {
        provider_turn_id: None,
        provider_item_id: None,
        id: id.into(),
        kind: SessionMessagePartKind::Text,
        text: body.into(),
        content: None,
        activity_kind: None,
        message_phase: None,
        tool_name: None,
        tool_data: None,
        arguments: None,
        arguments_truncated: false,
        result: None,
        result_truncated: false,
        action_execution_id: None,
        status: SessionMessagePartStatus::Running,
    }
}

#[test]
fn steering_captures_published_unicode_ranges_and_keeps_each_boundary_after_updates() {
    let (_directory, controller, guard, id) = fixture();
    guard.mark_running().unwrap();
    let mut snapshot = AgentTurnSnapshot {
        acp_message_parts: Default::default(),
        provider_duration_ms: None,
        internal_retry: None,
        provider_turns: Vec::new(),
        native_tool_bindings: Vec::new(),
        tool_invocation_bindings: Vec::new(),
        context_preparation: None,
        parts: vec![
            text("text:one", "甲😀**此前**"),
            SessionMessagePart {
                provider_turn_id: None,
                provider_item_id: None,
                kind: SessionMessagePartKind::ToolCall,
                tool_name: Some("read".into()),
                ..text("tool:old", "读取中")
            },
        ],
    };
    controller.update_snapshot(id.as_str(), &snapshot).unwrap();
    let first = TurnId::from("turn:steering-one".to_owned());
    claim(&controller, &id, &first);
    controller
        .settle_steering_delivery(
            &id,
            &first,
            guard.turn_id(),
            SteeringSettlement::Injected,
            None,
        )
        .unwrap();
    let first_page = controller.history_page(id.as_str(), None, 50).unwrap();
    let first_boundary = first_page.steering_boundaries[0].clone();
    assert_eq!(first_boundary.user_event_id, "user:turn:steering-one");
    assert_eq!(first_boundary.assistant_event_id, "assistant:input");
    assert_eq!(
        first_boundary.parts[0].text_offset_utf16,
        "甲😀**此前**".encode_utf16().count()
    );
    assert_eq!(first_boundary.parts[1].part_id, "tool:old");

    snapshot.parts[0].text.push_str("乙🧭`随后`");
    snapshot.parts[1].status = SessionMessagePartStatus::Complete;
    snapshot.parts[1].result = Some("same tool result".into());
    snapshot.parts.push(SessionMessagePart {
        provider_turn_id: None,
        provider_item_id: None,
        kind: SessionMessagePartKind::ToolCall,
        tool_name: Some("execute".into()),
        ..text("tool:new", "随后活动")
    });
    controller.update_snapshot(id.as_str(), &snapshot).unwrap();
    for message_id in ["turn:steering-two", "turn:steering-three"] {
        let message = TurnId::from(message_id.to_owned());
        claim(&controller, &id, &message);
        controller
            .settle_steering_delivery(
                &id,
                &message,
                guard.turn_id(),
                SteeringSettlement::Injected,
                None,
            )
            .unwrap();
    }
    let middle = controller.history_page(id.as_str(), None, 50).unwrap();
    assert_eq!(middle.steering_boundaries[0], first_boundary);
    assert_eq!(
        middle.steering_boundaries[1].parts,
        middle.steering_boundaries[2].parts
    );
    snapshot.parts[0].text.push_str("丙🌱最后");
    snapshot.parts.push(text("text:last", "新片段"));
    controller.update_snapshot(id.as_str(), &snapshot).unwrap();
    controller
        .set_final_history_assistant(
            id.as_str(),
            "assistant:input",
            snapshot.assistant_text(),
            snapshot.parts.clone(),
        )
        .unwrap();
    controller
        .finish_history_assistant(
            id.as_str(),
            "assistant:input",
            false,
            Some("provider:turn".into()),
        )
        .unwrap();
    let page = controller.history_page(id.as_str(), None, 50).unwrap();
    assert_eq!(page.steering_boundaries, middle.steering_boundaries);
    assert_eq!(page.messages.len(), 4);
    assert_eq!(page.messages[0].parts[0].text, snapshot.parts[0].text);
    assert_eq!(
        page.messages[0].parts[1].result.as_deref(),
        Some("same tool result")
    );
    assert_eq!(
        page.messages[0].parts[1].status,
        SessionMessagePartStatus::Complete
    );
    let last_page = controller.history_page(id.as_str(), None, 2).unwrap();
    let earlier = controller
        .history_page(id.as_str(), last_page.before_cursor.as_deref(), 2)
        .unwrap();
    assert_eq!(earlier.steering_boundaries, vec![first_boundary]);
    assert_eq!(last_page.steering_boundaries, page.steering_boundaries[1..]);
    assert_eq!(
        controller
            .lock_session(&id)
            .unwrap()
            .turns_for_session(&id)
            .len(),
        1
    );
}

#[test]
fn steering_before_first_output_records_the_turn_start_without_an_empty_assistant() {
    let (_directory, controller, guard, id) = fixture();
    guard.mark_running().unwrap();
    let message = TurnId::from("turn:before-output".to_owned());
    claim(&controller, &id, &message);
    controller
        .settle_steering_delivery(
            &id,
            &message,
            guard.turn_id(),
            SteeringSettlement::Injected,
            None,
        )
        .unwrap();
    let page = controller.history_page(id.as_str(), None, 50).unwrap();
    assert_eq!(page.messages.len(), 1);
    assert_eq!(page.messages[0].kind, SessionEventKind::UserMessage);
    assert!(page.steering_boundaries[0].parts.is_empty());
    controller
        .update_snapshot(
            id.as_str(),
            &AgentTurnSnapshot {
                acp_message_parts: Default::default(),
                provider_duration_ms: None,
                internal_retry: None,
                provider_turns: Vec::new(),
                native_tool_bindings: Vec::new(),
                tool_invocation_bindings: Vec::new(),
                context_preparation: None,
                parts: vec![text("text:first", "后来发布")],
            },
        )
        .unwrap();
    let updated = controller.history_page(id.as_str(), None, 50).unwrap();
    assert_eq!(updated.steering_boundaries, page.steering_boundaries);
    assert_eq!(updated.messages[1].event_id, "assistant:input");
}

#[test]
fn late_success_after_the_claimed_turn_finished_stays_uncertain() {
    let (_directory, controller, mut guard, id) = fixture();
    guard.mark_running().unwrap();
    let message = TurnId::from("turn:late-receipt".to_owned());
    claim(&controller, &id, &message);
    {
        let mut store = controller.lock_session(&id).unwrap();
        let mut next = store.clone();
        next.finish_turn(
            guard.turn_id(),
            AgentTurnStatus::Completed,
            Some("provider:turn".into()),
            None,
            guard.started_at_ms() + 1,
        )
        .unwrap();
        store.persist(next).unwrap();
    }
    guard.mark_terminal_persisted_for_test();
    assert!(
        controller
            .lock_session(&id)
            .unwrap()
            .active_turn_for_session(&id)
            .is_none()
    );
    assert_eq!(
        controller
            .settle_steering_delivery(
                &id,
                &message,
                guard.turn_id(),
                SteeringSettlement::Injected,
                None,
            )
            .unwrap(),
        QueueMessageState::Uncertain
    );
    let page = controller.history_page(id.as_str(), None, 50).unwrap();
    assert!(page.steering_boundaries.is_empty());
    assert!(page.messages.is_empty());
    let store = controller.lock_session(&id).unwrap();
    let queue = store.message_queue(&id).unwrap();
    assert_eq!(queue.messages[0].state, QueueMessageState::Uncertain);
    assert_eq!(
        queue.pause_reason,
        Some(sdable_core::session::QueuePauseReason::Uncertain)
    );
    assert_eq!(
        queue.error.as_deref(),
        Some(super::STEERING_TURN_ENDED_DIAGNOSTIC)
    );
    assert_eq!(store.turns_for_session(&id).len(), 1);
}

#[test]
fn pending_steering_retains_history_ownership_after_the_turn_guard_is_released() {
    for outcome in [
        SteeringSettlement::Injected,
        SteeringSettlement::Rejected,
        SteeringSettlement::Uncertain,
    ] {
        let (_directory, controller, mut guard, id) = fixture();
        guard.mark_running().unwrap();
        controller
            .update_snapshot(
                id.as_str(),
                &AgentTurnSnapshot {
                    acp_message_parts: Default::default(),
                    provider_duration_ms: None,
                    internal_retry: None,
                    provider_turns: Vec::new(),
                    native_tool_bindings: Vec::new(),
                    tool_invocation_bindings: Vec::new(),
                    context_preparation: None,
                    parts: vec![text("before", "已发布前文")],
                },
            )
            .unwrap();
        let message = TurnId::from("turn:pending-receipt".to_owned());
        claim(&controller, &id, &message);
        let turn_id = guard.turn_id().clone();
        {
            let mut store = controller.lock_session(&id).unwrap();
            let mut next = store.clone();
            next.finish_turn(
                &turn_id,
                AgentTurnStatus::Completed,
                Some("provider:turn".into()),
                None,
                guard.started_at_ms() + 1,
            )
            .unwrap();
            store.persist(next).unwrap();
        }
        guard.mark_terminal_persisted_for_test();
        drop(guard);
        assert!(
            !controller
                .begin_history_load(id.as_str(), "provider", "workspace", true)
                .unwrap(),
            "Provider replay must not overtake a pending Steering receipt"
        );
        controller
            .settle_steering_delivery(&id, &message, &turn_id, outcome, None)
            .unwrap();
        let page = controller.history_page(id.as_str(), None, 50).unwrap();
        assert!(
            page.steering_boundaries.is_empty(),
            "a delivery settled after its Turn ended cannot claim the input was consumed"
        );
        assert_eq!(
            page.messages
                .iter()
                .filter(|event| event.kind == SessionEventKind::UserMessage)
                .count(),
            0
        );
        assert!(
            controller
                .begin_history_load(id.as_str(), "provider", "workspace", true)
                .unwrap(),
            "settled Steering releases the existing history read boundary"
        );
        let waiting = Arc::clone(&controller);
        let waiting_session = id.clone();
        let (finished, received) = mpsc::channel();
        let reader = std::thread::spawn(move || {
            finished
                .send(waiting.begin_history_load(
                    waiting_session.as_str(),
                    "provider",
                    "workspace",
                    true,
                ))
                .unwrap();
        });
        assert!(received.recv_timeout(Duration::from_millis(30)).is_err());
        let projected = controller.project_history_inputs(&id, vec![]).unwrap();
        controller
            .finish_projected_history_load(id.as_str(), projected)
            .unwrap();
        assert!(
            !received
                .recv_timeout(Duration::from_secs(1))
                .unwrap()
                .unwrap()
        );
        reader.join().unwrap();
    }
}
