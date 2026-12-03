#![cfg(test)]
use super::*;

fn prepared(root: &Path, label: &str) -> (RunSpec, ownership::Store) {
    let mut spec = crate::workspace_tilt::tests::fixture(root, label);
    let path = ownership::owner_path(&spec.runtime_root, &spec.bindings[0]);
    spec.directory = path.parent().unwrap().join("close-generation");
    fs::create_dir_all(&spec.directory).unwrap();
    for binding in &mut spec.bindings {
        binding.orchestration_directory = Some(spec.directory.clone());
    }
    launch::freeze(&spec, Path::new("/fixture-worker")).unwrap();
    let store = ownership::claim(&spec, &path).unwrap();
    ownership::prepare(&store, &spec).unwrap();
    (spec, store)
}

#[test]
fn bindingless_attempt_closes_real_prepared_owner_and_retries_stopped() {
    let root = tempfile::tempdir().unwrap();
    let (spec, owner) = prepared(root.path(), "bindingless-close");
    let binding = &spec.bindings[0];
    drop(owner);
    assert!(
        close_attempt(
            &spec.runtime_root,
            &binding.project_id,
            &binding.attempt_id,
            CloseMode::Explicit
        )
        .unwrap()
    );
    assert!(
        settled_attempt_target(&spec.runtime_root, &binding.project_id, &binding.attempt_id)
            .unwrap()
            .is_some()
    );
    assert!(
        close_attempt(
            &spec.runtime_root,
            &binding.project_id,
            &binding.attempt_id,
            CloseMode::Explicit
        )
        .unwrap()
    );
    assert!(spec.directory.join("run.json").exists());
}

#[test]
fn bindingless_close_refuses_busy_or_mismatched_frozen_generation() {
    let root = tempfile::tempdir().unwrap();
    let (mut spec, owner) = prepared(root.path(), "close-mismatch");
    let binding = spec.bindings[0].clone();
    assert!(
        close_attempt(
            &spec.runtime_root,
            &binding.project_id,
            &binding.attempt_id,
            CloseMode::Explicit
        )
        .is_err()
    );
    drop(owner);
    spec.bindings[0].attempt_id = AttemptId::from("other-attempt".to_string());
    fs::write(
        spec.directory.join("run.json"),
        serde_json::to_vec(&spec).unwrap(),
    )
    .unwrap();
    assert!(
        close_attempt(
            &spec.runtime_root,
            &binding.project_id,
            &binding.attempt_id,
            CloseMode::Explicit
        )
        .is_err()
    );
    let owner = ownership::open(
        &ownership::owner_path(&spec.runtime_root, &binding),
        &spec.runtime_root,
    )
    .unwrap();
    assert!(owner.verified_snapshot().unwrap().value.phase == ownership::Phase::Prepared);
}

#[cfg(unix)]
#[test]
fn live_close_keeps_primary_and_closes_remaining_generation_after_service_failure() {
    use std::{io::Read, os::unix::process::CommandExt};
    let root = tempfile::tempdir().unwrap();
    let (mut spec, owner) = prepared(root.path(), "close-service-failures");
    let mut second = spec.bindings[0].clone();
    second.service_id = sdable_core::runtime::ServiceId::parse("second").unwrap();
    spec.bindings.push(second);
    spec.tilt_binary = root.path().join("missing-tilt");
    fs::write(
        spec.directory.join("run.json"),
        serde_json::to_vec(&spec).unwrap(),
    )
    .unwrap();
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            "trap 'exit 0' INT; printf ready; while :; do sleep 1; done",
        ])
        .process_group(0)
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command.spawn().unwrap();
    let mut ready = [0; 5];
    child.stdout.take().unwrap().read_exact(&mut ready).unwrap();
    ownership::record_pid(&owner, child.id()).unwrap();
    let binding = &spec.bindings[0];
    SESSIONS.lock().unwrap().insert(
        binding.attempt_id.as_str().to_owned(),
        Session {
            tilt_binary: spec.tilt_binary.clone(),
            child,
            port: 1,
            directory: spec.directory.clone(),
            resources: vec!["web".into(), "second".into()],
            peak_rss: 0,
            peak_generation: None,
            started_at: Instant::now(),
            readers: Vec::new(),
            owner,
        },
    );
    let failed = close_attempt(
        &spec.runtime_root,
        &binding.project_id,
        &binding.attempt_id,
        CloseMode::Explicit,
    );
    let exited = SESSIONS
        .lock()
        .unwrap()
        .get_mut(binding.attempt_id.as_str())
        .unwrap()
        .child
        .try_wait()
        .unwrap()
        .is_some();
    let retry = close_attempt(
        &spec.runtime_root,
        &binding.project_id,
        &binding.attempt_id,
        CloseMode::Force,
    );
    let error = ErrorScope::named("previewResourceManagementFailed").capture(failed.unwrap_err());
    assert!(exited);
    assert_eq!(
        error.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(retry.unwrap());
    assert!(
        settled_attempt_target(&spec.runtime_root, &binding.project_id, &binding.attempt_id)
            .unwrap()
            .is_some()
    );
}

#[test]
fn unpublished_first_claim_tail_removes_only_producer_staging_without_owner() {
    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("project".to_string());
    let attempt = AttemptId::from("unpublished-tilt".to_string());
    let directory = root
        .path()
        .join("tilt")
        .join(attempt_scope(&project, &attempt));
    fs::create_dir_all(&directory).unwrap();
    fs::write(
        directory.join(format!("owner.json.{}.tmp", "a".repeat(48))),
        b"partial owner",
    )
    .unwrap();
    fs::write(directory.join("owner.json.lock"), b"").unwrap();
    assert!(close_attempt(root.path(), &project, &attempt, CloseMode::Explicit).unwrap());
    assert!(!directory.exists());
    assert!(
        settled_attempt_target(root.path(), &project, &attempt)
            .unwrap()
            .is_none()
    );
    assert!(close_attempt(root.path(), &project, &attempt, CloseMode::Explicit).unwrap());
}

#[test]
fn unpublished_tilt_tail_refuses_busy_and_unknown_generation_before_removing() {
    use sdable_core::managed_storage::WriterLease;
    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("project".to_string());
    let attempt = AttemptId::from("unknown-tilt".to_string());
    let directory = root
        .path()
        .join("tilt")
        .join(attempt_scope(&project, &attempt));
    let lease = WriterLease::try_acquire(&directory.join("owner.json")).unwrap();
    let staging = directory.join(format!("owner.json.{}.tmp", "b".repeat(48)));
    fs::write(&staging, b"partial owner").unwrap();
    assert!(close_attempt(root.path(), &project, &attempt, CloseMode::Explicit).is_err());
    assert!(staging.exists());
    drop(lease);
    fs::create_dir_all(directory.join("unknown-generation")).unwrap();
    assert!(close_attempt(root.path(), &project, &attempt, CloseMode::Explicit).is_err());
    assert!(staging.exists());
    assert!(directory.join("unknown-generation").exists());
    assert!(!directory.join("owner.json").exists());
}
