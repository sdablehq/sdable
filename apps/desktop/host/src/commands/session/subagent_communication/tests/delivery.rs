#![cfg(test)]
use super::*;

fn delivery_family() -> (
    tempfile::TempDir,
    Arc<SessionController>,
    SessionId,
    TurnId,
    SessionId,
    TurnId,
) {
    let mut store = SessionStore::default();
    let project = sdable_core::ProjectId::from("project:delivery-boundary".to_owned());
    let parent = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap()
        .id;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, path).unwrap();
    let parent_turn = TurnId::from("turn:delivery-parent".to_owned());
    let child_turn = TurnId::from("turn:delivery-child".to_owned());
    let child = controller
        .with_family_owned(&parent, |store| {
            let mut next = store.clone();
            next.begin_turn(
                parent_turn.clone(),
                &parent,
                "model".into(),
                None,
                None,
                Some("requestApproval".into()),
                "parent input".into(),
                "event:parent".into(),
                1,
            )
            .unwrap();
            next.mark_turn_running(&parent_turn).unwrap();
            let child = next
                .admit_delegated_session(
                    &parent,
                    &parent_turn,
                    "child",
                    "delivery child",
                    "codex",
                    "model",
                    None,
                    None,
                )
                .unwrap()
                .session
                .id;
            next.bind_delegated_workspace(&child, "/test/workspace".into())
                .unwrap();
            next.begin_turn(
                child_turn.clone(),
                &child,
                "model".into(),
                None,
                None,
                Some("requestApproval".into()),
                "child input".into(),
                "event:child".into(),
                2,
            )
            .unwrap();
            next.mark_turn_running(&child_turn).unwrap();
            store.persist(next)?;
            Ok(child)
        })
        .unwrap();
    (
        directory,
        controller,
        parent,
        parent_turn,
        child,
        child_turn,
    )
}

fn claim_input_deliveries(controller: &Arc<SessionController>, parent: &SessionId, turn: &TurnId) {
    let (messages, results) = {
        let store = controller.read_family(parent).unwrap();
        (
            store
                .pending_delegated_messages_for_turn(parent, turn)
                .into_iter()
                .map(|message| message.fact_id)
                .collect::<Vec<_>>(),
            store
                .pending_parent_deliveries_for_turn(parent, turn)
                .into_iter()
                .map(|delivery| delivery.result_fact_id)
                .collect::<Vec<_>>(),
        )
    };
    claim_turn_input_deliveries(
        controller,
        parent,
        turn,
        &TurnInputDeliveries { messages, results },
    )
    .unwrap();
}

