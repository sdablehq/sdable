#![cfg(test)]
use super::*;
use sdable_core::session::{AgentTurnStatus, SessionSpace, TurnId};
use serde_json::json;

struct Family {
    _directory: tempfile::TempDir,
    controller: Arc<SessionController>,
    project: ProjectId,
    parent: SessionId,
    children: Vec<SessionId>,
    parent_guard: Option<SessionTurnGuard>,
    changes: mpsc::Receiver<()>,
}

fn family(child_count: usize) -> Family {
    family_with_parent_adapter(child_count, "codex")
}

fn family_with_parent_adapter(child_count: usize, parent_adapter: &str) -> Family {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    let project = ProjectId::from("project:delegation-controller".to_string());
    let mut store = SessionStore::default();
    let parent = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            parent_adapter.into(),
            "open".into(),
        )
        .unwrap()
        .id;
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, path).unwrap();
    let (changed, changes) = mpsc::channel();
    controller.observe_state_changes(move |_| {
        let _ = changed.send(());
    });
    let (cancel, _) = mpsc::channel();
    let parent_guard = controller
        .register_turn(
            "stream:parent".into(),
            project.clone(),
            parent.clone(),
            "model".into(),
            None,
            None,
            None,
            TurnId::from("turn:parent".to_string()),
            "fingerprint:parent".into(),
            "assistant:parent".into(),
            cancel,
        )
        .unwrap();
    parent_guard.mark_running().unwrap();
    let children = {
        let mut stored = controller.lock_session(&parent).unwrap();
        let mut next = stored.clone();
        let children = (0..child_count)
            .map(|index| {
                let child = next
                    .admit_delegated_session(
                        &parent,
                        parent_guard.turn_id(),
                        &format!("create:{index}"),
                        &format!("Task {index}"),
                        "codex",
                        "model",
                        None,
                        None,
                    )
                    .unwrap()
                    .session
                    .id;
                next.bind_delegated_workspace(
                    &child,
                    directory
                        .path()
                        .canonicalize()
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                )
                .unwrap();
                child
            })
            .collect();
        stored.persist(next).unwrap();
        children
    };
    Family {
        _directory: directory,
        controller,
        project,
        parent,
        children,
        parent_guard: Some(parent_guard),
        changes,
    }
}

fn child_turn(
    family: &Family,
    index: usize,
    suffix: &str,
) -> (SessionTurnGuard, mpsc::Receiver<()>) {
    let (cancel, cancelled) = mpsc::channel();
    let turn = TurnId::from(format!("turn:child:{index}:{suffix}"));
    let guard = family
        .controller
        .register_turn(
            format!("stream:child:{index}:{suffix}"),
            family.project.clone(),
            family.children[index].clone(),
            "model".into(),
            None,
            None,
            None,
            turn,
            format!("fingerprint:child:{index}:{suffix}"),
            format!("assistant:child:{index}:{suffix}"),
            cancel,
        )
        .unwrap();
    guard.mark_running().unwrap();
    (guard, cancelled)
}

fn finish(controller: &SessionController, project: &ProjectId, guard: &mut SessionTurnGuard) {
    let mut stored = controller.lock(project).unwrap();
    let mut next = stored.clone();
    next.finish_turn(guard.turn_id(), AgentTurnStatus::Completed, None, None, 1)
        .unwrap();
    stored.persist(next).unwrap();
    guard.mark_terminal_persisted_for_test();
}

fn wait_request(family: &Family) -> crate::agent_runtime::session_controller::InteractionRequest {
    let deadline = std::time::Instant::now() + Duration::from_secs(1);
    loop {
        if let Some(request) = family
            .controller
            .pending_interaction_for_family(family.parent.as_str(), None)
            .unwrap()
        {
            return request;
        }
        family
            .changes
            .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
            .expect("child interaction did not become pending");
    }
}

#[test]
fn completed_child_leaves_the_parent_turn_running() {
    let family = family(1);
    let (mut child, _cancelled) = child_turn(&family, 0, "initial");
    finish(&family.controller, &family.project, &mut child);
    drop(child);
    assert!(
        !family
            .controller
            .has_active_turn(family.children[0].as_str())
    );
    assert!(family.controller.has_active_turn(family.parent.as_str()));
    let stored = family.controller.lock(&family.project).unwrap();
    let parent = family.parent_guard.as_ref().unwrap();
    assert_eq!(
        stored.turn(parent.turn_id()).unwrap().status,
        AgentTurnStatus::Running
    );
}

