#![cfg(test)]
use super::*;
use crate::control_plane::exit::action_interrupts_exit;

fn request_id(exit: &ExitCoordinator) -> String {
    exit.request().unwrap().unwrap().request_id
}

#[test]
fn authorized_exit_closes_admission_before_owner_cleanup() {
    let exit = ExitCoordinator::default();
    assert_eq!(exit.review_exit().unwrap().1, ExitDecision::Cleanup);
    assert_eq!(exit.phase().unwrap(), Some(AppExitPhase::StoppingWork));
    assert!(exit.admit(|| Ok(())).is_err());
    assert!(!exit.cancel("stale"));
}

#[test]
fn active_exit_requires_confirmation_before_cleanup() {
    assert_eq!(
        serde_json::to_value(AppExitPhase::DisconnectingAgents).unwrap(),
        "disconnectingAgents"
    );
    let idle = ExitCoordinator::default();
    assert_eq!(idle.review_exit().unwrap().1, ExitDecision::Cleanup);
    assert_eq!(idle.phase().unwrap(), Some(AppExitPhase::StoppingWork));
    idle.set_phase(&request_id(&idle), AppExitPhase::DisconnectingAgents)
        .unwrap();
    assert_eq!(
        idle.phase().unwrap(),
        Some(AppExitPhase::DisconnectingAgents)
    );
    idle.set_phase(&request_id(&idle), AppExitPhase::Finishing)
        .unwrap();
    assert_eq!(idle.phase().unwrap(), Some(AppExitPhase::Finishing));
    assert_eq!(idle.review_exit().unwrap().1, ExitDecision::Pending);
    assert!(idle.admit(|| Ok(())).is_err());
    assert!(idle.allow_once(&request_id(&idle)));
    assert_eq!(idle.phase().unwrap(), None);
    assert!(
        idle.set_phase("stale", AppExitPhase::DisconnectingAgents)
            .is_err()
    );
    assert_eq!(idle.review_exit().unwrap().1, ExitDecision::Allow);

    let active = ExitCoordinator::default();
    let id = active.begin_exit_review().unwrap().0.unwrap().request_id;
    let mut work = AppExitRequest::empty(AppExitPhase::StoppingWork);
    work.agent_turn_count = 1;
    assert_eq!(
        active.update_review(&id, work).unwrap(),
        Some(ExitDecision::Pending)
    );
    assert_eq!(active.begin_exit_review().unwrap().1, ExitDecision::Pending);
    assert!(active.authorize_force_quit(&id).is_err());
    assert!(!active.confirm_interrupt("stale").unwrap());
    assert!(active.confirm_interrupt(&id).unwrap());
    assert_eq!(active.phase().unwrap(), Some(AppExitPhase::StoppingWork));
}

#[test]
fn a_waiting_input_receipt_does_not_interrupt_exit() {
    use sdable_core::action::{ActionKey, ActionStatus};

    assert!(action_interrupts_exit(
        ActionKey::ApproveAndRun,
        ActionStatus::Active
    ));
    assert!(!action_interrupts_exit(
        ActionKey::AgentTurn,
        ActionStatus::Active
    ));
    assert!(!action_interrupts_exit(
        ActionKey::DefineChange,
        ActionStatus::Active
    ));
    for status in [
        ActionStatus::NeedsInput,
        ActionStatus::Completed,
        ActionStatus::Failed,
        ActionStatus::Cancelled,
    ] {
        assert!(!action_interrupts_exit(ActionKey::ApproveAndRun, status));
    }
}

#[test]
fn update_fence_rejects_starts_and_exit_cancel_cannot_release_it() {
    let coordinator = ExitCoordinator::default();
    let mut admitted = 0;
    coordinator
        .admit(|| {
            admitted += 1;
            Ok(())
        })
        .unwrap();
    coordinator.begin_update().unwrap();
    assert!(
        coordinator
            .admit(|| {
                admitted += 1;
                Ok(())
            })
            .is_err()
    );
    coordinator.cancel("stale");
    assert!(coordinator.admit(|| Ok(())).is_err());
    coordinator.finish_update();
    coordinator
        .admit(|| {
            admitted += 1;
            Ok(())
        })
        .unwrap();
    assert_eq!(admitted, 2);
}