#[test]
fn bounded_observation_preserves_messages_until_turn_input_admits_them() {
    let (_directory, controller, parent, parent_turn, child, child_turn) = delivery_family();
    let message_id = controller
        .with_family_owned(&parent, |store| {
            let mut next = store.clone();
            next.record_delegated_message(
                &child,
                &child_turn,
                &parent,
                "child-to-parent",
                "inspect this fact",
            )
            .map_err(ErrorInput::source)?;
            store.persist(next)?;
            Ok(store
                .pending_delegated_messages_for_turn(&parent, &parent_turn)
                .into_iter()
                .map(|message| message.fact_id)
                .next()
                .expect("pending message targets the parent turn"))
        })
        .unwrap();
    let observed = agents::with_tool_request(agents::ToolRequestCancellation::default(), || {
        agents::with_tool_invocation(
            Some(agents::ToolInvocation {
                invocation_id: "observe-only".into(),
                session_id: parent.as_str().into(),
            }),
            || {
                wait_for_subagents(
                    &controller,
                    &parent,
                    &parent_turn,
                    json!({"sessionIds":[child],"timeoutMs":0}),
                )
            },
        )
    })
    .unwrap();
    let observed: Value = serde_json::to_value(observed).unwrap();
    assert_eq!(
        observed["data"]["pendingInputs"]["messages"][0]["factId"],
        message_id
    );
    {
        let store = controller.read_family(&parent).unwrap();
        let pending = store.pending_delegated_message(&message_id).unwrap();
        assert!(pending.claimed_by_turn_id.is_none());
        assert_eq!(pending.content.as_deref(), Some("inspect this fact"));
    }
    claim_input_deliveries(&controller, &parent, &parent_turn);
    {
        let store = controller.read_family(&parent).unwrap();
        assert_eq!(
            store
                .pending_delegated_message(&message_id)
                .unwrap()
                .claimed_by_turn_id
                .as_ref(),
            Some(&parent_turn)
        );
    }
    controller
        .with_family_owned(&parent, |store| {
            let mut next = store.clone();
            next.finish_turn(&parent_turn, AgentTurnStatus::Completed, None, None, 9)
                .unwrap();
            store.persist(next)
        })
        .unwrap();
    let store = controller.read_family(&parent).unwrap();
    assert_eq!(
        store
            .pending_delegated_message(&message_id)
            .unwrap()
            .content,
        None
    );
    let mut facts: sdable_core::session_context::SessionContextEnvelope =
        serde_json::from_value(json!({
            "schemaVersion": 1,
            "lifecycle": [],
            "currentStage": null,
            "currentTask": "test",
            "sessionSpace": "changes",
            "projectId": "project:delivery-boundary",
            "workspace": "/test",
            "change": null,
            "attempt": null,
            "semanticDocuments": [],
            "evidence": [],
            "evidenceBindings": [],
            "candidates": []
        }))
        .unwrap();
    let deliveries = append_context(&store, &parent, &parent_turn, &mut facts).unwrap();
    assert!(deliveries.messages.is_empty());
    assert!(deliveries.results.is_empty());
    assert!(
        !facts
            .semantic_documents
            .iter()
            .any(|document| document.key == message_id),
        "expired delivery text must not remain readable as context"
    );
}

#[test]
fn bounded_observation_preserves_parent_results_until_input_admission() {
    let (_directory, controller, parent, parent_turn, child, child_turn) = delivery_family();
    controller
        .with_family_owned(&parent, |store| {
            let mut next = store.clone();
            next.finish_turn(&child_turn, AgentTurnStatus::Completed, None, None, 3)
                .unwrap();
            next.record_delegated_result(
                &parent,
                &parent_turn,
                &child,
                &child_turn,
                "child settled",
            )
            .unwrap();
            store.persist(next)
        })
        .unwrap();
    let continuation = TurnId::from(format!("subagent-result:{}", child_turn.as_str()));
    let observed = agents::with_tool_request(agents::ToolRequestCancellation::default(), || {
        agents::with_tool_invocation(
            Some(agents::ToolInvocation {
                invocation_id: "observe-result".into(),
                session_id: parent.as_str().into(),
            }),
            || {
                wait_for_subagents(
                    &controller,
                    &parent,
                    &parent_turn,
                    json!({"sessionIds":[child],"timeoutMs":0}),
                )
            },
        )
    })
    .unwrap();
    let observed: Value = serde_json::to_value(observed).unwrap();
    assert_eq!(
        observed["data"]["pendingInputs"]["results"][0]["continuationTurnId"],
        json!(continuation)
    );
    {
        let store = controller.read_family(&parent).unwrap();
        let delivery = store.parent_delivery(&continuation).unwrap();
        assert!(delivery.claimed_by_turn_id.is_none());
        assert_eq!(delivery.content.as_deref(), Some("child settled"));
    }
    claim_input_deliveries(&controller, &parent, &parent_turn);
    {
        let store = controller.read_family(&parent).unwrap();
        assert_eq!(
            store
                .parent_delivery(&continuation)
                .unwrap()
                .claimed_by_turn_id
                .as_ref(),
            Some(&parent_turn)
        );
    }
    controller
        .with_family_owned(&parent, |store| {
            let mut next = store.clone();
            next.finish_turn(&parent_turn, AgentTurnStatus::Completed, None, None, 9)
                .unwrap();
            store.persist(next)
        })
        .unwrap();
    let store = controller.read_family(&parent).unwrap();
    let delivery = store.parent_delivery(&continuation).unwrap();
    assert_eq!(delivery.content, None);
    assert_eq!(
        delivery.state,
        sdable_core::session::ParentDeliveryState::Settled
    );
}

