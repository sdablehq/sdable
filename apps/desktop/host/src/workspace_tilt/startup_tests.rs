#![cfg(test)]
use super::*;
use sdable_core::runtime::{ServiceFailureKind, ServiceRuntimeState};

#[test]
fn first_start_and_failed_process_retry_allocate_valid_owner_generations() {
    let root = tempfile::tempdir().unwrap();
    let mut spec = tests::fixture(root.path(), "fresh-owner-retry");
    assert!(spec.directory.as_os_str().is_empty());
    spec.tilt_binary = PathBuf::from("/usr/bin/false");
    let attempt = key(&spec.bindings[0]);
    let path = ownership::owner_path(&spec.runtime_root, &spec.bindings[0]);
    let mut generations = Vec::new();

    for _ in 0..2 {
        let bindings = start_with_executable(spec.clone(), Path::new("/unused-worker"))
            .expect("an unallocated directory must not invalidate the first owner");
        let mut session = SESSIONS.lock().unwrap().remove(&attempt).unwrap();
        let directory = session.directory.clone();
        let pid = session.child.id();
        let owner_before = session.owner.verified_snapshot();
        let cleanup = stop_engine(&mut session);
        cleanup.unwrap();
        let owner_after = session.owner.verified_snapshot().unwrap();
        drop(session);

        let owner_before = serde_json::to_value(owner_before.unwrap().value).unwrap();
        let owner_after = serde_json::to_value(owner_after.value).unwrap();
        let run_bytes = fs::read(directory.join("run.json")).unwrap();
        let frozen: RunSpec = serde_json::from_slice(&run_bytes).unwrap();
        assert!(directory.is_absolute());
        assert_eq!(directory.parent(), path.parent());
        assert_eq!(frozen.directory, directory);
        assert_eq!(
            owner_before["tiltfile"],
            serde_json::json!(directory.join("Tiltfile"))
        );
        assert_eq!(owner_before["attemptId"], serde_json::json!(attempt));
        assert_eq!(owner_before["phase"], "spawned");
        assert_eq!(owner_before["pid"], pid);
        assert_eq!(owner_after["phase"], "stopped");
        assert!(owner_after["pid"].is_null());
        assert!(!ownership::has_recorded_owner(
            &spec.bindings[0],
            &spec.runtime_root
        ));
        assert_eq!(bindings[0].state, ServiceRuntimeState::Failed);
        assert_eq!(
            bindings[0].failure_kind,
            Some(ServiceFailureKind::OrchestratorFailed)
        );
        assert_eq!(
            bindings[0].orchestration_directory.as_ref(),
            Some(&directory)
        );
        assert_eq!(
            frozen.bindings[0].orchestration_directory.as_ref(),
            Some(&directory)
        );
        let tiltfile = fs::read_to_string(directory.join("Tiltfile")).unwrap();
        assert!(tiltfile.contains(directory.join("run.json").to_str().unwrap()));
        generations.push((directory, run_bytes));
    }

    assert_ne!(generations[0].0, generations[1].0);
    assert_eq!(
        fs::read(generations[0].0.join("run.json")).unwrap(),
        generations[0].1,
        "retry must preserve the previous generation's frozen material"
    );
}
