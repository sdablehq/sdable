#![cfg(test)]
use super::*;
use crate::commands::candidate_gate::read_tests::Fixture;
use sdable_core::session::{
    AgentTurnStatus, InteractionKind, InteractionResult, QueueMessageState, QueuedMessageInput,
    SessionAnchorKind, TurnId,
};
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};

#[derive(Clone, Copy)]
enum Consumer {
    Queue,
    Human,
}
fn read(
    consumer: Consumer,
    sessions: &agent_runtime::SessionController,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<serde_json::Value, ErrorInput> {
    match consumer {
        Consumer::Queue => {
            let bounded = sessions.read_scope(
                project,
                &sdable_core::session::SessionReadScope::Change(change.clone()),
            )?;
            Ok(serde_json::json!(has_queued_session_work(
                &bounded, project, change
            )?))
        }
        Consumer::Human => Ok(serde_json::json!(
            sessions.has_committed_human_gate(project, change)
        )),
    }
}
fn concurrent_read(consumer: Consumer) {
    let fixture = Fixture::new();
    {
        let mut guard = fixture.sessions.lock(&fixture.project).unwrap();
        let mut next = guard.clone();
        next.submit_interaction(
            "original",
            &fixture.session,
            None,
            InteractionKind::Questions,
            serde_json::json!({}),
            false,
        )
        .unwrap();
        next.process_interaction(
            "original",
            0,
            InteractionResult::Answered {
                response: serde_json::json!({"answer":"saved"}),
            },
        )
        .unwrap();
        guard.persist(next).unwrap();
    }
    let before = read(
        consumer,
        &fixture.sessions,
        &fixture.project,
        &fixture.change,
    )
    .unwrap();
    let controller = fixture.controller.clone();
    let project = fixture.project.clone();
    let change = fixture.change.clone();
    let session = fixture.session.clone();
    let sessions = fixture.sessions.clone();
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let active = std::thread::spawn(move || {
        let mut owner = sessions.lock(&project).unwrap();
        let (_, next) = controller
            .authority
            .write_owned(&project, |authority| {
                authority.update_change_with_sessions(&project, &change, &[], &owner, |_, next| {
                    next.enqueue_message(
                        &session,
                        "queued-turn".to_owned().into(),
                        QueuedMessageInput {
                            image_offsets: Vec::new(),
                            intent_snapshot: None,
                            model: "model".into(),
                            reasoning_effort: None,
                            service_tier: None,
                            content: "pending".into(),
                            images: vec![],
                            output_locale: "zh-CN".into(),
                            permission_mode: "requestApproval".into(),
                        },
                    )?;
                    next.submit_interaction(
                        "human",
                        &session,
                        None,
                        InteractionKind::Questions,
                        serde_json::json!({}),
                        true,
                    )
                    .map_err(ErrorInput::source)?;
                    entered_tx.send(()).unwrap();
                    release_rx.recv_timeout(Duration::from_secs(15)).unwrap();
                    Ok(())
                })
            })
            .unwrap();
        owner.adopt_committed(next).unwrap();
    });
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let sessions = fixture.sessions.clone();
    let project = fixture.project.clone();
    let (waiting_tx, waiting_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    let waiting = std::thread::spawn(move || {
        waiting_tx.send(()).unwrap();
        let mut guard = sessions.lock(&project).unwrap();
        let mut next = guard.clone();
        next.open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "agent".into(),
            "waiting".into(),
        )
        .unwrap();
        guard.persist(next).unwrap();
        done_tx.send(()).unwrap();
    });
    waiting_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(done_rx.recv_timeout(Duration::from_millis(50)).is_err());
    let sessions = Arc::clone(&fixture.sessions);
    let project = fixture.project.clone();
    let change = fixture.change.clone();
    let (observed_tx, observed_rx) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        observed_tx
            .send(read(consumer, &sessions, &project, &change))
            .unwrap();
    });
    let observed = observed_rx.recv_timeout(Duration::from_secs(2));
    let writer_still_waits = done_rx.try_recv().is_err();
    release_tx.send(()).unwrap();
    active.join().unwrap();
    waiting.join().unwrap();
    reader.join().unwrap();
    assert!(
        writer_still_waits,
        "read precedes release of active transaction and waiting writer"
    );
    assert_eq!(
        observed.expect("consumer must bypass writer").unwrap(),
        before
    );
    let after = read(
        consumer,
        &fixture.sessions,
        &fixture.project,
        &fixture.change,
    )
    .unwrap();
    assert_ne!(after, before, "next read must observe the committed facts");
}
#[test]
fn queued_work_consumer_reads_old_facts_before_writers_release() {
    concurrent_read(Consumer::Queue);
}
#[test]
fn human_wait_consumer_reads_old_facts_before_writers_release() {
    concurrent_read(Consumer::Human);
}
#[test]
fn driver_consumers_preserve_missing_scope_and_closed_project_results() {
    let fixture = Fixture::new();
    let absent = sdable_core::authority::ChangeId::from("absent".to_owned());
    let bounded = fixture
        .sessions
        .read_scope(
            &fixture.project,
            &sdable_core::session::SessionReadScope::Change(absent.clone()),
        )
        .unwrap();
    assert!(!has_queued_session_work(&bounded, &fixture.project, &absent).unwrap());
    assert!(
        !fixture
            .sessions
            .has_committed_human_gate(&fixture.project, &absent)
    );
    fixture.sessions.remove(&fixture.project).unwrap();
    assert!(
        read(
            Consumer::Queue,
            &fixture.sessions,
            &fixture.project,
            &fixture.change
        )
        .is_err()
    );
}

