#![cfg(test)]
use super::*;
use sdable_core::error::ErrorScope;

#[test]
fn independent_resource_failure_is_not_erased_by_connection_success() {
    let resource =
        ErrorScope::named("previewResourceManagementFailed").message("Actual Attempt close failed");
    let id = resource.error_id().unwrap().to_owned();
    let result = combine(
        Ok(sdable_core::acceptance::AcceptClosing {
            remaining: vec![],
            observed_at_ms: 1,
        }),
        Err(resource.into()),
    );
    let error = ErrorScope::named("acceptFailed").capture(result.unwrap_err());
    assert_eq!(error.error_id(), Some(id.as_str()));
}

#[test]
fn independent_failures_preserve_primary_and_attach_secondary() {
    let primary = ErrorScope::named("agentTransportFailed").message("Actual connection failure");
    let secondary =
        ErrorScope::named("previewResourceManagementFailed").message("Actual resource failure");
    let primary_id = primary.error_id().unwrap().to_owned();
    let secondary_id = secondary.error_id().unwrap().to_owned();
    let result = combine::<()>(Err(primary.into()), Err(secondary.into()));
    let error = ErrorScope::named("acceptFailed").capture(result.unwrap_err());
    assert_eq!(error.error_id(), Some(primary_id.as_str()));
    assert_eq!(
        error.diagnostic_data()["handlingErrors"][0]["data"]["errorId"],
        secondary_id
    );
}

#[cfg(target_os = "macos")]
#[test]
fn actual_accept_producer_relations_survive_sqlite_reopen() {
    crate::control_plane::managed_execution::accept_tests::relation_readback(
        attempt_resources_step(),
    );
}

#[test]
fn cleanup_detail_reports_stage_sample_and_unknown_total() {
    let snapshot = crate::git::CleanupSnapshot {
        stage: crate::git::CleanupStage::Deleting,
        count: 3,
        last_success_ms: Some(1234),
        observed_ms: 2345,
        elapsed_ms: 60_000,
        total_ms: 600_000,
        warning: true,
        stopping: false,
        failure: None,
    };
    let detail = cleanup_detail(&snapshot);
    assert!(detail.contains("本轮成功删除 3 项"));
    assert!(detail.contains("1970-01-01 00:00:01.234 UTC"));
    assert!(detail.contains("1970-01-01 00:00:02.345 UTC"));
    assert!(detail.contains("暂未观察到新的成功删除"));
    assert!(!detail.contains('%'));
    let stopping = cleanup_detail(&crate::git::CleanupSnapshot {
        stopping: true,
        ..snapshot.clone()
    });
    assert!(stopping.contains("正在停止并等待原进程确认退出"));
    let queued = cleanup_detail(&crate::git::CleanupSnapshot {
        stage: crate::git::CleanupStage::Queued,
        warning: false,
        ..snapshot
    });
    assert!(queued.contains("无进展期限仅适用于文件删除阶段"));
    assert!(!queued.contains("暂未观察到新的成功删除"));
}

#[test]
fn close_observation_persistence_failure_preserves_prior_errors_and_prevents_session_save() {
    let resource =
        ErrorScope::named("previewResourceManagementFailed").message("original resource failure");
    let quiet = ErrorScope::named("agentTransportFailed").message("original quiet failure");
    let persistence =
        ErrorScope::named("acceptFailed").message("close observation persistence failed");
    let resource_id = resource.error_id().unwrap().to_owned();
    let quiet_id = quiet.error_id().unwrap().to_owned();
    let persistence_id = persistence.error_id().unwrap().to_owned();
    let saved = std::cell::Cell::new(false);
    let result = save_after_observation::<()>(
        combine(Err(resource.into()), Err(quiet.into())),
        || Err(persistence.into()),
        || {
            saved.set(true);
            Ok(())
        },
    );
    assert!(!saved.get());
    let error = ErrorScope::named("acceptFailed").capture(result.unwrap_err());
    assert_eq!(error.error_id(), Some(resource_id.as_str()));
    let diagnostic = error.diagnostic_data();
    assert_eq!(diagnostic["handlingErrors"][0]["data"]["errorId"], quiet_id);
    assert_eq!(
        diagnostic["handlingErrors"][1]["data"]["errorId"],
        persistence_id
    );
}

#[test]
fn successful_close_observation_allows_save_but_preserves_earlier_failure() {
    let original =
        ErrorScope::named("agentTransportFailed").message("original notification failure");
    let original_id = original.error_id().unwrap().to_owned();
    let saved = std::cell::Cell::new(false);
    let result = save_after_observation::<()>(
        Err(original.into()),
        || Ok(()),
        || {
            saved.set(true);
            Ok(())
        },
    );
    assert!(saved.get());
    assert_eq!(
        ErrorScope::named("acceptFailed")
            .capture(result.unwrap_err())
            .error_id(),
        Some(original_id.as_str())
    );
}

#[test]
fn prior_empty_remaining_does_not_prove_a_current_unowned_connection_closed() {
    let controller = agent_runtime::SessionController::new();
    let previous = sdable_core::acceptance::AcceptClosing {
        remaining: vec![],
        observed_at_ms: 1,
    };
    let closing = controller
        .prepare_session_closing(
            &["current-session".into()],
            &["current-session".into()],
            Some(&previous),
        )
        .unwrap();
    assert_eq!(closing.remaining.len(), 1);
    assert_eq!(closing.remaining[0].session_id, "current-session");
    assert_eq!(
        closing.remaining[0].phase,
        sdable_core::acceptance::AcceptClosingPhase::OwnershipUnknown
    );
}
