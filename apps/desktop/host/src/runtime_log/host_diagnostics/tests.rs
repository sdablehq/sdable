#![cfg(test)]
use super::*;

#[test]
fn local_records_preserve_identity_redact_and_rotate() {
    let root = tempfile::tempdir().unwrap();
    let store = Diagnostics::open(root.path().to_owned(), "version=0.1.0 commit=test").unwrap();
    let mut error =
        ErrorScope::named("hostTaskPanicked").message("authorization: bearer sk-secret123456");
    error.context = json!({"operation":"diagnosticTest", "token":"secret123456", "prompt":"private prompt text", "body":{"content":"private user message"}, "messages":["private chat"], "promptText":"arbitrary private payload", "unrelated":{"text":"private opaque context"}});
    let identity = error.error_id().unwrap().to_owned();
    store.record(&error, None).unwrap();
    let batch = store.read(None);
    assert!(batch.error.is_none());
    assert!(batch.content.contains(&identity));
    assert!(!batch.content.contains("secret123456"));
    assert!(!batch.content.contains("private prompt text"));
    assert!(!batch.content.contains("private user message"));
    assert!(!batch.content.contains("private chat"));
    assert!(!batch.content.contains("arbitrary private payload"));
    assert!(!batch.content.contains("private opaque context"));
    assert!(batch.content.contains("version=0.1.0 commit=test"));
    let cursor = batch.cursor.unwrap();
    store.writer.lock().unwrap().bytes = FILE_LIMIT;
    store.record(&error, None).unwrap();
    let next = store.read(Some(&cursor));
    assert!(next.discontinuity);
    assert!(next.content.contains(&identity));
    assert!(store.path.with_extension("log.1").exists());
}

#[test]
fn write_failure_preserves_primary_without_source_display() {
    let root = tempfile::tempdir().unwrap();
    let store = Diagnostics::open(root.path().to_owned(), "test").unwrap();
    fs::create_dir(store.path.with_extension("log.1")).unwrap();
    store.writer.lock().unwrap().bytes = FILE_LIMIT;
    use std::sync::{Arc, atomic::AtomicBool};
    #[derive(Debug)]
    struct FallibleSource(Arc<AtomicBool>);
    impl std::fmt::Display for FallibleSource {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            assert!(
                !self.0.load(Ordering::Relaxed),
                "source Display must not be revisited"
            );
            formatter.write_str("primary panic")
        }
    }
    impl std::error::Error for FallibleSource {}
    let display_failed = Arc::new(AtomicBool::new(false));
    let mut primary =
        ErrorScope::named("hostTaskPanicked").source(FallibleSource(Arc::clone(&display_failed)));
    display_failed.store(true, Ordering::Relaxed);
    let identity = primary.error_id().unwrap().to_owned();
    record_in(Some(&store), &mut primary);
    let data = primary.minimal_diagnostic_data();
    assert_eq!(primary.error_id(), Some(identity.as_str()));
    assert_eq!(data["handlingErrors"].as_array().unwrap().len(), 1);
    let guard = store.writer.lock().unwrap();
    store.raw_panic("unavailable", None);
    assert_eq!(store.omitted.load(Ordering::Relaxed), 1);
    assert!(store.read(None).error.unwrap().contains("not saved"));
    drop(guard);
}

