#![cfg(test)]
use super::*;

#[test]
fn human_projection_retains_identity_build_and_only_same_run_task_observations() {
    let raw = |run, task, payload| {
        json!({"kind":"panicObservation", "diagnosticRun":run,
        "runtimeTaskId":task, "payload":payload, "location":{"file":"owner.rs","line":9}})
    };
    let first = json!({"kind":"structuredFailure", "code":90080,
        "diagnosticRun":"current-run", "buildIdentity":"version 0.1.0 commit abc timestamp 123",
        "timestampUnixMs":42, "runtimeTaskId":"settlement-task",
        "data":{"errorId":"source-occurrence", "technicalDetail":"original failure", "scenario":"hostTaskPanicked",
            "context":{"runtimeTaskId":"work-task", "operation":"ownedWork"}}});
    let mut next = first.clone();
    next["timestampUnixMs"] = json!(43);
    next["data"]["handlingErrors"] =
        json!([{"code":90081,"data":{"errorId":"handling-occurrence"}}]);
    let content = [
        raw("old-run", "work-task", "old unrelated panic"),
        raw("current-run", "work-task", "same task observation"),
        raw("current-run", "other-task", "unrelated task"),
        first,
        next,
    ]
    .iter()
    .map(Value::to_string)
    .collect::<Vec<_>>()
    .join("\n");
    let projected = project(&content, "current-run");
    assert_eq!(projected.len(), 1);
    assert_eq!(projected[0].id, "source-occurrence");
    assert_eq!(
        projected[0].data["handlingErrors"][0]["data"]["errorId"],
        "handling-occurrence"
    );
    let records = projected[0].data["hostDiagnostic"]["records"]
        .as_array()
        .unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(
        records[0]["buildIdentity"],
        "version 0.1.0 commit abc timestamp 123"
    );
    assert_eq!(
        records[0]["sameTaskObservations"].as_array().unwrap().len(),
        1
    );
    assert_eq!(records[0]["sameTaskObservations"][0]["location"]["line"], 9);
    assert!(
        !projected[0]
            .data
            .to_string()
            .contains("old unrelated panic")
    );
    assert!(!projected[0].data.to_string().contains("unrelated task"));
}

#[test]
fn raw_unassociated_observations_do_not_create_an_error_identity() {
    let content =
        json!({"kind":"panicObservation", "payload":"raw evidence", "threadId":"ThreadId(9)"})
            .to_string();
    assert!(project(&content, "current-run").is_empty());
}

#[test]
fn old_unknown_and_reused_pid_records_remain_history_without_current_notification() {
    let record = |run: Value, id| {
        json!({"kind":"structuredFailure", "processId":42,
        "diagnosticRun":run, "code":90803, "data":{"errorId":id,"technicalDetail":"same text"}})
    };
    let content = [
        record(json!("old-run"), "old"),
        record(Value::Null, "unknown"),
        record(json!("current-run"), "current"),
    ]
    .iter()
    .map(Value::to_string)
    .collect::<Vec<_>>()
    .join("\n");
    let current = project(&content, "current-run");
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].id, "current");
    assert!(project(&content, "next-run").is_empty());
    assert!(content.contains("old-run") && content.contains("unknown"));
}

#[test]
fn failed_history_read_keeps_source_identity_and_explicit_retry_recovers_original_content() {
    let root = tempfile::tempdir().unwrap();
    let store = Diagnostics::open(root.path().to_owned(), "test").unwrap();
    let historical = ErrorScope::named("hostTaskPanicked").message("original retained failure");
    store.record(&historical, None).unwrap();
    fs::write(
        store.path.with_extension("log.1"),
        "{\"kind\":\"panicObservation\"}\n",
    )
    .unwrap();
    let original = read_for_display_in(Some(&store), None).unwrap();
    let held = store.path.with_extension("held");
    fs::rename(&store.path, &held).unwrap();

    let failure = read_for_display_in(Some(&store), None)
        .unwrap_err()
        .into_failure();
    assert_eq!(failure.code.get(), 90809);
    let id = failure.error_id().unwrap().to_owned();
    let wire =
        serde_json::to_value(crate::response::CommandError::Failure(failure.clone())).unwrap();
    assert_eq!(wire["code"], 90809);
    assert_eq!(wire["data"]["errorId"], id);
    assert_ne!(id, historical.error_id().unwrap());

    fs::rename(&held, &store.path).unwrap();
    let recovered = read_for_display_in(Some(&store), None).unwrap();
    assert!(recovered.content.starts_with(&original.content));
    assert!(recovered.error.is_none());
    let records: Vec<Value> = recovered
        .content
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let reported: Vec<&Value> = records
        .iter()
        .filter(|record| record["data"]["errorId"] == id)
        .collect();
    assert_eq!(
        reported.len(),
        1,
        "the original read occurrence is recorded exactly once"
    );
    assert_eq!(reported[0]["code"], wire["code"]);
    assert_eq!(reported[0]["data"]["errorId"], wire["data"]["errorId"]);
    assert!(recovered.content.contains(historical.error_id().unwrap()));
}

