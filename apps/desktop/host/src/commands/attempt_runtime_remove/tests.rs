#![cfg(test)]
use super::remove_attempt_runtime_admitted;
use crate::{
    attempt_runtime_removal,
    control_plane::{create_test_project_file, preview::PreviewController},
    preview_capture_files,
    preview_provider::PreviewProviderRegistry,
    resource_owner::{self, CloseMode, ResourceScope},
};
use sdable_core::{
    ProjectId,
    authority::AttemptId,
    managed_storage::StorageError,
    runtime::{AttemptServiceBinding, PreviewCapture, RuntimeStore, ServiceRuntimeState},
};
use std::{fs, path::PathBuf};

struct Fixture {
    _temporary: tempfile::TempDir,
    root: PathBuf,
    database: PathBuf,
    controller: PreviewController,
    providers: PreviewProviderRegistry,
    binding: AttemptServiceBinding,
    other: AttemptServiceBinding,
    capture: PreviewCapture,
    other_capture: PreviewCapture,
    scope: ResourceScope,
    other_scope: ResourceScope,
    evidence: PathBuf,
    shared: PathBuf,
}

fn binding(root: &std::path::Path, attempt: &str) -> AttemptServiceBinding {
    serde_json::from_value(serde_json::json!({
        "projectId":"project:remove-tests", "changeId":"change:remove-tests",
        "attemptId":attempt, "serviceId":"web", "runtimeRevision":1,
        "runtimeBasisDigest":"basis", "runtimeInstanceName":"remove-tests",
        "worktreePath":root.join("workspace"), "state":"ready",
        "preview":{"capabilities":{"expand":false},"kind":"web","state":"ready",
            "presentation":"embeddedWeb"}
    }))
    .unwrap()
}

fn produce_capture(root: &std::path::Path, binding: &AttemptServiceBinding) -> PreviewCapture {
    let created = preview_capture_files::begin_create(root, binding).unwrap();
    fs::write(&created.staging_path, b"private original").unwrap();
    created.publish().unwrap();
    let capture: PreviewCapture = serde_json::from_value(serde_json::json!({
        "id":created.id,"route":"/","filePath":created.file_path,"createdAtMs":created.created_at_ms
    }))
    .unwrap();
    capture
}

impl Fixture {
    fn new() -> Self {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().join("runtime");
        let database = temporary.path().join("project.sqlite3");
        let binding = binding(temporary.path(), "test:remove-current");
        let mut other = binding.clone();
        other.attempt_id = AttemptId::from("test:remove-other".to_string());
        let scope = crate::service_bundle::resource_scope(&root, &binding);
        let other_scope = crate::service_bundle::resource_scope(&root, &other);
        resource_owner::prepare(scope.clone()).unwrap();
        let other_ticket = resource_owner::prepare(other_scope.clone()).unwrap();
        resource_owner::stop(&other_ticket, CloseMode::Explicit).unwrap();
        let capture = produce_capture(&root, &binding);
        let other_capture = produce_capture(&root, &other);
        fs::write(scope.run_directory.join("service.log"), b"private log").unwrap();
        let mut runtime = RuntimeStore::default();
        runtime.put_binding(binding.clone());
        runtime.put_binding(other.clone());
        runtime
            .register_capture(preview_capture_files::test_capture(
                &binding,
                capture.clone(),
            ))
            .unwrap();
        runtime
            .register_capture(preview_capture_files::test_capture(
                &other,
                other_capture.clone(),
            ))
            .unwrap();
        preview_capture_files::recover_before_activation(&root, &runtime, &binding.project_id)
            .unwrap();
        create_test_project_file(&database, &binding.project_id, runtime);
        let controller = PreviewController::new();
        controller
            .register(&binding.project_id, database.clone())
            .unwrap();
        let providers = PreviewProviderRegistry::new(
            root.clone(),
            crate::application_configuration::test_preview_configuration(),
        );
        let evidence = temporary.path().join("evidence-original.png");
        fs::copy(&capture.file_path, &evidence).unwrap();
        let shared = root.join("shared-bundle.bin");
        fs::write(&shared, b"shared installation").unwrap();
        Self {
            _temporary: temporary,
            root,
            database,
            controller,
            providers,
            binding,
            other,
            capture,
            other_capture,
            scope,
            other_scope,
            evidence,
            shared,
        }
    }

    fn project(&self) -> &ProjectId {
        &self.binding.project_id
    }
    fn attempt(&self) -> &AttemptId {
        &self.binding.attempt_id
    }

