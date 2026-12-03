#![cfg(test)]
use super::*;
use sdable_core::session::{QueueMessageState, QueuedMessageInput, SessionSpace};
use std::{sync::mpsc, thread};

#[test]
fn production_wait_distinguishes_business_deadline_cancellation_and_original_turn_expiry() {
    let mut store = SessionStore::default();
    let project = sdable_core::ProjectId::from("project:wait-cancellation".to_owned());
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
    let turn = TurnId::from("turn:wait-cancellation".to_owned());
    let (cancel, _cancellation) = mpsc::channel();
    let guard = controller
        .register_turn(
            "stream:wait-cancellation".into(),
            project,
            parent.clone(),
            "model".into(),
            None,
            None,
            None,
            turn.clone(),
            "input".into(),
            "assistant:wait".into(),
            cancel,
        )
        .unwrap();
    guard.mark_running().unwrap();
    let child = {
        let mut store = controller.lock_session(&parent).unwrap();
        let mut next = store.clone();
        let child = next
            .admit_delegated_session(
                &parent,
                &turn,
                "child",
                "wait fixture",
                "codex",
                "model",
                None,
                None,
            )
            .unwrap()
            .session;
        next.bind_delegated_workspace(&child.id, directory.path().to_string_lossy().into_owned())
            .unwrap();
        store.persist(next).unwrap();
        child.id
    };
    let invoke = |timeout, request| {
        agents::with_tool_request(request, || {
            agents::with_tool_invocation(
                Some(agents::ToolInvocation {
                    invocation_id: "bounded-wait".into(),
                    session_id: parent.as_str().into(),
                }),
                || {
                    wait_for_subagents(
                        &controller,
                        &parent,
                        &turn,
                        json!({"sessionIds":[child],"timeoutMs":timeout}),
                    )
                },
            )
        })
    };
    let result =
        serde_json::to_value(invoke(20, agents::ToolRequestCancellation::default()).unwrap())
            .unwrap();
    assert_eq!(result["isError"], false);
    assert_eq!(result["data"]["timedOut"], true);
    assert!(
        !controller
            .lock_session(&child)
            .unwrap()
            .turns_for_session(&child)
            .iter()
            .any(|turn| turn.status == AgentTurnStatus::Interrupted)
    );

    let request = agents::ToolRequestCancellation::default();
    let waiting_request = request.clone();
    let waiting_controller = Arc::clone(&controller);
    let waiting_parent = parent.clone();
    let waiting_turn = turn.clone();
    let waiting_child = child.clone();
    let (started, entered) = mpsc::channel();
    let (finished, outcome) = mpsc::channel();
    let worker = thread::spawn(move || {
        let result = agents::with_tool_request(waiting_request, || {
            agents::with_tool_invocation(
                Some(agents::ToolInvocation {
                    invocation_id: "cancelled-wait".into(),
                    session_id: waiting_parent.as_str().into(),
                }),
                || {
                    started.send(()).unwrap();
                    wait_for_subagents(
                        &waiting_controller,
                        &waiting_parent,
                        &waiting_turn,
                        json!({"sessionIds":[waiting_child],"timeoutMs":30000}),
                    )
                },
            )
        });
        finished.send(result).unwrap();
    });
    entered.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(matches!(
        outcome.recv_timeout(Duration::from_millis(50)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
    request.cancel();
    let error = outcome
        .recv_timeout(Duration::from_secs(2))
        .unwrap()
        .unwrap_err();
    assert!(error.is_rejection());
    worker.join().unwrap();
    assert!(invoke(0, agents::ToolRequestCancellation::default()).is_ok());
    thread::scope(|scope| {
        let waiting = scope.spawn(|| invoke(30000, agents::ToolRequestCancellation::default()));
        thread::sleep(Duration::from_millis(50));
        assert!(!waiting.is_finished());
        let mut store = controller.lock_session(&parent).unwrap();
        let mut next = store.clone();
        next.finish_turn(&turn, AgentTurnStatus::Completed, None, None, 10)
            .unwrap();
        store.persist(next).unwrap();
        drop(store);
        controller.wake_session_turn_waits();
        assert!(waiting.join().unwrap().is_err());
    });
    assert!(invoke(0, agents::ToolRequestCancellation::default()).is_err());
    assert!(
        controller
            .lock_session(&child)
            .unwrap()
            .turns_for_session(&child)
            .is_empty()
    );
}

fn human_input(content: &str) -> QueuedMessageInput {
    QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "parent-model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: content.into(),
        images: Vec::new(),
        output_locale: "en-US".into(),
        permission_mode: "requestApproval".into(),
    }
}

fn family() -> (SessionStore, SessionId, TurnId, SessionId) {
    let mut store = SessionStore::default();
    let parent = store
        .open_global_session(
            &sdable_core::ProjectId::from("project:messages".to_owned()),
            SessionSpace::Changes,
            "agent".into(),
            "open:parent".into(),
        )
        .unwrap();
    let turn = TurnId::from("turn:parent".to_owned());
    store
        .begin_turn(
            turn.clone(),
            &parent.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "event".into(),
            1,
        )
        .unwrap();
    store.mark_turn_running(&turn).unwrap();
    let child = store
        .admit_delegated_session(
            &parent.id,
            &turn,
            "create",
            "bounded work",
            "agent",
            "child-model",
            None,
            None,
        )
        .unwrap()
        .session;
    store
        .bind_delegated_workspace(&child.id, "/test/workspace".into())
        .unwrap();
    (store, parent.id, turn, child.id)
}

#[test]
fn passive_facts_are_exactly_idempotent_and_never_start_work() {
    let (mut store, parent, source, child) = family();
    let first = store
        .record_delegated_message(&parent, &source, &child, "one", "inspect this fact")
        .unwrap();
    assert!(first.created);
    let repeat = store
        .record_delegated_message(&parent, &source, &child, "one", "inspect this fact")
        .unwrap();
    assert!(!repeat.created);
    assert_eq!(first.fact, repeat.fact);
    assert!(
        store
            .record_delegated_message(&parent, &source, &child, "one", "changed")
            .is_err()
    );
    assert!(store.turns_for_session(&child).is_empty());
    assert!(store.message_queue(&child).unwrap().messages.is_empty());
    assert_eq!(message_facts(&store, &child).len(), 1);
    assert!(
        !serde_json::to_string(&first.fact)
            .unwrap()
            .contains("inspect this fact")
    );
}

#[test]
fn a_message_cannot_escape_its_family_or_choose_a_childs_parent() {
    let (store, parent, _, child) = family();
    assert_eq!(
        message_target(&store, &parent, Some(child.as_str())).unwrap(),
        child
    );
    assert_eq!(message_target(&store, &child, None).unwrap(), parent);
    assert!(message_target(&store, &child, Some(parent.as_str())).is_err());
    assert!(message_target(&store, &parent, Some("unrelated")).is_err());
    assert!(message_target(&store, &parent, None).is_err());
}

#[test]
fn child_snapshot_preserves_start_failure_without_full_records() {
    let (mut store, parent, _, child) = family();
    store
        .mark_delegation_start_failed(&child, "unavailable runtime".into())
        .unwrap();
    let result = child_snapshot(&store, &parent, &child).unwrap();
    assert_eq!(result["lastError"], "unavailable runtime");
    assert_eq!(result["settled"], true);
    assert!(result.get("session").is_none());
    assert!(result.get("activeTurn").is_none());
    assert!(result.get("latestTurn").is_none());
}

#[test]
fn outbox_identity_rejects_rerouting_a_lost_receipt_to_another_child() {
    let (mut store, parent, source, child) = family();
    store
        .record_delegated_message(&parent, &source, &child, "one", "same")
        .unwrap();
    let sibling = store
        .admit_delegated_session(
            &parent,
            &source,
            "create:sibling",
            "sibling",
            "agent",
            "child-model",
            None,
            None,
        )
        .unwrap()
        .session;
    assert!(
        store
            .record_delegated_message(&parent, &source, &sibling.id, "one", "same")
            .is_err()
    );
}

#[test]
fn stop_receipt_reconciles_the_original_run_after_effect_failure_or_new_work() {
    let (mut store, parent, source, child) = family();
    let (original, created) =
        admit_stop(&mut store, &parent, &source, &child, "delegation-stop:one").unwrap();
    assert!(created);
    let original = original.unwrap();
    let (retry, created) =
        admit_stop(&mut store, &parent, &source, &child, "delegation-stop:one").unwrap();
    assert!(!created);
    assert_eq!(retry, Some(original.clone()));
    store
        .begin_turn(
            original.clone(),
            &child,
            "child-model".into(),
            None,
            None,
            None,
            "child-input".into(),
            "child-event".into(),
            2,
        )
        .unwrap();
    store
        .finish_turn(&original, AgentTurnStatus::Completed, None, None, 3)
        .unwrap();
    let newer = TurnId::from("new-child-run".to_owned());
    store
        .begin_turn(
            newer.clone(),
            &child,
            "child-model".into(),
            None,
            None,
            None,
            "next-input".into(),
            "next-event".into(),
            4,
        )
        .unwrap();
    let (retry, _) =
        admit_stop(&mut store, &parent, &source, &child, "delegation-stop:one").unwrap();
    assert_eq!(retry, Some(original));
    assert_ne!(retry, Some(newer));
}

#[test]
fn wait_baseline_ignores_old_input_and_detects_only_new_human_queue_admission() {
    let (mut store, parent, _, _) = family();
    let old = TurnId::from("human:old".to_owned());
    store
        .enqueue_message(&parent, old.clone(), human_input("already waiting"))
        .unwrap();
    let baseline = human_input_baseline(&store, &parent).unwrap();
    assert!(!human_input_arrived(
        &baseline,
        &human_input_baseline(&store, &parent).unwrap()
    ));

    let new = TurnId::from("human:new".to_owned());
    store
        .enqueue_message(&parent, new, human_input("new while waiting"))
        .unwrap();
    let current = human_input_baseline(&store, &parent).unwrap();
    assert!(human_input_arrived(&baseline, &current));
    assert_eq!(current[0].0, old);
    assert_eq!(current[0].2, QueueMessageState::Pending);
}

#[test]
fn wait_baseline_detects_steer_or_edit_without_treating_prior_steering_settlement_as_new() {
    let (mut store, parent, active_turn, _) = family();
    let queued = TurnId::from("human:queued".to_owned());
    store
        .enqueue_message(&parent, queued.clone(), human_input("queued before wait"))
        .unwrap();
    let baseline = human_input_baseline(&store, &parent).unwrap();
    store
        .claim_steering_message(&parent, &queued, 0, &active_turn)
        .unwrap();
    let steering_baseline = human_input_baseline(&store, &parent).unwrap();
    store
        .settle_steering_message(
            &parent,
            &queued,
            &active_turn,
            sdable_core::session::SteeringSettlement::Injected,
            None,
        )
        .unwrap();
    assert!(human_input_arrived(
        &baseline,
        &human_input_baseline(&store, &parent).unwrap()
    ));
    assert!(!human_input_arrived(
        &steering_baseline,
        &human_input_baseline(&store, &parent).unwrap()
    ));

    let settled_baseline = human_input_baseline(&store, &parent).unwrap();
    assert!(!human_input_arrived(
        &settled_baseline,
        &human_input_baseline(&store, &parent).unwrap()
    ));

    let pending = TurnId::from("human:editable".to_owned());
    store
        .enqueue_message(&parent, pending.clone(), human_input("draft"))
        .unwrap();
    let edit_baseline = human_input_baseline(&store, &parent).unwrap();
    store
        .revise_queued_message(&parent, &pending, 0, Some("edited".into()))
        .unwrap();
    assert!(human_input_arrived(
        &edit_baseline,
        &human_input_baseline(&store, &parent).unwrap()
    ));
}

mod delivery;

#[test]
fn stop_preserves_passive_input_and_excludes_it_from_a_new_followup() {
    let (mut store, parent, source, child) = family();
    let initial = sdable_core::session::initial_delegated_turn_id(&child);
    store
        .begin_turn(
            initial.clone(),
            &child,
            "model".into(),
            None,
            None,
            None,
            "initial-input".into(),
            "initial-event".into(),
            2,
        )
        .unwrap();
    let old = store
        .record_delegated_message(&parent, &source, &child, "old", "old note")
        .unwrap();
    admit_stop(&mut store, &parent, &source, &child, "stop").unwrap();
    store
        .finish_turn(&initial, AgentTurnStatus::Interrupted, None, None, 3)
        .unwrap();
    let fresh = store
        .record_delegated_message(&parent, &source, &child, "fresh", "new note")
        .unwrap();
    let followup = store
        .admit_delegated_followup(&parent, &source, &child, "more", "continue")
        .unwrap()
        .turn_id;
    store
        .begin_turn(
            followup.clone(),
            &child,
            "model".into(),
            None,
            None,
            None,
            "new-input".into(),
            "new-event".into(),
            4,
        )
        .unwrap();
    let messages = store.pending_delegated_messages_for_turn(&child, &followup);
    assert_eq!(
        messages.iter().map(|m| &m.fact_id).collect::<Vec<_>>(),
        [&fresh.fact.id]
    );
    assert!(
        store
            .claim_delegated_message_ids(&child, &followup, &[old.fact.id.clone()])
            .is_err()
    );
    assert_eq!(
        store
            .pending_delegated_message(&old.fact.id)
            .unwrap()
            .content
            .as_deref(),
        Some("old note")
    );
}