#[test]
fn orchestration_lifecycle_observation_does_not_wait_for_the_project_writer() {
    let fixture = Fixture::new();
    let controller = Arc::clone(&fixture.controller);
    let project = fixture.project.clone();
    let change = fixture.change.clone();
    let observed = fixture.while_writers_wait(move || {
        controller
            .authority
            .read_owned(&project, |repository| {
                repository.observe_change_lifecycle(&project, &change)
            })
            .unwrap()
            .stage
    });
    assert_eq!(observed, sdable_core::authority::Stage::Draft);
}

#[test]
fn change_detail_does_not_load_independent_session_roster() {
    let fixture = Fixture::new();
    let other = fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repository| {
            repository
                .create_change(
                    &fixture.project,
                    sdable_core::authority::CommandId::from("other".to_owned()),
                    sdable_core::authority::CreateChangeInput {
                        title: "Other".into(),
                        description: "other".into(),
                        ..Default::default()
                    },
                )
                .map_err(ErrorInput::from)
        })
        .unwrap();
    {
        let mut guard = fixture.sessions.lock(&fixture.project).unwrap();
        let mut next = guard.clone();
        next.open_change_session(
            &fixture.project,
            other.id.clone(),
            vec![],
            other.stage,
            None,
            "codex".into(),
            "other-open".into(),
        )
        .unwrap();
        guard.persist(next).unwrap();
    }

    let (read, diagnostics) = sdable_core::session::observe_read_diagnostics(|| {
        fixture.controller.change_detail_ordered(
            crate::commands::work_round::CoordinatorRead::from_test_sessions(&fixture.sessions),
            &fixture.project,
            &fixture.change,
            &std::sync::atomic::AtomicU64::default(),
        )
    });
    let (runtime, ..) = read.unwrap();
    assert!(
        diagnostics.is_empty(),
        "Change detail must not load a Session Store"
    );
    assert!(
        runtime.sessions.is_empty(),
        "ordinary Session identities are not detail facts"
    );
}

fn explicit_input() -> QueuedMessageInput {
    QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "fixture".into(),
        reasoning_effort: None,
        service_tier: None,
        content: "显式人工输入".into(),
        images: vec![],
        output_locale: "zh-CN".into(),
        permission_mode: "requestApproval".into(),
    }
}