#[test]
fn parent_turn_completion_preserves_live_child() {
    let mut family = family(1);
    let (_child_guard, _cancelled) = child_turn(&family, 0, "initial");
    let mut parent_guard = family.parent_guard.take().unwrap();
    finish(&family.controller, &family.project, &mut parent_guard);
    drop(parent_guard);
    assert!(!family.controller.has_active_turn(family.parent.as_str()));
    assert!(
        family
            .controller
            .has_active_turn(family.children[0].as_str())
    );
    assert!(
        family
            .controller
            .snapshot(&family.project)
            .unwrap()
            .subagent_is_active(&family.children[0])
    );
}

#[test]
fn cancelling_parent_signals_each_child_and_releases_pending_child() {
    let family = family(3);
    let (_first, first_cancelled) = child_turn(&family, 0, "initial");
    let (_second, second_cancelled) = child_turn(&family, 1, "initial");
    {
        let mut saved = family.controller.lock(&family.project).unwrap();
        let mut next = saved.clone();
        next.mark_delegation_start_failed(&family.children[2], "prior attempt unavailable".into())
            .unwrap();
        next.admit_delegated_followup(
            &family.parent,
            family.parent_guard.as_ref().unwrap().turn_id(),
            &family.children[2],
            "followup:pending",
            "explicit new work",
        )
        .unwrap();
        saved.persist(next).unwrap();
    }
    family
        .controller
        .cancel_turn(family.parent.as_str())
        .unwrap();
    assert_eq!(first_cancelled.recv_timeout(Duration::from_secs(1)), Ok(()));
    assert_eq!(
        second_cancelled.recv_timeout(Duration::from_secs(1)),
        Ok(())
    );
    let snapshot = family.controller.snapshot(&family.project).unwrap();
    assert_eq!(
        snapshot
            .turn(&TurnId::from("turn:child:0:initial".to_string()))
            .unwrap()
            .status,
        AgentTurnStatus::Cancelling
    );
    assert_eq!(
        snapshot
            .turn(&TurnId::from("turn:child:1:initial".to_string()))
            .unwrap()
            .status,
        AgentTurnStatus::Cancelling
    );
    assert!(
        snapshot
            .session(&family.children[2])
            .unwrap()
            .last_error
            .is_some()
    );
    assert!(!snapshot.subagent_is_active(&family.children[2]));
    assert!(!snapshot.has_pending_delegated_followup(&family.children[2]));
    assert!(snapshot.message_queue(&family.parent).unwrap().paused);
}

#[test]
fn project_stop_settles_durable_children_before_closing_session_owner() {
    let mut family = family(2);
    let pending_turn = {
        let mut saved = family.controller.lock(&family.project).unwrap();
        let mut next = saved.clone();
        next.mark_delegation_start_failed(&family.children[1], "earlier launch failed".into())
            .unwrap();
        let pending = next
            .admit_delegated_followup(
                &family.parent,
                family.parent_guard.as_ref().unwrap().turn_id(),
                &family.children[1],
                "followup:project-stop",
                "Inspect once more",
            )
            .unwrap();
        saved.persist(next).unwrap();
        pending.turn_id
    };
    let before = family.controller.snapshot(&family.project).unwrap();
    assert!(before.subagent_is_active(&family.children[0]));
    assert!(before.has_pending_delegated_followup(&family.children[1]));
    assert!(
        !family
            .controller
            .has_active_turn(family.children[0].as_str())
    );
    assert!(
        !family
            .controller
            .has_active_turn(family.children[1].as_str())
    );

    family
        .controller
        .signal_project_turns(&family.project)
        .unwrap();
    family
        .controller
        .signal_project_session_families(&family.project)
        .unwrap();
    let settled = family.controller.snapshot(&family.project).unwrap();
    assert!(settled.message_queue(&family.parent).unwrap().paused);
    for child in &family.children {
        assert!(!settled.subagent_is_active(child));
        assert!(settled.message_queue(child).unwrap().paused);
        assert!(settled.session(child).unwrap().last_error.is_some());
    }
    assert!(!settled.has_pending_delegated_followup(&family.children[1]));
    let initial_result = format!(
        "delegation-result:subagent:{}:initial",
        family.children[0].as_str()
    );
    let followup_result = format!("delegation-result:{}", pending_turn.as_str());
    let results = settled.delegated_facts_for_target(&family.parent);
    assert!(results.iter().any(|event| event.id == initial_result));
    assert!(results.iter().any(|event| event.id == followup_result));

    let (cancel, _) = mpsc::channel();
    assert!(
        family
            .controller
            .register_turn(
                "late:child".into(),
                family.project.clone(),
                family.children[0].clone(),
                "model".into(),
                None,
                None,
                None,
                TurnId::from(format!("subagent:{}:initial", family.children[0].as_str())),
                "late:fingerprint".into(),
                "late:event".into(),
                cancel,
            )
            .is_err()
    );
    let stopped_child = settled.session(&family.children[0]).unwrap();
    family
        .controller
        .signal_project_session_families(&family.project)
        .unwrap();
    let repeated = family.controller.snapshot(&family.project).unwrap();
    assert_eq!(
        repeated.session(&family.children[0]).unwrap().revision,
        stopped_child.revision
    );
    assert_eq!(
        repeated.session(&family.children[0]).unwrap().last_error,
        stopped_child.last_error
    );
    drop(family.parent_guard.take());
    family.controller.remove(&family.project).unwrap();
    let path = family._directory.path().join("sessions.sqlite3");
    let on_disk = SessionStore::read_project_snapshot(&path, &family.project).unwrap();
    assert!(!on_disk.subagent_is_active(&family.children[0]));
    assert!(!on_disk.has_pending_delegated_followup(&family.children[1]));
    assert!(
        on_disk
            .delegated_facts_for_target(&family.parent)
            .iter()
            .any(|event| event.id == followup_result)
    );

    let reopened = SessionController::new();
    reopened.register(&family.project, path).unwrap();
    let after = reopened.snapshot(&family.project).unwrap();
    assert!(!after.subagent_is_active(&family.children[0]));
    assert!(!after.has_pending_delegated_followup(&family.children[1]));
    assert_eq!(
        after.delegated_facts_for_target(&family.parent),
        on_disk.delegated_facts_for_target(&family.parent)
    );
}