    fn assert_retained(&self) {
        assert_eq!(fs::read(&self.evidence).unwrap(), b"private original");
        assert_eq!(fs::read(&self.shared).unwrap(), b"shared installation");
        assert_eq!(
            fs::read(&self.other_capture.file_path).unwrap(),
            b"private original"
        );
        assert!(self.other_scope.record_path.exists());
        let other = self
            .controller
            .snapshot(self.project())
            .unwrap()
            .binding(&self.other.attempt_id, &self.other.service_id)
            .unwrap();
        assert_eq!(other, self.other);
    }
}

#[test]
fn actual_remove_reopens_after_binding_commit_failure_with_sources_already_gone() {
    let fixture = Fixture::new();
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    db.execute_batch("CREATE TABLE removal_fault_parent(id INTEGER PRIMARY KEY);
        CREATE TABLE removal_fault_deferred(id INTEGER REFERENCES removal_fault_parent(id) DEFERRABLE INITIALLY DEFERRED);
        CREATE TRIGGER removal_fault_on_commit AFTER UPDATE ON configuration_values
        WHEN json_extract(CAST(OLD.envelope AS TEXT),'$.data.bindings.\"test:remove-current::web\"') IS NOT NULL
         AND json_extract(CAST(NEW.envelope AS TEXT),'$.data.bindings.\"test:remove-current::web\"') IS NULL
        BEGIN INSERT INTO removal_fault_deferred VALUES(1); END;").unwrap();
    let lifecycle = fixture
        .controller
        .begin_stop_lifecycle(fixture.attempt())
        .unwrap();
    let failure = remove_attempt_runtime_admitted(
        &fixture.controller,
        &fixture.providers,
        &fixture.root,
        fixture.project(),
        fixture.attempt(),
    )
    .unwrap_err();
    assert!(matches!(
        failure
            .find_source::<StorageError>()
            .unwrap()
            .root_failure(),
        StorageError::CommitUncertain(_)
    ));
    assert!(!fixture.scope.run_directory.exists());
    assert!(!fixture.capture.file_path.exists());
    let receipt =
        attempt_runtime_removal::load(&fixture.root, fixture.project(), fixture.attempt())
            .unwrap()
            .unwrap();
    let receipt_path = receipt.path().to_owned();
    let removal_scope = receipt_path.parent().unwrap().to_owned();
    let receipt_bytes = fs::read(&receipt_path).unwrap();
    drop(receipt);
    let fenced = fixture.controller.snapshot(fixture.project()).unwrap_err();
    assert!(matches!(
        fenced.find_source::<StorageError>().unwrap().root_failure(),
        StorageError::Fenced
    ));
    assert_eq!(fs::read(&receipt_path).unwrap(), receipt_bytes);
    drop(lifecycle);
    db.execute_batch("DROP TRIGGER removal_fault_on_commit; DROP TABLE removal_fault_deferred; DROP TABLE removal_fault_parent;").unwrap();
    fixture.controller.remove(fixture.project()).unwrap();
    fixture
        .controller
        .register(fixture.project(), fixture.database.clone())
        .unwrap();
    let reopened = fixture.controller.snapshot(fixture.project()).unwrap();
    assert_eq!(
        reopened
            .binding(fixture.attempt(), &fixture.binding.service_id)
            .unwrap()
            .state,
        ServiceRuntimeState::Stopped
    );
    crate::attempt_runtime_removal::prepare_project(&fixture.root, fixture.project()).unwrap();
    fixture.assert_retained();
    let lifecycle = fixture
        .controller
        .begin_stop_lifecycle(fixture.attempt())
        .unwrap();
    remove_attempt_runtime_admitted(
        &fixture.controller,
        &fixture.providers,
        &fixture.root,
        fixture.project(),
        fixture.attempt(),
    )
    .unwrap();
    drop(lifecycle);
    assert!(
        fixture
            .controller
            .snapshot(fixture.project())
            .unwrap()
            .binding(fixture.attempt(), &fixture.binding.service_id)
            .is_none()
    );
    assert!(!receipt_path.exists());
    assert!(!removal_scope.exists());
    assert!(matches!(
        failure
            .find_source::<StorageError>()
            .unwrap()
            .root_failure(),
        StorageError::CommitUncertain(_)
    ));
    fixture.assert_retained();
}

#[test]
fn actual_remove_retries_finish_failure_after_binding_deletion_without_guessing_tail() {
    let fixture = Fixture::new();
    resource_owner::stop(&fixture.scope.ticket(), CloseMode::Explicit).unwrap();
    let settled = resource_owner::settled_run_target(&fixture.scope)
        .unwrap()
        .unwrap();
    let receipt = attempt_runtime_removal::publish_settled(
        &fixture.root,
        fixture.project(),
        fixture.attempt(),
        vec![settled],
        None,
    )
    .unwrap();
    let receipt_path = receipt.path().to_owned();
    let removal_scope = receipt_path.parent().unwrap().to_owned();
    let unknown = removal_scope.join("unknown-material");
    fs::write(&unknown, b"do not guess ownership").unwrap();
    drop(receipt);
    let lifecycle = fixture
        .controller
        .begin_stop_lifecycle(fixture.attempt())
        .unwrap();
    let failure = remove_attempt_runtime_admitted(
        &fixture.controller,
        &fixture.providers,
        &fixture.root,
        fixture.project(),
        fixture.attempt(),
    )
    .unwrap_err();
    let original_error = failure.as_error().to_string();
    assert!(original_error.contains("Unknown material remains in the exact Attempt removal scope"));
    assert!(!fixture.scope.run_directory.exists());
    assert!(
        fixture
            .controller
            .snapshot(fixture.project())
            .unwrap()
            .binding(fixture.attempt(), &fixture.binding.service_id)
            .is_none()
    );
    assert_eq!(fs::read(&unknown).unwrap(), b"do not guess ownership");
    assert!(receipt_path.exists());
    assert!(
        attempt_runtime_removal::ensure_not_removing(
            &fixture.root,
            fixture.project(),
            fixture.attempt()
        )
        .is_err()
    );
    fixture.assert_retained();
    drop(lifecycle);
    fixture.controller.remove(fixture.project()).unwrap();
    fixture
        .controller
        .register(fixture.project(), fixture.database.clone())
        .unwrap();
    fs::remove_file(&unknown).unwrap();
    crate::attempt_runtime_removal::prepare_project(&fixture.root, fixture.project()).unwrap();
    let lifecycle = fixture
        .controller
        .begin_stop_lifecycle(fixture.attempt())
        .unwrap();
    remove_attempt_runtime_admitted(
        &fixture.controller,
        &fixture.providers,
        &fixture.root,
        fixture.project(),
        fixture.attempt(),
    )
    .unwrap();
    drop(lifecycle);
    assert!(!receipt_path.exists());
    assert!(!removal_scope.exists());
    assert_eq!(failure.as_error().to_string(), original_error);
    fixture.assert_retained();
}

#[test]
fn actual_remove_reclaims_normal_starting_binding_before_any_generation_or_source_exists() {
    let fixture = Fixture::new();
    let mut unpublished = binding(fixture.root.parent().unwrap(), "attempt:unpublished-normal");
    unpublished.state = ServiceRuntimeState::Starting;
    let scope = crate::service_bundle::resource_scope(&fixture.root, &unpublished);
    assert!(scope.orchestration_directory.is_none());
    assert!(scope.run_generation.is_none());
    assert!(!scope.run_directory.exists());
    fixture
        .controller
        .update_store(fixture.project(), |store| {
            store.put_binding(unpublished.clone());
            Ok(())
        })
        .unwrap();
    let lifecycle = fixture
        .controller
        .begin_stop_lifecycle(&unpublished.attempt_id)
        .unwrap();
    remove_attempt_runtime_admitted(
        &fixture.controller,
        &fixture.providers,
        &fixture.root,
        fixture.project(),
        &unpublished.attempt_id,
    )
    .unwrap();
    drop(lifecycle);
    assert!(
        fixture
            .controller
            .snapshot(fixture.project())
            .unwrap()
            .binding(&unpublished.attempt_id, &unpublished.service_id)
            .is_none()
    );
    assert!(!scope.run_directory.exists());
    assert!(
        attempt_runtime_removal::load(&fixture.root, fixture.project(), &unpublished.attempt_id)
            .unwrap()
            .is_none()
    );
    let lifecycle = fixture
        .controller
        .begin_stop_lifecycle(&unpublished.attempt_id)
        .unwrap();
    remove_attempt_runtime_admitted(
        &fixture.controller,
        &fixture.providers,
        &fixture.root,
        fixture.project(),
        &unpublished.attempt_id,
    )
    .unwrap();
    drop(lifecycle);
    assert!(fixture.scope.record_path.exists());
    assert_eq!(
        fs::read(&fixture.capture.file_path).unwrap(),
        b"private original"
    );
    fixture.assert_retained();
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Contract test owns and joins actual runtime removal after releasing the log reader."
)]
fn final_removal_waits_for_log_reader_before_removing_sources_and_bindings() {
    use std::{
        sync::Arc,
        time::{Duration, Instant},
    };
    let fixture = Arc::new(Fixture::new());
    let project = fixture.binding.project_id.clone();
    let attempt = fixture.binding.attempt_id.clone();
    let usage = fixture
        .controller
        .observe_resources(&project, &attempt)
        .unwrap()
        .unwrap();
    let worker_fixture = fixture.clone();
    let worker = std::thread::spawn(move || {
        let f = worker_fixture;
        let _lifecycle = f
            .controller
            .begin_stop_lifecycle(&f.binding.attempt_id)
            .unwrap();
        remove_attempt_runtime_admitted(
            &f.controller,
            &f.providers,
            &f.root,
            &f.binding.project_id,
            &f.binding.attempt_id,
        )
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while fixture
        .controller
        .observe_resources(&project, &attempt)
        .unwrap()
        .is_some()
    {
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
    assert!(fixture.scope.run_directory.join("service.log").is_file());
    assert!(
        fixture
            .controller
            .snapshot(&project)
            .unwrap()
            .binding(&attempt, &fixture.binding.service_id)
            .is_some()
    );
    assert!(
        fixture
            .controller
            .observe_resources(&project, &fixture.other.attempt_id)
            .unwrap()
            .is_some()
    );
    drop(usage);
    worker.join().unwrap().unwrap();
    assert!(!fixture.scope.run_directory.exists());
    assert!(
        fixture
            .controller
            .snapshot(&project)
            .unwrap()
            .binding(&attempt, &fixture.binding.service_id)
            .is_none()
    );
    assert!(
        attempt_runtime_removal::load(&fixture.root, &project, &attempt)
            .unwrap()
            .is_none()
    );
}

#[test]
fn admitted_removal_retries_original_runtime_after_unreadable_owner() {
    let fixture = Fixture::new();
    fixture.controller.remove(fixture.project()).unwrap();
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::active_for_test();
    fixture
        .controller
        .register_with_lifecycle(
            fixture.project(),
            fixture.database.clone(),
            lifecycle.clone(),
        )
        .unwrap();
    let handle = crate::control_plane::project_handle::ProjectHandle::with_lifecycle(
        fixture.project(),
        (),
        lifecycle.clone(),
    );
    let permit = handle.lock().unwrap().continuation().unwrap();
    let bad = fixture
        .root
        .join("attempts")
        .join(format!("{}::broken", fixture.attempt().as_str()));
    fs::create_dir_all(&bad).unwrap();
    fs::write(bad.join("resource-owner.json"), b"{}").unwrap();
    lifecycle.set("Quiescing");
    let _lease = fixture
        .controller
        .begin_stop_lifecycle(fixture.attempt())
        .unwrap();
    assert!(fixture.controller.snapshot(fixture.project()).is_err());
    assert!(
        super::remove_attempt_runtime_admitted_with_progress(
            &fixture.controller,
            &fixture.providers,
            &fixture.root,
            fixture.project(),
            fixture.attempt(),
            None,
            Some(&permit)
        )
        .is_err()
    );
    assert!(
        fixture
            .controller
            .snapshot_with_continuation(fixture.project(), &permit)
            .unwrap()
            .binding(fixture.attempt(), &fixture.binding.service_id)
            .is_some()
    );
    fs::remove_dir_all(&bad).unwrap();
    super::remove_attempt_runtime_admitted_with_progress(
        &fixture.controller,
        &fixture.providers,
        &fixture.root,
        fixture.project(),
        fixture.attempt(),
        None,
        Some(&permit),
    )
    .unwrap();
    let readback = fixture
        .controller
        .snapshot_with_continuation(fixture.project(), &permit)
        .unwrap();
    assert!(
        readback
            .binding(fixture.attempt(), &fixture.binding.service_id)
            .is_none()
    );
    assert!(
        readback
            .binding(&fixture.other.attempt_id, &fixture.other.service_id)
            .is_some()
    );
    assert!(fixture.other_scope.record_path.exists());
    assert_eq!(fs::read(&fixture.evidence).unwrap(), b"private original");
    permit.revoke();
    assert!(
        fixture
            .controller
            .snapshot_with_continuation(fixture.project(), &permit)
            .is_err()
    );
}
