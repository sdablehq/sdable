#![cfg(test)]
use super::*;

#[test]
fn uncertain_commit_preserves_primary_identity_and_projects_recovery_failure() {
    let primary =
        ErrorScope::named("previewCaptureFailed").source(std::io::Error::other("uncertain commit"));
    let primary_id = primary.error_id().unwrap().to_owned();
    let fenced = ErrorScope::named("previewCaptureFailed")
        .source(std::io::Error::other("owner fenced until reopen"));
    let fenced_id = fenced.error_id().unwrap().to_owned();
    let error = finish::<()>(Err(primary.into()), Err(fenced.into())).unwrap_err();
    let projected =
        crate::response::transport_error(ErrorScope::named("capture_attempt_preview"), error);
    let response = crate::response::AppResponse::failure(
        sdable_core::session_context::OutputLocale::EnUs,
        projected,
    );
    assert_eq!(response.completed().data["errorId"], primary_id);
    assert_eq!(
        response.completed().data["handlingErrors"][0]["data"]["errorId"],
        fenced_id
    );
}

#[test]
fn material_change_remains_a_fault_when_capture_cleanup_fails() {
    let changed = ErrorInput::source(crate::git::GitMaterialError::BasisChanged(
        "working material changed".into(),
    ));
    let cleanup = ErrorScope::named("previewCaptureFailed")
        .source(std::io::Error::other("cleanup failed"));
    let cleanup_id = cleanup.error_id().unwrap().to_owned();
    let error = finish::<()>(Err(changed), Err(cleanup.into())).unwrap_err();
    let preserved = crate::agents::continue_on_git_change::<serde_json::Value>(
        Err(error), "Capture again",
    ).unwrap_err();
    let diagnostic = ErrorScope::named("previewCaptureFailed").capture(preserved).diagnostic_data();
    assert_eq!(diagnostic["handlingErrors"][0]["data"]["errorId"], cleanup_id);
}

#[test]
fn committed_file_cleanup_failure_is_not_reported_as_success() {
    let failure = ErrorScope::named("previewCaptureFailed")
        .source(std::io::Error::other("directory sync failed"));
    let id = failure.error_id().unwrap().to_owned();
    let error = finish(Ok(()), Err(failure.into())).unwrap_err();
    let projected =
        crate::response::transport_error(ErrorScope::named("delete_preview_capture"), error);
    assert_eq!(projected.error_id(), Some(id.as_str()));
}

#[test]
fn sqlite_commit_failure_fences_capture_cleanup_until_production_reopen() {
    use crate::control_plane::{ProjectFiles, create_test_project_file};
    use sdable_core::{managed_storage::StorageError, runtime::RuntimeStore};
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    let binding: AttemptServiceBinding = serde_json::from_value(serde_json::json!({
        "projectId":"project:test", "changeId":"change:test", "attemptId":"attempt:test",
        "serviceId":"web", "runtimeRevision":1,"runtimeBasisDigest":"basis",
        "runtimeInstanceName":"test", "worktreePath":"/workspace", "state":"ready",
        "preview":{"capabilities":{"expand":false},"kind":"web","state":"ready","presentation":"embeddedWeb"}
    })).unwrap();
    let mut store = RuntimeStore::default();
    store.put_binding(binding.clone());
    create_test_project_file(&path, &binding.project_id, store);
    let owner = ProjectFiles::<RuntimeStore>::default();
    owner.register(&binding.project_id, path.clone()).unwrap();
    let created = files::begin_create(directory.path(), &binding).unwrap();
    std::fs::write(&created.staging_path, b"original").unwrap();
    created.publish().unwrap();
    let capture: PreviewCapture = serde_json::from_value(serde_json::json!({
        "id":created.id, "route":"/", "filePath":created.file_path,"createdAtMs":1
    }))
    .unwrap();
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE capture_fault_parent(id INTEGER PRIMARY KEY); CREATE TABLE capture_fault_deferred(id INTEGER REFERENCES capture_fault_parent(id) DEFERRABLE INITIALLY DEFERRED); CREATE TRIGGER capture_fault_on_commit AFTER UPDATE ON configuration_values BEGIN INSERT INTO capture_fault_deferred VALUES(1); END;").unwrap();
    let result = owner.update(&binding.project_id, |runtime| {
        runtime.register_capture(files::test_capture(&binding, capture))?;
        Ok(())
    });
    assert!(matches!(
        result
            .as_ref()
            .unwrap_err()
            .find_source::<StorageError>()
            .unwrap()
            .root_failure(),
        StorageError::CommitUncertain(_)
    ));
    let recovery = owner.snapshot(&binding.project_id).and_then(|store| {
        files::recover_scope(
            directory.path(),
            &store,
            &binding.project_id,
            &binding.attempt_id,
            &binding.service_id,
        )
    });
    assert!(matches!(
        recovery
            .as_ref()
            .unwrap_err()
            .find_source::<StorageError>()
            .unwrap()
            .root_failure(),
        StorageError::Fenced
    ));
    let error = finish::<()>(result, recovery).unwrap_err();
    let response = crate::response::diagnostic("capture_attempt_preview", error);
    assert_eq!(
        response["data"]["handlingErrors"].as_array().unwrap().len(),
        1
    );
    assert!(created.file_path.exists());
    assert!(created.staging_path.exists());
    db.execute_batch("DROP TRIGGER capture_fault_on_commit; DROP TABLE capture_fault_deferred; DROP TABLE capture_fault_parent;").unwrap();
    owner.remove(&binding.project_id).unwrap();
    owner.register(&binding.project_id, path).unwrap();
    let reopened = owner.snapshot(&binding.project_id).unwrap();
    assert!(
        reopened
            .captures_for_attempt(&binding.project_id, &binding.attempt_id)
            .is_empty()
    );
    files::recover_before_activation(directory.path(), &reopened, &binding.project_id).unwrap();
    assert!(!created.file_path.exists());
    assert!(!created.staging_path.exists());
}