#[test]
fn update_waits_for_atomic_admission_registration() {
    let coordinator = std::sync::Arc::new(ExitCoordinator::default());
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let other = coordinator.clone();
    let worker = std::thread::spawn(move || {
        other.admit(|| {
            entered_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            Ok(())
        })
    });
    entered_rx.recv().unwrap();
    assert!(coordinator.state.try_lock().is_err());
    release_tx.send(()).unwrap();
    worker.join().unwrap().unwrap();
    coordinator.begin_update().unwrap();
    assert!(coordinator.admit(|| Ok(())).is_err());
}

#[test]
fn existing_discussion_and_change_turn_registration_obeys_update_fence() {
    use sdable_core::{
        ProjectId,
        authority::{ChangeId, Stage},
        session::{SessionSpace, SessionStore, TurnId},
    };
    for change_bound in [false, true] {
        let project = ProjectId::from("project:update-race".to_string());
        let mut store = SessionStore::default();
        let session = if change_bound {
            store
                .open_change_session(
                    &project,
                    ChangeId::from("change:update-race".to_string()),
                    vec![],
                    Stage::Running,
                    None,
                    "codex".into(),
                    "open".into(),
                )
                .unwrap()
        } else {
            store
                .open_global_session(
                    &project,
                    SessionSpace::Changes,
                    "codex".into(),
                    "open".into(),
                )
                .unwrap()
        };
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("sessions.sqlite3");
        SessionStore::create_project_database(&path, &project, &store).unwrap();
        let controller = std::sync::Arc::new(crate::agent_runtime::SessionController::new());
        controller.register(&project, path).unwrap();
        let coordinator = std::sync::Arc::new(ExitCoordinator::default());
        let register = {
            let controller = controller.clone();
            let session = session.clone();
            move |id: &str| {
                let (cancel, _) = std::sync::mpsc::channel();
                controller.register_turn(
                    id.into(),
                    project.clone(),
                    session.id.clone(),
                    "model".into(),
                    None,
                    None,
                    None,
                    TurnId::from(id.to_string()),
                    id.into(),
                    format!("assistant:{id}"),
                    cancel,
                )
            }
        };
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let other = coordinator.clone();
        let worker = std::thread::spawn(move || {
            other.admit(|| {
                entered_tx.send(()).unwrap();
                release_rx.recv().unwrap();
                register("turn:before")
            })
        });
        entered_rx.recv().unwrap();
        assert!(coordinator.state.try_lock().is_err());
        release_tx.send(()).unwrap();
        let guard = worker.join().unwrap().unwrap();
        coordinator.begin_update().unwrap();
        assert_eq!(controller.active_turn_count(), 1);
        let before =
            serde_json::to_vec(&controller.snapshot(&session.project_id).unwrap()).unwrap();
        let (cancel, _) = std::sync::mpsc::channel();
        assert!(
            coordinator
                .admit(|| controller.register_turn(
                    "turn:after".into(),
                    session.project_id.clone(),
                    session.id.clone(),
                    "model".into(),
                    None,
                    None,
                    None,
                    TurnId::from("turn:after".to_string()),
                    "after".into(),
                    "assistant:after".into(),
                    cancel
                ))
                .is_err()
        );
        assert_eq!(
            before,
            serde_json::to_vec(&controller.snapshot(&session.project_id).unwrap()).unwrap()
        );
        assert_eq!(controller.active_turn_count(), 1);
        drop(guard);
        coordinator.finish_update();
        assert!(coordinator.admit(|| Ok(())).is_ok());
    }
}

#[test]
fn cancelling_returns_to_idle() {
    let coordinator = ExitCoordinator::default();
    assert_eq!(coordinator.review_exit().unwrap().1, ExitDecision::Cleanup);
    assert!(coordinator.admit(|| Ok(())).is_err());
    coordinator
        .await_decision(
            &request_id(&coordinator),
            AppExitRequest::empty(AppExitPhase::AwaitingDecision),
            vec!["process still running".into()],
        )
        .unwrap();
    assert!(coordinator.cancel(&request_id(&coordinator)));
    assert!(coordinator.admit(|| Ok(())).is_ok());
    assert_eq!(coordinator.review_exit().unwrap().1, ExitDecision::Cleanup);
}