#[test]
fn actual_hook_correlates_with_join_failure_in_isolated_process() {
    const CHILD: &str = "SDABLE_DIAGNOSTIC_HOOK_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let root = tempfile::tempdir().unwrap();
        install(root.path().to_owned(), "hook-test-real-build").unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let join = tokio::spawn(async {
                panic!("hook test token=sk-secret123456");
            });
            let join_error = join.await.unwrap_err();
            let mut failure = crate::response::unwind::join_failure("hookTest", join_error);
            let task_id = failure.context["runtimeTaskId"]
                .as_str()
                .unwrap()
                .to_owned();
            record(&mut failure);
            let batch = read(None);
            let records: Vec<Value> = batch
                .content
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
            let raw = records
                .iter()
                .find(|value| value["kind"] == "panicObservation")
                .unwrap();
            let structured = records
                .iter()
                .find(|value| value["kind"] == "structuredFailure")
                .unwrap();
            assert_eq!(raw["runtimeTaskId"], task_id);
            assert!(raw.get("errorId").is_none());
            assert!(raw["location"]["line"].is_number());
            assert_eq!(structured["data"]["errorId"], failure.error_id().unwrap());
            assert!(!batch.content.contains("secret123456"));
        });
        return;
    }
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "runtime_log::host_diagnostics::tests::actual_hook_correlates_with_join_failure_in_isolated_process"])
        .env(CHILD, "1").output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn transported_failure_keeps_source_identity_in_local_records() {
    let root = tempfile::tempdir().unwrap();
    let store = Diagnostics::open(root.path().to_owned(), "transport-test").unwrap();
    let source = ErrorScope::named("previewIntegrationProtocol").message("invalid protocol");
    let original = source.diagnostic_data();
    let wire = json!({"code":source.code,"data":original,"message":source.technical_detail});
    let failure = crate::response::runtime_failure(
        ErrorScope::named("agentTurnFailed"),
        "outer operation failed",
        &wire,
    );
    store.record(&failure, None).unwrap();
    let batch = store.read(None);
    assert!(batch.error.is_none());
    let record: Value = serde_json::from_str(batch.content.trim()).unwrap();
    assert_eq!(record["code"], wire["code"]);
    assert_eq!(record["data"]["errorId"], original["errorId"]);
    assert_eq!(record["data"]["module"], original["module"]);
    assert_eq!(record["data"]["scenario"], original["scenario"]);
    assert_eq!(record["data"]["scopes"][1]["scenario"], "agentTurnFailed");
}

#[test]
fn local_records_redact_credential_assignments_without_value_shape_heuristics() {
    let root = tempfile::tempdir().unwrap();
    let store = Diagnostics::open(root.path().to_owned(), "redaction-test").unwrap();
    let payload = "password=secretvalue token=abcdefgh api_key=x\nclient_secret='two secret words'\nAuthorization: Bearer alphabetical\ncookie: session=letters; private=moreletters\nrequest failed: password=\\\"escapedsecret\\\"\nrequest failed: {\\\"password\\\":\\\"nestedsecret\\\"}";
    let payload =
        format!("{payload}\nOPENAI_API_KEY='provider secret words'\n--api-key=flagsecret");
    store.raw_panic(&payload, None);
    let primary = ErrorScope::named("hostTaskPanicked").message(payload);
    store.record(&primary, None).unwrap();
    let batch = store.read(None);
    assert!(batch.error.is_none());
    for secret in [
        "secretvalue",
        "abcdefgh",
        "api_key=x",
        "two secret words",
        "alphabetical",
        "session=letters",
        "private=moreletters",
        "escapedsecret",
        "nestedsecret",
        "provider secret words",
        "flagsecret",
    ] {
        assert!(
            !batch.content.contains(secret),
            "credential remained: {secret}"
        );
    }
    let records: Vec<Value> = batch
        .content
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records[0]["kind"], "panicObservation");
    assert_eq!(records[1]["kind"], "structuredFailure");
    assert_eq!(records[1]["data"]["errorId"], primary.error_id().unwrap());
    assert!(
        records[0]["payload"]
            .as_str()
            .unwrap()
            .contains("password=")
    );
    assert!(
        records[1]["data"]["technicalDetail"]
            .as_str()
            .unwrap()
            .contains("token=")
    );
    let benign = "token count unavailable; password field absent; tokenizer=active";
    assert_eq!(safe_text(benign), benign);
    let bounded = safe_text(&format!("{} token=abcdefgh", "汉".repeat(TEXT_LIMIT)));
    assert!(bounded.len() <= TEXT_LIMIT + "[truncated]".len());
    assert!(!bounded.contains("abcdefgh"));
}

