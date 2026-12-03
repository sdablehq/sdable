#![cfg(test)]
use super::*;
use crate::resource_owner::{CloseMode, ResourceScope, prepare, spawn_process, stop};

fn scope(root: &Path) -> ResourceScope {
    let workspace = root.join("workspace");
    fs::create_dir_all(&workspace).unwrap();
    let run_directory = root.join("attempts/metrics-race::service");
    ResourceScope {
        record_path: run_directory.join("resource-owner.json"),
        run_directory,
        workspace,
        project_id: "project".into(),
        attempt_id: "metrics-race".into(),
        service_id: "service".into(),
        runtime_revision: 1,
        orchestration_directory: None,
        run_generation: Some("first".into()),
    }
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Synchronous test owns the metrics future and waits for its result."
)]
fn persistent_owner_without_tilt_is_sampled_then_stopped_and_next_generation_recovers() {
    let root = tempfile::tempdir().unwrap();
    let scope = scope(root.path());
    let project = ProjectId::from("project".to_owned());
    let attempt = AttemptId::from("metrics-race".to_owned());
    let ticket = prepare(scope.clone()).unwrap();
    let identity = spawn_process(
        &ticket,
        "exec /bin/sleep 30",
        &scope.workspace,
        &[("PATH".into(), "/usr/bin:/bin".into())],
        &scope.run_directory.join("runtime.log"),
    )
    .unwrap();
    let first = tauri::async_runtime::block_on(metrics(root.path(), &project, &attempt, None))
        .unwrap()
        .unwrap();
    let first_json = serde_json::to_value(&first).unwrap();
    assert!(
        first_json["processes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|process| process["pid"] == identity.supervisor_pid)
    );
    assert!(first.diagnostics.is_empty());
    let race = tauri::async_runtime::block_on(metrics_with_sample(
        root.path(),
        &project,
        &attempt,
        None,
        |identities, since| {
            let scope = &scope;
            let ticket = &ticket;
            async move {
                let sample = crate::workspace_metrics::snapshot(&identities, since).await?;
                stop(ticket, CloseMode::Explicit)?;
                let mut next = scope.clone();
                next.run_generation = Some("second".into());
                prepare(next)?;
                Ok(sample)
            }
        },
    ));
    assert!(
        race.unwrap().is_none(),
        "a retired sample is unavailable, not a fault or zero"
    );
    assert!(
        tauri::async_runtime::block_on(metrics(root.path(), &project, &attempt, None))
            .unwrap()
            .is_none()
    );
    let mut next = scope.clone();
    next.run_generation = Some("second".into());
    let next_ticket = prepare(next.clone()).unwrap();
    let new = spawn_process(
        &next_ticket,
        "exec /bin/sleep 30",
        &next.workspace,
        &[("PATH".into(), "/usr/bin:/bin".into())],
        &next.run_directory.join("runtime.log"),
    )
    .unwrap();
    let recovered = tauri::async_runtime::block_on(metrics(root.path(), &project, &attempt, None))
        .unwrap()
        .unwrap();
    assert_ne!(recovered.generation, first.generation);
    assert_eq!(
        recovered.peak_process_rss_bytes,
        recovered.process_rss_bytes
    );
    let json = serde_json::to_value(recovered).unwrap();
    assert!(
        json["processes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|process| process["pid"] == new.supervisor_pid)
    );
    assert!(stop(&next_ticket, CloseMode::Explicit).unwrap());
    assert!(
        tauri::async_runtime::block_on(metrics(root.path(), &project, &attempt, None))
            .unwrap()
            .is_none()
    );
}

#[test]
fn helper_membership_does_not_change_curve_generation_but_invalidates_in_flight_selection() {
    let root = tempfile::tempdir().unwrap();
    let scope = scope(root.path());
    prepare(scope.clone()).unwrap();
    let before = inspect(
        root.path(),
        &ProjectId::from("project".to_owned()),
        &AttemptId::from("metrics-race".to_owned()),
    );
    let mut changed = before.clone();
    let mut helper = changed.resources.resources[0].clone();
    helper.scope.record_path = scope.run_directory.join("resource-owners/helper.json");
    changed.resources.resources.push(helper);
    assert_eq!(before.generation().unwrap(), changed.generation().unwrap());
    assert!(!before.same_owners(&changed));
    changed.resources.resources.pop();
    changed.resources.resources[0].phase = crate::resource_owner::ResourcePhase::Stopped;
    assert_eq!(before.generation().unwrap(), changed.generation().unwrap());
    assert!(!before.same_owners(&changed));
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Synchronous test receives the production metrics result and native response."
)]
fn metrics_failure_retains_request_and_owner_identity_in_command_response() {
    let root = tempfile::tempdir().unwrap();
    let scope = scope(root.path());
    prepare(scope.clone()).unwrap();
    fs::write(&scope.record_path, b"invalid owner json").unwrap();
    let project = ProjectId::from("project".to_owned());
    let attempt = AttemptId::from("metrics-race".to_owned());
    let error =
        tauri::async_runtime::block_on(metrics(root.path(), &project, &attempt, None)).unwrap_err();
    let original = error
        .find_source::<sdable_core::error::ScopedError>()
        .unwrap();
    assert_eq!(
        original.code,
        ErrorScope::named("previewResourceManagementFailed")
            .descriptor()
            .code
    );
    let id = original.error_id().unwrap().to_owned();
    let context = original.context.clone();
    let response = serde_json::to_value(crate::response::CommandError::capture(
        ErrorScope::named("get_attempt_resource_metrics"),
        error,
    ))
    .unwrap();
    assert_eq!(response["data"]["errorId"], id);
    assert_eq!(response["data"]["context"], context);
    assert_eq!(
        response["data"]["context"]["resourceMetricsRequest"],
        serde_json::json!({
            "projectId": "project", "attemptId": "metrics-race",
        })
    );
    assert_eq!(
        response["data"]["scenario"],
        ErrorScope::named("previewResourceManagementFailed")
            .descriptor()
            .scenario
    );
}
