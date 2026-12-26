#![cfg(test)]
use super::tests::fixture;
use super::*;

#[test]
fn imported_json_formatting_does_not_block_observation_or_host_cleanup() {
    let root = tempfile::tempdir().unwrap();
    let (registry, _, binding, service) = fixture(root.path());
    execute_with(
        &registry,
        root.path(),
        &binding,
        &service,
        "start",
        json!({}),
        json!([]),
        |request| {
            assert_eq!(request["action"], "start");
            Ok(json!({"state":"ready","endpoint":null}))
        },
    )
    .unwrap();

    let directory = run_directory(root.path(), &binding);
    let frozen = directory.join("service.json");
    let value: Value = serde_json::from_slice(&fs::read(&frozen).unwrap()).unwrap();
    fs::write(&frozen, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    execute_with(
        &registry,
        root.path(),
        &binding,
        &service,
        "query",
        json!({}),
        json!([]),
        |request| {
            assert_eq!(request["action"], "query");
            Ok(json!({"state":"ready","endpoint":null}))
        },
    )
    .unwrap();
    execute_with(
        &registry,
        root.path(),
        &binding,
        &service,
        "stop",
        json!({}),
        json!([]),
        |_| panic!("Host cleanup must not call the Bundle transport"),
    )
    .unwrap();
    assert_eq!(
        crate::resource_owner::inspect(&directory)
            .unwrap()
            .unwrap()
            .phase,
        crate::resource_owner::ResourcePhase::Stopped
    );
    assert!(!directory.join("settled.json").exists());
}

#[test]
fn configuration_change_is_rejected_while_the_registered_resource_is_unsettled() {
    let root = tempfile::tempdir().unwrap();
    let (registry, _, binding, service) = fixture(root.path());
    execute_with(
        &registry,
        root.path(),
        &binding,
        &service,
        "start",
        json!({}),
        json!([]),
        |_| Ok(json!({"state":"ready","endpoint":null})),
    )
    .unwrap();

    let directory = run_directory(root.path(), &binding);
    let frozen_path = directory.join("service.json");
    let original = fs::read(&frozen_path).unwrap();
    let mut edited = service.clone();
    edited.configuration.configuration = json!({"start":"different"});
    let error = execute_with(
        &registry,
        root.path(),
        &binding,
        &edited,
        "start",
        json!({}),
        json!([]),
        |_| panic!("changed configuration must be rejected before Bundle execution"),
    )
    .unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("Frozen Service configuration changed")
    );
    assert_eq!(fs::read(&frozen_path).unwrap(), original);
    assert_eq!(
        crate::resource_owner::inspect(&directory)
            .unwrap()
            .unwrap()
            .phase,
        crate::resource_owner::ResourcePhase::Prepared
    );
}

#[test]
fn stopped_same_generation_rejects_new_configuration_without_replacing_frozen_material() {
    let root = tempfile::tempdir().unwrap();
    let (registry, _, binding, service) = fixture(root.path());
    execute_with(
        &registry,
        root.path(),
        &binding,
        &service,
        "start",
        json!({}),
        json!([]),
        |_| Ok(json!({"state":"ready","endpoint":null})),
    )
    .unwrap();
    execute_with(
        &registry,
        root.path(),
        &binding,
        &service,
        "stop",
        json!({}),
        json!([]),
        |_| panic!("Host cleanup must not call the Bundle transport"),
    )
    .unwrap();

    let directory = run_directory(root.path(), &binding);
    let frozen_path = directory.join("service.json");
    let original = fs::read(&frozen_path).unwrap();
    let mut edited = service.clone();
    edited.configuration.configuration = json!({"start":"different"});
    let error = execute_with(
        &registry,
        root.path(),
        &binding,
        &edited,
        "start",
        json!({}),
        json!([]),
        |_| panic!("stopped generation must not reach Bundle execution"),
    )
    .unwrap_err();
    assert!(error.as_error().to_string().contains("generation"));
    assert_eq!(fs::read(&frozen_path).unwrap(), original);

    let mut next_binding = binding.clone();
    let next_orchestration = root.path().join("tilt/generation-next");
    fs::create_dir_all(&next_orchestration).unwrap();
    next_binding.orchestration_directory = Some(next_orchestration);
    execute_with(
        &registry,
        root.path(),
        &next_binding,
        &edited,
        "start",
        json!({}),
        json!([]),
        |request| {
            assert_eq!(request["action"], "start");
            Ok(json!({"state":"ready","endpoint":null}))
        },
    )
    .unwrap();
    assert_eq!(
        fs::read(&frozen_path).unwrap(),
        serde_json::to_vec(&edited).unwrap()
    );
}