#[test]
fn current_diagnostics_keep_handling_failures_when_later_local_write_fails() {
    const CHILD: &str = "SDABLE_DIAGNOSTIC_FRESHNESS_CHILD";
    if std::env::var_os(CHILD).is_some() {
        use tauri::Manager;
        let root = tempfile::tempdir().unwrap();
        install(root.path().to_owned(), "freshness-test").unwrap();
        let prior = ErrorScope::named("previewIntegrationProtocol").message("prior occurrence");
        let mut prior = prior;
        record(&mut prior);
        let mut primary =
            crate::response::unwind::sync("nativeRequest", || panic!("original command panic"))
                .unwrap_err();
        let id = primary.error_id().unwrap().to_owned();
        record(&mut primary);
        let handling =
            crate::response::unwind::sync("nativeReplyDelivery", || panic!("reply delivery panic"))
                .unwrap_err();
        let handling_id = handling.error_id().unwrap().to_owned();
        primary.handling_failed(handling);
        let store = STORE.get().unwrap();
        fs::create_dir(store.path.with_extension("log.1")).unwrap();
        store.writer.lock().unwrap().bytes = FILE_LIMIT;
        let app = tauri::test::mock_builder()
            .manage(crate::startup::StartupDiagnostics::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        crate::control_plane::task_supervisor::report(app.handle(), primary.clone());
        let diagnostics =
            crate::startup::diagnostic_snapshot(&app.state::<crate::startup::StartupDiagnostics>());
        let current = diagnostics
            .iter()
            .find(|diagnostic| diagnostic.id == id)
            .unwrap();
        assert_eq!(current.code, primary.code.get());
        assert_eq!(current.component, "hostTasks");
        assert_eq!(current.technical_detail, primary.technical_detail);
        let handling = current.data["handlingErrors"].as_array().unwrap();
        assert_eq!(handling.len(), 2);
        assert_eq!(handling[0]["data"]["errorId"], handling_id);
        assert!(
            handling[1]["data"]["technicalDetail"]
                .as_str()
                .unwrap()
                .contains("not saved")
        );
        let records = current.data["hostDiagnostic"]["records"]
            .as_array()
            .unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0]["buildIdentity"], "freshness-test");
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.id == prior.error_id().unwrap())
        );
        let disk = store.read(None);
        assert!(!disk.content.contains("not saved"));
        return;
    }
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "runtime_log::host_diagnostics::tests::current_diagnostics_keep_handling_failures_when_later_local_write_fails"])
        .env(CHILD, "1").output().unwrap();
    assert!(
        result.status.success(),
        "child stdout: {}\nchild stderr: {}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn native_io_cause_survives_normal_response_disk_readback_and_record_budget() {
    let root = tempfile::tempdir().unwrap();
    let store = Diagnostics::open(root.path().to_owned(), "native-io-test").unwrap();
    let source = File::open(root.path().join("missing-native-file")).unwrap_err();
    let os_code = source.raw_os_error().unwrap();
    let mut error = ErrorScope::named("agentTransportFailed").source(source);
    error.context = json!({"operation":"acpConnectionClose", "connection":"native-io",
        "instanceId":"instance-1", "observationId":"observation-1", "phase":"ResourceVerification",
        "runtimeDiagnostics":{"name":"IOError","message":"native worker refused"},"prompt":"private"});
    let wire = serde_json::to_value(crate::response::CommandError::Failure(error.clone())).unwrap();
    store.record(&error, None).unwrap();
    let batch = store.read(None);
    let record: Value = serde_json::from_str(batch.content.trim()).unwrap();
    assert_eq!(record["code"], wire["code"]);
    assert_eq!(record["data"]["errorId"], wire["data"]["errorId"]);
    assert_eq!(record["data"]["sources"][0]["rawOsError"], os_code);
    assert!(record["data"].get("projectionIncomplete").is_none());
    for key in [
        "connection",
        "instanceId",
        "observationId",
        "phase",
        "runtimeDiagnostics",
    ] {
        assert_eq!(record["data"]["context"][key], error.context[key]);
    }
    assert!(!batch.content.contains("private"));
    error.context["runtimeDiagnostics"] = json!({"long":"x".repeat(RECORD_LIMIT * 2)});
    store.record(&error, None).unwrap();
    let batch = store.read(None);
    let trimmed: Value = serde_json::from_str(batch.content.lines().last().unwrap()).unwrap();
    assert_eq!(trimmed["data"]["errorId"], wire["data"]["errorId"]);
    assert_eq!(trimmed["data"]["sources"][0]["rawOsError"], os_code);
    assert_eq!(trimmed["data"]["context"]["instanceId"], "instance-1");
    assert!(trimmed["data"]["diagnosticLosses"].is_array());
    assert!(batch.content.lines().all(|line| line.len() < RECORD_LIMIT));
    let current = view::project(&batch.content, store.diagnostic_run.as_deref().unwrap());
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].data["sources"][0]["rawOsError"], os_code);
}