#[test]
fn force_quit_requires_a_normal_cleanup_attempt() {
    let coordinator = ExitCoordinator::default();
    assert_eq!(coordinator.phase().unwrap(), None);
    assert!(coordinator.authorize_force_quit("stale").is_err());
    assert_eq!(coordinator.review_exit().unwrap().1, ExitDecision::Cleanup);
    assert!(
        coordinator
            .authorize_force_quit(&request_id(&coordinator))
            .is_err()
    );
    coordinator
        .await_decision(
            &request_id(&coordinator),
            AppExitRequest::empty(AppExitPhase::AwaitingDecision),
            vec!["Preview still closing".into()],
        )
        .unwrap();
    coordinator
        .authorize_force_quit(&request_id(&coordinator))
        .unwrap();
    assert_eq!(coordinator.phase().unwrap(), Some(AppExitPhase::Forcing));
    assert!(
        coordinator
            .authorize_force_quit(&request_id(&coordinator))
            .is_err()
    );
    assert!(coordinator.allow_once(&request_id(&coordinator)));
    assert_eq!(coordinator.review_exit().unwrap().1, ExitDecision::Allow);
    assert_eq!(coordinator.review_exit().unwrap().1, ExitDecision::Cleanup);
    coordinator
        .fail_with_report(&["cleanup failed".into()], &[], &[])
        .unwrap();
    coordinator
        .authorize_force_quit(&request_id(&coordinator))
        .unwrap();
    assert_eq!(coordinator.phase().unwrap(), Some(AppExitPhase::Forcing));
}

#[test]
fn first_failure_retains_reason_and_repeated_quit_does_not_rescan() {
    let exit = ExitCoordinator::default();
    let failure = "Business inventory could not be read";
    assert_eq!(exit.review_exit().unwrap().1, ExitDecision::Cleanup);
    exit.fail_with_report(&[failure.into()], &[], &[]).unwrap();
    let request = exit.request().unwrap().unwrap();
    assert_eq!(request.phase, AppExitPhase::Failed);
    assert_eq!(request.failures, [failure]);
    let (repeated, decision) = exit.review_exit().unwrap();
    assert_eq!(decision, ExitDecision::Pending);
    assert_eq!(repeated.unwrap().failures, [failure]);
    assert!(exit.cancel(&request_id(&exit)));
    assert!(exit.request().unwrap().is_none());
    assert!(exit.admit(|| Ok(())).is_ok());
}

#[test]
fn cleanup_failure_survives_retry_and_a_new_pending_result() {
    let exit = ExitCoordinator::default();
    assert_eq!(exit.review_exit().unwrap().1, ExitDecision::Cleanup);
    exit.set_phase(&request_id(&exit), AppExitPhase::DisconnectingAgents)
        .unwrap();
    exit.fail_with_report(&["ACP connection did not exit".into()], &[], &[]).unwrap();
    assert_eq!(
        exit.request().unwrap().unwrap().failures,
        ["ACP connection did not exit"]
    );
    exit.retry(&request_id(&exit)).unwrap();
    exit.set_phase(&request_id(&exit), AppExitPhase::StoppingWork)
        .unwrap();
    assert_eq!(
        exit.request().unwrap().unwrap().failures,
        ["ACP connection did not exit"]
    );
    let mut current = AppExitRequest::empty(AppExitPhase::AwaitingDecision);
    current.process_count = 1;
    current.scope_identity = "remaining resource".into();
    exit.await_decision(
        &request_id(&exit),
        current,
        vec!["remaining resource".into()],
    )
    .unwrap();
    let request = exit.request().unwrap().unwrap();
    assert_eq!(request.process_count, 1);
    assert_eq!(request.phase, AppExitPhase::AwaitingDecision);
    assert_eq!(request.failures, ["ACP connection did not exit"]);
    assert_eq!(request.notices, ["remaining resource"]);
    assert!(exit.request().unwrap().is_some());
    assert_eq!(exit.review_exit().unwrap().1, ExitDecision::Pending);
    assert!(exit.cancel(&request_id(&exit)));
    assert!(exit.admit(|| Ok(())).is_ok());
    assert_eq!(exit.review_exit().unwrap().1, ExitDecision::Cleanup);
    assert!(exit.allow_once(&request_id(&exit)));
    assert_eq!(exit.review_exit().unwrap().1, ExitDecision::Allow);
    assert!(exit.request().unwrap().is_none());
    assert!(!exit.take_exit_permission());
}

