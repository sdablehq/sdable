#![cfg(test)]
use super::*;
use crate::control_plane::action_dispatch_tests::Fixture;

mod dependency_progress;

fn stopped() -> crate::StopProjectExecutionResult {
    crate::StopProjectExecutionResult {
        stopped_change_count: 0,
        stopped_runtime_count: 0,
        cancelled_turn_count: 0,
        stopped_changes: vec![],
        stopped_runtimes: vec![],
        cancelled_turn_session_ids: vec![],
        released_transport_session_ids: vec![],
        preserved_session_ids: vec![],
        failures: vec![],
        pending: vec![],
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "This test owns and awaits its isolated Tokio runtime to exercise the asynchronous managed receipt boundary"
)]
#[tokio::test]
async fn stop_all_partial_result_preserves_resource_failure_or_unconfirmed_step() {
    for failed in [false, true] {
        let fixture = Fixture::new(vec![]);
        let execution = ManagedExecution {
            receipt: fixture.begin_key(ActionKey::StopAll).unwrap(),
        };
        let id = execution.id().clone();
        let primary =
            ErrorScope::named("stop_project_execution").message("original resource stop failure");
        let diagnostic = crate::response::diagnostic("stop_project_execution", primary.clone());
        let expected = diagnostic.clone();
        execution
            .execute_stop_all_async(|execution| {
                Box::pin(async move {
                    execution.step("settleChanges", || Ok(()))?;
                    execution.step_async("stopTurns", async { Ok(()) }).await?;
                    let mut result = stopped();
                    if failed {
                        result.failures.push(crate::StopProjectExecutionFailure {
                            target: "attemptServices".into(),
                            resource_id: "attempt:actual".into(),
                            service_id: Some("web".into()),
                            error: primary.technical_detail.clone(),
                            diagnostic,
                        });
                    } else {
                        result.pending.push(crate::StopProjectExecutionPending {
                            target: "attemptServices".into(),
                            resource_id: "attempt:actual".into(),
                            service_id: Some("web".into()),
                            notice: "process exit remains unconfirmed".into(),
                        });
                    }
                    execution
                        .step_stop_result_async("stopRuntimes", async { Ok(result) })
                        .await
                })
            })
            .await
            .unwrap();
        let action = fixture.current(&id);
        assert_eq!(
            action.status,
            if failed {
                ActionStatus::Failed
            } else {
                ActionStatus::NeedsInput
            }
        );
        assert_eq!(
            action.steps[2].status,
            if failed {
                ActionStepStatus::Failed
            } else {
                ActionStepStatus::Active
            }
        );
        if failed {
            let summary = action.result_summary.unwrap();
            assert_eq!(summary["code"], expected["code"]);
            assert_eq!(summary["data"]["errorId"], expected["data"]["errorId"]);
            assert_eq!(summary["stopResult"]["failures"][0]["diagnostic"], expected);
        }
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "This test owns and awaits its isolated Tokio runtime to exercise the asynchronous managed receipt boundary"
)]
#[tokio::test]
async fn compensation_diagnostic_is_recorded_before_operation_failure_settlement() {
    let fixture = Fixture::new(vec![]);
    let execution = ManagedExecution {
        receipt: fixture.begin().unwrap(),
    };
    let id = execution.id().clone();
    let primary = ErrorScope::named("agentTurnFailed").message("actual step failed");
    let expected = primary.error_id().map(str::to_owned);
    let result: Result<(), ScopedError> = execution
        .execute_async(
            |execution| {
                Box::pin(async move {
                    let mut error = execution
                        .step::<()>("dispatching", || Err(primary))
                        .unwrap_err();
                    error.handling_failed(
                        ErrorScope::named("errorHandlingFailed")
                            .message("actual compensation failed"),
                    );
                    Err(error)
                })
            },
            |_| (None, None),
        )
        .await;
    assert_eq!(result.unwrap_err().error_id(), expected.as_deref());
    let action = fixture.current(&id);
    assert_eq!(action.status, ActionStatus::Failed);
    assert_eq!(action.steps[0].status, ActionStepStatus::Failed);
    assert_eq!(action.steps[1].status, ActionStepStatus::Pending);
    let summary = action.result_summary.unwrap();
    assert_eq!(summary["data"]["errorId"], serde_json::json!(expected));
    assert_eq!(
        summary["data"]["handlingErrors"].as_array().unwrap().len(),
        1
    );
}