#[test]
fn damaged_owner_keeps_frozen_run_unsettled_until_the_record_is_recovered() {
    let root = tempfile::tempdir().unwrap();
    let (registry, _, binding, service) = fixture(root.path());
    execute_with(
        &registry,
        root.path(),
        &binding,
        &service,
        "start",
        json!({}),
        json!([]),
        |_| Ok(json!({"state":"ready","endpoint":null})),
    )
    .unwrap();

    let directory = run_directory(root.path(), &binding);
    let owner_path = directory.join("resource-owner.json");
    let owner = fs::read(&owner_path).unwrap();
    let frozen = fs::read(directory.join("service.json")).unwrap();
    fs::write(&owner_path, b"{}").unwrap();
    let error = execute_with(
        &registry,
        root.path(),
        &binding,
        &service,
        "stop",
        json!({}),
        json!([]),
        |_| panic!("Host cleanup must not call the Bundle transport"),
    )
    .unwrap_err();
    assert!(!error.as_error().to_string().is_empty());
    assert_eq!(fs::read(&owner_path).unwrap(), b"{}");
    assert_eq!(fs::read(directory.join("service.json")).unwrap(), frozen);
    assert!(!directory.join("settled.json").exists());
    assert!(occupied_bundle_ids(root.path()).is_err());

    fs::write(&owner_path, owner).unwrap();
    execute_with(
        &registry,
        root.path(),
        &binding,
        &service,
        "stop",
        json!({}),
        json!([]),
        |_| panic!("Host cleanup must not call the Bundle transport"),
    )
    .unwrap();
    assert_eq!(
        crate::resource_owner::inspect(&directory)
            .unwrap()
            .unwrap()
            .phase,
        crate::resource_owner::ResourcePhase::Stopped
    );
}

#[test]
fn an_unstarted_run_can_be_removed_without_configuration_validation() {
    let root = tempfile::tempdir().unwrap();
    let (registry, _, binding, mut service) = fixture(root.path());
    service.name.clear();
    let result = execute_with(
        &registry,
        root.path(),
        &binding,
        &service,
        "stop",
        json!({}),
        json!([]),
        |_| panic!("no run was allocated"),
    )
    .unwrap();
    assert_eq!(result["state"], "stopped");
}

#[test]
fn unknown_legacy_owner_is_not_forged_stopped_from_a_receipt() {
    let root = tempfile::tempdir().unwrap();
    let (registry, _, binding, service) = fixture(root.path());
    let directory = run_directory(root.path(), &binding);
    fs::create_dir_all(&directory).unwrap();
    fs::write(
        directory.join("service.json"),
        serde_json::to_vec(&service).unwrap(),
    )
    .unwrap();
    let receipt = br#"{"stopped":true}"#;
    fs::write(directory.join("settled.json"), receipt).unwrap();

    let error = execute_with(
        &registry,
        root.path(),
        &binding,
        &service,
        "stop",
        json!({}),
        json!([]),
        |_| panic!("unknown legacy ownership must not call Bundle cleanup"),
    )
    .unwrap_err();
    // A frozen service without an owner is an invalid run, not an unpublished one.
    // Both cleanup and occupancy must fail closed even with a stale settled receipt.
    let failure = error
        .as_error()
        .downcast_ref::<sdable_core::error::ScopedError>()
        .unwrap();
    assert!(
        failure.technical_detail.contains("no durable owner"),
        "{failure:?}"
    );
    assert!(crate::resource_owner::inspect(&directory).is_err());
    assert!(!directory.join("resource-owner.json").exists());
    assert_eq!(
        fs::read(directory.join("service.json")).unwrap(),
        serde_json::to_vec(&service).unwrap()
    );
    assert_eq!(fs::read(directory.join("settled.json")).unwrap(), receipt);
    assert!(occupied_bundle_ids(root.path()).is_err());
}

#[test]
fn concurrent_bundle_occupancy_queries_do_not_acquire_resource_writer() {
    use sdable_core::managed_storage::WriterLease;
    use std::sync::{Arc, Barrier};
    let root = tempfile::tempdir().unwrap();
    let (registry, _, binding, service) = fixture(root.path());
    execute_with(
        &registry,
        root.path(),
        &binding,
        &service,
        "start",
        json!({}),
        json!([]),
        |_| Ok(json!({"state":"ready","endpoint":null})),
    )
    .unwrap();
    let directory = run_directory(root.path(), &binding);
    let view = crate::resource_owner::inspect(&directory).unwrap().unwrap();
    let ticket = crate::resource_owner::ResourceTicket {
        record_path: directory.join("resource-owner.json"),
        generation: view.generation,
    };
    crate::resource_owner::stop(&ticket, crate::resource_owner::CloseMode::Explicit).unwrap();
    let before = fs::read(&ticket.record_path).unwrap();
    let _writer = WriterLease::try_acquire(&ticket.record_path).unwrap();
    let barrier = Arc::new(Barrier::new(3));
    std::thread::scope(|threads| {
        let readers: Vec<_> = (0..2)
            .map(|_| {
                let barrier = barrier.clone();
                let root = root.path();
                threads.spawn(move || {
                    barrier.wait();
                    occupied_bundle_ids(root)
                })
            })
            .collect();
        barrier.wait();
        for reader in readers {
            assert!(reader.join().unwrap().unwrap().is_empty());
        }
    });
    assert_eq!(fs::read(&ticket.record_path).unwrap(), before);
}
