#![cfg(test)]
use super::*;

fn recorded(root: &Path, pid: Option<u32>) -> (RunSpec, Store) {
    let mut spec = super::super::tests::fixture(root, "ownership");
    let path = owner_path(&spec.runtime_root, &spec.bindings[0]);
    spec.directory = path.parent().unwrap().join("generation");
    fs::create_dir_all(&spec.directory).unwrap();
    launch::freeze(&spec, Path::new("/fixture-worker")).unwrap();
    let store = claim(&spec, &path).unwrap();
    prepare(&store, &spec).unwrap();
    if let Some(pid) = pid {
        record_pid(
            &store,
            pid,
            #[cfg(windows)]
            "unverified-test-job".into(),
        )
        .unwrap();
    }
    (spec, store)
}
#[cfg(unix)]
#[test]
fn process_identity_pins_c_locale_and_keeps_command_offset() {
    let command = process_identity_command(std::process::id());
    assert!(
        command.get_envs().any(|(key, value)| {
            key == std::ffi::OsStr::new("LC_ALL") && value == Some(std::ffi::OsStr::new("C"))
        }),
        "Tilt process identity must not follow the user's locale"
    );
    let observed = process_identity(std::process::id()).unwrap().unwrap();
    assert!(observed.split_whitespace().count() >= 8);
}

#[cfg(unix)]
#[test]
fn live_unrelated_process_is_never_signalled_and_receipt_survives() {
    let root = tempfile::tempdir().unwrap();
    let (spec, store) = recorded(root.path(), Some(std::process::id()));
    let before = fs::read(store.path()).unwrap();
    assert!(
        recover(&spec, &store)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("recovery refused")
    );
    assert_eq!(before, fs::read(store.path()).unwrap());
    assert!(process_identity(std::process::id()).unwrap().is_some());
}
#[cfg(unix)]
#[test]
fn dead_owner_cleanup_is_idempotent_and_scope_mismatch_fails_closed() {
    let root = tempfile::tempdir().unwrap();
    let (mut spec, store) = recorded(root.path(), Some(i32::MAX as u32));
    spec.bindings[0].worktree_path = root.path().join("other");
    assert!(
        recover(&spec, &store)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("workspace")
    );
    assert!(recorded_state(&store));
    spec.bindings[0].worktree_path = root.path().join("ownership");
    recover(&spec, &store).unwrap();
    assert!(!recorded_state(&store));
    recover(&spec, &store).unwrap();
}
fn recorded_state(store: &Store) -> bool {
    super::recorded(store.path())
}
#[test]
fn unconfirmed_native_cleanup_retains_receipt_until_verified_retry() {
    let root = tempfile::tempdir().unwrap();
    let (spec, store) = recorded(root.path(), Some(i32::MAX as u32));
    let directory = crate::service_bundle::run_directory(&spec.runtime_root, &spec.bindings[0]);
    fs::create_dir_all(&directory).unwrap();
    fs::write(
        directory.join("service.json"),
        serde_json::to_vec(&spec.services[0]).unwrap(),
    )
    .unwrap();
    assert!(recover(&spec, &store).is_err());
    assert!(recorded_state(&store));
    assert!(directory.join("service.json").exists());
    fs::remove_file(directory.join("service.json")).unwrap();
    recover(&spec, &store).unwrap();
    assert!(!recorded_state(&store));
}
#[test]
fn prepared_launch_recovers_without_replay_and_lease_survives_stopped_tombstone() {
    let root = tempfile::tempdir().unwrap();
    let (spec, store) = recorded(root.path(), None);
    let path = store.path().to_owned();
    assert!(
        open(&path, &spec.runtime_root).is_err(),
        "another Host cannot recover this owner"
    );
    recover(&spec, &store).unwrap();
    assert!(!recorded_state(&store));
    assert!(
        open(&path, &spec.runtime_root).is_err(),
        "stopped receipt still belongs to this owner"
    );
    drop(store);
    let reopened = claim(&spec, &path).unwrap();
    assert!(!recorded_state(&reopened));
    prepare(&reopened, &spec).unwrap();
    assert!(recorded_state(&reopened));
}
#[test]
fn raw_legacy_and_future_receipts_require_maintenance_without_rewriting() {
    let root = tempfile::tempdir().unwrap();
    let (spec, store) = recorded(root.path(), None);
    let path = store.path().to_owned();
    let current = fs::read(&path).unwrap();
    drop(store);
    for content in [
        serde_json::json!({"pid":2147483647u32,"tiltfile":spec.directory.join("Tiltfile"),"attemptId":spec.bindings[0].attempt_id}),
        {
            let mut future: serde_json::Value = serde_json::from_slice(&current).unwrap();
            future["schemaVersion"] = serde_json::json!(99);
            future
        },
    ] {
        fs::write(&path, serde_json::to_vec(&content).unwrap()).unwrap();
        let before = fs::read(&path).unwrap();
        assert!(claim(&spec, &path).is_err());
        assert_eq!(before, fs::read(&path).unwrap());
    }
}