#[test]
fn preparation_wait_is_visible_and_drains_into_the_same_business_review() {
    let exit = ExitCoordinator::default();
    assert!(exit.begin_preparation_wait().unwrap());
    assert_eq!(
        exit.request().unwrap().unwrap().phase,
        AppExitPhase::WaitingForPreparation
    );
    assert!(!exit.begin_preparation_wait().unwrap());
    assert!(!exit.cancel(&request_id(&exit)));
    assert!(exit.admit(|| Ok(())).is_err());
    assert!(exit.resume_after_preparation(&request_id(&exit)).unwrap());
    assert_eq!(exit.review_exit().unwrap().1, ExitDecision::Cleanup);
    assert_eq!(
        exit.request().unwrap().unwrap().phase,
        AppExitPhase::StoppingWork
    );
}

#[test]
fn preparation_timeout_is_pending_and_can_continue_without_a_new_exit_request() {
    let exit = ExitCoordinator::default();
    assert!(exit.begin_preparation_wait().unwrap());
    exit.await_decision(
        &request_id(&exit),
        AppExitRequest::empty(AppExitPhase::AwaitingDecision),
        vec!["Storage preparation is still running".into()],
    )
    .unwrap();
    assert!(!exit.begin_preparation_wait().unwrap());
    assert_eq!(exit.review_exit().unwrap().1, ExitDecision::Pending);
    assert_eq!(
        exit.request().unwrap().unwrap().phase,
        AppExitPhase::AwaitingDecision
    );
    exit.retry(&request_id(&exit)).unwrap();
    assert!(exit.begin_preparation_wait().unwrap());
    assert!(exit.request().unwrap().unwrap().notices.is_empty());
    assert_eq!(exit.review_exit().unwrap().1, ExitDecision::Cleanup);
    assert!(exit.allow_once(&request_id(&exit)));
    assert!(exit.take_exit_permission());
    assert!(!exit.take_exit_permission());
}

#[test]
fn update_ownership_cannot_be_taken_by_a_preparation_exit() {
    let exit = ExitCoordinator::default();
    let update = exit.begin_update().unwrap();
    assert!(!exit.begin_preparation_wait().unwrap());
    let request = exit.request().unwrap().unwrap();
    assert_eq!(request.request_id, update.request_id);
    assert_eq!(request.close_intent, AppCloseIntent::Update);
    assert_eq!(request.close_stage, AppCloseStage::Quiescing);
    assert_eq!(exit.review_exit().unwrap().1, ExitDecision::Pending);
    assert!(exit.finish_update());
    assert!(exit.begin_preparation_wait().unwrap());
}

#[test]
fn repeated_exit_reuses_the_same_normal_cleanup_and_pending_notice() {
    let exit = ExitCoordinator::default();
    assert_eq!(exit.review_exit().unwrap().1, ExitDecision::Cleanup);
    assert_eq!(exit.review_exit().unwrap().1, ExitDecision::Pending);
    exit.await_decision(
        &request_id(&exit),
        AppExitRequest::empty(AppExitPhase::AwaitingDecision),
        vec!["Preview still closing".into()],
    )
    .unwrap();
    assert_eq!(exit.review_exit().unwrap().1, ExitDecision::Pending);
    assert_eq!(
        exit.request().unwrap().unwrap().notices,
        ["Preview still closing"]
    );
    exit.retry(&request_id(&exit)).unwrap();
    assert_eq!(
        exit.request().unwrap().unwrap().phase,
        AppExitPhase::StoppingWork
    );
}

#[test]
fn recorded_failure_reuses_one_occurrence_for_state_lookup_and_command_projection() {
    use sdable_core::{error::ErrorScope, session_context::OutputLocale};
    let exit = ExitCoordinator::default();
    assert_eq!(exit.review_exit().unwrap().1, ExitDecision::Cleanup);
    let returned = crate::response::transport_error(
        ErrorScope::named("resolve_app_exit"),
        ErrorInput::from("ownership unavailable"),
    );
    let response = crate::response::AppResponse::failure(OutputLocale::EnUs, returned.clone());
    exit.fail_with_report(&[returned.to_string()], &[response.clone()], &[])
        .unwrap();
    let recorded = exit.request().unwrap().unwrap().diagnostics;
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].completed().data, response.completed().data);
    assert!(response.completed().data["errorId"].as_str().is_some());
    let repeated = exit.review_exit().unwrap().0.unwrap();
    assert_eq!(
        repeated.diagnostics[0].completed().data,
        response.completed().data
    );
    assert!(exit.cancel(&request_id(&exit)));
    assert_eq!(exit.review_exit().unwrap().1, ExitDecision::Cleanup);
    let next =
        ErrorScope::named("resolve_app_exit").capture(ErrorInput::from("ownership unavailable"));
    assert_ne!(
        next.diagnostic_data()["errorId"],
        response.completed().data["errorId"]
    );
}

