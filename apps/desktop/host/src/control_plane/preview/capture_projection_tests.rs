#![cfg(test)]
use super::*;
use sdable_core::runtime::{
    AttemptServiceBinding, PreviewCapture, RegisteredPreviewCapture, ServiceRuntimeState,
};
use sha2::{Digest, Sha256};

struct Fixture {
    _temporary: tempfile::TempDir,
    path: PathBuf,
    controller: PreviewController,
    binding: AttemptServiceBinding,
    capture: RegisteredPreviewCapture,
}

impl Fixture {
    fn new() -> Self {
        let temporary = tempfile::tempdir().unwrap();
        let path = temporary.path().join("project.sqlite3");
        let template =
            crate::preview_provider::tests::binding(temporary.path(), "capture-projection");
        let mut store = RuntimeStore::default();
        let service = crate::preview_provider::tests::service();
        let basis = store
            .adopt_runtime_basis(
                &sdable_core::runtime::ChangeRuntimeSelection {
                    project_id: template.project_id.clone(),
                    change_id: template.change_id.clone(),
                    inherit_project_defaults: false,
                    selected_service_ids: vec![service.id.clone()],
                    revision: 1,
                    updated_at_ms: 1,
                },
                template.attempt_id,
                vec![service.clone()],
                Some("node:test".into()),
                1,
            )
            .unwrap();
        let mut binding = AttemptServiceBinding::new(&basis, &service, template.worktree_path);
        binding.state = ServiceRuntimeState::Ready;
        store.put_binding(binding.clone());
        crate::control_plane::project_files::create_test_project_file(
            &path,
            &binding.project_id,
            store,
        );
        let controller = PreviewController::new();
        controller
            .register(&binding.project_id, path.clone())
            .unwrap();
        let created =
            crate::preview_capture_files::begin_create(temporary.path(), &binding).unwrap();
        std::fs::write(&created.staging_path, b"immutable original image").unwrap();
        created.publish().unwrap();
        let capture: PreviewCapture = serde_json::from_value(serde_json::json!({
            "id":created.id,"route":"/observed","filePath":created.file_path,
            "createdAtMs":created.created_at_ms,"verificationBasis":"capture-time-basis",
            "imageSha256":format!("sha256:{:x}", Sha256::digest(b"immutable original image"))
        }))
        .unwrap();
        let capture = crate::preview_capture_files::test_capture(&binding, capture);
        Self {
            _temporary: temporary,
            path,
            controller,
            binding,
            capture,
        }
    }

    fn register_capture(&self) {
        self.controller
            .update_store(&self.binding.project_id, |store| {
                store.register_capture(self.capture.clone())?;
                Ok(())
            })
            .unwrap();
    }

    fn observed_binding(&self) -> AttemptServiceBinding {
        let mut observed = self.binding.clone();
        observed.endpoint = Some("http://127.0.0.1:8123".into());
        observed
    }

    fn reopen(&self) -> RuntimeStore {
        self.controller.remove(&self.binding.project_id).unwrap();
        self.controller
            .register(&self.binding.project_id, self.path.clone())
            .unwrap();
        self.controller.snapshot(&self.binding.project_id).unwrap()
    }

    fn assert_projection_committed(&self, store: &RuntimeStore) {
        assert_eq!(
            store
                .binding(&self.binding.attempt_id, &self.binding.service_id)
                .unwrap()
                .endpoint
                .as_deref(),
            Some("http://127.0.0.1:8123")
        );
        assert_eq!(
            std::fs::read(&self.capture.capture.file_path).unwrap(),
            b"immutable original image"
        );
    }
}

#[test]
fn stale_runtime_projection_preserves_registered_capture_after_reopen() {
    let fixture = Fixture::new();
    let observed = fixture.observed_binding();
    fixture.register_capture();
    fixture
        .controller
        .record_runtime_observation(&fixture.binding, &observed)
        .unwrap();
    let reopened = fixture.reopen();
    assert_eq!(
        reopened.capture(
            &fixture.binding.project_id,
            &fixture.binding.attempt_id,
            &fixture.capture.capture.id
        ),
        Some(fixture.capture.clone())
    );
    fixture.assert_projection_committed(&reopened);
}

#[test]
fn stale_runtime_projection_cannot_resurrect_deleted_capture_after_reopen() {
    let fixture = Fixture::new();
    fixture.register_capture();
    let observed = fixture.observed_binding();
    fixture
        .controller
        .update_store(&fixture.binding.project_id, |store| {
            store.remove_capture(
                &fixture.binding.project_id,
                &fixture.binding.attempt_id,
                &fixture.capture.capture.id,
            );
            Ok(())
        })
        .unwrap();
    fixture
        .controller
        .record_runtime_observation(&fixture.binding, &observed)
        .unwrap();
    let reopened = fixture.reopen();
    assert!(
        reopened
            .capture(
                &fixture.binding.project_id,
                &fixture.binding.attempt_id,
                &fixture.capture.capture.id
            )
            .is_none()
    );
    fixture.assert_projection_committed(&reopened);
}

