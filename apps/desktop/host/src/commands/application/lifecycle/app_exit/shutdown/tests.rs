#![cfg(test)]
use super::*;
use std::time::Duration;

#[test]
fn observed_shutdown_reports_original_failure() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let owner = Arc::new(TaskSupervisor::new(runtime.handle().clone(), || {}, |_| {}));
    let failure = ErrorScope::named("projectPreparation").message("actual close failed");
    let expected = failure.error_id().unwrap().to_owned();
    let observed = Arc::new(std::sync::Mutex::new(None));
    let receiver = observed.clone();
    let mut batch = ShutdownBatch::new(owner.clone());
    batch.start_report_observed(
        "candidate",
        "candidate",
        None,
        async move { CloseReport::failed(failure.into()) },
        move |result| {
            let error = match result {
                Err(error) => Some(error.clone()),
                Ok(report) => report.failures.first().map(|failure| {
                    ErrorScope::named("projectPreparation").capture(failure.error.clone())
                }),
            };
            if let Some(error) = error {
                *receiver.lock().unwrap() = error.error_id().map(str::to_owned);
            }
        },
    );
    runtime
        .block_on(owner.finish_all(Duration::from_millis(100)))
        .unwrap();
    assert_eq!(observed.lock().unwrap().as_deref(), Some(expected.as_str()));
    let reports = runtime.block_on(batch.collect());
    assert_eq!(reports.len(), 1);
    assert!(!reports[0].1.settled());
}

#[test]
fn independent_close_results_survive_a_dropped_round_observer() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let owner = Arc::new(TaskSupervisor::new(runtime.handle().clone(), || {}, |_| {}));
    let (release, wait) = oneshot::channel();
    let (fast_tx, fast_rx) = oneshot::channel();
    let mut batch = ShutdownBatch::new(Arc::clone(&owner));
    batch.start_report("slow", "slow", async {
        wait.await.unwrap();
        CloseReport::default()
    });
    batch.start_report("fast", "fast", async {
        fast_tx.send(()).unwrap();
        CloseReport::default()
    });
    drop(batch);
    runtime.block_on(async {
        tokio::time::timeout(Duration::from_secs(1), fast_rx)
            .await
            .unwrap()
            .unwrap();
    });
    release.send(()).unwrap();
    runtime
        .block_on(owner.finish_all(Duration::from_secs(1)))
        .unwrap();
}

#[test]
fn preview_exit_projection_keeps_whole_owner_failure_unscoped_and_pending() {
    use crate::control_plane::preview::stopping::AttemptStopOutcome;
    let project = crate::ProjectId::from("project:preview".to_owned());
    let attempt = sdable_core::authority::AttemptId::from("attempt:native".to_owned());
    let instance = sdable_core::runtime_instance::ServiceRuntimeRef::new(
        attempt.clone(),
        sdable_core::runtime::ServiceId::parse("failed-a").unwrap(),
    );
    let whole =
        ErrorScope::named("previewResourceManagementFailed").message("whole owner unavailable");
    let whole_id = whole.error_id().unwrap().to_owned();
    let specific = ErrorScope::named("previewResourceManagementFailed").message("A failed");
    let specific_id = specific.error_id().unwrap().to_owned();
    let outcome = AttemptStopOutcome {
        pending: vec![instance.clone()],
        failures: vec![(instance, specific.into())],
        unscoped_failures: vec![whole.into()],
        ..Default::default()
    };
    let report = OwnerCloseResult::Preview(project, attempt, Ok(outcome)).report();
    assert_eq!(report.pending.len(), 1);
    assert!(report.pending[0].contains("failed-a"));
    assert_eq!(report.failures.len(), 2);
    let global = report
        .failures
        .iter()
        .find(|failure| failure.resource.is_none())
        .unwrap();
    assert_eq!(
        ErrorScope::named("resolve_app_exit")
            .capture(global.error.clone())
            .error_id(),
        Some(whole_id.as_str())
    );
    let resource = report
        .failures
        .iter()
        .find(|failure| failure.resource.is_some())
        .unwrap();
    assert_eq!(
        resource.resource.as_ref().unwrap().service.as_deref(),
        Some("failed-a")
    );
    assert_eq!(
        ErrorScope::named("resolve_app_exit")
            .capture(resource.error.clone())
            .error_id(),
        Some(specific_id.as_str())
    );
    assert!(!report.settled());
    let mut failures = super::super::ExitFailures::default();
    for failure in report.failures {
        failures.record(failure.resource, failure.summary, failure.error);
    }
    let final_report = failures.into_result(0, report.recovery);
    let primary = ErrorScope::named("resolve_app_exit")
        .capture(final_report.failure(ErrorScope::named("resolve_app_exit")));
    assert_eq!(primary.error_id(), Some(specific_id.as_str()));
    assert!(primary.diagnostic_data().to_string().contains(&whole_id));
}
