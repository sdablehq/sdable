#![cfg(test)]
use super::*;
use crate::control_plane::change::ActionReadScope;
use sdable_core::{ProjectId, action::ActionExecution, authority_storage::AuthorityRepository};

struct Fixture {
    owners: Arc<AcpProcessOwners>,
    process: Arc<AcpProcess>,
    directory: tempfile::TempDir,
}
impl Fixture {
    fn new(provider: &'static dyn providers::ProviderLocalHooks) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let mut command = Command::new("/bin/sh");
        command
            .args([
                "-c",
                "cat >/dev/null; while [ ! -f \"$1\" ]; do sleep 0.01; done",
                "fixture",
            ])
            .arg(directory.path().join("release"))
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let owners = Arc::new(AcpProcessOwners::default());
        let (process, _, _) = owners
            .spawn(&mut command, "Codex fixture", "session", provider)
            .unwrap();
        assert_eq!(owners.spawned_processes(), 1);
        Self {
            owners,
            process,
            directory,
        }
    }
    fn stop(&self) -> Result<(), ErrorInput> {
        self.owners.stop_session_until(
            "session",
            Instant::now() + Duration::from_millis(20),
            |_| Ok(()),
        )
    }
    fn release(&self) {
        std::fs::write(self.directory.path().join("release"), "").unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.release();
        let _ = self.owners.force_close(Duration::from_secs(2));
    }
}

fn assert_receipt_roundtrip(error: ScopedError) {
    let native =
        serde_json::to_value(crate::response::CommandError::Failure(error.clone())).unwrap();
    let mut receipt: ActionExecution = serde_json::from_value(json!({
        "id":"action:close", "projectId":"p", "domain":"change", "actor":{"kind":"human"},
        "kind":"resumeChange", "title":"Resume", "presentation":"dialog", "status":"active",
        "startedAtMs":1,"updatedAtMs":1,"deadlineAtMs":100,"revision":0,"resultSourceTurnId":null,
        "steps":[{"key":"preflight","status":"active","startedAtMs":1}]
    }))
    .unwrap();
    crate::control_plane::project_action_failure(&mut receipt, &error, true, 2);
    receipt.validate().unwrap();
    assert_eq!(receipt.result_summary.as_ref(), Some(&native));
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("receipt.sqlite3");
    let project = ProjectId::from("p".to_owned());
    let scope = ActionReadScope::Execution(receipt.id.clone());
    let mut repository = AuthorityRepository::create_project(&path, &project).unwrap();
    let stored = repository
        .seed_domains_for_test(&project, &scope.fixture_selection(), |work| {
            work.actions.put(receipt).map_err(ErrorInput::source)
        })
        .unwrap();
    drop(repository);
    let restored = AuthorityRepository::open_project(&path, &project)
        .unwrap()
        .read_fixture_domains(&project, &scope.fixture_selection())
        .unwrap();
    assert_eq!(
        restored
            .actions
            .execution(&stored.id)
            .unwrap()
            .result_summary
            .as_ref(),
        Some(&native)
    );
}

#[test]
fn pending_stop_retains_exact_owner_context_and_receipt_without_replaying_close() {
    struct CountCodex(AtomicU64);
    impl providers::model_discovery::ProviderModelDiscovery for CountCodex {}
    impl providers::ProviderLocalHooks for CountCodex {
        fn request_connection_close(&self, child: &Child) -> Result<(), ErrorInput> {
            self.0.fetch_add(1, Ordering::AcqRel);
            provider_definition(AcpProviderId::Codex)
                .local
                .request_connection_close(child)
        }
    }
    static PROVIDER: CountCodex = CountCodex(AtomicU64::new(0));
    let fixture = Fixture::new(&PROVIDER);
    let first = ErrorScope::named("agentTransportFailed").capture(fixture.stop().unwrap_err());
    let second = ErrorScope::named("agentTransportFailed").capture(fixture.stop().unwrap_err());
    assert_eq!(first.error_id(), second.error_id());
    assert_eq!(first.context["closeStatus"], "unconfirmed");
    assert_eq!(first.context["instanceId"], fixture.process.instance_id);
    assert_eq!(first.context["phase"], "resourceVerification");
    assert_eq!(
        first.context["runtimeDiagnostics"]["connectionClose"]["remaining"][0]["instanceId"],
        fixture.process.instance_id
    );
    assert_eq!(
        first.context["observationId"],
        second.context["observationId"]
    );
    assert_eq!(
        first.context["runtimeDiagnostics"]["connectionClose"]["remaining"][0]["diagnostic"],
        Value::Null
    );
    assert_eq!(first.diagnostic_data()["sources"], json!([]));
    assert!(fixture.process.facts.lock().unwrap().failure.is_none());
    assert!(!fixture.process.is_settled());
    assert!(!fixture.process.is_open());
    assert_receipt_roundtrip(first);
    fixture.release();
    fixture.owners.stop_session("session", |_| Ok(())).unwrap();
    let facts = fixture.process.facts.lock().unwrap();
    assert_eq!(facts.child_status.unwrap().code(), Some(0));
    assert!(!facts.force_started);
    let observation = facts.observation_id.clone();
    drop(facts);
    fixture.owners.stop_session("session", |_| Ok(())).unwrap();
    assert_eq!(
        fixture.process.facts.lock().unwrap().observation_id,
        observation
    );
    assert!(fixture.process.is_settled());
    assert_eq!(
        PROVIDER.0.load(Ordering::Acquire),
        1,
        "repeated stop must not notify again"
    );
}