#[test]
fn a_successful_history_read_does_not_reclassify_omitted_panic_evidence() {
    let root = tempfile::tempdir().unwrap();
    let store = Diagnostics::open(root.path().to_owned(), "test").unwrap();
    store.omitted.store(2, Ordering::Relaxed);
    let batch = read_for_display_in(Some(&store), None).unwrap();
    assert_eq!(
        batch.error.as_deref(),
        Some("2 panic observations were not saved")
    );
    assert!(batch.content.is_empty());
}

#[test]
fn failed_read_recording_preserves_primary_identity_and_attaches_handling_failure() {
    let root = tempfile::tempdir().unwrap();
    let store = Diagnostics::open(root.path().to_owned(), "test").unwrap();
    fs::create_dir(store.path.with_extension("log.1")).unwrap();
    store.writer.lock().unwrap().bytes = FILE_LIMIT;
    let cursor = LogCursor {
        generation: "invalid".into(),
        offset: 0,
        anchor: vec![0; 33],
    };
    let failure = read_for_display_in(Some(&store), Some(&cursor))
        .unwrap_err()
        .into_failure();
    assert_eq!(failure.code.get(), 90809);
    let id = failure.error_id().unwrap().to_owned();
    let data = failure.diagnostic_data();
    assert_eq!(data["errorId"], id);
    assert_eq!(data["scenario"], "read_host_diagnostics");
    assert_eq!(data["handlingErrors"].as_array().unwrap().len(), 1);
    let wire = serde_json::to_value(crate::response::CommandError::Failure(failure)).unwrap();
    assert_eq!(wire["code"], 90809);
    assert_eq!(wire["data"]["errorId"], id);
    assert_eq!(wire["data"]["handlingErrors"], data["handlingErrors"]);
    assert!(store.read(None).content.is_empty());
}

#[test]
fn scoped_report_keeps_component_when_projected_from_the_current_log() {
    let root = tempfile::tempdir().unwrap();
    let store = Diagnostics::open(root.path().to_owned(), "test").unwrap();
    let failure = ErrorScope::named("refresh_agent_models").message("catalog unavailable");
    store.record(&failure, Some("agentModelDiscovery")).unwrap();
    let batch = store.read(None);
    let current = project(&batch.content, store.diagnostic_run.as_deref().unwrap());
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].component, "agentModelDiscovery");
    assert_eq!(Some(current[0].id.as_str()), failure.error_id());
}

#[test]
fn local_connections_stay_in_raw_diagnostics_but_only_independent_failures_reach_projects() {
    let root = tempfile::tempdir().unwrap();
    let store = Diagnostics::open(root.path().to_owned(), "test").unwrap();
    let scope = ErrorScope::named("prepare_agent_target");
    let mut local = scope.message("initialize");
    local.context["agentConnectionStage"] = json!("protocol");
    store.record(&local, Some("hostTasks")).unwrap();
    let warmup = scope.message("warmup");
    store.record(&warmup, Some("agentWarmup")).unwrap();
    let global = scope.message("initialize");
    store.record(&global, Some("hostTasks")).unwrap();
    let raw = store.read_raw(None).unwrap();
    assert!(raw.content.contains(local.error_id().unwrap()));
    let display = read_for_display_in(Some(&store), None).unwrap();
    assert!(!display.content.contains(local.error_id().unwrap()));
    assert!(display.content.contains(global.error_id().unwrap()));
    assert!(display.content.contains(warmup.error_id().unwrap()));
    let diagnostics = project(&raw.content, store.diagnostic_run.as_deref().unwrap());
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].id, global.error_id().unwrap());
}
