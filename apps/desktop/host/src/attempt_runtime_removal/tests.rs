#![cfg(test)]
use super::*;
use crate::resource_owner::{self, CloseMode, ResourceScope};

fn project() -> ProjectId {
    ProjectId::from("project".to_string())
}
fn attempt(id: &str) -> AttemptId {
    AttemptId::from(id.to_string())
}
fn settled(root: &Path, id: &str) -> SettledRunTarget {
    let directory = root.join("attempts").join(format!("{id}::service"));
    let scope = ResourceScope {
        record_path: directory.join("resource-owner.json"),
        run_directory: directory,
        workspace: root.join(format!("workspace-{id}")),
        project_id: project().as_str().into(),
        attempt_id: id.into(),
        service_id: "service".into(),
        runtime_revision: 1,
        orchestration_directory: Some(
            root.join("tilt")
                .join(crate::workspace_tilt::attempt_scope(
                    &project(),
                    &attempt(id),
                ))
                .join("current"),
        ),
        run_generation: None,
    };
    let ticket = resource_owner::prepare(scope.clone()).unwrap();
    resource_owner::stop(&ticket, CloseMode::Explicit).unwrap();
    fs::create_dir_all(scope.run_directory.join("captures")).unwrap();
    fs::write(scope.run_directory.join("captures/original.png"), "capture").unwrap();
    resource_owner::settled_run_target(&scope).unwrap().unwrap()
}
#[test]
fn publication_failure_keeps_source_and_scope_isolation() {
    let root = tempfile::tempdir().unwrap();
    let one = settled(root.path(), "one");
    let other = settled(root.path(), "other");
    let path = receipt_path(root.path(), &project(), &attempt("one"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "unknown receipt").unwrap();
    assert!(
        publish_settled(
            root.path(),
            &project(),
            &attempt("one"),
            vec![one.clone()],
            None
        )
        .is_err()
    );
    assert!(
        one.scope()
            .run_directory
            .join("captures/original.png")
            .exists()
    );
    fs::remove_file(path).unwrap();
    let store = publish_settled(root.path(), &project(), &attempt("one"), vec![one], None).unwrap();
    retire_and_remove_targets(&store).unwrap();
    assert!(
        other
            .scope()
            .run_directory
            .join("captures/original.png")
            .exists()
    );
    finish(store).unwrap();
}
#[test]
fn committed_receipt_reopens_and_fences_new_control_without_second_state() {
    let root = tempfile::tempdir().unwrap();
    let target = settled(root.path(), "one");
    let store =
        publish_settled(root.path(), &project(), &attempt("one"), vec![target], None).unwrap();
    assert!(load(root.path(), &project(), &attempt("one")).is_err());
    assert!(ensure_not_removing(root.path(), &project(), &attempt("one")).is_err());
    assert!(finish_empty_scope(root.path(), &project(), &attempt("one")).is_err());
    drop(store);
    prepare_project(root.path(), &project()).unwrap();
    let store = load(root.path(), &project(), &attempt("one"))
        .unwrap()
        .unwrap();
    retire_and_remove_targets(&store).unwrap();
    finish(store).unwrap();
    assert!(
        load(root.path(), &project(), &attempt("one"))
            .unwrap()
            .is_none()
    );
    ensure_not_removing(root.path(), &project(), &attempt("one")).unwrap();
}
#[test]
fn partial_retired_deletion_does_not_block_production_preparation_and_retry() {
    let root = tempfile::tempdir().unwrap();
    let target = settled(root.path(), "one");
    let store =
        publish_settled(root.path(), &project(), &attempt("one"), vec![target], None).unwrap();
    let receipt = store.verified_snapshot().unwrap().value;
    retire(&receipt.targets[0]).unwrap();
    fs::write(
        receipt.targets[0].retired.join("resource-owner.json"),
        "{\"kind\":",
    )
    .unwrap();
    assert!(crate::resource_owner::validate_current(&receipt.targets[0].retired).is_err());
    drop(store);
    crate::attempt_runtime_removal::prepare_project(root.path(), &project()).unwrap();
    let inspection = crate::resource_owner::inspect_storage(root.path()).unwrap();
    assert_eq!(inspection["status"], "ready");
    assert!(
        inspection["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["pendingRemoval"] == true)
    );
    let store = load(root.path(), &project(), &attempt("one"))
        .unwrap()
        .unwrap();
    retire_and_remove_targets(&store).unwrap();
    drop(store);
    let store = load(root.path(), &project(), &attempt("one"))
        .unwrap()
        .unwrap();
    retire_and_remove_targets(&store).unwrap();
    finish(store).unwrap();
    assert!(!scope_directory(root.path(), &project(), &attempt("one")).exists());
}
#[test]
fn finish_tail_retries_after_receipt_is_gone_and_preserves_unknown_material() {
    let root = tempfile::tempdir().unwrap();
    let directory = scope_directory(root.path(), &project(), &attempt("one"));
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("receipt.json.lock"), "").unwrap();
    fs::write(
        directory.join(format!("receipt.json.{}.tmp", "a".repeat(48))),
        "interrupted publication",
    )
    .unwrap();
    prepare_project(root.path(), &project()).unwrap();
    assert!(directory.exists());
    fs::write(directory.join("unknown"), "preserve").unwrap();
    assert!(finish_empty_scope(root.path(), &project(), &attempt("one")).is_err());
    assert_eq!(
        fs::read_to_string(directory.join("unknown")).unwrap(),
        "preserve"
    );
    fs::remove_file(directory.join("unknown")).unwrap();
    finish_empty_scope(root.path(), &project(), &attempt("one")).unwrap();
    finish_empty_scope(root.path(), &project(), &attempt("one")).unwrap();
    assert!(!directory.exists());
}
#[test]
fn receipt_cannot_authorize_changed_owner_or_conflicting_retirement() {
    let root = tempfile::tempdir().unwrap();
    let target = settled(root.path(), "one");
    let mut changed = target.scope().clone();
    changed.runtime_revision += 1;
    resource_owner::prepare(changed.clone()).unwrap();
    assert!(publish_settled(root.path(), &project(), &attempt("one"), vec![target], None).is_err());
    assert!(changed.run_directory.exists());
    resource_owner::stop(&changed.ticket(), CloseMode::Explicit).unwrap();
    let target = resource_owner::settled_run_target(&changed)
        .unwrap()
        .unwrap();
    let store =
        publish_settled(root.path(), &project(), &attempt("one"), vec![target], None).unwrap();
    let receipt = store.verified_snapshot().unwrap().value;
    fs::create_dir(&receipt.targets[0].retired).unwrap();
    assert!(retire_and_remove_targets(&store).is_err());
    assert!(receipt.targets[0].source.exists());
    assert!(store.path().exists());
}

#[test]
fn unknown_receipt_version_or_target_is_preserved_before_effects() {
    let root = tempfile::tempdir().unwrap();
    let target = settled(root.path(), "one");
    let source = target.scope().run_directory.clone();
    let store =
        publish_settled(root.path(), &project(), &attempt("one"), vec![target], None).unwrap();
    let path = store.path().to_owned();
    drop(store);
    let mut envelope: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    envelope["schemaVersion"] = serde_json::json!(2);
    fs::write(&path, envelope.to_string()).unwrap();
    let bytes = fs::read(&path).unwrap();
    assert!(load(root.path(), &project(), &attempt("one")).is_err());
    assert!(prepare_project(root.path(), &project()).is_err());
    assert_eq!(fs::read(&path).unwrap(), bytes);
    envelope["schemaVersion"] = serde_json::json!(1);
    envelope["data"]["targets"][0]["source"] = serde_json::json!(root.path().join("evidence"));
    fs::write(&path, envelope.to_string()).unwrap();
    assert!(load(root.path(), &project(), &attempt("one")).is_err());
    assert!(source.join("captures/original.png").exists());
}
#[test]
fn settlement_publication_cannot_omit_a_registered_owner() {
    let root = tempfile::tempdir().unwrap();
    let target = settled(root.path(), "one");
    assert!(publish_settled(root.path(), &project(), &attempt("one"), vec![], None).is_err());
    assert!(target.scope().run_directory.exists());
    assert!(!receipt_path(root.path(), &project(), &attempt("one")).exists());
}