#[test]
fn project_stop_keeps_unsettled_child_claims_when_durable_cancel_fails() {
    let family = family(2);
    let pending_turn = {
        let mut saved = family.controller.lock(&family.project).unwrap();
        let mut next = saved.clone();
        next.mark_delegation_start_failed(&family.children[1], "earlier launch failed".into())
            .unwrap();
        let pending = next
            .admit_delegated_followup(
                &family.parent,
                family.parent_guard.as_ref().unwrap().turn_id(),
                &family.children[1],
                "followup:locked-stop",
                "Inspect once more",
            )
            .unwrap();
        saved.persist(next).unwrap();
        pending.turn_id
    };
    let before = family.controller.snapshot(&family.project).unwrap();
    let before_results = before.delegated_facts_for_target(&family.parent);
    let path = family._directory.path().join("sessions.sqlite3");
    let lock = rusqlite::Connection::open(&path).unwrap();
    lock.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(
        family
            .controller
            .signal_project_session_families(&family.project)
            .is_err()
    );
    let still_open = family.controller.snapshot(&family.project).unwrap();
    assert!(still_open.subagent_is_active(&family.children[0]));
    assert!(still_open.has_pending_delegated_followup(&family.children[1]));
    assert!(!still_open.message_queue(&family.parent).unwrap().paused);
    assert_eq!(
        still_open.delegated_facts_for_target(&family.parent),
        before_results
    );
    lock.execute_batch("ROLLBACK").unwrap();

    let on_disk = SessionStore::read_project_snapshot(&path, &family.project).unwrap();
    assert!(on_disk.subagent_is_active(&family.children[0]));
    assert!(on_disk.has_pending_delegated_followup(&family.children[1]));
    assert_eq!(
        on_disk.delegated_facts_for_target(&family.parent),
        before_results
    );
    assert!(
        !on_disk
            .delegated_facts_for_target(&family.parent)
            .iter()
            .any(|event| event.id == format!("delegation-result:{}", pending_turn.as_str()))
    );

    family
        .controller
        .signal_project_session_families(&family.project)
        .unwrap();
    let settled = family.controller.snapshot(&family.project).unwrap();
    assert!(!settled.subagent_is_active(&family.children[0]));
    assert!(!settled.has_pending_delegated_followup(&family.children[1]));
}

#[test]
fn delayed_exact_stop_does_not_cancel_later_child_turn() {
    let family = family(1);
    let (mut first, _first_cancelled) = child_turn(&family, 0, "first");
    let first_id = first.turn_id().clone();
    finish(&family.controller, &family.project, &mut first);
    drop(first);
    let (_second, second_cancelled) = child_turn(&family, 0, "second");
    family
        .controller
        .cancel_exact_subagent_turn(&family.children[0], &first_id)
        .unwrap();
    assert_eq!(second_cancelled.try_recv(), Err(mpsc::TryRecvError::Empty));
    assert_eq!(
        family
            .controller
            .snapshot(&family.project)
            .unwrap()
            .turn(&TurnId::from("turn:child:0:second".to_string()))
            .unwrap()
            .status,
        AgentTurnStatus::Running
    );
}

