#![cfg(test)]
use super::*;
use crate::{commands::app_exit::AppExitResult, response::CommandError};
use serde_json::json;

#[test]
fn update_failure_keeps_one_identity_in_status_and_command_response() {
    let scope = ErrorScope::named("download_app_update");
    let source = scope.message("signature check failed");
    let error_id = source.error_id().unwrap().to_owned();
    let mut status = UpdateStatus::default();

    let returned = record_failure(&mut status.error, scope, source.into());
    let status_error = status.error.expect("failure is visible in update status");
    assert_eq!(status_error.completed().data["errorId"], error_id);

    let command_error = CommandError::Failure(crate::response::transport_error(scope, returned));
    let command_response = serde_json::to_value(command_error).unwrap();
    assert_eq!(command_response["data"], status_error.completed().data);
    assert_eq!(command_response["data"]["errorId"], error_id);
}

#[test]
fn stopped_failure_rehydration_keeps_the_exit_primary_identity_for_command_error() {
    let primary = ErrorScope::named("resolve_app_exit").message("Preview cleanup failed");
    let error_id = primary.error_id().unwrap().to_owned();
    let diagnostic = AppResponse::failure(OutputLocale::EnUs, primary);
    let stopped = AppExitResult {
        stopped_project_count: 0,
        failures: vec!["attempt:web: Preview cleanup failed".into()],
        notices: Vec::new(),
        diagnostics: vec![diagnostic],
        connection_recovery: Vec::new(),
    };

    let scope = ErrorScope::named("install_app_update");
    let returned = stopped.failure(scope);
    let command_response = serde_json::to_value(CommandError::Failure(
        crate::response::transport_error(scope, returned),
    ))
    .unwrap();
    assert_eq!(command_response["data"]["errorId"], error_id);
    assert_eq!(
        command_response["data"]["context"]["exitDiagnostics"][0]["data"]["errorId"],
        error_id
    );
}

#[test]
fn update_requires_actual_owner_reap_even_without_a_shutdown_error() {
    let stopped = AppExitResult {
        stopped_project_count: 1,
        failures: Vec::new(),
        notices: vec!["Preview web is still closing".into()],
        diagnostics: Vec::new(),
        connection_recovery: Vec::new(),
    };
    let error =
        super::require_stopped_for_update(&stopped, ErrorScope::named("install_app_update"))
            .unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("Preview web is still closing")
    );
    let complete = AppExitResult {
        notices: Vec::new(),
        ..stopped
    };
    assert!(
        super::require_stopped_for_update(&complete, ErrorScope::named("install_app_update"),)
            .is_ok()
    );
}

#[test]
fn status_projection_is_an_app_response_with_a_stable_failure_shape() {
    let mut status = UpdateStatus::default();
    let scope = ErrorScope::named("install_app_update");
    let _ = record_failure(
        &mut status.error,
        scope,
        ErrorInput::from("package verification failed"),
    );

    let value = serde_json::to_value(status).unwrap();
    assert_eq!(value["error"]["code"], 90105);
    assert_eq!(value["error"]["data"]["handlingErrors"], json!([]));
    assert!(value["error"]["data"]["errorId"].as_str().is_some());
}

#[test]
fn changed_activity_requires_a_new_confirmation_even_when_counts_match() {
    use crate::control_plane::exit::AppExitPhase;
    let config = crate::application_configuration::ApplicationConfiguration::embedded().unwrap();
    let owner = AppUpdate::new(config.environment, config.updater);
    let mut status = UpdateStatus {
        version: Some("99.0.0".into()),
        downloaded: 10,
        ..Default::default()
    };
    let mut snapshot = AppExitRequest::empty(AppExitPhase::AwaitingDecision);
    snapshot.agent_turn_count = 1;
    snapshot.scope_identity = "turn-one".into();
    review(&owner, &mut status, &snapshot);
    let first = status.confirmation.clone().unwrap();
    assert!(scope_matches(&first, &snapshot));
    snapshot.scope_identity = "turn-two".into();
    assert!(!scope_matches(&first, &snapshot));
    review(&owner, &mut status, &snapshot);
    let next = status.confirmation.unwrap();
    assert!(next.revision > first.revision);
    assert!(scope_matches(&next, &snapshot));
}

