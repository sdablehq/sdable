#![cfg(test)]
use super::*;
use crate::control_plane::{
    exit::{AppExitPhase, AppExitRequest, ExitCoordinator},
    task_supervisor::TaskSupervisor,
};
use std::time::Duration;

fn close_then_allow_cancel(exit: &ExitCoordinator) -> String {
    exit.review_exit().unwrap();
    let id = exit.request_id().unwrap().unwrap();
    exit.await_decision(
        &id,
        AppExitRequest::empty(AppExitPhase::AwaitingDecision),
        vec![],
    )
    .unwrap();
    id
}

#[test]
fn activation_result_joins_exit_and_cancel_in_either_order_once() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    for result_before_cancel in [false, true] {
        let owner = StartupPreparation::default();
        owner.application.lock().unwrap().lifecycle("Activating");
        let exit = ExitCoordinator::default();
        let supervisor = Arc::new(TaskSupervisor::new(runtime.handle().clone(), || {}, |_| {}));
        let id = close_then_allow_cancel(&exit);
        let sessions = Arc::new(crate::agent_runtime::SessionController::new());
        if result_before_cancel {
            owner
                .retain_application_activation((true, sessions.clone()))
                .unwrap();
            assert!(
                owner
                    .commit_application_activation(&exit, |_| panic!("closed admission"))
                    .is_err()
            );
            assert_eq!(owner.application().unwrap().status, "preparing");
        }
        assert!(exit.cancel(&id));
        if !result_before_cancel {
            assert!(
                owner
                    .commit_application_activation(&exit, |_| panic!("no result"))
                    .unwrap()
                    .is_none()
            );
            owner
                .retain_application_activation((true, sessions))
                .unwrap();
        }
        let committed = owner
            .commit_application_activation(&exit, |sessions| {
                super::super::maintenance::start_session_sweep(
                    supervisor.clone(),
                    sessions.clone(),
                    |_| {},
                )
            })
            .unwrap()
            .unwrap();
        committed.2.unwrap();
        assert_eq!(committed.0.lifecycle_phase, "Running");
        assert!(owner.application_ready());
        assert!(
            owner
                .commit_application_activation(&exit, |_| panic!("already consumed"))
                .unwrap()
                .is_none()
        );
        supervisor.stop_maintenance();
        runtime
            .block_on(supervisor.finish_work(Duration::from_secs(3)))
            .unwrap();
    }
}

#[test]
fn failure_preserves_original_identity_without_activation() {
    let owner = StartupPreparation::default();
    owner.application.lock().unwrap().lifecycle("Activating");
    let failure = APP_SCOPE.message("activation failed");
    let id = failure.error_id().unwrap().to_owned();
    let snapshot = owner.finish_application(Some(failure)).unwrap();
    assert_eq!(snapshot.lifecycle_phase, "Activating");
    assert_eq!(snapshot.status, "blocked");
    let Some(CommandError::Failure(error)) = snapshot.error else {
        panic!("missing failure")
    };
    assert_eq!(error.error_id().unwrap(), id);
    assert!(
        owner
            .pending_application_activation
            .lock()
            .unwrap()
            .is_none()
    );
}
