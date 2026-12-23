#![cfg(test)]
use super::*;
use sdable_core::authority::ChangeId;

fn binding() -> AttemptServiceBinding {
    serde_json::from_value(serde_json::json!({
        "projectId":"project:test", "changeId":"change:test", "attemptId":"attempt:test",
        "serviceId":"web", "runtimeRevision":1,"runtimeBasisDigest":"basis",
        "runtimeInstanceName":"test", "worktreePath":"/workspace", "state":"ready",
        "preview":{"capabilities":{"expand":false},"kind":"web","state":"ready","presentation":"embeddedWeb"}
    })).unwrap()
}

fn capture(created: &CreatedCapture) -> PreviewCapture {
    serde_json::from_value(serde_json::json!({
        "id":created.id, "route":"/", "filePath":created.file_path,
        "createdAtMs":created.created_at_ms,"verificationBasis":"basis"
    }))
    .unwrap()
}

fn written(root: &Path, binding: &AttemptServiceBinding) -> CreatedCapture {
    let created = begin_create(root, binding).unwrap();
    fs::write(&created.staging_path, b"original").unwrap();
    created.publish().unwrap();
    created
}

#[test]
fn capture_cannot_use_an_attempt_as_a_path() {
    let root = tempfile::tempdir().unwrap();
    let mut current = binding();
    current.attempt_id = AttemptId::from("../foreign".to_owned());
    assert!(begin_create(root.path(), &current).is_err());
    assert!(!root.path().join("foreign::web").exists());
}

#[test]
fn interrupted_create_recovers_from_formal_record_and_preserves_other_attempt() {
    let root = tempfile::tempdir().unwrap();
    let current = binding();
    let mut other = current.clone();
    other.attempt_id = AttemptId::from("attempt:other".to_string());
    other.change_id = ChangeId::from("change:other".to_string());
    let retained_other = written(root.path(), &other);
    let uncommitted = written(root.path(), &current);
    let mut runtime = RuntimeStore::default();
    runtime
        .register_capture(test_capture(&other, capture(&retained_other)))
        .unwrap();
    recover_before_activation(root.path(), &runtime, &current.project_id).unwrap();
    assert!(!uncommitted.staging_path.exists());
    assert!(!uncommitted.file_path.exists());
    assert!(retained_other.file_path.exists());
    let committed = written(root.path(), &current);
    runtime
        .register_capture(test_capture(&current, capture(&committed)))
        .unwrap();
    recover_before_activation(root.path(), &runtime, &current.project_id).unwrap();
    assert_eq!(fs::read(&committed.file_path).unwrap(), b"original");
    assert!(!committed.staging_path.exists());
    recover_before_activation(root.path(), &runtime, &current.project_id).unwrap();
    assert!(committed.file_path.exists());
}

#[test]
fn incomplete_image_production_is_reclaimed_without_a_capture_record() {
    let root = tempfile::tempdir().unwrap();
    let current = binding();
    let created = begin_create(root.path(), &current).unwrap();
    fs::write(&created.staging_path, b"partial image").unwrap();
    let mut runtime = RuntimeStore::default();
    runtime.put_binding(current.clone());
    recover_scope(
        root.path(),
        &runtime,
        &current.project_id,
        &current.attempt_id,
        &current.service_id,
    )
    .unwrap();
    assert!(!created.staging_path.exists());
    assert!(!created.file_path.exists());
}

#[test]
fn interrupted_delete_preserves_before_commit_and_reclaims_after_commit() {
    let root = tempfile::tempdir().unwrap();
    let current = binding();
    let created = written(root.path(), &current);
    let capture = capture(&created);
    let mut runtime = RuntimeStore::default();
    runtime
        .register_capture(test_capture(&current, capture.clone()))
        .unwrap();
    recover_scope(
        root.path(),
        &runtime,
        &current.project_id,
        &current.attempt_id,
        &current.service_id,
    )
    .unwrap();
    stage_delete(
        root.path(),
        &current.attempt_id,
        &current.service_id,
        &capture,
    )
    .unwrap();
    recover_before_activation(root.path(), &runtime, &current.project_id).unwrap();
    assert_eq!(fs::read(&created.file_path).unwrap(), b"original");
    let evidence = root.path().join("independent-evidence.png");
    fs::copy(&created.file_path, &evidence).unwrap();
    stage_delete(
        root.path(),
        &current.attempt_id,
        &current.service_id,
        &capture,
    )
    .unwrap();
    runtime.remove_capture(&current.project_id, &current.attempt_id, &capture.id);
    fs::remove_file(&created.file_path).unwrap();
    recover_before_activation(root.path(), &runtime, &current.project_id).unwrap();
    assert!(!created.staging_path.exists());
    assert_eq!(fs::read(evidence).unwrap(), b"original");
    recover_scope(
        root.path(),
        &runtime,
        &current.project_id,
        &current.attempt_id,
        &current.service_id,
    )
    .unwrap();
}

#[test]
fn committed_delete_reclaims_private_original_without_retention_gate() {
    let root = tempfile::tempdir().unwrap();
    let current = binding();
    let created = written(root.path(), &current);
    let capture = capture(&created);
    let mut runtime = RuntimeStore::default();
    runtime
        .register_capture(test_capture(&current, capture.clone()))
        .unwrap();
    recover_scope(
        root.path(),
        &runtime,
        &current.project_id,
        &current.attempt_id,
        &current.service_id,
    )
    .unwrap();
    stage_delete(
        root.path(),
        &current.attempt_id,
        &current.service_id,
        &capture,
    )
    .unwrap();
    runtime.remove_capture(&current.project_id, &current.attempt_id, &capture.id);
    recover_scope(
        root.path(),
        &runtime,
        &current.project_id,
        &current.attempt_id,
        &current.service_id,
    )
    .unwrap();
    assert!(!created.file_path.exists());
    assert!(!created.staging_path.exists());
}

#[test]
fn activation_does_not_audit_unmarked_history_or_retired_attempt_directories() {
    let root = tempfile::tempdir().unwrap();
    let current = binding();
    let created = written(root.path(), &current);
    let mut runtime = RuntimeStore::default();
    runtime
        .register_capture(test_capture(&current, capture(&created)))
        .unwrap();
    recover_scope(
        root.path(),
        &runtime,
        &current.project_id,
        &current.attempt_id,
        &current.service_id,
    )
    .unwrap();
    fs::remove_file(&created.file_path).unwrap();
    recover_before_activation(root.path(), &runtime, &current.project_id).unwrap();
    fs::remove_dir_all(created.file_path.parent().unwrap().parent().unwrap()).unwrap();
    recover_before_activation(root.path(), &runtime, &current.project_id).unwrap();
    assert_eq!(
        runtime
            .captures_for_attempt(&current.project_id, &current.attempt_id)
            .len(),
        1
    );
}

#[test]
fn marker_may_only_reclaim_its_exact_regular_original() {
    let root = tempfile::tempdir().unwrap();
    let current = binding();
    let created = written(root.path(), &current);
    fs::remove_file(&created.file_path).unwrap();
    fs::write(&created.file_path, b"different inode").unwrap();
    let mut runtime = RuntimeStore::default();
    runtime.put_binding(current.clone());
    assert!(
        recover_scope(
            root.path(),
            &runtime,
            &current.project_id,
            &current.attempt_id,
            &current.service_id
        )
        .is_err()
    );
    assert_eq!(fs::read(&created.file_path).unwrap(), b"different inode");
    assert!(created.staging_path.exists());
}
