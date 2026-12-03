#![cfg(test)]
use super::*;
use crate::control_plane::action_dispatch_tests::Fixture;

#[test]
fn observed_preflight_settles_original_receipt_and_preserves_diagnostic() {
    let fixture = Fixture::new(vec![]);
    let project = ProjectId::from("action-owner-combinations".to_string());
    let change = fixture
        .change()
        .authority
        .write_owned(&project, |authority| {
            authority.create_change(
                &project,
                "create-preflight".to_string().into(),
                sdable_core::authority::CreateChangeInput {
                    title: "preflight".into(),
                    description: "preflight".into(),
                    ..Default::default()
                },
            )
            .map_err(ErrorInput::from)
        })
        .unwrap();
    let mut receipt = TypedActionDispatch::begin_bound_in(
        &fixture,
        ActionKey::ApproveAndRun,
        project,
        Some(change.id.as_str().to_owned()),
        ActionActor::Human,
        std::time::Duration::from_secs(30),
        None,
        None,
        Some("original-preflight".into()),
        Some(serde_json::json!({"startupRequest":{}})),
    )
    .unwrap();
    receipt
        .plan(sdable_core::action::startup::plan(&[]).unwrap())
        .unwrap();
    receipt.start_step("preflight").unwrap();
    let mut failure =
        ErrorScope::named("changeStartupFailed").message("original preflight failure");
    receipt.record_step_failure("preflight", &mut failure);
    receipt.observe_failure(&mut failure);
    let original = fixture.current(receipt.id());
    let diagnostic = original
        .steps
        .iter()
        .find(|step| step.key == "preflight")
        .unwrap()
        .diagnostic
        .clone();
    let mut owner =
        ManagedExecution::claim_original_startup_recovery_in(&fixture, &original, &change).unwrap();
    let mut stale = change.clone();
    stale.revision += 1;
    assert!(tauri::async_runtime::block_on(owner.observe_startup_step_off_worker(&stale, "preflight")).is_err());
    assert_eq!(fixture.current(&original.id).status, ActionStatus::Active);
    let saved = tauri::async_runtime::block_on(owner.observe_startup_step_off_worker(&change, "preflight")).unwrap();
    assert_eq!(saved.id, original.id);
    assert_eq!(saved.status, ActionStatus::Active);
    assert_eq!(
        saved
            .steps
            .iter()
            .find(|step| step.key == "preflight")
            .unwrap()
            .diagnostic,
        diagnostic
    );
}

#[test]
fn an_already_claimed_startup_recovery_is_reclaimable_before_execution_starts() {
    let fixture = Fixture::new(vec![]);
    let project = ProjectId::from("action-owner-combinations".to_string());
    let change = fixture
        .change()
        .authority
        .write_owned(&project, |authority| {
            authority
                .create_change(
                    &project,
                    "create-reclaim".to_string().into(),
                    sdable_core::authority::CreateChangeInput {
                        title: "reclaim".into(),
                        description: "reclaim".into(),
                        ..Default::default()
                    },
                )
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let mut receipt = TypedActionDispatch::begin_bound_in(
        &fixture,
        ActionKey::ApproveAndRun,
        project,
        Some(change.id.as_str().to_owned()),
        ActionActor::Human,
        std::time::Duration::from_secs(30),
        None,
        None,
        Some("original-reclaim".into()),
        Some(serde_json::json!({"startupRequest":{}})),
    )
    .unwrap();
    receipt
        .plan(sdable_core::action::startup::plan(&[]).unwrap())
        .unwrap();
    receipt.start_step("preflight").unwrap();
    let mut failure = ErrorScope::named("changeStartupFailed").message("original failure");
    receipt.record_step_failure("preflight", &mut failure);
    receipt.observe_failure(&mut failure);
    let original = fixture.current(receipt.id());
    ManagedExecution::claim_original_startup_recovery_in(&fixture, &original, &change).unwrap();
    let claimed = fixture.current(&original.id);
    assert_eq!(claimed.status, ActionStatus::Active);
    ManagedExecution::claim_original_startup_recovery_in(&fixture, &claimed, &change).unwrap();
    assert_eq!(fixture.current(&original.id).status, ActionStatus::Active);
}

#[expect(
    clippy::disallowed_methods,
    reason = "The test awaits its isolated managed receipt runtime"
)]
#[tokio::test]
async fn unstarted_prerequisite_is_executed_once_and_original_failure_is_retained() {
    let fixture = Fixture::new(vec![]);
    let project = ProjectId::from("action-owner-combinations".to_string());
    let change = fixture
        .change()
        .authority
        .write_owned(&project, |authority| {
            authority.create_change(
                &project,
                "create-pending".to_string().into(),
                sdable_core::authority::CreateChangeInput {
                    title: "pending".into(),
                    description: "pending".into(),
                    ..Default::default()
                },
            )
            .map_err(ErrorInput::from)
        })
        .unwrap();
    let mut receipt = TypedActionDispatch::begin_bound_in(
        &fixture,
        ActionKey::ResumeChange,
        project,
        Some(change.id.as_str().to_owned()),
        ActionActor::Human,
        std::time::Duration::from_secs(30),
        None,
        None,
        Some("original-pending".into()),
        Some(serde_json::json!({"startupRequest":{}})),
    )
    .unwrap();
    receipt
        .plan(sdable_core::action::startup::plan(&[]).unwrap())
        .unwrap();
    receipt.start_step("preflight").unwrap();
    receipt
        .dependency_step("preflight", ActionStepStatus::Completed, None)
        .unwrap();
    let mut failure = ErrorScope::named("changeStartupFailed").message("original failure");
    receipt.observe_failure(&mut failure);
    let original = fixture.current(receipt.id());
    let diagnostic = original.result_summary.clone();
    let execution =
        ManagedExecution::claim_original_startup_recovery_in(&fixture, &original, &change).unwrap();
    let original_error_id = diagnostic.as_ref().unwrap()["data"]["errorId"].clone();
    let outcome: Result<(), _> = execution
        .execute_async(
            |owner| {
                Box::pin(async move {
                    owner.step_async("managedTools", async { Ok(()) }).await?;
                    let active = owner.startup_snapshot_off_worker().await.unwrap();
                    assert_eq!(active.status, ActionStatus::Active);
                    assert_eq!(active.source_command_id, original.source_command_id);
                    let mut previous =
                        crate::response::error_from_response(diagnostic.as_ref().unwrap()).unwrap();
                    previous.handling_failed(
                        ErrorScope::named("changeStartupFailed").message("new preparation failure"),
                    );
                    Err(previous)
                })
            },
            |_| (None, None),
        )
        .await;
    assert!(outcome.is_err());
    let failed = fixture.current(receipt.id());
    assert_eq!(failed.status, ActionStatus::Failed);
    assert_eq!(
        failed.result_summary.unwrap()["data"]["errorId"],
        original_error_id
    );
}