#[test]
fn pending_upgrade_blocks_tilt_claim_inside_owner_lease_until_completed() {
    let root = tempfile::tempdir().unwrap();
    let (spec, owner) = recorded(root.path(), None);
    let path = owner.path().to_owned();
    let before = fs::read(&path).unwrap();
    drop(owner);
    let plan_id = "a".repeat(64);
    let receipt_dir = spec.runtime_root.join("storage-upgrades").join(&plan_id);
    fs::create_dir_all(&receipt_dir).unwrap();
    let relative = path
        .strip_prefix(&spec.runtime_root)
        .unwrap()
        .to_str()
        .unwrap();
    let scope = path
        .parent()
        .unwrap()
        .file_name()
        .unwrap()
        .to_str()
        .unwrap();
    let receipt = serde_json::json!({
        "schemaVersion": 1, "planId": plan_id, "status": "pending",
        "entries": [{
            "relativePath": relative, "instanceKey": scope, "kind": "tilt-owner", "action": "upgrade",
            "sourceDigest": "b".repeat(64), "backupName": format!("{}.legacy.json", "c".repeat(64)),
            "candidateDigest": "d".repeat(64), "candidateBase64": ""
        }],
        "steps": [{"relativePath": relative, "kind": "tilt-owner", "step": {
            "id": "tilt-owner:unversioned->1", "from": "unversioned", "to": 1,
            "checksum": "05f772f638072efda6c8dbe651e177bddd80f8c6da79fd1b10e18846221920bc"
        }}]
    });
    let receipt_path = receipt_dir.join("receipt.json");
    fs::write(&receipt_path, serde_json::to_vec(&receipt).unwrap()).unwrap();
    assert!(
        claim(&spec, &path)
            .err()
            .unwrap()
            .as_error()
            .to_string()
            .contains("upgrade is pending")
    );
    assert_eq!(fs::read(&path).unwrap(), before);

    let mut unknown = receipt.clone();
    unknown["steps"][0]["step"]["id"] = serde_json::json!("");
    fs::write(&receipt_path, serde_json::to_vec(&unknown).unwrap()).unwrap();
    assert!(
        claim(&spec, &path)
            .err()
            .unwrap()
            .as_error()
            .to_string()
            .contains("Unknown Preview storage upgrade receipt")
    );
    assert_eq!(fs::read(&path).unwrap(), before);

    let mut invalid_path = receipt.clone();
    invalid_path["entries"][0]["relativePath"] = serde_json::json!("tilt/../owner.json");
    invalid_path["steps"][0]["relativePath"] = serde_json::json!("tilt/../owner.json");
    fs::write(&receipt_path, serde_json::to_vec(&invalid_path).unwrap()).unwrap();
    assert!(
        claim(&spec, &path)
            .err()
            .unwrap()
            .as_error()
            .to_string()
            .contains("Unknown Preview storage upgrade receipt")
    );
    assert_eq!(fs::read(&path).unwrap(), before);

    let mut duplicate = receipt.clone();
    duplicate["entries"]
        .as_array_mut()
        .unwrap()
        .push(receipt["entries"][0].clone());
    duplicate["steps"]
        .as_array_mut()
        .unwrap()
        .push(receipt["steps"][0].clone());
    fs::write(&receipt_path, serde_json::to_vec(&duplicate).unwrap()).unwrap();
    assert!(
        claim(&spec, &path)
            .err()
            .unwrap()
            .as_error()
            .to_string()
            .contains("Unknown Preview storage upgrade receipt")
    );
    assert_eq!(fs::read(&path).unwrap(), before);

    fs::write(&receipt_path, b"{bad").unwrap();
    let malformed = claim(&spec, &path).err().unwrap();
    assert!(
        malformed
            .as_error()
            .to_string()
            .contains("Unknown Preview storage upgrade receipt")
    );
    assert!(malformed.find_source::<serde_json::Error>().is_some());
    assert!(matches!(
        malformed
            .find_source::<StorageError>()
            .unwrap()
            .root_failure(),
        StorageError::Validation(_)
    ));
    assert_eq!(fs::read(&path).unwrap(), before);

    let mut completed = receipt;
    completed["status"] = serde_json::json!("completed");
    fs::write(&receipt_path, serde_json::to_vec(&completed).unwrap()).unwrap();
    let reopened = claim(&spec, &path).unwrap();
    assert!(!recorded_state(&reopened));
}