#[test]
fn parent_projects_child_permission_but_answer_stays_on_original_session_and_turn() {
    let family = family_with_parent_adapter(1, "claude");
    let (_guard, _cancelled) = child_turn(&family, 0, "initial");
    let (sent, received) = mpsc::channel();
    let _cancel = family
        .controller
        .register_permission_for_test(
            family.children[0].as_str(),
            "turn:child:0:initial",
            serde_json::from_value(json!({
                "toolCall":{"toolCallId":"command", "title":"Run command"},
                "options":[{"optionId":"turn", "name":"Allow for Turn", "kind":"allow_once"}]
            }))
            .unwrap(),
            Box::new(move |answer| {
                sent.send(answer).unwrap();
                Ok(())
            }),
        )
        .unwrap();
    let request = wait_request(&family);
    assert_eq!(request.session_id, family.children[0].as_str());
    assert_eq!(request.turn_id, "turn:child:0:initial");
    assert_eq!(request.source_agent.as_deref(), Some("codex"));
    assert!(
        family
            .controller
            .respond_interaction(
                family.parent.as_str(),
                &request.request_id,
                json!({"outcome":"selected","optionId":"turn"})
            )
            .is_err()
    );
    let recorded = family
        .controller
        .respond_interaction(
            family.children[0].as_str(),
            &request.request_id,
            json!({"outcome":"selected","optionId":"turn"}),
        )
        .unwrap();
    assert_eq!(recorded.content, "权限响应");
    assert_eq!(
        received.recv_timeout(Duration::from_secs(1)).unwrap(),
        agents::AgentPermissionResponse::Selected {
            option_id: "turn".into()
        }
    );
    assert!(
        family
            .controller
            .pending_interaction_for_family(family.parent.as_str(), None)
            .unwrap()
            .is_none()
    );
}

#[test]
fn parent_stop_racing_creation_closes_admission_and_stops_every_accepted_child() {
    for index in 0..12 {
        let family = family(0);
        let controller = Arc::clone(&family.controller);
        let parent = family.parent.clone();
        let source = family.parent_guard.as_ref().unwrap().turn_id().clone();
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let creator_barrier = Arc::clone(&barrier);
        let creator = thread::spawn(move || {
            creator_barrier.wait();
            let mut saved = controller.lock_session(&parent).unwrap();
            let mut next = saved.clone();
            let admission = next.admit_delegated_session(
                &parent,
                &source,
                &format!("race:{index}"),
                "read-only work",
                "codex",
                "model",
                None,
                None,
            );
            if let Ok(child) = admission {
                saved.persist(next).unwrap();
                Some(child.session.id)
            } else {
                None
            }
        });
        barrier.wait();
        family
            .controller
            .cancel_turn(family.parent.as_str())
            .unwrap();
        let child = creator.join().unwrap();
        let snapshot = family.controller.snapshot(&family.project).unwrap();
        assert!(snapshot.message_queue(&family.parent).unwrap().paused);
        if let Some(child) = child {
            assert!(snapshot.message_queue(&child).unwrap().paused);
            assert!(!snapshot.subagent_is_active(&child));
        }
    }
}

#[test]
fn project_stop_racing_creation_closes_admission_and_stops_every_accepted_child() {
    for index in 0..12 {
        let family = family(0);
        let controller = Arc::clone(&family.controller);
        let parent = family.parent.clone();
        let source = family.parent_guard.as_ref().unwrap().turn_id().clone();
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let creator_barrier = Arc::clone(&barrier);
        let creator = thread::spawn(move || {
            creator_barrier.wait();
            let mut saved = controller.lock_session(&parent).unwrap();
            let mut next = saved.clone();
            let admission = next.admit_delegated_session(
                &parent,
                &source,
                &format!("race:{index}"),
                "read-only work",
                "codex",
                "model",
                None,
                None,
            );
            if let Ok(child) = admission {
                saved.persist(next).unwrap();
                Some(child.session.id)
            } else {
                None
            }
        });
        barrier.wait();
        family
            .controller
            .signal_project_session_families(&family.project)
            .unwrap();
        let child = creator.join().unwrap();
        let snapshot = family.controller.snapshot(&family.project).unwrap();
        assert!(snapshot.message_queue(&family.parent).unwrap().paused);
        if let Some(child) = child {
            assert!(snapshot.message_queue(&child).unwrap().paused);
            assert!(!snapshot.subagent_is_active(&child));
        }
    }
}