#[expect(
    clippy::disallowed_methods,
    reason = "The test awaits its isolated managed receipt runtime"
)]
#[tokio::test]
async fn pending_original_startup_resumes_and_settles_same_receipt() {
    let fixture = Fixture::new(vec![]);
    let project = ProjectId::from("action-owner-combinations".to_string());
    let change = fixture
        .change()
        .authority
        .write_owned(&project, |authority| {
            authority.create_change(
                &project,
                "create-recovery".to_string().into(),
                sdable_core::authority::CreateChangeInput {
                    title: "recovery".into(),
                    description: "recovery".into(),
                    ..Default::default()
                },
            )
            .map_err(ErrorInput::from)
        })
        .unwrap();
    let mut receipt = TypedActionDispatch::begin_bound_in(
        &fixture, ActionKey::ResumeChange, project.clone(), Some(change.id.as_str().to_owned()),
        ActionActor::Human, std::time::Duration::from_secs(30), None, None,
        Some("original".into()), Some(serde_json::json!({"startupRequest":{"expectedRevision":change.revision,"outputLocale":"zh-CN"}})),
    ).unwrap();
    receipt
        .plan(sdable_core::action::startup::plan(&[]).unwrap())
        .unwrap();
    for key in [
        "preflight",
        "managedTools",
        "workspacePreparation",
        "runtimeRecovery",
    ] {
        receipt.start_step(key).unwrap();
        receipt
            .dependency_step(key, ActionStepStatus::Completed, None)
            .unwrap();
    }
    let mut failure =
        ErrorScope::named("changeStartupFailed").message("interrupted before agent admission");
    receipt.observe_failure(&mut failure);
    let original = fixture.current(receipt.id());
    let id = original.id.clone();
    let mut execution =
        ManagedExecution::claim_original_startup_recovery_in(&fixture, &original, &change).unwrap();
    let session = execution
        .continue_original_agent_startup(
            async { Ok(StepResult::Completed("mock-admitted-session".to_string())) },
            |session| (serde_json::json!({"sessionId":session}), change.revision),
        )
        .await
        .unwrap();
    assert_eq!(session, "mock-admitted-session");
    let saved = fixture.current(&id);
    assert_eq!(saved.id, original.id);
    assert_eq!(saved.source_command_id.as_deref(), Some("original"));
    assert_eq!(saved.status, ActionStatus::Completed);
    assert_eq!(
        saved.result_summary.unwrap()["startupResult"]["sessionId"],
        "mock-admitted-session"
    );
    assert!(
        ManagedExecution::claim_original_startup_recovery_in(&fixture, &original, &change).is_err()
    );
    let actions = fixture
        .change()
        .project_actions(&project)
        .unwrap()
        .executions_for_project(&project);
    assert_eq!(
        actions
            .iter()
            .filter(|action| action.kind == ActionKey::ResumeChange
                && action.source_command_id.as_deref() == Some("original"))
            .count(),
        1
    );
}