fn queue_state(fixture: &Fixture) -> (bool, Vec<(TurnId, QueueMessageState, u64)>) {
    let stored = fixture
        .sessions
        .read_scope(
            &fixture.project,
            &sdable_core::session::SessionReadScope::Change(fixture.change.clone()),
        )
        .unwrap();
    let queue = stored.message_queue(&fixture.session).unwrap();
    (
        queue.paused,
        queue
            .messages
            .iter()
            .map(|message| (message.turn_id.clone(), message.state, message.revision))
            .collect(),
    )
}

#[test]
fn suspended_and_paused_queue_block_auto_advance_explicit_input_gate() {
    let fixture = Fixture::new();
    assert!(
        !has_pending_explicit_input(&fixture.sessions, &fixture.project, &fixture.change).unwrap()
    );
    let queued = TurnId::from("explicit-input".to_owned());
    {
        let mut guard = fixture.sessions.lock(&fixture.project).unwrap();
        let mut next = guard.clone();
        let turn = crate::commands::definition_recovery::test_support::human_turn(
            &mut next,
            &fixture.session,
            "explicit-turn",
            SessionAnchorKind::UserMessage,
        );
        next.enqueue_message(&fixture.session, queued.clone(), explicit_input())
            .unwrap();
        next.mark_turn_cancelling(&turn.id).unwrap();
        next.finish_turn(&turn.id, AgentTurnStatus::Interrupted, None, None, 30)
            .unwrap();
        guard.persist(next).unwrap();
    }
    let (paused, messages) = queue_state(&fixture);
    assert!(paused, "Stop pauses the queue");
    assert!(
        messages
            .iter()
            .any(|(turn, state, _)| turn == &queued && state == &QueueMessageState::Suspended),
        "Stop retains the unadmitted message"
    );
    assert!(
        has_pending_explicit_input(&fixture.sessions, &fixture.project, &fixture.change).unwrap(),
        "a suspended message retained by Stop must win over auto-advance"
    );
    {
        let mut guard = fixture.sessions.lock(&fixture.project).unwrap();
        let mut next = guard.clone();
        next.resume_message_queue(&fixture.session).unwrap();
        guard.persist(next).unwrap();
    }
    let (paused, messages) = queue_state(&fixture);
    assert!(!paused);
    assert_eq!(messages[0].1, QueueMessageState::Pending);
    assert!(
        has_pending_explicit_input(&fixture.sessions, &fixture.project, &fixture.change).unwrap()
    );
    {
        let mut guard = fixture.sessions.lock(&fixture.project).unwrap();
        let mut next = guard.clone();
        next.revise_queued_message(&fixture.session, &queued, messages[0].2, None)
            .unwrap();
        guard.persist(next).unwrap();
    }
    assert!(
        !has_pending_explicit_input(&fixture.sessions, &fixture.project, &fixture.change).unwrap()
    );
    {
        let mut guard = fixture.sessions.lock(&fixture.project).unwrap();
        let mut next = guard.clone();
        let turn = crate::commands::definition_recovery::test_support::human_turn(
            &mut next,
            &fixture.session,
            "paused-turn",
            SessionAnchorKind::UserMessage,
        );
        next.mark_turn_cancelling(&turn.id).unwrap();
        next.finish_turn(&turn.id, AgentTurnStatus::Interrupted, None, None, 40)
            .unwrap();
        guard.persist(next).unwrap();
    }
    let (paused, messages) = queue_state(&fixture);
    assert!(paused);
    assert!(
        messages
            .iter()
            .all(|(_, state, _)| *state == QueueMessageState::Removed),
        "the removed message stays as terminal history, not pending input"
    );
    assert!(
        has_pending_explicit_input(&fixture.sessions, &fixture.project, &fixture.change).unwrap(),
        "a paused queue must not be treated as idle"
    );
}
