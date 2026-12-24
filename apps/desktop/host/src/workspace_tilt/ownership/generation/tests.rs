#![cfg(test)]
use super::*;

#[test]
fn generation_pointer_reads_unallocated_first_claim_and_changes_only_on_prepare() {
    let root = tempfile::tempdir().unwrap();
    let mut spec = crate::workspace_tilt::tests::fixture(root.path(), "generation-pointer");
    let binding = spec.bindings[0].clone();
    let path = owner_path(&spec.runtime_root, &binding);
    assert_eq!(
        recorded_generation(&spec.runtime_root, &binding.project_id, &binding.attempt_id).unwrap(),
        None
    );
    spec.directory = path.parent().unwrap().join("first");
    let owner = claim(&spec, &path).unwrap();
    assert!(!spec.directory.exists());
    assert_eq!(
        recorded_generation(&spec.runtime_root, &binding.project_id, &binding.attempt_id).unwrap(),
        Some(spec.directory.clone())
    );
    spec.directory = path.parent().unwrap().join("second");
    fs::create_dir_all(&spec.directory).unwrap();
    for binding in &mut spec.bindings {
        binding.orchestration_directory = Some(spec.directory.clone());
    }
    launch::freeze(&spec, Path::new("/fixture-worker")).unwrap();
    assert_eq!(
        recorded_generation(&spec.runtime_root, &binding.project_id, &binding.attempt_id).unwrap(),
        Some(path.parent().unwrap().join("first"))
    );
    prepare(&owner, &spec).unwrap();
    assert_eq!(
        recorded_generation(&spec.runtime_root, &binding.project_id, &binding.attempt_id).unwrap(),
        Some(spec.directory.clone())
    );
}

#[test]
fn unknown_or_wrong_scope_generation_is_not_absence_and_preserves_owner() {
    let root = tempfile::tempdir().unwrap();
    let mut spec = crate::workspace_tilt::tests::fixture(root.path(), "generation-invalid");
    let binding = spec.bindings[0].clone();
    let path = owner_path(&spec.runtime_root, &binding);
    spec.directory = path.parent().unwrap().join("generation");
    let owner = claim(&spec, &path).unwrap();
    let snapshot = owner.verified_snapshot().unwrap();
    owner
        .update(&snapshot.revision, |record| {
            record.tiltfile = root.path().join("other-generation/Tiltfile");
            Ok(())
        })
        .unwrap();
    let bytes = fs::read(&path).unwrap();
    assert!(
        recorded_generation(&spec.runtime_root, &binding.project_id, &binding.attempt_id).is_err()
    );
    assert_eq!(fs::read(&path).unwrap(), bytes);
    drop(owner);
    fs::write(&path, b"{partial owner").unwrap();
    assert!(
        recorded_generation(&spec.runtime_root, &binding.project_id, &binding.attempt_id).is_err()
    );
    assert_eq!(fs::read(&path).unwrap(), b"{partial owner");
}

#[test]
fn active_generation_is_false_for_a_settled_stopped_owner() {
    let root = tempfile::tempdir().unwrap();
    let mut spec = crate::workspace_tilt::tests::fixture(root.path(), "active-generation");
    let binding = spec.bindings[0].clone();
    let path = owner_path(&spec.runtime_root, &binding);
    assert!(
        !active_generation(&spec.runtime_root, &binding.project_id, &binding.attempt_id).unwrap()
    );
    spec.directory = path.parent().unwrap().join("generation");
    fs::create_dir_all(&spec.directory).unwrap();
    let owner = claim(&spec, &path).unwrap();
    assert!(
        !active_generation(&spec.runtime_root, &binding.project_id, &binding.attempt_id).unwrap()
    );
    prepare(&owner, &spec).unwrap();
    assert!(
        active_generation(&spec.runtime_root, &binding.project_id, &binding.attempt_id).unwrap()
    );
    super::super::record_pid(
        &owner,
        4242,
        #[cfg(windows)]
        "unverified-test-job".into(),
    )
    .unwrap();
    assert!(
        active_generation(&spec.runtime_root, &binding.project_id, &binding.attempt_id).unwrap()
    );
    super::super::stopped(&owner).unwrap();
    assert!(
        !active_generation(&spec.runtime_root, &binding.project_id, &binding.attempt_id).unwrap()
    );
}
