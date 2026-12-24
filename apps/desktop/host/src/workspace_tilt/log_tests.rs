#![cfg(test)]
use super::*;

fn retained(root: &Path, generation: &str) -> AttemptServiceBinding {
    let mut binding = crate::preview_provider::tests::binding(root, "retained-tilt");
    let directory = root
        .join("tilt")
        .join(attempt_scope(&binding.project_id, &binding.attempt_id))
        .join(generation);
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("tilt.log"), generation).unwrap();
    fs::write(directory.join("tilt-error.log"), "stderr").unwrap();
    binding.orchestration_directory = Some(directory);
    binding.state = sdable_core::runtime::ServiceRuntimeState::Stopped;
    binding
}

#[test]
fn retained_generations_read_without_session_and_cursors_do_not_cross_generations() {
    let root = tempfile::tempdir().unwrap();
    let old = retained(root.path(), "old");
    let old_logs = logs(root.path(), &old, &BTreeMap::new());
    assert_eq!(old_logs[0].content, "old");
    let next = retained(root.path(), "next");
    let cursors = old_logs
        .into_iter()
        .filter_map(|batch| batch.cursor.map(|cursor| (batch.source, cursor)))
        .collect();
    let next_logs = logs(root.path(), &next, &cursors);
    assert_eq!(next_logs[0].content, "next");
    assert!(next_logs[0].discontinuity);
    assert_eq!(logs(root.path(), &old, &BTreeMap::new())[0].content, "old");
}

#[test]
fn scope_mismatch_deleted_material_and_io_failure_remain_errors() {
    let root = tempfile::tempdir().unwrap();
    let binding = retained(root.path(), "retained");
    let mut wrong = binding.clone();
    wrong.project_id = sdable_core::ProjectId::from("other".to_string());
    assert!(
        logs(root.path(), &wrong, &BTreeMap::new())[0]
            .error
            .is_some()
    );
    let directory = binding.orchestration_directory.as_ref().unwrap();
    fs::remove_file(directory.join("tilt.log")).unwrap();
    assert!(
        logs(root.path(), &binding, &BTreeMap::new())[0]
            .error
            .is_some()
    );
    fs::create_dir(directory.join("tilt.log")).unwrap();
    assert!(
        logs(root.path(), &binding, &BTreeMap::new())[0]
            .error
            .is_some()
    );
    fs::remove_dir_all(directory).unwrap();
    assert!(
        logs(root.path(), &binding, &BTreeMap::new())[0]
            .error
            .is_some()
    );
}

#[test]
fn substituted_generation_cannot_read_external_material() {
    let root = tempfile::tempdir().unwrap();
    let external = tempfile::tempdir().unwrap();
    let binding = retained(root.path(), "linked");
    let directory = binding.orchestration_directory.as_ref().unwrap();
    fs::remove_dir_all(directory).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(external.path(), directory).unwrap();
    #[cfg(windows)]
    assert!(
        std::process::Command::new("cmd.exe")
            .args(["/D", "/C", "mklink", "/J"])
            .arg(directory)
            .arg(external.path())
            .status()
            .unwrap()
            .success()
    );
    fs::write(external.path().join("tilt.log"), "external").unwrap();
    let batches = logs(root.path(), &binding, &BTreeMap::new());
    assert!(batches[0].content.is_empty());
    assert!(batches[0].error.is_some());
}

#[test]
fn retained_binding_does_not_borrow_a_successor_live_session() {
    let root = tempfile::tempdir().unwrap();
    let mut spec = tests::fixture(root.path(), "log-successor-session");
    spec.tilt_binary = PathBuf::from("/usr/bin/false");
    let attempt = key(&spec.bindings[0]);
    let old = start_with_executable(spec.clone(), Path::new("/unused-worker"))
        .unwrap()
        .remove(0);
    let mut old_session = SESSIONS.lock().unwrap().remove(&attempt).unwrap();
    stop_engine(&mut old_session).unwrap();
    drop(old_session);
    let old_directory = old.orchestration_directory.as_ref().unwrap();
    fs::write(old_directory.join("tilt.log"), "original generation").unwrap();
    let next = start_with_executable(spec.clone(), Path::new("/unused-worker"))
        .unwrap()
        .remove(0);
    let old_logs = logs(&spec.runtime_root, &old, &BTreeMap::new());
    let mut next_session = SESSIONS.lock().unwrap().remove(&attempt).unwrap();
    stop_engine(&mut next_session).unwrap();
    assert_ne!(old.orchestration_directory, next.orchestration_directory);
    assert_eq!(old_logs[0].content, "original generation");
    assert!(old_logs[0].error.is_none());
}