#[test]
fn failed_runtime_commit_retries_without_undoing_another_attempt() {
    let fixture = Fixture::new();
    let observed = fixture.observed_binding();
    let fault = rusqlite::Connection::open(&fixture.path).unwrap();
    fault.execute_batch("CREATE TRIGGER reject_runtime BEFORE UPDATE ON configuration_values BEGIN SELECT RAISE(ABORT, 'runtime write failure'); END;").unwrap();
    assert!(
        fixture
            .controller
            .record_runtime_observation(&fixture.binding, &observed)
            .is_err()
    );
    assert_eq!(
        fixture
            .controller
            .snapshot(&fixture.binding.project_id)
            .unwrap()
            .binding(&fixture.binding.attempt_id, &fixture.binding.service_id),
        Some(fixture.binding.clone())
    );
    fault.execute_batch("DROP TRIGGER reject_runtime;").unwrap();
    let other = fixture
        .controller
        .update_store(&fixture.binding.project_id, |store| {
            let basis = store.runtime_basis(&fixture.binding.attempt_id).unwrap();
            let other_basis = store.adopt_runtime_basis(
                &sdable_core::runtime::ChangeRuntimeSelection {
                    project_id: fixture.binding.project_id.clone(),
                    change_id: sdable_core::authority::ChangeId::from("change:other".to_string()),
                    inherit_project_defaults: false,
                    selected_service_ids: basis.selected_service_ids.clone(),
                    revision: 1,
                    updated_at_ms: 1,
                },
                AttemptId::from("attempt:other".to_string()),
                basis.effective_services,
                basis.node_runtime_basis,
                2,
            )?;
            store
                .set_workspace_command(fixture.binding.project_id.clone(), "new preparation".into())
                .map_err(sdable_core::error::ErrorInput::message)?;
            Ok(store
                .begin_runtime_services(&other_basis, &fixture.binding.worktree_path)?
                .remove(0))
        })
        .unwrap();
    fixture.register_capture();
    assert!(
        fixture
            .controller
            .record_runtime_observation(&fixture.binding, &observed)
            .unwrap()
            .1
    );
    let reopened = fixture.reopen();
    assert_eq!(
        reopened.binding(&other.attempt_id, &other.service_id),
        Some(other.clone())
    );
    assert!(reopened.runtime_basis(&other.attempt_id).is_some());
    assert_eq!(
        reopened.workspace_command(&fixture.binding.project_id),
        "new preparation"
    );
    assert_eq!(
        reopened.captures_for_attempt(&fixture.binding.project_id, &fixture.binding.attempt_id),
        vec![fixture.capture.clone()]
    );
    fixture.assert_projection_committed(&reopened);
}

#[test]
fn observation_waits_for_lifecycle_and_cannot_revive_stopped_or_deleted_target() {
    let fixture = Fixture::new();
    let observed = fixture.observed_binding();
    let stopping = fixture
        .controller
        .begin_stop_lifecycle(&fixture.binding.attempt_id)
        .unwrap();
    let (current, applied) = fixture
        .controller
        .record_runtime_observation(&fixture.binding, &observed)
        .unwrap();
    assert!(!applied);
    assert_eq!(current, Some(fixture.binding.clone()));
    fixture
        .controller
        .update_store(&fixture.binding.project_id, |store| {
            let mut stopped = fixture.binding.clone();
            stopped.state = ServiceRuntimeState::Stopped;
            store.settle_runtime_binding(&fixture.binding, stopped)?;
            Ok(())
        })
        .unwrap();
    drop(stopping);
    let (current, applied) = fixture
        .controller
        .record_runtime_observation(&fixture.binding, &observed)
        .unwrap();
    assert!(!applied);
    assert_eq!(current.unwrap().state, ServiceRuntimeState::Stopped);
    fixture
        .controller
        .update_store(&fixture.binding.project_id, |store| {
            store.remove_bindings_for_attempt(&fixture.binding.attempt_id);
            Ok(())
        })
        .unwrap();
    assert_eq!(
        fixture
            .controller
            .record_runtime_observation(&fixture.binding, &observed)
            .unwrap(),
        (None, false)
    );
    assert!(
        fixture
            .reopen()
            .binding(&fixture.binding.attempt_id, &fixture.binding.service_id)
            .is_none()
    );
}