#[test]
fn malformed_owner_preserves_serde_cause_and_reopens_only_after_repair() {
    let root = tempfile::tempdir().unwrap();
    let (spec, owner) = recorded(root.path(), None);
    let path = owner.path().to_owned();
    let original = fs::read(&path).unwrap();
    drop(owner);
    fs::write(&path, b"{bad").unwrap();
    let failure = claim(&spec, &path).err().unwrap();
    assert!(failure.find_source::<serde_json::Error>().is_some());
    assert!(matches!(
        failure
            .find_source::<StorageError>()
            .unwrap()
            .root_failure(),
        StorageError::Corrupt(_)
    ));
    assert_eq!(fs::read(&path).unwrap(), b"{bad");
    fs::write(&path, original).unwrap();
    let reopened = claim(&spec, &path).unwrap();
    assert!(!recorded_state(&reopened));
}

#[test]
fn future_non_tilt_step_does_not_block_independent_tilt_owner() {
    let root = tempfile::tempdir().unwrap();
    let (spec, owner) = recorded(root.path(), None);
    let path = owner.path().to_owned();
    drop(owner);
    let plan_id = "a".repeat(64);
    let receipt_dir = spec.runtime_root.join("storage-upgrades").join(&plan_id);
    fs::create_dir_all(&receipt_dir).unwrap();
    let receipt = serde_json::json!({
        "schemaVersion": 1, "planId": plan_id, "status": "pending",
        "entries": [{
            "relativePath": "future/record.json", "instanceKey": "future", "kind": "runtime.future-record",
            "action": "upgrade", "sourceDigest": "b".repeat(64),
            "backupName": format!("{}.legacy.json", "c".repeat(64)),
            "candidateDigest": "d".repeat(64), "candidateBase64": ""
        }],
        "steps": [{"relativePath": "future/record.json", "kind": "runtime.future-record", "step": {
            "id": "future:2->3", "from": 2, "to": 3, "checksum": "e".repeat(64)
        }}]
    });
    fs::write(
        receipt_dir.join("receipt.json"),
        serde_json::to_vec(&receipt).unwrap(),
    )
    .unwrap();
    let reopened = claim(&spec, &path).unwrap();
    assert!(!recorded_state(&reopened));
}

#[test]
fn current_tilt_owner_retains_entire_run_after_service_settles() {
    let root = tempfile::tempdir().unwrap();
    let (spec, owner) = recorded(root.path(), None);
    let service_run = crate::service_bundle::run_directory(&spec.runtime_root, &spec.bindings[0]);
    fs::create_dir_all(&service_run).unwrap();
    let mut binding = spec.bindings[0].clone();
    binding.orchestration_directory = Some(spec.directory.clone());
    let ticket = crate::resource_owner::prepare(crate::service_bundle::resource_scope(
        &spec.runtime_root,
        &binding,
    ))
    .unwrap();
    fs::write(
        service_run.join("service.json"),
        serde_json::to_vec(&spec.services[0]).unwrap(),
    )
    .unwrap();
    assert!(
        crate::resource_owner::stop(&ticket, crate::resource_owner::CloseMode::Normal).unwrap()
    );
    assert!(crate::resource_owner::run_settled(&service_run).unwrap());
    assert!(
        crate::service_bundle::occupied_bundle_ids(&spec.runtime_root)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        occupied_bundle_ids(&spec.runtime_root).unwrap(),
        BTreeSet::from(["web".to_string()])
    );
    assert_eq!(
        occupied_component_ids(&spec.runtime_root).unwrap(),
        BTreeSet::from(["tilt".to_string(), "web".to_string()])
    );
    stopped(&owner).unwrap();
    assert!(occupied_bundle_ids(&spec.runtime_root).unwrap().is_empty());
    assert!(
        occupied_component_ids(&spec.runtime_root)
            .unwrap()
            .is_empty()
    );
}
