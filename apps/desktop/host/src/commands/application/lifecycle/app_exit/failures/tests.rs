#![cfg(test)]
use super::*;
use sdable_core::error::ErrorScope;
use serde_json::json;

#[test]
fn cleanup_retry_and_pending_observation_stay_with_the_first_resource_failure() {
    let source = ErrorScope::named("stop_project_execution").message("manifest missing");
    let first_id = source.error_id().unwrap().to_owned();
    let retry = ErrorScope::named("resolve_app_exit").message("manifest missing");
    let retry_id = retry.error_id().unwrap().to_owned();
    let mut report = ExitFailures::default();
    report.record(
        Some(ExitResource::project_failure(
            "project:a",
            "attemptServices",
            "attempt:a",
            Some("web"),
        )),
        "Project stop: attempt:a could not stop".into(),
        source.into(),
    );
    report.record(
        Some(ExitResource::preview("project:a", "attempt:a", "web")),
        "Fallback Preview cleanup failed".into(),
        retry.into(),
    );
    report.pending(
        ExitResource::preview("project:a", "attempt:a", "web"),
        "Preview cleanup is not confirmed".into(),
    );
    let (summaries, diagnostics) = report.into_parts();
    assert_eq!(summaries.len(), 1);
    assert_eq!(diagnostics.len(), 1);
    let primary = &diagnostics[0];
    assert_eq!(primary.completed().data["errorId"], first_id);
    assert_eq!(
        primary.completed().data["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        primary.completed().data["handlingErrors"][0]["data"]["errorId"],
        retry_id
    );
    assert_ne!(first_id, retry_id);
    assert!(
        primary.completed().data["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|source| { source["message"] == "Preview cleanup is not confirmed" })
    );
    assert_eq!(
        primary.completed().data["technicalDetail"],
        "manifest missing"
    );
}

#[test]
fn independent_resources_and_actual_new_attempts_are_not_text_deduplicated() {
    let scope = ErrorScope::named("resolve_app_exit");
    let mut report = ExitFailures::default();
    for project in ["project:a", "project:b"] {
        report.record(
            Some(ExitResource::preview(project, "attempt:same", "web")),
            "same text".into(),
            scope.message("same text").into(),
        );
    }
    let (_, first) = report.into_parts();
    assert_eq!(first.len(), 2);
    assert_ne!(
        first[0].completed().data["errorId"],
        first[1].completed().data["errorId"]
    );
    let mut next = ExitFailures::default();
    next.record(
        Some(ExitResource::preview("project:a", "attempt:same", "web")),
        "same text".into(),
        scope.message("same text").into(),
    );
    assert_ne!(
        next.into_parts().1[0].completed().data["errorId"],
        first[0].completed().data["errorId"]
    );
}

#[test]
fn an_unobserved_pending_resource_still_blocks_exit_and_success_has_no_report() {
    let successful = ExitFailures::default();
    assert!(successful.is_empty());
    assert_eq!(successful.into_parts().0, Vec::<String>::new());
    let mut report = ExitFailures::default();
    report.pending(
        ExitResource::preview("project:a", "attempt:a", "web"),
        "cleanup unconfirmed".into(),
    );
    assert!(!report.is_empty());
    let (summaries, diagnostics) = report.into_parts();
    assert_eq!(summaries, ["cleanup unconfirmed"]);
    assert!(
        diagnostics[0].completed().data["errorId"]
            .as_str()
            .is_some()
    );
    assert_eq!(diagnostics[0].completed().data["handlingErrors"], json!([]));
}

#[test]
fn classification_before_exit_observation_matches_the_command_rejection() {
    let observed = exit_failure(ErrorInput::from("ownership unavailable"));
    let diagnostic = AppResponse::failure(OutputLocale::EnUs, observed.clone());
    let response = serde_json::to_value(crate::response::CommandError::Failure(observed)).unwrap();
    assert_eq!(response["data"], diagnostic.completed().data);
    assert!(response["data"]["errorId"].as_str().is_some());
}

#[test]
fn different_services_in_one_attempt_remain_independent_resources() {
    let mut report = ExitFailures::default();
    for service in ["web", "database"] {
        report.record(
            Some(ExitResource::preview("project", "attempt", service)),
            format!("{service} cleanup failed"),
            ErrorScope::named("stop_change_execution")
                .message("same failure")
                .into(),
        );
        report.pending(
            ExitResource::preview("project", "attempt", service),
            format!("{service} still pending"),
        );
    }
    let (summaries, diagnostics) = report.into_parts();
    assert_eq!(summaries.len(), 2);
    assert_ne!(
        diagnostics[0].completed().data["errorId"],
        diagnostics[1].completed().data["errorId"]
    );
    for diagnostic in diagnostics {
        assert!(
            diagnostic.completed().data["handlingErrors"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn later_inventory_or_progress_failure_retains_the_collected_report() {
    let primary = ErrorScope::named("stop_change_execution").message("cleanup failed");
    let primary_id = primary.error_id().unwrap().to_owned();
    let mut report = ExitFailures::default();
    report.record(
        Some(ExitResource::preview("project", "attempt", "web")),
        "web cleanup failed".into(),
        primary.into(),
    );
    assert!(
        report
            .observe::<()>(
                Err("inventory unavailable".into()),
                "Could not confirm cleanup"
            )
            .is_none()
    );
    let result = report.into_result(2, vec!["session preserved".into()]);
    assert_eq!(result.failures, ["web cleanup failed"]);
    assert_eq!(result.stopped_project_count, 2);
    assert_eq!(result.connection_recovery, ["session preserved"]);
    assert_eq!(
        result.diagnostics[0].completed().data["errorId"],
        primary_id
    );
    assert_eq!(
        result.diagnostics[0].completed().data["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let mut no_primary = ExitFailures::default();
    assert_eq!(no_primary.observe(Ok(7), "inventory"), Some(7));
    assert!(no_primary.is_empty());
    assert!(
        no_primary
            .observe::<()>(
                Err("progress unavailable".into()),
                "Could not publish progress"
            )
            .is_none()
    );
    assert_eq!(no_primary.into_parts().1.len(), 1);
}

#[test]
fn failed_final_publication_preserves_primary_and_all_resource_diagnostics() {
    let mut report = ExitFailures::default();
    for service in ["web", "database"] {
        report.record(
            Some(ExitResource::preview("project", "attempt", service)),
            service.into(),
            ErrorScope::named("stop_change_execution")
                .message(service)
                .into(),
        );
    }
    let result = report.into_result(0, vec![]);
    let coordinator = crate::control_plane::exit::ExitCoordinator::default();
    let error = super::super::publish_failure_result(&result, |failures, diagnostics| {
        coordinator.fail_with_report(failures, diagnostics, &[])?;
        Err("event transport unavailable".into())
    })
    .unwrap_err();
    let state = coordinator.request().unwrap().unwrap();
    let command = serde_json::to_value(crate::response::CommandError::Failure(error)).unwrap();
    assert_eq!(
        state.diagnostics[0].completed().data["errorId"],
        command["data"]["errorId"]
    );
    assert_eq!(
        command["data"]["context"]["exitDiagnostics"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        command["data"]["handlingErrors"].as_array().unwrap().len(),
        1
    );
    assert_ne!(
        command["data"]["handlingErrors"][0]["data"]["errorId"],
        command["data"]["errorId"]
    );
    assert!(super::super::publish_failure_result(&result, |_, _| Ok(())).is_ok());
}
