#![cfg(test)]
use super::*;

#[test]
fn first_observation_failure_wins_over_later_cancellation() {
    let now = Instant::now();
    let progress = CleanupProgress::new(now, now + Duration::from_secs(600), false, None).unwrap();
    let first = sdable_core::error::ErrorScope::named("gitOperationFailed")
        .message("first observation failure");
    let id = first.error_id().unwrap().to_owned();
    let _ = progress.stop(first.into());
    let mut cancel =
        sdable_core::error::ErrorScope::named("processTaskFailed").message("cancel signal");
    cancel.context["observedCancellationSignal"] = serde_json::json!(true);
    let result = sdable_core::error::ErrorScope::named("gitOperationFailed")
        .capture(progress.stopped(&cancel.into()));
    assert_eq!(result.error_id(), Some(id.as_str()));
    assert!(
        !result.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn raw_observation_failure_has_one_identity_at_first_lock() {
    let now = Instant::now();
    let progress = CleanupProgress::new(now, now + Duration::from_secs(600), false, None).unwrap();
    progress.stage(CleanupStage::Deleting).unwrap();
    let error = progress
        .observe(b"{\"successful_deletions\":0,\"last_success_monotonic_ns\":0}\n")
        .unwrap_err();
    let producer =
        sdable_core::error::ErrorScope::named("processTaskFailed").capture(error.clone());
    let snapshot = progress.snapshot().unwrap().failure.unwrap();
    let result =
        sdable_core::error::ErrorScope::named("gitOperationFailed").capture(progress.stop(error));
    assert_eq!(producer.error_id(), snapshot.error_id());
    assert_eq!(producer.error_id(), result.error_id());
}

#[test]
fn untyped_stops_and_invalid_frames_receive_one_identity() {
    let now = Instant::now();
    for raw in [
        ErrorInput::message("raw"),
        ErrorInput::source(std::io::Error::other("raw")),
    ] {
        let progress =
            CleanupProgress::new(now, now + Duration::from_secs(600), false, None).unwrap();
        let stopped = progress.stop(raw);
        let one =
            sdable_core::error::ErrorScope::named("processTaskFailed").capture(stopped.clone());
        let two = progress.snapshot().unwrap().failure.unwrap();
        assert_eq!(one.error_id(), two.error_id());
        assert_eq!(
            one.error_id(),
            sdable_core::error::ErrorScope::named("acceptFailed")
                .capture(stopped)
                .error_id()
        );
    }
    let progress = CleanupProgress::new(now, now + Duration::from_secs(600), false, None).unwrap();
    progress.stage(CleanupStage::Deleting).unwrap();
    let error = progress.observe(b"not-json\n").unwrap_err();
    assert_eq!(
        sdable_core::error::ErrorScope::named("processTaskFailed")
            .capture(error)
            .error_id(),
        progress.snapshot().unwrap().failure.unwrap().error_id()
    );
}

#[test]
fn cancellation_without_prior_failure_preserves_signal_identity() {
    let now = Instant::now();
    let progress = CleanupProgress::new(now, now + Duration::from_secs(600), false, None).unwrap();
    let mut signal = sdable_core::error::ErrorScope::named("processTaskFailed").message("cancel");
    signal.context["observedCancellationSignal"] = serde_json::json!(true);
    let id = signal.error_id().unwrap().to_owned();
    let returned = sdable_core::error::ErrorScope::named("processTaskFailed")
        .capture(progress.stopped(&signal.into()));
    assert_eq!(returned.error_id(), Some(id.as_str()));
    assert_eq!(returned.context["observedCancellationSignal"], true);
    assert!(progress.snapshot().unwrap().failure.is_none());
}

#[test]
fn stopped_progress_preserves_late_handling_diagnostics_without_duplicates() {
    let now = Instant::now();
    let progress = CleanupProgress::new(now, now + Duration::from_secs(600), false, None).unwrap();
    let primary =
        sdable_core::error::ErrorScope::named("gitOperationTimedOut").message("original stop");
    let id = primary.error_id().unwrap().to_owned();
    let _ = progress.stop(primary.clone().into());
    let mut enhanced = primary;
    enhanced.handling_failed(
        sdable_core::error::ErrorScope::named("acceptStopUnconfirmed").message("still running"),
    );
    let first = progress.stop(enhanced.clone().into());
    let second = progress.stop(enhanced.into());
    for error in [first, second] {
        let error = sdable_core::error::ErrorScope::named("gitOperationTimedOut").capture(error);
        assert_eq!(error.error_id(), Some(id.as_str()));
        let data = error.diagnostic_data();
        let handling = data["handlingErrors"].as_array().unwrap();
        assert_eq!(handling.len(), 1);
        assert_eq!(
            handling[0]["code"],
            serde_json::json!(
                sdable_core::error::ErrorScope::named("acceptStopUnconfirmed")
                    .descriptor()
                    .code
            )
        );
    }
}

#[test]
fn worker_success_ends_idle_measurement_but_not_decided_stop_or_total_deadline() {
    let now = Instant::now();
    let progress = CleanupProgress::new(now, now + Duration::from_secs(600), false, None).unwrap();
    progress.stage(CleanupStage::Deleting).unwrap();
    progress.state.lock().unwrap().stage_started_ns = monotonic_ns().unwrap() - 181_000_000_000;
    progress.finish_deletion().unwrap();
    assert_eq!(
        progress.snapshot().unwrap().stage,
        CleanupStage::GitFinalization
    );
    progress.check().unwrap();

    let stopped = CleanupProgress::new(now, now + Duration::from_secs(600), false, None).unwrap();
    stopped.stage(CleanupStage::Deleting).unwrap();
    let _ = stopped.stop(ErrorInput::message("original stop"));
    assert!(
        stopped
            .finish_deletion()
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("original stop")
    );
    assert_eq!(stopped.snapshot().unwrap().stage, CleanupStage::Deleting);

    let cancellation =
        CleanupProgress::new(now, now + Duration::from_secs(600), false, None).unwrap();
    cancellation.stage(CleanupStage::Deleting).unwrap();
    let mut signal =
        sdable_core::error::ErrorScope::named("processTaskFailed").message("cancelled");
    signal.context["observedCancellationSignal"] = serde_json::json!(true);
    let _ = cancellation.stopped(&signal.into());
    assert!(cancellation.finish_deletion().is_err());

    let expired = CleanupProgress::new(
        now - Duration::from_secs(2),
        now - Duration::from_secs(1),
        true,
        None,
    )
    .unwrap();
    expired.state.lock().unwrap().stage = CleanupStage::Deleting;
    let error = sdable_core::error::ErrorScope::named("gitOperationTimedOut")
        .capture(expired.finish_deletion().unwrap_err());
    assert_eq!(error.context["cleanupReason"], "callerDeadline");
    assert_eq!(expired.snapshot().unwrap().stage, CleanupStage::Deleting);
}

#[test]
fn stale_samples_do_not_extend_stop_and_new_success_clears_warning() {
    let now = Instant::now();
    let progress = CleanupProgress::new(now, now + Duration::from_secs(600), false, None).unwrap();
    progress.stage(CleanupStage::Deleting).unwrap();
    let clock = 170_000_000_000;
    {
        let mut state = progress.state.lock().unwrap();
        state.stage_started_ns = clock - 70_000_000_000;
    }
    CleanupProgress::check_idle(&mut progress.state.lock().unwrap(), clock).unwrap();
    assert!(progress.snapshot().unwrap().warning);
    let first = Sample {
        successful_deletions: 1,
        last_success_monotonic_ns: clock - 1_000_000,
    };
    CleanupProgress::sample(&mut progress.state.lock().unwrap(), first, clock, 1_000_000).unwrap();
    assert!(!progress.snapshot().unwrap().warning);
    let old = Sample {
        successful_deletions: 1,
        last_success_monotonic_ns: clock,
    };
    let mut state = progress.state.lock().unwrap();
    CleanupProgress::sample(&mut state, old, clock, 1_000_000).unwrap();
    assert!(CleanupProgress::check_idle(&mut state, clock + 181_000_000_000).is_err());
}

#[test]
fn earlier_total_deadline_is_not_extended_by_progress() {
    let now = Instant::now();
    let progress = CleanupProgress::new(
        now - Duration::from_secs(2),
        now - Duration::from_secs(1),
        true,
        None,
    )
    .unwrap();
    let error = sdable_core::error::ErrorScope::named("gitOperationTimedOut")
        .capture(progress.check().unwrap_err());
    assert_eq!(error.context["cleanupReason"], "callerDeadline");
}

#[test]
fn late_sample_after_stop_cannot_change_success_count() {
    let now = Instant::now();
    let progress = CleanupProgress::new(now, now + Duration::from_secs(600), false, None).unwrap();
    progress.stage(CleanupStage::Deleting).unwrap();
    let stopped = progress.stop(ErrorInput::message("stopped"));
    assert!(stopped.as_error().to_string().contains("stopped"));
    let sample = format!(
        "{{\"successful_deletions\":1,\"last_success_monotonic_ns\":{}}}\n",
        monotonic_ns().unwrap()
    );
    progress.observe(sample.as_bytes()).unwrap();
    assert_eq!(progress.snapshot().unwrap().count, 0);
    assert!(progress.check().is_err());
}

#[test]
fn arrived_success_before_idle_deadline_is_evaluated_by_occurrence_time() {
    let now = Instant::now();
    let progress = CleanupProgress::new(now, now + Duration::from_secs(600), false, None).unwrap();
    progress.stage(CleanupStage::Deleting).unwrap();
    let clock = monotonic_ns().unwrap();
    assert!(clock > 182_000_000_000);
    progress.state.lock().unwrap().stage_started_ns = clock - 181_000_000_000;
    let sample = format!(
        "{{\"successful_deletions\":1,\"last_success_monotonic_ns\":{}}}\n",
        clock - 2_000_000_000
    );
    progress
        .observe(sample.as_bytes())
        .expect("success occurred before the idle deadline and no stop was decided");
    assert_eq!(progress.snapshot().unwrap().count, 1);
}

#[test]
fn success_occurring_after_idle_limit_cannot_revive_the_run() {
    let now = Instant::now();
    let progress = CleanupProgress::new(now, now + Duration::from_secs(600), false, None).unwrap();
    progress.stage(CleanupStage::Deleting).unwrap();
    let clock = monotonic_ns().unwrap();
    assert!(clock > 182_000_000_000);
    progress.state.lock().unwrap().stage_started_ns = clock - 181_000_000_000;
    let sample = format!(
        "{{\"successful_deletions\":1,\"last_success_monotonic_ns\":{}}}\n",
        clock - 500_000_000
    );
    assert!(progress.observe(sample.as_bytes()).is_err());
    assert!(progress.check().is_err());
    assert_eq!(progress.snapshot().unwrap().count, 0);
}

#[test]
fn timed_out_child_preserves_actual_cleanup_deadline_and_stage() {
    let now = Instant::now();
    let progress = CleanupProgress::new(
        now - Duration::from_secs(2),
        now - Duration::from_secs(1),
        false,
        None,
    )
    .unwrap();
    progress.state.lock().unwrap().stage = CleanupStage::GitFinalization;
    let child =
        sdable_core::error::ErrorScope::named("processExecutionTimedOut").message("child timeout");
    let result = sdable_core::error::ErrorScope::named("gitOperationTimedOut")
        .capture(progress.classify_timeout(child.into()));
    assert_eq!(result.context["cleanupReason"], "cleanupDeadline");
    assert_eq!(result.context["cleanupStage"], "GitFinalization");
    assert_eq!(
        result.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn cleanup_budget_starts_before_waiting_for_users() {
    let session = super::super::tests::test_session()
        .with_cleanup_started(Instant::now() - Duration::from_secs(601));
    let slot = Arc::new(std::sync::Mutex::new(None));
    let session = session.with_cleanup_progress(slot, None);
    let error = sdable_core::error::ErrorScope::named("gitOperationTimedOut")
        .capture(session.prepare_cleanup_progress().unwrap_err());
    assert_eq!(error.context["cleanupReason"], "cleanupDeadline");
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "The synchronous unit fixture awaits an in-memory notification."
)]
fn stop_notifies_and_exposes_original_failure_without_waiting_for_exit() {
    let now = Instant::now();
    let notify = Arc::new(tokio::sync::Notify::new());
    let progress = CleanupProgress::new(
        now,
        now + Duration::from_secs(600),
        false,
        Some(notify.clone()),
    )
    .unwrap();
    progress.stage(CleanupStage::Deleting).unwrap();
    tauri::async_runtime::block_on(notify.notified());
    let failure =
        sdable_core::error::ErrorScope::named("gitOperationTimedOut").message("original failure");
    let id = failure.error_id().unwrap().to_owned();
    let _ = progress.stopped(&failure.into());
    tauri::async_runtime::block_on(async {
        tokio::time::timeout(Duration::from_secs(1), notify.notified()).await
    })
    .unwrap();
    let snapshot = progress.snapshot().unwrap();
    assert!(snapshot.stopping);
    assert_eq!(snapshot.failure.unwrap().error_id(), Some(id.as_str()));
}