#[test]
fn partial_tail_keeps_prior_complete_records_and_explicit_raw_loss() {
    let root = tempfile::tempdir().unwrap();
    let store = Diagnostics::open(root.path().to_owned(), "tail-test").unwrap();
    let primary =
        ErrorScope::named("agentTransportFailed").source(io::Error::from_raw_os_error(13));
    store.record(&primary, None).unwrap();
    store
        .writer
        .lock()
        .unwrap()
        .file
        .write_all(b"{\"kind\":")
        .unwrap();
    let batch = store.read(None);
    assert!(
        batch
            .error
            .as_deref()
            .unwrap()
            .contains("1 incomplete or invalid")
    );
    let current = view::project(&batch.content, store.diagnostic_run.as_deref().unwrap());
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].id, primary.error_id().unwrap());
}

#[test]
fn record_limit_handles_large_non_string_cause_extensions() {
    let raw = json!({"errorId":"source-occurrence","module":"system","scenario":"native",
        "sources":[{"name":"IOError","message":"permission denied","rawOsError":13,
            "context":{"values":(0..20_000).collect::<Vec<_>>()},"vendor":(0..20_000).map(|_|true).collect::<Vec<_>>()}]});
    let record = json!({"kind":"structuredFailure","code":90806,"data":raw});
    let text = disclosure::fit_record(record, RECORD_LIMIT - 1);
    assert!(text.len() < RECORD_LIMIT, "{} bytes", text.len());
    let kept: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(kept["data"]["errorId"], "source-occurrence");
    assert_eq!(kept["data"]["sources"][0]["rawOsError"], 13);
    assert!(kept["data"]["diagnosticLosses"].is_array());
}

#[test]
fn interrupted_rotation_and_partial_tail_reopen_preserve_readability_and_resume() {
    let root = tempfile::tempdir().unwrap();
    let store = Diagnostics::open(root.path().to_owned(), "rotation-recovery").unwrap();
    let primary =
        ErrorScope::named("agentTransportFailed").source(io::Error::from_raw_os_error(13));
    store.record(&primary, None).unwrap();
    let original = store.read(None).content;
    fs::create_dir(store.path.with_extension("log.next")).unwrap();
    store.writer.lock().unwrap().bytes = FILE_LIMIT;
    assert!(store.record(&primary, None).is_err());
    assert_eq!(store.read(None).content, original);
    fs::remove_dir(store.path.with_extension("log.next")).unwrap();
    fs::rename(&store.path, store.path.with_extension("log.1")).unwrap();
    let retained = store.read(None);
    assert_eq!(retained.content, original);
    assert!(retained.discontinuity && retained.error.is_some());
    store.record(&primary, None).unwrap();
    let original = store.read(None).content;
    assert_eq!(original.lines().count(), 1);
    fs::rename(&store.path, store.path.with_extension("log.1")).unwrap();
    drop(store);
    let store = Diagnostics::open(root.path().to_owned(), "rotation-restart").unwrap();
    let retained = store.read(None);
    assert_eq!(retained.content, original);
    assert!(retained.discontinuity && retained.error.is_some());
    store.record(&primary, None).unwrap();
    assert_eq!(store.read(None).content.lines().count(), 1);
    drop(store);
    OpenOptions::new()
        .append(true)
        .open(root.path().join("host-diagnostics.log"))
        .unwrap()
        .write_all(b"{partial")
        .unwrap();
    let reopened = Diagnostics::open(root.path().to_owned(), "reopened").unwrap();
    reopened.record(&primary, None).unwrap();
    let batch = reopened.read(None);
    let records = batch
        .content
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .collect::<Vec<_>>();
    assert_eq!(records.len(), 2);
    assert!(
        records
            .iter()
            .all(|record| record["data"]["errorId"] == primary.error_id().unwrap())
    );
    assert!(batch.error.as_deref().unwrap().contains("1 incomplete"));
}
