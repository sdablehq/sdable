#![cfg(test)]
use super::*;
use crate::control_plane::task_supervisor::TaskOutcome;

#[test]
fn project_failure_retains_activating_projection_and_does_not_open_shared_lifecycle() {
    let id = ProjectId::from("candidate".to_owned());
    let mut snapshot = PreparationSnapshot::new("project:candidate".into(), Some(id), 0);
    let lifecycle = snapshot.project_lifecycle.clone().unwrap();
    snapshot.lifecycle("Activating");
    let mut error = PROJECT_SCOPE.message("activation failed");
    error.handling_failed(PROJECT_SCOPE.message("cleanup failed"));
    snapshot.finish(Some(error));
    let value = serde_json::to_value(snapshot).unwrap();
    assert_eq!(value["lifecyclePhase"], "Activating");
    assert_eq!(value["status"], "blocked");
    assert_eq!(
        value["error"]["data"]["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(!lifecycle.is_active());
}

#[test]
fn owner_recovery_failure_finishes_ready_and_active_without_blocking_projection() {
    let id = ProjectId::from("recovery".to_owned());
    let mut snapshot = PreparationSnapshot::new("project:recovery".into(), Some(id.clone()), 0);
    snapshot.lifecycle("Activating");
    snapshot.record_post_activation_recovery(
        project_data::PostActivationRecoveryOutcome::from_action_failure(
            sdable_core::authority::ActionRecoveryFailure::project_level(
                &id,
                ErrorScope::named("changeStartupFailed")
                    .message("Change cleanup recovery failed")
                    .into(),
            ),
        ),
    );
    snapshot.finish(None);
    let value = serde_json::to_value(&snapshot).unwrap();
    assert_eq!(value["status"], "ready");
    assert_eq!(value["lifecyclePhase"], "Active");
    assert!(value["error"].is_null());
    assert_eq!(value["postActivationRecovery"]["status"], "failed");
    assert_eq!(
        value["postActivationRecovery"]["failures"][0]["owner"],
        "changeLifecycle"
    );
    assert_eq!(
        value["postActivationRecovery"]["failures"][0]["reference"]["kind"],
        "change"
    );
    assert_eq!(
        value["postActivationRecovery"]["failures"][0]["retryKey"],
        "changeActionRecovery:recovery"
    );
    snapshot.begin_post_activation_recovery_retry().unwrap();
    assert!(
        serde_json::to_value(snapshot).unwrap()["postActivationRecovery"]
            .get("inflight")
            .is_none()
    );
}

#[test]
fn replacement_request_has_fresh_identity_and_newer_scope_revision() {
    let mut first = PreparationSnapshot::new("application".into(), None, 0);
    first.advance("Backup".into());
    first.finish(Some(APP_SCOPE.message("write interrupted")));
    let second = PreparationSnapshot::new("application".into(), None, first.revision + 1);
    assert_ne!(first.request_id, second.request_id);
    assert!(second.revision > first.revision);
    assert_eq!(second.status, "preparing");
    assert_eq!(first.status, "blocked");
}

#[test]
fn background_snapshot_and_command_rejection_share_full_failure_and_retry_clears_it() {
    use crate::storage_upgrade::StorageUpgradeStepSnapshot;
    use serde_json::json;
    let mut original = PROJECT_SCOPE.source(std::io::Error::other("exact storage cause"));
    original.context = json!({"store": "project.layout", "sourceVersion": 2, "detail": "kept"});
    original.handling_failed(APP_SCOPE.message("progress reporting also failed"));
    let expected = serde_json::to_value(CommandError::Failure(original.clone())).unwrap();
    let mut snapshot = PreparationSnapshot::new("project:test".into(), None, 0);
    snapshot.set_object(StorageUpgradeObjectSnapshot::new(
        "project.layout",
        "1",
        "2",
        Some("1".into()),
        vec![StorageUpgradeStepSnapshot {
            id: "layout-1-2".into(),
            source_version: "1".into(),
            target_version: "2".into(),
            status: UpgradeStatus::Active,
            phase: Some("Convert".into()),
            error: None,
        }],
    ));
    snapshot.finish(Some(original));
    let event = serde_json::to_value(&snapshot).unwrap();
    let readback = serde_json::to_value(snapshot.clone()).unwrap();
    assert_eq!(event, readback);
    assert_eq!(event["error"], expected);
    assert_eq!(event["objects"][0]["error"], expected);
    assert_eq!(event["objects"][0]["steps"][0]["error"], expected);
    assert_eq!(event["status"], "blocked");
    assert_eq!(
        event["error"]["data"]["handlingErrors"][0]["data"]["technicalDetail"],
        "progress reporting also failed"
    );
    let mut retry = PreparationSnapshot::new("project:test".into(), None, snapshot.revision + 1);
    retry.finish(None);
    let done = serde_json::to_value(retry).unwrap();
    assert_eq!(done["status"], "ready");
    assert!(done["error"].is_null());
}

#[test]
fn root_received_preparation_outcomes_finish_original_snapshot_and_release_active() {
    use crate::control_plane::task_supervisor::{TaskLifetime, TaskSupervisor};
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    for mode in ["success", "ordinary", "panic"] {
        let preparation = Arc::new(StartupPreparation::default());
        preparation.active.fetch_add(1, Ordering::AcqRel);
        let owned = Arc::clone(&preparation);
        let primary = APP_SCOPE.message("ordinary preparation failure");
        let primary_id = primary.error_id().unwrap().to_owned();
        let root = TaskSupervisor::new(runtime.handle().clone(), || {}, |_| {});
        root.submit(
            "preparationComponentTest",
            TaskLifetime::Work,
            async move {
                TaskOutcome::from_scoped_result(match mode {
                    "panic" => panic!("component work panicked"),
                    "ordinary" => Err(primary),
                    _ => Ok(()),
                })
            },
            move |outcome| async move {
                let _active = ActivePreparation(&owned.active);
                owned.finish_application(outcome.and_then(|result| result).err())?;
                Ok(())
            },
        )
        .unwrap();
        runtime
            .block_on(root.finish_work(std::time::Duration::from_secs(3)))
            .unwrap();
        assert!(!preparation.is_preparing());
        let snapshot = preparation.application().unwrap();
        assert_ne!(snapshot.status, "preparing");
        if mode == "ordinary" {
            assert_eq!(
                snapshot.error.unwrap().failure().error_id(),
                Some(primary_id.as_str())
            );
        } else if mode == "panic" {
            assert_eq!(
                snapshot.error.unwrap().failure().code,
                ErrorScope::named("hostTaskPanicked").descriptor().code
            );
        } else {
            assert_eq!(snapshot.status, "ready");
        }
    }
}

#[test]
fn terminal_state_failure_retains_the_observed_preparation_error() {
    let owner = StartupPreparation::default();
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = owner.application.lock().unwrap();
        panic!("poison terminal snapshot owner");
    }));
    let primary = APP_SCOPE.message("known preparation failure");
    let id = primary.error_id().unwrap().to_owned();
    let failure = owner.finish_application(Some(primary)).unwrap_err();
    assert_eq!(failure.error_id(), Some(id.as_str()));
    assert_eq!(
        failure.minimal_diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}