#[test]
fn stale_exit_decisions_and_observers_cannot_mutate_a_new_request() {
    let exit = ExitCoordinator::default();
    assert_eq!(exit.review_exit().unwrap().1, ExitDecision::Cleanup);
    let first = request_id(&exit);
    exit.await_decision(
        &first,
        AppExitRequest::empty(AppExitPhase::AwaitingDecision),
        vec!["first resource still closing".into()],
    )
    .unwrap();
    assert!(exit.cancel(&first));

    assert_eq!(exit.review_exit().unwrap().1, ExitDecision::Cleanup);
    let second = request_id(&exit);
    assert!(second.parse::<u64>().unwrap() > first.parse::<u64>().unwrap());
    assert!(!exit.cancel(&first));
    assert!(exit.retry(&first).is_err());
    assert!(exit.authorize_force_quit(&first).is_err());
    assert!(!exit.allow_once(&first));
    assert!(exit.set_phase(&first, AppExitPhase::Finishing).is_err());
    assert!(
        exit.await_decision(
            &first,
            AppExitRequest::empty(AppExitPhase::AwaitingDecision),
            vec!["stale".into()],
        )
        .is_err()
    );
    assert_eq!(exit.phase_for_request(&first).unwrap(), None);
    assert_eq!(exit.phase().unwrap(), Some(AppExitPhase::StoppingWork));

    exit.await_decision(
        &second,
        AppExitRequest::empty(AppExitPhase::AwaitingDecision),
        vec!["second resource still closing".into()],
    )
    .unwrap();
    assert_eq!(
        exit.request().unwrap().unwrap().notices,
        ["second resource still closing"]
    );
    assert!(exit.cancel(&second));
}

#[test]
fn admission_distinguishes_close_from_real_registration_failures_and_recovers_poison() {
    let exit = ExitCoordinator::default();
    let failure = sdable_core::error::ErrorScope::named("hostTaskAdmissionFailed")
        .message("registration fault");
    let id = failure.error_id().unwrap().to_owned();
    let input = exit.admit::<()>(|| Err(failure.into())).unwrap_err();
    assert!(crate::response::NotAdmitted::in_input(&input).is_none());
    assert_eq!(
        input
            .find_source::<sdable_core::error::ScopedError>()
            .unwrap()
            .error_id(),
        Some(id.as_str())
    );
    exit.begin_update().unwrap();
    assert_eq!(
        crate::response::NotAdmitted::in_input(
            &exit
                .admit::<()>(|| panic!("registration must not run"))
                .unwrap_err()
        ),
        Some(crate::response::NotAdmitted::APPLICATION_CLOSING)
    );
    exit.finish_update();
    assert!(exit.admit(|| Ok(())).is_ok());
    let _ = std::panic::catch_unwind(|| {
        let _held = exit.state.lock().unwrap();
        panic!("poison coordinator");
    });
    assert!(exit.state.is_poisoned());
    assert!(exit.admit(|| Ok(())).is_ok());
    assert!(!exit.state.is_poisoned());
    let failure = sdable_core::error::ErrorScope::named("hostTaskAdmissionFailed")
        .message("registration fault after recovery");
    let id = failure.error_id().unwrap().to_owned();
    let input = exit.admit::<()>(|| Err(failure.into())).unwrap_err();
    assert!(crate::response::NotAdmitted::in_input(&input).is_none());
    assert_eq!(
        input
            .find_source::<sdable_core::error::ScopedError>()
            .unwrap()
            .error_id(),
        Some(id.as_str())
    );
}