#[test]
fn install_admission_preserves_download_failure_and_newer_confirmation() {
    let config = crate::application_configuration::ApplicationConfiguration::embedded().unwrap();
    let owner = AppUpdate::new(config.environment, config.updater);
    let failed = ErrorScope::named("download_app_update").message("signature check failed");
    let error_id = failed.error_id().unwrap().to_owned();
    {
        let mut status = owner.status.lock().unwrap();
        status.phase = "failed".into();
        status.error = Some(AppResponse::failure(OutputLocale::EnUs, failed));
    }
    assert!(owner.install_status(None).is_err());
    let after = owner.snapshot().unwrap().update;
    assert_eq!(after.phase, "failed");
    assert_eq!(after.error.unwrap().completed().data["errorId"], error_id);

    let mut snapshot =
        AppExitRequest::empty(crate::control_plane::exit::AppExitPhase::AwaitingDecision);
    let old = {
        let mut status = owner.status.lock().unwrap();
        snapshot.scope_identity = "first".into();
        review(&owner, &mut status, &snapshot);
        let old = status.confirmation.clone().unwrap();
        snapshot.scope_identity = "second".into();
        review(&owner, &mut status, &snapshot);
        old
    };
    let current = owner.snapshot().unwrap().update.confirmation.unwrap();
    let reason = owner.install_status(Some(&old)).err().unwrap();
    assert!(
        ErrorScope::named("install_app_update")
            .capture(reason)
            .to_string()
            .contains("stale")
    );
    let after = owner.snapshot().unwrap().update;
    assert_eq!(after.phase, "awaitingConfirmation");
    assert!(after.confirmation.as_ref() == Some(&current));
}

#[cfg(target_os = "macos")]
#[path = "../../../../../../../../quality/cases/rust/desktop/commands/app_update_tests.rs"]
mod transport;

#[test]
fn disabled_update_rejects_actions_without_changing_owner_state() {
    let config = crate::application_configuration::ApplicationConfiguration::embedded().unwrap();
    let mut updater = config.updater;
    updater.enabled = false;
    let owner = AppUpdate::new(config.environment, updater);
    for action in [
        "check_app_update",
        "download_app_update",
        "install_app_update",
    ] {
        let scope = ErrorScope::named(action);
        let error = owner.require_enabled(scope).unwrap_err();
        let response = AppResponse::failure(OutputLocale::EnUs, scope.capture(error));
        assert!(
            response.completed().data["technicalDetail"]
                .as_str()
                .unwrap()
                .contains("disabled")
        );
        assert_eq!(response.completed().code, scope.descriptor().code.get());
        let state = owner.read_status_for_test();
        assert_eq!(state.phase, "disabled");
        assert!(state.disabled_reason.is_some());
        assert!(owner.package.lock().unwrap().is_none());
    }
}

#[test]
fn update_return_reopens_before_real_maintenance_recovery_for_success_error_and_unwind() {
    use crate::control_plane::{exit::ExitCoordinator, task_supervisor::TaskSupervisor};
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    for outcome in 0..3 {
        let owner = TaskSupervisor::new(runtime.handle().clone(), || {}, |_| {});
        let exit = ExitCoordinator::default();
        struct Fence<'a>(&'a ExitCoordinator);
        impl Drop for Fence<'_> {
            fn drop(&mut self) {
                self.0.finish_update();
            }
        }
        exit.begin_update().unwrap();
        let primary = ErrorScope::named("install_app_update").message("install failed");
        let id = primary.error_id().unwrap().to_owned();
        let result = runtime.block_on(receive_update_return(
            ErrorScope::named("install_app_update"),
            async {
                let _fence = Fence(&exit);
                owner.stop_maintenance();
                match outcome {
                    0 => Ok(()),
                    1 => Err(primary.into()),
                    _ => panic!("installer unwind"),
                }
            },
            || async {
                owner
                    .resume_maintenance(&exit, Duration::from_secs(1), || Ok(()))
                    .await?;
                Ok(())
            },
        ));
        assert!(!owner.maintenance_stopping());
        exit.admit(|| Ok(())).unwrap();
        match outcome {
            0 => result.unwrap(),
            1 => assert_eq!(
                ErrorScope::named("install_app_update")
                    .capture(result.unwrap_err())
                    .error_id()
                    .unwrap(),
                id
            ),
            _ => {
                assert!(result.is_err());
            }
        }
        assert!(
            !runtime
                .block_on(
                    owner.resume_maintenance(&exit, Duration::from_secs(1), || panic!(
                        "duplicate recovery"
                    ))
                )
                .unwrap()
        );
    }
}

#[test]
fn update_recovery_error_and_unwind_preserve_original_failure() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let scope = ErrorScope::named("install_app_update");
    for unwind in [false, true] {
        let primary = scope.message("install failed");
        let id = primary.error_id().unwrap().to_owned();
        let error = runtime
            .block_on(receive_update_return(
                scope,
                async { Err::<(), _>(primary.into()) },
                || async {
                    if unwind {
                        panic!("recovery unwind");
                    }
                    Err(scope.message("recovery failed").into())
                },
            ))
            .unwrap_err();
        let error = scope.capture(error);
        assert_eq!(error.error_id().unwrap(), id);
        assert_eq!(
            error.minimal_diagnostic_data()["handlingErrors"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }
}