#[test]
fn real_close_failure_keeps_native_primary_and_remaining_context_in_receipt() {
    let fixture = Fixture::new(&REFUSE);
    let error = ErrorScope::named("agentTransportFailed").capture(fixture.stop().unwrap_err());
    let original = fixture
        .process
        .facts
        .lock()
        .unwrap()
        .failure
        .clone()
        .unwrap();
    assert_eq!(error.error_id(), original.error_id());
    assert_eq!(error.code, original.code);
    assert_eq!(error.context["closeStatus"], "failed");
    assert_eq!(error.context["instanceId"], fixture.process.instance_id);
    assert_eq!(error.diagnostic_data()["sources"][0]["rawOsError"], 2);
    assert_eq!(
        error.context["runtimeDiagnostics"]["connectionClose"]["remaining"][0]["diagnostic"]["data"]
            ["errorId"],
        original.error_id().unwrap()
    );
    assert_eq!(error.context["runtimeDiagnostics"]["nativeDetail"], true);
    assert!(!fixture.process.is_settled());
    assert_receipt_roundtrip(error);
}

struct Refuse;
impl providers::model_discovery::ProviderModelDiscovery for Refuse {}
impl providers::ProviderLocalHooks for Refuse {
    fn request_connection_close(&self, _: &Child) -> Result<(), ErrorInput> {
        std::fs::File::open("/sdable-controlled-fixture/missing-close-resource")
            .map(|_| ())
            .map_err(|source| {
                let mut error = ErrorScope::named("agentTransportFailed").source(source);
                error.context = json!({"runtimeDiagnostics":{"nativeDetail":true}});
                ErrorInput::from(error)
            })
    }
}
static REFUSE: Refuse = Refuse;

#[test]
fn observed_failure_and_receipt_do_not_change_when_another_stop_retries() {
    let fixture = Fixture::new(&REFUSE);
    let captured = Arc::new(std::sync::Barrier::new(2));
    let project = Arc::new(std::sync::Barrier::new(2));
    let owners = Arc::clone(&fixture.owners);
    let captured_a = Arc::clone(&captured);
    let project_a = Arc::clone(&project);
    let first = thread::spawn(move || {
        let (closing, diagnostics) = owners
            .close_group_snapshot(
                Some(&["session".into()]),
                None,
                None,
                Instant::now() + Duration::from_millis(20),
                None,
                false,
                |_| Ok(()),
            )
            .unwrap();
        let observation = closing.remaining[0].observation_id.clone();
        let source_id =
            closing.remaining[0].diagnostic.as_ref().unwrap()["data"]["errorId"].clone();
        captured_a.wait();
        project_a.wait();
        let error = ErrorScope::named("agentTransportFailed")
            .capture(AcpProcessOwners::project_session_stop(closing, diagnostics).unwrap_err());
        (error, observation, source_id)
    });
    captured.wait();
    let retry = ErrorScope::named("agentTransportFailed").capture(fixture.stop().unwrap_err());
    project.wait();
    let (first, observation, source_id) = first.join().unwrap();
    assert_ne!(first.error_id(), retry.error_id());
    assert_ne!(observation, retry.context["observationId"]);
    assert_eq!(first.context["observationId"], observation);
    assert_eq!(first.diagnostic_data()["errorId"], source_id);
    assert_eq!(first.context["closeStatus"], "failed");
    assert_eq!(
        first.context["runtimeDiagnostics"]["connectionClose"]["remaining"][0]["observationId"],
        observation
    );
    assert_eq!(first.diagnostic_data()["sources"][0]["rawOsError"], 2);
    assert_receipt_roundtrip(first);
}

#[test]
fn reader_failure_is_primary_even_while_child_close_remains_pending() {
    let fixture = Fixture::new(provider_definition(AcpProviderId::Codex).local);
    let (finished, received) = mpsc::channel();
    fixture
        .process
        .start_reader(
            "acpStdout",
            || {
                std::fs::File::open("/sdable-controlled-fixture/missing-reader-resource")
                    .map(|_| ())
                    .map_err(ErrorInput::source)
            },
            move |error| {
                finished
                    .send(error.unwrap().error_id().unwrap().to_owned())
                    .unwrap();
            },
        )
        .unwrap();
    let source_id = received.recv_timeout(Duration::from_secs(1)).unwrap();
    let error = ErrorScope::named("agentTransportFailed").capture(fixture.stop().unwrap_err());
    assert_eq!(error.error_id(), Some(source_id.as_str()));
    assert_eq!(error.context["closeStatus"], "failed");
    assert_eq!(error.diagnostic_data()["sources"][0]["rawOsError"], 2);
    assert!(fixture.process.facts.lock().unwrap().child_status.is_none());
    assert!(!fixture.process.is_settled());
    assert_receipt_roundtrip(error);
}

#[test]
fn change_cleanup_timeout_leaves_the_original_process_owner_pending() {
    let fixture = Fixture::new(provider_definition(AcpProviderId::Codex).local);
    let sessions = ["session".to_owned()];
    fixture
        .owners
        .request_change_cleanup_close(
            &sessions,
            Instant::now() + Duration::from_millis(30),
            |_| Ok(()),
        )
        .unwrap();
    assert!(!fixture.process.is_settled());
    assert!(!fixture.process.is_open());
    assert!(!fixture.process.facts.lock().unwrap().force_started);
    fixture.release();
    fixture.owners.stop_session("session", |_| Ok(())).unwrap();
    assert!(fixture.process.is_settled());
}