#[test]
fn child_interactions_have_no_independent_human_control_entry() {
    let family = family(1);
    assert!(
        family
            .controller
            .pending_interaction_for_family(family.children[0].as_str(), None)
            .is_err()
    );
    assert!(
        family
            .controller
            .pending_interaction_for_family(family.parent.as_str(), None)
            .unwrap()
            .is_none()
    );
}

#[test]
fn failed_initial_then_finished_followup_rejects_late_initial_after_reopen() {
    let mut family = family(1);
    let child = family.children[0].clone();
    let followup = {
        let mut saved = family.controller.lock(&family.project).unwrap();
        let mut next = saved.clone();
        next.mark_delegation_start_failed(&child, "initial failed".into())
            .unwrap();
        let followup = next
            .admit_delegated_followup(
                &family.parent,
                family.parent_guard.as_ref().unwrap().turn_id(),
                &child,
                "explicit",
                "retry",
            )
            .unwrap();
        saved.persist(next).unwrap();
        followup.turn_id
    };
    let (cancel, _) = mpsc::channel();
    let mut guard = family
        .controller
        .register_turn(
            "followup".into(),
            family.project.clone(),
            child.clone(),
            "model".into(),
            None,
            None,
            None,
            followup,
            "followup".into(),
            "followup-event".into(),
            cancel,
        )
        .unwrap();
    guard.mark_running().unwrap();
    finish(&family.controller, &family.project, &mut guard);
    drop(guard);
    drop(family.parent_guard.take());
    family.controller.remove(&family.project).unwrap();
    let reopened = Arc::new(SessionController::new());
    reopened
        .register(
            &family.project,
            family._directory.path().join("sessions.sqlite3"),
        )
        .unwrap();
    let (cancel, _) = mpsc::channel();
    assert!(
        reopened
            .register_turn(
                "late-initial".into(),
                family.project.clone(),
                child.clone(),
                "model".into(),
                None,
                None,
                None,
                sdable_core::session::initial_delegated_turn_id(&child),
                "initial".into(),
                "initial-event".into(),
                cancel
            )
            .is_err()
    );
}

#[test]
fn repeated_exact_initial_stop_preserves_child_queue_and_result() {
    let family = family(1);
    let child = &family.children[0];
    let initial = sdable_core::session::initial_delegated_turn_id(child);
    family
        .controller
        .cancel_exact_subagent_turn(child, &initial)
        .unwrap();
    let before = family.controller.snapshot(&family.project).unwrap();
    family
        .controller
        .cancel_exact_subagent_turn(child, &initial)
        .unwrap();
    let after = family.controller.snapshot(&family.project).unwrap();
    assert_eq!(before.session(child), after.session(child));
    assert_eq!(
        before.message_queue(child).unwrap(),
        after.message_queue(child).unwrap()
    );
    assert_eq!(
        before.delegated_facts_for_target(&family.parent),
        after.delegated_facts_for_target(&family.parent)
    );
}

#[test]
fn project_stop_preserves_finished_child_queue_while_stopping_pending_sibling() {
    let family = family(2);
    let (mut completed, _) = child_turn(&family, 1, "historic");
    finish(&family.controller, &family.project, &mut completed);
    drop(completed);
    {
        let mut saved = family.controller.lock(&family.project).unwrap();
        let mut next = saved.clone();
        next.pause_message_queue(&family.children[1], Some("historical queue error".into()));
        saved.persist(next).unwrap();
    }
    let permit = family
        .controller
        .begin_session_use(family.children[1].as_str())
        .unwrap();
    assert!(
        family
            .controller
            .project_stop_sessions(&family.project)
            .unwrap()
            .iter()
            .any(|session| session.id == family.children[1])
    );
    drop(permit);
    assert!(
        !family
            .controller
            .project_stop_sessions(&family.project)
            .unwrap()
            .iter()
            .any(|session| session.id == family.children[1])
    );
    let before = family.controller.snapshot(&family.project).unwrap();
    family
        .controller
        .signal_project_session_families(&family.project)
        .unwrap();
    let after = family.controller.snapshot(&family.project).unwrap();
    assert!(!after.subagent_is_active(&family.children[0]));
    assert_eq!(
        after.session(&family.children[1]),
        before.session(&family.children[1])
    );
    assert_eq!(
        after.message_queue(&family.children[1]).unwrap(),
        before.message_queue(&family.children[1]).unwrap()
    );
}

#[path = "delegation_controller_stop_tests.rs"]
mod stop_tests;
