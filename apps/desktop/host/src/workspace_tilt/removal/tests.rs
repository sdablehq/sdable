#![cfg(test)]
use super::*;

#[test]
fn tilt_target_requires_stopped_owner_and_covers_all_generations() {
    let root = tempfile::tempdir().unwrap();
    let mut spec = super::super::tests::fixture(root.path(), "removal-target");
    let binding = spec.bindings[0].clone();
    let path = ownership::owner_path(&spec.runtime_root, &binding);
    spec.directory = path.parent().unwrap().join("current");
    fs::create_dir_all(&spec.directory).unwrap();
    fs::create_dir_all(path.parent().unwrap().join("old")).unwrap();
    launch::freeze(&spec, Path::new("/fixture-worker")).unwrap();
    let owner = ownership::claim(&spec, &path).unwrap();
    ownership::prepare(&owner, &spec).unwrap();
    drop(owner);
    assert!(
        settled_attempt_target(&spec.runtime_root, &binding.project_id, &binding.attempt_id)
            .is_err()
    );
    let owner = ownership::open(&path, &spec.runtime_root).unwrap();
    ownership::stopped(&owner).unwrap();
    drop(owner);
    let target =
        settled_attempt_target(&spec.runtime_root, &binding.project_id, &binding.attempt_id)
            .unwrap()
            .unwrap();
    assert_eq!(target.directory(&spec.runtime_root), path.parent().unwrap());
    assert!(target.directory(&spec.runtime_root).join("old").exists());
}
#[test]
fn tilt_missing_owner_never_authorizes_an_existing_scope() {
    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("project".to_string());
    let attempt = AttemptId::from("attempt".to_string());
    assert!(
        settled_attempt_target(root.path(), &project, &attempt)
            .unwrap()
            .is_none()
    );
    let directory = root
        .path()
        .join("tilt")
        .join(attempt_scope(&project, &attempt));
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("Tiltfile"), "unknown").unwrap();
    assert!(settled_attempt_target(root.path(), &project, &attempt).is_err());
    assert!(directory.join("Tiltfile").exists());
}
