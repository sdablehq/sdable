#![cfg(test)]

use super::*;
use sdable_core::session::{AgentTurnStatus, QueuePauseReason, QueuedMessageInput, SessionSpace};

fn fixture() -> (
    tempfile::TempDir,
    Arc<SessionController>,
    ProjectId,
    SessionId,
    TurnId,
) {
    let project = ProjectId::from("project:first".to_owned());
    let turn = TurnId::from("turn:first".to_owned());
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            SessionSpace::Settings,
            "claude".into(),
            format!("{}:open", turn.as_str()),
        )
        .unwrap()
        .id;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, path).unwrap();
    (directory, controller, project, session, turn)
}

#[test]
fn stop_before_command_requests_retry_and_pending_stop_expires_with_last_owner() {
    let (_directory, controller, project, _, _) = fixture();
    let turn = TurnId::from("turn:early".to_owned());
    assert!(
        !controller
            .cancel_first_message(&project, turn.as_str(), &turn)
            .unwrap()
    );
    let first = controller.begin_first_message(project.clone(), turn.clone());
    let second = controller.begin_first_message(project.clone(), turn.clone());
    assert!(
        controller
            .cancel_first_message(&project, turn.as_str(), &turn)
            .unwrap()
    );
    drop(first);
    assert!(controller.first_message_stopped(&project, &turn));
    assert!(!controller.first_message_stopped(&project, &TurnId::from("turn:other".to_owned())));
    drop(second);
    assert!(!controller.first_message_stopped(&project, &turn));
}

#[test]
fn stop_by_alias_suspends_first_message_before_or_after_claim_and_survives_restart() {
    for (claim, handoff) in [(false, false), (true, false), (true, true)] {
        let (directory, controller, project, session, turn) = fixture();
        controller
            .with_family_owned(&session, |store| {
                let mut next = store.clone();
                next.enqueue_message(
                    &session,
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
                )?;
                if claim {
                    next.claim_queued_message(&session)?.unwrap();
                }
                store.persist(next)
            })
            .unwrap();
        let _starting = controller.begin_session_use(session.as_str()).unwrap();
        assert!(
            controller
                .cancel_first_message(&project, "other", &turn)
                .is_err()
        );
        if handoff {
            controller.cancel_turn(session.as_str()).unwrap();
        } else {
            assert!(
                controller
                    .cancel_first_message(&project, turn.as_str(), &turn)
                    .unwrap()
            );
        }
        assert!(
            controller
                .register_turn(
                    session.as_str().into(),
                    project.clone(),
                    session.clone(),
                    "model".into(),
                    None,
                    None,
                    None,
                    turn.clone(),
                    "input".into(),
                    "assistant:turn:first".into(),
                    mpsc::channel().0,
                )
                .is_err()
        );
        let mut store =
            SessionStore::load_project(&directory.path().join("sessions.sqlite3"), &project)
                .unwrap();
        assert_eq!(
            store.queued_message(&session, &turn).unwrap().state,
            QueueMessageState::Suspended
        );
        assert_eq!(
            store.message_queue(&session).unwrap().pause_reason,
            Some(QueuePauseReason::Interrupted)
        );
        assert!(store.claim_queued_message(&session).unwrap().is_none());
        assert!(store.turn(&turn).is_none());
    }
}

#[test]
fn precise_stop_interrupts_preset_before_dispatch_and_leaves_later_turn_alone() {
    for before_registration in [false, true] {
        let (_directory, controller, project, session, turn) = fixture();
        let _request = controller.begin_first_message(project.clone(), turn.clone());
        let register = |id: &TurnId| {
            let (cancel, receiver) = mpsc::channel();
            let guard = controller
                .register_turn(
                    id.as_str().into(),
                    project.clone(),
                    session.clone(),
                    "model".into(),
                    None,
                    None,
                    None,
                    id.clone(),
                    "input".into(),
                    format!("assistant:{}", id.as_str()),
                    cancel,
                )
                .unwrap();
            (guard, receiver)
        };
        if before_registration {
            assert!(
                controller
                    .cancel_first_message(&project, turn.as_str(), &turn)
                    .unwrap()
            );
        }
        let (mut guard, receiver) = register(&turn);
        if !before_registration {
            assert!(
                controller
                    .cancel_first_message(&project, session.as_str(), &turn)
                    .unwrap()
            );
            assert!(receiver.try_recv().is_ok());
        }
        assert_eq!(
            guard
                .start_or_interrupt("assistant:turn:first")
                .unwrap()
                .unwrap()
                .status,
            AgentTurnStatus::Interrupted
        );
        drop(guard);
        let (_later, receiver) = register(&TurnId::from("turn:later".to_owned()));
        assert!(
            controller
                .cancel_first_message(&project, turn.as_str(), &turn)
                .unwrap()
        );
        assert!(matches!(
            receiver.try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));
    }
}
