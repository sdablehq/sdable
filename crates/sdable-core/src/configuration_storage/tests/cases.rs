#![cfg(test)]
use super::*;
use serde_json::json;
fn fixture() -> (tempfile::TempDir, PathBuf, ConfigurationIdentity) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.sqlite3");
    let db = Connection::open(&path).unwrap();
    initialize_schema(&db).unwrap();
    let identity = ConfigurationIdentity::application("test.settings");
    insert_initial(&db, &identity, &json!({"selected":"first"})).unwrap();
    (dir, path, identity)
}
#[test]
fn stale_edit_and_failed_mutation_leave_committed_row() {
    let (_dir, path, id) = fixture();
    let owner = SqliteConfiguration::<Value>::open(path, id, |_| Ok(())).unwrap();
    let old = owner.snapshot().unwrap();
    let next = owner
        .update(&old.revision, |value| {
            value["selected"] = json!("second");
            Ok(())
        })
        .unwrap();
    assert!(matches!(
        owner.update(&old.revision, |_| Ok(())),
        Err(StorageError::Conflict)
    ));
    assert!(
        owner
            .update(&next.revision, |value| {
                value["selected"] = json!("third");
                Err("rejected".into())
            })
            .is_err()
    );
    assert_eq!(owner.snapshot().unwrap().value, next.value);
}
#[test]
fn owner_scope_and_duplicate_owner_are_enforced_without_legacy_row_checksum_admission() {
    let (_dir, path, id) = fixture();
    let wrong = ConfigurationIdentity::project("test.settings", "another");
    assert!(SqliteConfiguration::<Value>::open(&path, wrong, |_| Ok(())).is_err());
    let owner = SqliteConfiguration::<Value>::open(&path, id.clone(), |_| Ok(())).unwrap();
    assert!(matches!(
        SqliteConfiguration::<Value>::open(&path, id, |_| Ok(())),
        Err(StorageError::Busy)
    ));
    Connection::open(&path)
        .unwrap()
        .execute("UPDATE configuration_values SET checksum='tampered'", [])
        .unwrap();
    assert_eq!(
        owner.verified_snapshot().unwrap().value["selected"],
        "first"
    );
    Connection::open(&path)
        .unwrap()
        .execute("UPDATE configuration_values SET envelope=x'00'", [])
        .unwrap();
    assert!(matches!(
        owner.verified_snapshot().unwrap_err().root_failure(),
        StorageError::Corrupt(_)
    ));
}

#[test]
fn sqlite_failure_retains_corrupt_root_and_native_diagnostics() {
    let (_dir, path, id) = fixture();
    let owner = SqliteConfiguration::<Value>::open(&path, id, |_| Ok(())).unwrap();
    Connection::open(&path)
        .unwrap()
        .execute_batch("DROP TABLE configuration_values")
        .unwrap();
    let error = owner.verified_snapshot().unwrap_err();
    assert!(matches!(error.root_failure(), StorageError::Corrupt(_)));
    let scoped = crate::error::ErrorScope::named("storageMaintenance").source(error);
    assert!(
        scoped.diagnostic_data()["sources"]
            .to_string()
            .contains("no such table: configuration_values")
    );
}
#[test]
fn replaced_database_fences_old_handle() {
    let (_dir, path, id) = fixture();
    let owner = SqliteConfiguration::<Value>::open(&path, id, |_| Ok(())).unwrap();
    let old = owner.snapshot().unwrap();
    let backup = path.with_extension("old");
    if !crate::project_storage::replacement_fixture::displace_open(&path, &backup) {
        // Keep the original identity and writer lease but release SQLite's file handle.
        *owner.state.lock().unwrap() = State::Application(Connection::open_in_memory().unwrap());
        std::fs::rename(&path, &backup).unwrap();
    }
    std::fs::write(&path, b"replacement").unwrap();
    assert!(matches!(
        owner.update(&old.revision, |_| Ok(())),
        Err(StorageError::Fenced)
    ));
}

#[test]
fn owner_backpressure_is_busy_but_project_identity_conflicts_are_fenced() {
    let saturated = project_write_error(crate::error::ErrorInput::source(
        crate::project_storage::WriteAdmissionError::Saturated,
    ));
    assert!(matches!(saturated.root_failure(), StorageError::Busy));

    let replaced = project_write_error(crate::error::ErrorInput::source(
        crate::project_storage::ProjectStorageError::Conflict(
            "Project database identity changed before COMMIT".into(),
        ),
    ));
    assert!(matches!(replaced.root_failure(), StorageError::Fenced));
    for error in [
        crate::project_storage::ProjectStorageError::Conflict(
            "Project database identity changed while its owner was active".into(),
        ),
        crate::project_storage::ProjectStorageError::OwnerMismatch {
            expected: "project:a".into(),
            actual: "project:b".into(),
        },
        crate::project_storage::ProjectStorageError::Unsupported(
            "Project database layout requires explicit maintenance".into(),
        ),
    ] {
        let read = project_owner_error(crate::error::ErrorInput::source(error));
        assert!(matches!(read.root_failure(), StorageError::Fenced));
    }
}

#[test]
fn missing_database_and_missing_row_never_create_defaults() {
    let (dir, path, id) = fixture();
    assert!(SqliteConfiguration::<Value>::open(dir.path().join("absent"), id, |_| Ok(())).is_err());
    assert!(!dir.path().join("absent").exists());
    assert!(
        SqliteConfiguration::<Value>::open(
            path,
            ConfigurationIdentity::application("absent"),
            |_| Ok(())
        )
        .is_err()
    );
}

