#![cfg(test)]
use super::*;

#[test]
fn close_stage_moves_only_with_real_owner_results() {
    let exit = ExitCoordinator::default();
    assert_eq!(exit.close_stage().unwrap(), AppCloseStage::Running);
    let (request, decision) = exit.review_exit().unwrap();
    assert_eq!(decision, ExitDecision::Cleanup);
    let request = request.unwrap();
    assert_eq!(request.close_stage, AppCloseStage::Quiescing);
    assert_eq!(request.close_intent, AppCloseIntent::Exit);
    assert!(exit.enter_closing(&request.request_id).unwrap());
    assert_eq!(exit.close_stage().unwrap(), AppCloseStage::Closing);

    exit.await_decision(
        &request.request_id,
        AppExitRequest::empty(AppExitPhase::AwaitingDecision),
        vec!["project:p1 still closing".into()],
    )
    .unwrap();
    let pending = exit.request().unwrap().unwrap();
    assert_eq!(pending.close_stage, AppCloseStage::Closing);
    assert_eq!(pending.notices, ["project:p1 still closing"]);

    exit.retry(&request.request_id).unwrap();
    assert!(exit.enter_closing(&request.request_id).unwrap());
    exit.fail_with_report(&["acp connection failed".into()], &[], &[]).unwrap();
    let failed = exit.request().unwrap().unwrap();
    assert_eq!(failed.close_stage, AppCloseStage::Closing);
    assert_eq!(failed.failures, ["acp connection failed"]);
    assert_eq!(exit.close_stage().unwrap(), AppCloseStage::Closing);

    exit.retry(&request.request_id).unwrap();
    let round = exit
        .begin_owner_progress(&request.request_id)
        .unwrap()
        .unwrap();
    let mut partial = AppExitRequest::empty(AppExitPhase::Finishing);
    partial.notices.push("process 42 still closing".into());
    let expired = exit
        .observation_expired(&request.request_id, round, "project:p1")
        .unwrap()
        .unwrap();
    assert_eq!(expired.phase, AppExitPhase::AwaitingDecision);
    assert!(!exit.take_exit_permission());
    assert_eq!(
        exit.settle_owner_round(&request.request_id, round, partial)
            .unwrap(),
        ExitDecision::Pending
    );
    assert_eq!(exit.close_stage().unwrap(), AppCloseStage::Closing);
    assert_ne!(
        exit.request().unwrap().unwrap().close_stage,
        AppCloseStage::Terminated
    );

    exit.retry(&request.request_id).unwrap();
    let round = exit
        .begin_owner_progress(&request.request_id)
        .unwrap()
        .unwrap();
    let expired = exit
        .observation_expired(&request.request_id, round, "project:p1")
        .unwrap()
        .unwrap();
    assert_eq!(
        exit.settle_owner_round(
            &request.request_id,
            round,
            AppExitRequest::empty(AppExitPhase::Finishing)
        )
        .unwrap(),
        ExitDecision::Allow
    );
    let terminated = exit.request().unwrap().unwrap();
    assert_eq!(terminated.close_stage, AppCloseStage::Terminated);
    assert!(terminated.revision > expired.revision);
    assert!(terminated.notices.is_empty());
    assert!(terminated.failures.is_empty());
    let wire = serde_json::to_value(&terminated).unwrap();
    assert_eq!(wire["closeStage"], "terminated");
    assert_eq!(wire["closeIntent"], "exit");
    assert_eq!(exit.close_stage().unwrap(), AppCloseStage::Terminated);
    assert!(exit.take_exit_permission());
    assert_eq!(exit.close_stage().unwrap(), AppCloseStage::Running);
    assert!(exit.request().unwrap().is_none());
}

#[test]
fn update_and_exit_share_one_close_operation_identity() {
    let exit = ExitCoordinator::default();
    let first = exit.begin_update().unwrap();
    assert!(!first.resumed);
    let request = exit.request().unwrap().unwrap();
    assert_eq!(request.request_id, first.request_id);
    assert_eq!(request.close_intent, AppCloseIntent::Update);
    assert_eq!(
        serde_json::to_value(&request).unwrap()["closeIntent"],
        "update"
    );

    let (joined, decision) = exit.review_exit().unwrap();
    assert_eq!(decision, ExitDecision::Pending);
    let joined = joined.unwrap();
    assert_eq!(joined.request_id, first.request_id);
    assert_eq!(joined.close_intent, AppCloseIntent::Update);

    assert!(exit.enter_closing(&first.request_id).unwrap());
    assert_eq!(exit.close_stage().unwrap(), AppCloseStage::Closing);
    assert!(exit.allow_update_once("stale").is_err());
    exit.allow_update_once(&first.request_id).unwrap();
    assert_eq!(
        exit.request().unwrap().unwrap().close_stage,
        AppCloseStage::Terminated
    );
    assert!(exit.finish_update());
    assert!(exit.is_accepting().unwrap());
}