#[test]
fn bounded_wait_observes_only_selected_children_and_never_claims_their_inputs() {
    let (_directory, controller, parent, parent_turn, selected, _selected_turn) = delivery_family();
    let (sibling, sibling_turn) = controller
        .with_family_owned(&parent, |store| {
            let mut next = store.clone();
            let sibling = next
                .admit_delegated_session(
                    &parent,
                    &parent_turn,
                    "sibling",
                    "unselected child",
                    "codex",
                    "model",
                    None,
                    None,
                )
                .unwrap()
                .session
                .id;
            next.bind_delegated_workspace(&sibling, "/test/sibling".into())
                .unwrap();
            let sibling_turn = TurnId::from("turn:delivery-sibling".to_owned());
            next.begin_turn(
                sibling_turn.clone(),
                &sibling,
                "model".into(),
                None,
                None,
                None,
                "sibling input".into(),
                "event:sibling".into(),
                3,
            )
            .unwrap();
            next.mark_turn_running(&sibling_turn).unwrap();
            store.persist(next)?;
            Ok((sibling, sibling_turn))
        })
        .unwrap();
    controller
        .with_family_owned(&parent, |store| {
            let mut next = store.clone();
            next.record_delegated_message(
                &sibling,
                &sibling_turn,
                &parent,
                "sibling-to-parent",
                "unselected child fact",
            )
            .map_err(ErrorInput::source)?;
            store.persist(next)
        })
        .unwrap();
    let sibling_fact = controller
        .read_family(&parent)
        .unwrap()
        .pending_delegated_messages_for_turn(&parent, &parent_turn)
        .into_iter()
        .find(|message| message.fact_id.contains("sibling-to-parent"))
        .map(|message| message.fact_id)
        .expect("sibling message is pending");

    let invoke = |timeout| {
        agents::with_tool_request(agents::ToolRequestCancellation::default(), || {
            agents::with_tool_invocation(
                Some(agents::ToolInvocation {
                    invocation_id: format!("selected-wait-{timeout}"),
                    session_id: parent.as_str().into(),
                }),
                || {
                    wait_for_subagents(
                        &controller,
                        &parent,
                        &parent_turn,
                        json!({"sessionIds":[selected],"timeoutMs":timeout}),
                    )
                },
            )
        })
    };
    let observed: Value = serde_json::to_value(invoke(20).unwrap()).unwrap();
    assert_eq!(observed["data"]["timedOut"], true);
    assert_eq!(observed["data"]["messages"], json!([]));
    assert_eq!(observed["data"]["pendingInputs"]["messages"], json!([]));
    assert_eq!(observed["data"]["pendingInputs"]["results"], json!([]));
    {
        let store = controller.read_family(&parent).unwrap();
        let pending = store.pending_delegated_message(&sibling_fact).unwrap();
        assert!(pending.claimed_by_turn_id.is_none());
        assert_eq!(pending.content.as_deref(), Some("unselected child fact"));
    }

    controller
        .with_family_owned(&parent, |store| {
            let mut next = store.clone();
            next.finish_turn(&sibling_turn, AgentTurnStatus::Completed, None, None, 4)
                .unwrap();
            store.persist(next)
        })
        .unwrap();
    let observed: Value = serde_json::to_value(invoke(20).unwrap()).unwrap();
    assert_eq!(observed["data"]["timedOut"], true);
    assert_eq!(
        observed["data"]["subagents"][0]["sessionId"],
        json!(selected)
    );

    let waiting_controller = Arc::clone(&controller);
    let waiting_parent = parent.clone();
    let waiting_turn = parent_turn.clone();
    let waiting_selected = selected.clone();
    let (entered_tx, entered_rx) = mpsc::channel();
    let (finished_tx, finished_rx) = mpsc::channel();
    let worker = thread::spawn(move || {
        let result = agents::with_tool_request(agents::ToolRequestCancellation::default(), || {
            agents::with_tool_invocation(
                Some(agents::ToolInvocation {
                    invocation_id: "selected-message-wait".into(),
                    session_id: waiting_parent.as_str().into(),
                }),
                || {
                    entered_tx.send(()).unwrap();
                    wait_for_subagents(
                        &waiting_controller,
                        &waiting_parent,
                        &waiting_turn,
                        json!({"sessionIds":[waiting_selected],"timeoutMs":30000}),
                    )
                },
            )
        });
        finished_tx.send(result).unwrap();
    });
    entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(matches!(
        finished_rx.recv_timeout(Duration::from_millis(50)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
    controller
        .with_family_owned(&parent, |store| {
            let mut next = store.clone();
            next.record_delegated_message(
                &selected,
                &TurnId::from("turn:delivery-child".to_owned()),
                &parent,
                "selected-to-parent",
                "selected child fact",
            )
            .map_err(ErrorInput::source)?;
            store.persist(next)
        })
        .unwrap();
    let selected_fact = controller
        .read_family(&parent)
        .unwrap()
        .pending_delegated_messages_for_turn(&parent, &parent_turn)
        .into_iter()
        .find(|message| message.fact_id.contains("selected-to-parent"))
        .map(|message| message.fact_id)
        .expect("selected message is pending");
    let observed: Value = serde_json::to_value(
        finished_rx
            .recv_timeout(Duration::from_secs(2))
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    worker.join().unwrap();
    assert_eq!(observed["data"]["timedOut"], false);
    assert!(
        observed["data"]["pendingInputs"]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|message| message["factId"] == json!(&selected_fact))
    );
    {
        let store = controller.read_family(&parent).unwrap();
        let pending = store.pending_delegated_message(&selected_fact).unwrap();
        assert!(pending.claimed_by_turn_id.is_none());
        assert_eq!(pending.content.as_deref(), Some("selected child fact"));
    }

    let request = agents::ToolRequestCancellation::default();
    let waiting_request = request.clone();
    let waiting_controller = Arc::clone(&controller);
    let waiting_parent = parent.clone();
    let waiting_turn = parent_turn.clone();
    let waiting_selected = selected.clone();
    let (entered_tx, entered_rx) = mpsc::channel();
    let worker = thread::spawn(move || {
        agents::with_tool_request(waiting_request, || {
            agents::with_tool_invocation(
                Some(agents::ToolInvocation {
                    invocation_id: "selected-cancelled-wait".into(),
                    session_id: waiting_parent.as_str().into(),
                }),
                || {
                    entered_tx.send(()).unwrap();
                    wait_for_subagents(
                        &waiting_controller,
                        &waiting_parent,
                        &waiting_turn,
                        json!({"sessionIds":[waiting_selected],"timeoutMs":30000}),
                    )
                },
            )
        })
    });
    entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    thread::sleep(Duration::from_millis(50));
    request.cancel();
    assert!(worker.join().unwrap().is_err());
    {
        let store = controller.read_family(&parent).unwrap();
        let pending = store.pending_delegated_message(&selected_fact).unwrap();
        assert!(pending.claimed_by_turn_id.is_none());
        assert_eq!(pending.content.as_deref(), Some("selected child fact"));
        assert_eq!(
            store
                .pending_delegated_message(&sibling_fact)
                .unwrap()
                .claimed_by_turn_id,
            None
        );
    }
}

#[test]
fn selected_child_cancelling_returns_before_timeout() {
    let (_directory, controller, parent, parent_turn, child, child_turn) = delivery_family();
    thread::scope(|scope| {
        let wait = scope.spawn(|| {
            agents::with_tool_invocation(
                Some(agents::ToolInvocation {
                    invocation_id: "state-wait".into(),
                    session_id: parent.as_str().into(),
                }),
                || {
                    wait_for_subagents(
                        &controller,
                        &parent,
                        &parent_turn,
                        json!({"sessionIds":[child],"timeoutMs":1000}),
                    )
                },
            )
        });
        thread::sleep(Duration::from_millis(100));
        controller
            .cancel_exact_subagent_turn(&child, &child_turn)
            .unwrap();
        let result = serde_json::to_value(wait.join().unwrap().unwrap()).unwrap();
        assert_eq!(result["data"]["timedOut"], false);
        assert_eq!(
            result["data"]["subagents"][0]["turn"]["status"],
            "cancelling"
        );
    });
}

#[test]
fn delegated_steering_uses_original_fact_and_settles_only_the_attempted_input() {
    use sdable_core::session::{ParentDeliveryState, SessionMessageSource, SteeringSettlement};
    for outcome in [
        SteeringSettlement::Injected,
        SteeringSettlement::NoRunningTurn,
        SteeringSettlement::Uncertain,
    ] {
        let (_dir, controller, parent, parent_turn, child, child_turn) = delivery_family();
        let (receipt, fact) = controller
            .with_family_owned(&child, |store| {
                let mut next = store.clone();
                let fact = next
                    .admit_active_delegated_followup(
                        &parent,
                        &parent_turn,
                        &child,
                        "more",
                        "additional task",
                    )?
                    .unwrap()
                    .fact;
                let receipt = next
                    .prepare_delegated_steering(&child, &child_turn, &fact.id, "en-US")?
                    .unwrap();
                assert!(
                    next.pending_delegated_messages_for_turn(&child, &child_turn)
                        .is_empty()
                );
                assert!(
                    next.prepare_delegated_steering(&child, &child_turn, &fact.id, "en-US")?
                        .is_none()
                );
                store.persist(next)?;
                Ok((receipt, fact))
            })
            .unwrap();
        let prepared = controller.prepare_steering_input(&child, &receipt).unwrap();
        let input = prepared.supplement_meta();
        let blocks = crate::agent_runtime::AcpPrompt::text_blocks(&prepared).unwrap();
        assert!(!prepared.requires_supplement());
        assert!(
            blocks[0]["text"]
                .as_str()
                .unwrap()
                .contains(parent.as_str())
        );
        assert_eq!(input["sdable.com/input-claim"]["userEventId"], fact.id);
        assert_eq!(
            input["sdable.com/input-claim"]["display"]["source"],
            "delegated"
        );
        let state = controller
            .settle_steering_delivery(&child, &receipt.turn_id, &child_turn, outcome, None)
            .unwrap();
        let (history, _) = controller.history_messages(child.as_str()).unwrap();
        let visible: Vec<_> = history
            .iter()
            .filter(|event| event.event_id == fact.id)
            .collect();
        if outcome == SteeringSettlement::Injected {
            assert_eq!(visible.len(), 1);
            assert_eq!(visible[0].content, "additional task");
            assert_eq!(visible[0].source, Some(SessionMessageSource::Delegated));
            assert!(
                controller
                    .settle_steering_delivery(&child, &receipt.turn_id, &child_turn, outcome, None)
                    .is_err()
            );
        } else {
            assert!(visible.is_empty());
        }
        controller
            .with_family_owned(&parent, |store| {
                let mut next = store.clone();
                assert_eq!(
                    next.queued_message_source(&child, &receipt.turn_id),
                    SessionMessageSource::Delegated
                );
                assert!(next.claim_queued_message(&child)?.is_none());
                let retry = next
                    .admit_active_delegated_followup(
                        &parent,
                        &parent_turn,
                        &child,
                        "more",
                        "additional task",
                    )?
                    .unwrap();
                assert!(!retry.created);
                next.finish_turn(&child_turn, AgentTurnStatus::Completed, None, None, 4)?;
                let original = next.pending_delegated_message(&fact.id).unwrap();
                match outcome {
                    SteeringSettlement::Injected => {
                        assert_eq!(state, QueueMessageState::Dispatched);
                        assert!(original.content.is_none());
                    }
                    SteeringSettlement::NoRunningTurn => {
                        assert_eq!(state, QueueMessageState::Removed);
                        assert!(original.claimed_by_turn_id.is_none());
                        assert!(original.content.is_some());
                    }
                    SteeringSettlement::Uncertain => {
                        assert_eq!(state, QueueMessageState::Uncertain);
                        assert_eq!(original.claimed_by_turn_id, Some(child_turn.clone()));
                        assert!(original.content.is_some());
                    }
                    _ => unreachable!(),
                }
                let result = next.record_delegated_result(
                    &parent,
                    &parent_turn,
                    &child,
                    &child_turn,
                    "child result",
                )?;
                let receipt = next
                    .prepare_delegated_steering(&parent, &parent_turn, &result.fact.id, "en-US")?
                    .unwrap();
                next.settle_steering_message(
                    &parent,
                    &receipt.turn_id,
                    &parent_turn,
                    outcome,
                    None,
                )?;
                next.finish_turn(&parent_turn, AgentTurnStatus::Completed, None, None, 5)?;
                let delivery = next
                    .parent_delivery(&TurnId::from(format!(
                        "subagent-result:{}",
                        child_turn.as_str()
                    )))
                    .unwrap();
                let expected = match outcome {
                    SteeringSettlement::Injected => ParentDeliveryState::Settled,
                    SteeringSettlement::NoRunningTurn => ParentDeliveryState::Pending,
                    _ => ParentDeliveryState::Uncertain,
                };
                assert_eq!(delivery.state, expected);
                assert_eq!(
                    delivery.content.is_some(),
                    expected != ParentDeliveryState::Settled
                );
                store.persist(next)
            })
            .unwrap();
    }
}

#[test]
fn ordinary_note_keeps_the_original_body_when_steering_returns_after_child_settlement() {
    use sdable_core::session::SteeringSettlement;
    for outcome in [
        SteeringSettlement::Injected,
        SteeringSettlement::NoRunningTurn,
    ] {
        let (_directory, controller, parent, source, child, active) = delivery_family();
        let receipt = controller
            .with_family_owned(&child, |store| {
                let mut next = store.clone();
                let note = next.record_delegated_message(
                    &parent,
                    &source,
                    &child,
                    "late",
                    "ordinary note",
                )?;
                let receipt = next
                    .prepare_delegated_steering(&child, &active, &note.fact.id, "en-US")?
                    .unwrap();
                next.finish_turn(&active, AgentTurnStatus::Completed, None, None, 4)?;
                store.persist(next)?;
                Ok(receipt)
            })
            .unwrap();
        let state = controller
            .settle_steering_delivery(&child, &receipt.turn_id, &active, outcome, None)
            .unwrap();
        let store = controller.read_family(&child).unwrap();
        let original = store
            .pending_delegated_message(receipt.turn_id.as_str())
            .unwrap();
        assert_eq!(original.content.as_deref(), Some("ordinary note"));
        let observed = message_facts(&store, &child)
            .into_iter()
            .find(|fact| fact["id"] == receipt.turn_id.as_str())
            .unwrap();
        let expected_status = if outcome == SteeringSettlement::Injected {
            "deliveryUncertain"
        } else {
            "storedForFollowup"
        };
        assert_eq!(observed["steeringState"], json!(expected_status));
        assert_eq!(observed["targetTurnId"], json!(original.claimed_by_turn_id));
        if outcome == SteeringSettlement::Injected {
            assert_eq!(state, QueueMessageState::Uncertain);
            assert_eq!(original.claimed_by_turn_id, Some(active));
        } else {
            assert_eq!(state, QueueMessageState::Removed);
            assert!(original.claimed_by_turn_id.is_none());
            assert!(
                store
                    .queued_message(&child, &receipt.turn_id)
                    .unwrap()
                    .input
                    .content
                    .is_empty()
            );
        }
    }
}

#[test]
fn failed_steering_input_preparation_releases_the_claimed_input() {
    let (_directory, controller, parent, parent_turn, child, child_turn) = delivery_family();
    let (receipt, fact) = controller
        .with_family_owned(&child, |store| {
            let mut next = store.clone();
            let fact = next
                .admit_active_delegated_followup(
                    &parent,
                    &parent_turn,
                    &child,
                    "more",
                    "additional task",
                )?
                .unwrap()
                .fact;
            let receipt = next
                .prepare_delegated_steering(&child, &child_turn, &fact.id, "en-US")?
                .unwrap();
            store.persist(next)?;
            Ok((receipt, fact))
        })
        .unwrap();
    {
        let store = controller.read_family(&child).unwrap();
        assert!(!store.queue_can_steer_new_message(&child));
        assert_eq!(
            store
                .pending_delegated_message(&fact.id)
                .unwrap()
                .claimed_by_turn_id,
            Some(child_turn.clone())
        );
    }

    let mut broken = receipt.clone();
    broken.turn_id = TurnId::from("delegated-input-without-body".to_owned());
    broken.input.content.clear();
    broken.original_input.content.clear();
    assert!(controller.prepare_steering_input(&child, &broken).is_err());

    let state = controller
        .settle_steering_before_send(
            &child,
            &receipt.turn_id,
            &child_turn,
            "input preparation failed",
        )
        .unwrap();
    assert_eq!(state, QueueMessageState::Removed);
    {
        let store = controller.read_family(&child).unwrap();
        let pending = store.pending_delegated_message(&fact.id).unwrap();
        assert_eq!(pending.content.as_deref(), Some("additional task"));
        assert!(pending.claimed_by_turn_id.is_none());
        assert!(store.queue_can_steer_new_message(&child));
    }

    controller
        .with_family_owned(&child, |store| {
            let mut next = store.clone();
            next.finish_turn(&child_turn, AgentTurnStatus::Completed, None, None, 5)?;
            store.persist(next)?;
            Ok(())
        })
        .unwrap();
    let next_turn = TurnId::from("turn:child:after-failed-steer".to_owned());
    let claimed = controller
        .with_family_owned(&child, |store| {
            let mut next = store.clone();
            next.begin_turn(
                next_turn.clone(),
                &child,
                "model".into(),
                None,
                None,
                Some("requestApproval".into()),
                "next input".into(),
                "event:child:next".into(),
                6,
            )?;
            next.mark_turn_running(&next_turn)?;
            let claimed = next.claim_delegated_message_ids(
                &child,
                &next_turn,
                std::slice::from_ref(&fact.id),
            )?;
            store.persist(next)?;
            Ok(claimed)
        })
        .unwrap();
    assert_eq!(claimed[0].content.as_deref(), Some("additional task"));
}

#[test]
fn unknown_turn_keeps_a_claimed_passive_message_as_delivery_uncertain() {
    let (_directory, controller, parent, parent_turn, child, child_turn) = delivery_family();
    let fact = controller
        .with_family_owned(&child, |store| {
            let mut next = store.clone();
            let note = next
                .record_delegated_message(&parent, &parent_turn, &child, "note", "ordinary note")
                .map_err(sdable_core::error::ErrorInput::source)?
                .fact;
            next.claim_delegated_message_ids(&child, &child_turn, std::slice::from_ref(&note.id))
                .map_err(sdable_core::error::ErrorInput::source)?;
            store.persist(next)?;
            Ok(note)
        })
        .unwrap();
    controller
        .with_family_owned(&child, |store| {
            let mut next = store.clone();
            next.finish_turn_unknown(&child_turn, "host lost after dispatch".into(), 5)
                .map_err(sdable_core::error::ErrorInput::source)?;
            store.persist(next)?;
            Ok(())
        })
        .unwrap();

    let store = controller.read_family(&child).unwrap();
    let message = store.pending_delegated_message(&fact.id).unwrap();
    assert_eq!(message.content.as_deref(), Some("ordinary note"));
    assert_eq!(message.claimed_by_turn_id.as_ref(), Some(&child_turn));

    let observed = message_facts(&store, &child)
        .into_iter()
        .find(|observed| observed["id"] == fact.id)
        .unwrap();
    assert_eq!(observed["targetTurnId"], json!(child_turn));
    assert_eq!(observed["steeringState"], json!("deliveryUncertain"));
    let (target, status) =
        delegated_delivery_projection(&store, store.delegated_fact(&fact.id).as_ref().unwrap());
    assert_eq!(target, Some(child_turn.clone()));
    assert_eq!(status, Some("deliveryUncertain"));
    assert!(
        store
            .pending_delegated_messages_for_turn(
                &child,
                &TurnId::from("turn:child:next".to_owned())
            )
            .is_empty()
    );
}