#[expect(
    clippy::disallowed_methods,
    reason = "isolated async owner test awaits startup settlement and recovery"
)]
#[tokio::test]
async fn startup_completion_failure_remains_inside_recovery_before_failure_receipt() {
    let fixture = Fixture::new(vec![]);
    let mut execution = ManagedExecution {
        receipt: fixture.begin_key(ActionKey::ApproveAndRun).unwrap(),
    };
    execution
        .plan(sdable_core::action::startup::plan(&[]).unwrap())
        .unwrap();
    let id = execution.id().clone();
    execution
        .receipt
        .update(|action| {
            action.result_summary = Some(serde_json::json!({"startupRequest":{"revision":1}}))
        })
        .unwrap();
    fixture
        .change_controller()
        .update_action(&fixture.project, &id, None, now_ms().unwrap(), |action| {
            action.result_summary.as_mut().unwrap()["startupRequest"]["observedAt"] = 1.into();
            Ok(())
        })
        .unwrap();
    let result: Result<(), ScopedError> = execution
        .execute_async(
            |execution| {
                Box::pin(async move {
                    let mut error = execution
                        .settle_startup_off_worker(serde_json::json!({"sessionId":"accepted"}), 2)
                        .await
                        .unwrap_err();
                    error.handling_failed(
                        ErrorScope::named("errorHandlingFailed")
                            .message("recovery remained unconfirmed"),
                    );
                    Err(error)
                })
            },
            |_| (None, None),
        )
        .await;
    let primary = result.unwrap_err();
    assert!(
        format!("{primary:?}").contains("stale action execution revision"),
        "startup completion must fail on the persisted revision conflict: {primary:?}"
    );
    let stored = fixture.current(&id);
    assert_eq!(stored.status, ActionStatus::Failed);
    let summary = stored.result_summary.unwrap();
    assert_eq!(summary["startupRequest"]["revision"], 1);
    let read = crate::response::error_from_response(&summary).unwrap();
    assert_eq!(read.error_id(), primary.error_id());
    assert_eq!(
        summary["data"]["handlingErrors"].as_array().unwrap().len(),
        1
    );
}

#[expect(
    clippy::disallowed_methods,
    reason = "isolated async owner test verifies committed success survives publication failure"
)]
#[tokio::test]
async fn committed_startup_is_not_resettled_after_publication_failure() {
    let fixture = Fixture::new(vec![3]);
    let mut execution = ManagedExecution {
        receipt: fixture.begin_key(ActionKey::ResumeChange).unwrap(),
    };
    execution
        .plan(sdable_core::action::startup::plan(&[]).unwrap())
        .unwrap();
    let id = execution.id().clone();
    let stored = execution
        .receipt
        .update_owned(Some(execution.receipt.revision), |action| {
            for step in &mut action.steps {
                step.status = ActionStepStatus::Completed;
            }
            Ok(())
        })
        .unwrap();
    execution.receipt.revision = stored.revision;
    let result = execution
        .execute_async(
            |execution| {
                Box::pin(async move {
                    execution.settle_startup_off_worker(serde_json::json!({"sessionId":"accepted"}), 2).await?;
                    Ok(())
                })
            },
            |_| panic!("startup owner already committed its result"),
        )
        .await;
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(fixture.current(&id).status, ActionStatus::Completed);
    assert_eq!(
        fixture.current(&id).result_summary.unwrap()["startupResult"]["sessionId"],
        "accepted"
    );
}

#[expect(
    clippy::disallowed_methods,
    reason = "isolated async owner test verifies off-worker startup settlement marks the owner terminal"
)]
#[tokio::test]
async fn off_worker_startup_settlement_does_not_run_the_result_callback_twice() {
    let fixture = Fixture::new(vec![]);
    let mut execution = ManagedExecution {
        receipt: fixture.begin_key(ActionKey::ResumeChange).unwrap(),
    };
    execution
        .plan(sdable_core::action::startup::plan(&[]).unwrap())
        .unwrap();
    let id = execution.id().clone();
    let result: Result<(), ScopedError> = execution
        .execute_async(
            |execution| {
                Box::pin(async move {
                    for key in [
                        "preflight",
                        "managedTools",
                        "workspacePreparation",
                        "runtimeRecovery",
                        "agentStartup",
                    ] {
                        execution.step(key, || Ok(()))?;
                    }
                    execution
                        .settle_startup_off_worker(serde_json::json!({"sessionId":"accepted"}), 2)
                        .await?;
                    Ok(())
                })
            },
            |_| panic!("off-worker settlement already completed the owner"),
        )
        .await;
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(fixture.current(&id).status, ActionStatus::Completed);
    assert_eq!(
        fixture.current(&id).result_summary.unwrap()["startupResult"]["sessionId"],
        "accepted"
    );
}