#[test]
fn failed_update_close_retains_stage_and_admission_until_explicit_resume() {
    let exit = ExitCoordinator::default();
    let first = exit.begin_update().unwrap();
    assert!(exit.enter_closing(&first.request_id).unwrap());
    exit.fail_with_report_if_current(
        &first.request_id,
        &["project close failed".into()],
        &[],
        &["remaining owner".into()],
    )
    .unwrap();
    assert!(!exit.finish_update());
    assert!(!exit.is_accepting().unwrap());
    assert!(exit.admit(|| Ok(())).is_err());

    let readback = exit.request().unwrap().unwrap();
    assert_eq!(readback.close_stage, AppCloseStage::Closing);
    assert_eq!(readback.failures, ["project close failed"]);
    assert_eq!(readback.notices, ["remaining owner"]);

    let resumed = exit.begin_update().unwrap();
    assert!(resumed.resumed);
    assert_eq!(resumed.request_id, first.request_id);
    assert_eq!(exit.close_stage().unwrap(), AppCloseStage::Closing);
    let resumed_request = exit.request().unwrap().unwrap();
    assert_eq!(resumed_request.request_id, first.request_id);
    assert_eq!(resumed_request.failures, ["project close failed"]);
    assert!(resumed_request.notices.is_empty());

    exit.fail_with_report_if_current(&first.request_id, &[], &[], &["remaining owner".into()])
        .unwrap();
    let pending = exit.request().unwrap().unwrap();
    assert_eq!(pending.failures, ["project close failed"]);
    assert_eq!(pending.notices, ["remaining owner"]);
}

#[test]
fn human_exit_after_failed_update_close_resumes_the_same_operation_as_exit() {
    let exit = ExitCoordinator::default();
    let update = exit.begin_update().unwrap();
    assert!(exit.enter_closing(&update.request_id).unwrap());
    exit.fail_with_report(&["close failed".into()], &[], &[]).unwrap();
    assert!(!exit.finish_update());

    let (request, decision) = exit.review_exit().unwrap();
    assert_eq!(decision, ExitDecision::Cleanup);
    let request = request.unwrap();
    assert_eq!(request.request_id, update.request_id);
    assert_eq!(request.close_intent, AppCloseIntent::Exit);
    assert_eq!(request.close_stage, AppCloseStage::Closing);
    assert_eq!(request.failures, ["close failed"]);
    assert!(exit.allow_update_once(&update.request_id).is_err());
}

#[test]
fn failed_update_close_can_be_cancelled_for_return_but_an_active_close_cannot() {
    let exit = ExitCoordinator::default();
    let update = exit.begin_update().unwrap();
    assert!(!exit.cancel(&update.request_id));
    assert!(exit.admit(|| Ok(())).is_err());

    assert!(exit.enter_closing(&update.request_id).unwrap());
    exit.fail_with_report(&["project close failed".into()], &[], &[]).unwrap();
    assert!(exit.cancel(&update.request_id));
    assert!(exit.is_accepting().unwrap());
    assert!(exit.request().unwrap().is_none());
    assert!(!exit.cancel(&update.request_id));
}

#[test]
fn retry_retains_original_failure_until_a_complete_result() {
    let exit = ExitCoordinator::default();
    exit.review_exit().unwrap();
    let id = request_id(&exit);
    exit.set_phase(&id, AppExitPhase::DisconnectingAgents)
        .unwrap();
    exit.fail_with_report(&["ACP connection did not exit".into()], &[], &[]).unwrap();

    exit.retry(&id).unwrap();
    exit.set_phase(&id, AppExitPhase::StoppingWork).unwrap();
    assert_eq!(
        exit.request().unwrap().unwrap().failures,
        ["ACP connection did not exit"]
    );
    exit.set_phase(&id, AppExitPhase::Finishing).unwrap();
    assert_eq!(
        exit.request().unwrap().unwrap().failures,
        ["ACP connection did not exit"]
    );

    exit.await_decision(
        &id,
        AppExitRequest::empty(AppExitPhase::AwaitingDecision),
        vec!["Preview still closing".into()],
    )
    .unwrap();
    let pending = exit.request().unwrap().unwrap();
    assert_eq!(pending.failures, ["ACP connection did not exit"]);
    assert_eq!(pending.notices, ["Preview still closing"]);

    exit.retry(&id).unwrap();
    let round = exit.begin_owner_progress(&id).unwrap().unwrap();
    assert_eq!(
        exit.settle_owner_round(&id, round, AppExitRequest::empty(AppExitPhase::Finishing))
            .unwrap(),
        ExitDecision::Allow
    );
    assert!(exit.request().unwrap().unwrap().failures.is_empty());
}

#[test]
fn completed_update_close_releases_only_after_the_supervised_result() {
    let exit = ExitCoordinator::default();
    let update = exit.begin_update().unwrap();
    assert!(exit.enter_closing(&update.request_id).unwrap());
    assert!(!exit.finish_update());
    assert!(!exit.is_accepting().unwrap());

    assert!(exit.mark_close_complete(&update.request_id).unwrap());
    assert!(exit.finish_update());
    assert!(exit.is_accepting().unwrap());
    assert!(exit.request().unwrap().is_none());

    let released = ExitCoordinator::default();
    let update = released.begin_update().unwrap();
    assert!(released.enter_closing(&update.request_id).unwrap());
    assert!(released.mark_close_complete(&update.request_id).unwrap());
    assert!(
        released
            .release_completed_update_close(&update.request_id)
            .unwrap()
    );
    assert!(released.is_accepting().unwrap());
}

#[test]
fn recovery_observation_contains_no_request_identity() {
    let status = ExitStatus {
        state: ExitState::Stopping(AppExitPhase::StoppingWork),
        ..Default::default()
    };
    assert_eq!(
        recovery_observation(&status),
        serde_json::json!({"state": "stopping", "reason": "previousPanic"})
    );
}