#[test]
fn sibling_project_databases_have_independent_configuration_owners() {
    let dir = tempfile::tempdir().unwrap();
    let mut owners = Vec::new();
    for project_id in ["project-a", "project-b"] {
        let path = dir.path().join(format!("{project_id}.sqlite3"));
        let identity = ConfigurationIdentity::project("project.runtime", project_id);
        let project = crate::ProjectId::from(project_id.to_owned());
        let repository =
            crate::authority_storage::AuthorityRepository::create_project(&path, &project).unwrap();
        let mut current = read_value(&repository.db, &identity).unwrap();
        let mut runtime = crate::runtime::RuntimeStore::default();
        runtime
            .set_workspace_command(project.clone(), project_id.to_owned())
            .unwrap();
        current.value = serde_json::to_value(runtime).unwrap();
        write_snapshot(&repository.db, &identity, &current).unwrap();
        drop(repository);
        let owner =
            SqliteConfiguration::<Value>::open(&path, identity.clone(), |_| Ok(())).unwrap();
        assert!(matches!(
            SqliteConfiguration::<Value>::open(&path, identity, |_| Ok(())),
            Err(StorageError::Busy)
        ));
        owners.push(owner);
    }
    let first = owners[0].snapshot().unwrap();
    owners[0]
        .update(&first.revision, |value| {
            let mut runtime: crate::runtime::RuntimeStore =
                serde_json::from_value(value.clone()).unwrap();
            runtime
                .set_workspace_command(
                    crate::ProjectId::from("project-a".to_owned()),
                    "changed-a".to_owned(),
                )
                .unwrap();
            *value = serde_json::to_value(runtime).unwrap();
            Ok(())
        })
        .unwrap();
    let first: crate::runtime::RuntimeStore =
        serde_json::from_value(owners[0].snapshot().unwrap().value).unwrap();
    let second: crate::runtime::RuntimeStore =
        serde_json::from_value(owners[1].snapshot().unwrap().value).unwrap();
    assert_eq!(
        first.workspace_command(&crate::ProjectId::from("project-a".to_owned())),
        "changed-a"
    );
    assert_eq!(
        second.workspace_command(&crate::ProjectId::from("project-b".to_owned())),
        "project-b"
    );
}

#[test]
fn project_configuration_reads_share_the_bounded_project_owner_pool() {
    let dir = tempfile::tempdir().unwrap();
    let project = crate::ProjectId::from("project:configuration-pool".to_owned());
    let path = dir.path().join("project.sqlite3");
    let repository =
        crate::authority_storage::AuthorityRepository::create_project(&path, &project).unwrap();
    let identity = ConfigurationIdentity::project("project.runtime", project.as_str());
    let mut current = read_value(&repository.db, &identity).unwrap();
    current.value = serde_json::to_value(crate::runtime::RuntimeStore::default()).unwrap();
    write_snapshot(&repository.db, &identity, &current).unwrap();
    drop(repository);
    let owner = SqliteConfiguration::<Value>::open(&path, identity, |_| Ok(())).unwrap();
    let leases = (0..8)
        .map(|_| {
            crate::authority_storage::read_lease(&path, &project, std::time::Duration::from_secs(2))
                .unwrap()
        })
        .collect::<Vec<_>>();
    assert!(matches!(
        owner.snapshot().unwrap_err().root_failure(),
        StorageError::Busy
    ));
    drop(leases);
    serde_json::from_value::<crate::runtime::RuntimeStore>(owner.snapshot().unwrap().value)
        .unwrap();
}

#[test]
fn versionless_migration_retains_revision_checksum_and_current_cas() {
    let (_dir, path, identity) = fixture();
    let mut db = Connection::open(&path).unwrap();
    let original = read_value(&db, &identity).unwrap();
    let tx = db.transaction().unwrap();
    let mut migrated = original.clone();
    migrated.value["selected"] = json!("migrated");
    write_snapshot(&tx, &identity, &migrated).unwrap();
    tx.commit().unwrap();
    let (bytes, digest): (Vec<u8>, String) = db
        .query_row(
            "SELECT envelope,checksum FROM configuration_values",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(checksum(&bytes), digest);
    let envelope: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        envelope
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>(),
        vec!["data", "kind", "owner", "revision"]
    );
    assert_eq!(
        read_value(&db, &identity).unwrap().revision,
        original.revision
    );
    drop(db);
    let owner = SqliteConfiguration::<Value>::open(&path, identity, |_| Ok(())).unwrap();
    let updated = owner
        .update(&original.revision, |value| {
            value["selected"] = json!("updated");
            Ok(())
        })
        .unwrap();
    assert_ne!(updated.revision, original.revision);
    assert_eq!(owner.snapshot().unwrap().value["selected"], "updated");
    let db = Connection::open(&path).unwrap();
    let (bytes, digest): (Vec<u8>, String) = db
        .query_row(
            "SELECT envelope,checksum FROM configuration_values",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(checksum(&bytes), digest);
}
#[test]
fn current_reader_refuses_historical_envelope_without_modifying_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("historical.sqlite3");
    let db = Connection::open(&path).unwrap();
    initialize_schema(&db).unwrap();
    let old = crate::managed_storage::Identity::application("test.settings", 1);
    historical::insert_initial(&db, &old, &json!({"selected":"old"})).unwrap();
    let before: Vec<u8> = db
        .query_row("SELECT envelope FROM configuration_values", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert!(read_value(&db, &ConfigurationIdentity::application("test.settings")).is_err());
    assert_eq!(
        db.query_row("SELECT envelope FROM configuration_values", [], |r| r
            .get::<_, Vec<u8>>(0))
            .unwrap(),
        before
    );
    assert_eq!(
        historical::read_value(&db, &old).unwrap().value["selected"],
        "old"
    );
}