#[test]
fn old_owner_round_cannot_publish_or_allow_after_explicit_retry_or_return() {
    let exit = ExitCoordinator::default();
    let request = exit.review_exit().unwrap().0.unwrap();
    let old_decision = exit.decision_revision(&request.request_id).unwrap();
    let old = exit
        .begin_owner_progress(&request.request_id)
        .unwrap()
        .unwrap();
    exit.fail_with_report(&["original failure".into()], &[], &[]).unwrap();
    exit.retry(&request.request_id).unwrap();
    assert!(
        exit.fail_for_decision(
            &request.request_id,
            old_decision,
            &["stale supervisor failure".into()],
            &[],
            &[]
        )
        .unwrap()
        .is_none()
    );
    let current = exit
        .begin_owner_progress(&request.request_id)
        .unwrap()
        .unwrap();
    let assert_obsolete = |request_id: &str, round: u64| {
        let before = exit.request().unwrap().unwrap();
        for kind in 0..3 {
            let mut old_report = AppExitRequest::empty(AppExitPhase::Finishing);
            if kind == 1 {
                old_report.failures.push("late old failure".into());
            }
            if kind == 2 {
                old_report.notices.push("late old pending".into());
            }
            assert_eq!(
                exit.settle_owner_round(request_id, round, old_report)
                    .unwrap(),
                ExitDecision::Pending
            );
            let after = exit.request().unwrap().unwrap();
            assert_eq!(after.request_id, before.request_id);
            assert_eq!(after.revision, before.revision);
            assert_eq!(after.phase, before.phase);
            assert_eq!(after.failures, before.failures);
            assert_eq!(after.notices, before.notices);
            assert!(!exit.take_exit_permission());
        }
    };
    assert_obsolete(&request.request_id, old);
    exit.fail_with_report(&["return boundary".into()], &[], &[]).unwrap();
    assert!(exit.cancel(&request.request_id));
    let newer = exit.review_exit().unwrap().0.unwrap();
    let newer_round = exit
        .begin_owner_progress(&newer.request_id)
        .unwrap()
        .unwrap();
    assert_obsolete(&request.request_id, current);
    assert_eq!(
        exit.settle_owner_round(
            &newer.request_id,
            newer_round,
            AppExitRequest::empty(AppExitPhase::Finishing)
        )
        .unwrap(),
        ExitDecision::Allow
    );
    assert!(exit.take_exit_permission());
}

#[test]
fn terminal_display_receipt_is_not_exit_work_but_unended_turn_is() {
    use sdable_core::{
        ProjectId,
        session::{AgentTurnStatus, SessionSpace, SessionStore, TurnId},
    };
    let project = ProjectId::from("exit-owner".to_owned());
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    let turn = TurnId::from("finished".to_owned());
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
        .bind_turn_receipt(&turn, "old-display".into())
        .unwrap();
    store
        .finish_turn(&turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    assert_eq!(store.pending_terminal_receipts().len(), 1);
    assert!(crate::control_plane::exit::pending_session_turns(&store, &project).is_empty());
    let next = TurnId::from("unended".to_owned());
    store
        .begin_turn(
            next.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "next-input".into(),
            "next-assistant".into(),
            3,
        )
        .unwrap();
    let work = crate::control_plane::exit::pending_session_turns(&store, &project);
    assert_eq!(work.len(), 1);
    assert_eq!(work[0].id, next);
}

#[test]
fn poisoned_exit_state_lock_recovers_idle_admission() {
    let coordinator = ExitCoordinator::default();
    let _ = std::panic::catch_unwind(|| {
        let _held = coordinator.state.lock().unwrap();
        panic!("poison exit coordinator");
    });
    assert!(coordinator.state.is_poisoned());
    assert!(coordinator.admit(|| Ok(())).is_ok());
    assert!(!coordinator.state.is_poisoned());
    assert_eq!(coordinator.phase().unwrap(), None);
}

#[test]
fn poisoned_exit_state_lock_keeps_in_flight_update_closed() {
    let coordinator = ExitCoordinator::default();
    coordinator.begin_update().unwrap();
    let _ = std::panic::catch_unwind(|| {
        let _held = coordinator.state.lock().unwrap();
        panic!("poison during update");
    });
    assert!(coordinator.state.is_poisoned());
    let refusal = coordinator.admit(|| Ok(())).unwrap_err();
    assert_eq!(
        crate::response::NotAdmitted::in_input(&refusal),
        Some(crate::response::NotAdmitted::APPLICATION_CLOSING)
    );
    coordinator.finish_update();
    assert!(coordinator.admit(|| Ok(())).is_ok());
}

#[cfg(test)]
#[path = "tests/close_operation.rs"]
mod close_operation;