#[expect(
    clippy::disallowed_methods,
    reason = "The test owns both the actual producer and original managed consumer and awaits them together"
)]
#[tokio::test]
async fn discovered_plan_is_committed_before_ack_and_failed_observation_keeps_original_diagnostic()
{
    let fixture = Fixture::new(vec![]);
    let mut owner = ManagedExecution {
        receipt: fixture.begin().unwrap(),
    };
    let id = owner.id().clone();
    owner
        .receipt
        .dependency_step("dispatching", ActionStepStatus::Active, None)
        .unwrap();
    let (producer, mut receiver) = super::super::domain_progress::channel();
    let primary = ErrorScope::named("agentTurnFailed").message("actual child failed");
    let expected = serde_json::json!({"code": primary.code, "data": primary.diagnostic_data(), "message": primary.technical_detail});
    let produce = async {
        assert!(
            producer
                .admit_children(
                    "dispatching",
                    vec![ActionStep {
                        key: "dispatching".into(),
                        ..Default::default()
                    }]
                )
                .await
                .is_err()
        );
        producer
            .admit_children(
                "dispatching",
                vec![ActionStep {
                    key: "actual-resource".into(),
                    ..Default::default()
                }],
            )
            .await
            .unwrap();
        assert_eq!(
            fixture
                .current(&id)
                .steps
                .last()
                .unwrap()
                .parent_key
                .as_deref(),
            Some("dispatching")
        );
        producer.observe("actual-resource", ActionStepStatus::Active, None, None);
        producer.observe(
            "actual-resource",
            ActionStepStatus::Failed,
            Some(primary.technical_detail.clone()),
            Some(primary),
        );
        producer.observe(
            "actual-resource",
            ActionStepStatus::Failed,
            Some("late replacement".into()),
            Some(ErrorScope::named("agentTurnFailed").message("late replacement")),
        );
        producer.observe("actual-resource", ActionStepStatus::Completed, None, None);
        drop(producer);
    };
    let (_, errors) = tokio::join!(
        produce,
        owner.drain_domain_progress(&mut receiver, |_| Ok(()))
    );
    assert_eq!(errors.len(), 2);
    let stored = fixture.current(&id);
    let child = stored.steps.last().unwrap();
    assert_eq!(child.status, ActionStepStatus::Failed);
    assert_eq!(child.diagnostic.as_ref(), Some(&expected));
    assert_eq!(stored.steps[0].status, ActionStepStatus::Active);
}

#[test]
fn children_complete_does_not_settle_parent_or_bypass_its_commit() {
    let fixture = Fixture::new(vec![]);
    let mut owner = ManagedExecution {
        receipt: fixture.begin().unwrap(),
    };
    let id = owner.id().clone();
    owner
        .receipt
        .dependency_step("dispatching", ActionStepStatus::Active, None)
        .unwrap();
    owner
        .admit_children(
            "dispatching",
            vec![ActionStep {
                key: "effect".into(),
                ..Default::default()
            }],
        )
        .unwrap();
    owner.step("effect", || Ok(())).unwrap();
    let before = fixture.current(&id);
    assert_eq!(before.steps[0].status, ActionStepStatus::Active);
    assert_eq!(
        before.steps.last().unwrap().status,
        ActionStepStatus::Completed
    );
    fixture.reject_completed_receipt();
    assert!(owner.receipt.complete(None, None).is_err());
    let after = fixture.current(&id);
    assert_eq!(after.status, ActionStatus::Active);
    assert_eq!(after.steps[0].status, ActionStepStatus::Active);
    assert_eq!(
        after.steps.last().unwrap().status,
        ActionStepStatus::Completed
    );
}

#[test]
fn synchronous_owner_drives_async_admission_and_receipt_without_detached_worker() {
    let fixture = Fixture::new(vec![]);
    let mut owner = ManagedExecution {
        receipt: fixture.begin().unwrap(),
    };
    let id = owner.id().clone();
    owner
        .receipt
        .dependency_step("dispatching", ActionStepStatus::Active, None)
        .unwrap();
    let (result, projection_errors) = owner.domain_progress(|producer| async move {
        producer
            .admit_children(
                "dispatching",
                vec![ActionStep {
                    key: "actual-async-operation".into(),
                    ..Default::default()
                }],
            )
            .await
            .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))?;
        producer.observe(
            "actual-async-operation",
            ActionStepStatus::Active,
            None,
            None,
        );
        producer.observe(
            "actual-async-operation",
            ActionStepStatus::Completed,
            Some("actual result".into()),
            None,
        );
        Ok::<_, ScopedError>("domain result")
    });
    assert_eq!(result.unwrap(), "domain result");
    assert!(projection_errors.is_empty());
    let stored = fixture.current(&id);
    assert_eq!(
        stored.steps.last().unwrap().status,
        ActionStepStatus::Completed
    );
    assert_eq!(stored.steps[0].status, ActionStepStatus::Active);
}

#[test]
fn duplicate_active_observation_is_noop_but_new_detail_and_diagnostic_are_recorded() {
    let fixture = Fixture::new(vec![]);
    let mut receipt = fixture.begin().unwrap();
    let id = receipt.id().clone();
    let original = ErrorScope::named("agentTurnFailed").message("actual observation");
    receipt
        .dependency_step_with_diagnostic(
            "dispatching",
            ActionStepStatus::Active,
            Some("waiting".into()),
            Some(&original),
        )
        .unwrap();
    let first = fixture.current(&id);
    for _ in 0..3 {
        receipt
            .dependency_step_with_diagnostic(
                "dispatching",
                ActionStepStatus::Active,
                Some("waiting".into()),
                Some(&original),
            )
            .unwrap();
    }
    assert_eq!(fixture.current(&id), first);
    receipt
        .dependency_step_with_diagnostic(
            "dispatching",
            ActionStepStatus::Active,
            Some("new actual detail".into()),
            Some(&original),
        )
        .unwrap();
    let refined = fixture.current(&id);
    assert_eq!(refined.revision, first.revision + 1);
    assert_eq!(refined.steps[0].started_at_ms, first.steps[0].started_at_ms);
    assert_eq!(
        refined.steps[0].detail.as_deref(),
        Some("new actual detail")
    );
    let updated_error = ErrorScope::named("agentTurnFailed").message("new actual diagnostic");
    receipt
        .dependency_step_with_diagnostic(
            "dispatching",
            ActionStepStatus::Active,
            Some("new actual detail".into()),
            Some(&updated_error),
        )
        .unwrap();
    let updated = fixture.current(&id);
    assert_eq!(updated.revision, refined.revision + 1);
    assert_ne!(updated.steps[0].diagnostic, refined.steps[0].diagnostic);
    assert_eq!(updated.steps[0].started_at_ms, first.steps[0].started_at_ms);
}

#[expect(
    clippy::disallowed_methods,
    reason = "This test awaits the real receipt worker and reads back its committed result"
)]
#[tokio::test]
async fn draft_openspec_blocked_receipt_settles_without_starting_or_fencing_a_new_request() {
    use sdable_core::action::startup::{DRAFT_OPENSPEC_CHECK, draft_openspec_blocked_check};
    use sdable_core::authority::CreateChangeInput;
    use sdable_core::checks::{CheckConclusion, CheckReason};
    use std::ops::ControlFlow;
    let fixture = Fixture::new(vec![]);
    let authority = &fixture.change_controller().authority;
    let draft = authority
        .write_owned(&fixture.project, |repository| {
            repository
                .create_change(
                    &fixture.project,
                    "draft-for-openspec".to_owned().into(),
                    CreateChangeInput {
                        title: "Draft with an outdated OpenSpec Definition".into(),
                        description: "The start must not create an Attempt".into(),
                        ..Default::default()
                    },
                )
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let change = draft.id.clone();
    let original =
        serde_json::json!({"expectedRevision": draft.revision, "expectedCommit": "original"});
    let mut receipt = TypedActionDispatch::begin_bound_in(
        &fixture,
        ActionKey::ApproveAndRun,
        fixture.project.clone(),
        Some(change.as_str().into()),
        ActionActor::Human,
        Duration::from_secs(30),
        None,
        None,
        Some("original".into()),
        Some(serde_json::json!({"startupRequest": original})),
    )
    .unwrap();
    receipt
        .update(|action| action.steps = sdable_core::action::startup::plan(&[]).unwrap())
        .unwrap();
    let execution = ManagedExecution::from_receipt(receipt);
    let id = execution.id().clone();
    let check = crate::check_projection::settled(
        DRAFT_OPENSPEC_CHECK,
        "OpenSpec",
        CheckConclusion::Blocked {
            reason: CheckReason::new("definitionNeedsRevision", "preserve existing scenarios"),
        },
    );
    let expected = check.clone();
    let result: ControlFlow<_, ()> = execution
        .execute_async(
            |execution| {
                Box::pin(async move {
                    execution
                        .draft_preflight_blocking(|_| Ok(ControlFlow::Break(check)))
                        .await
                })
            },
            |_| (None, None),
        )
        .await
        .unwrap();
    assert_eq!(result, ControlFlow::Break(expected.clone()));
    let action = fixture.current(&id);
    assert_eq!(action.steps[0].status, ActionStepStatus::Completed);
    assert_eq!(
        action.result_summary.as_ref().unwrap()["startupRequest"],
        original
    );
    assert_eq!(draft_openspec_blocked_check(&action), Some(expected));
    assert!(
        sdable_core::action::startup::unfinished_plan(
            &[action.clone()],
            &action.project_id,
            &change
        )
        .unwrap()
        .is_none()
    );
    let after = authority
        .read_owned(&fixture.project, |repository| {
            repository
                .change(&fixture.project, &change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    assert_eq!(after, draft);
}
