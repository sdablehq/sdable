#![cfg(test)]

use sdable_core::{
    GitStatus, Project, ProjectId,
    managed_storage::{PublicationMode, StorageError, WriterLease, publish_bytes},
    project_storage::{
        PreparedProjectData, ProjectDatabase, ProjectRemovalStore, RemovalPhase,
        initialize_removal_schema,
    },
    storage_compatibility::preflight_storage_space,
};
use std::fs;

#[test]
fn publication_syncs_or_leaves_the_target_untouched() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("settings.json");
    let lease = WriterLease::try_acquire(&path).unwrap();
    let sync = native_filesystem::prepare_directory_sync(root.path());
    let create = publish_bytes(&lease, &path, b"first", PublicationMode::CreateNew);
    if let Err(error) = sync {
        assert!(cfg!(windows), "missing directory sync: {error}");
        assert!(
            std::env::var_os("SDABLE_REQUIRE_NATIVE_SYNC").is_none(),
            "Native acceptance requires successful directory sync: {error}"
        );
        eprintln!("Checking safe rejection on this filesystem: {error}");
        assert!(matches!(
            create.unwrap_err().root_failure(),
            StorageError::KnownUncommitted(_)
        ));
        assert!(!path.try_exists().unwrap());
        fs::write(&path, b"old").unwrap();
        let update = publish_bytes(&lease, &path, b"second", PublicationMode::Replace);
        assert!(matches!(
            update.unwrap_err().root_failure(),
            StorageError::KnownUncommitted(_)
        ));
        assert_eq!(fs::read(&path).unwrap(), b"old");
    } else {
        create.unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"first");
        publish_bytes(&lease, &path, b"second", PublicationMode::Replace).unwrap();
        drop(lease);
        assert_eq!(fs::read(&path).unwrap(), b"second");
    }
}

#[test]
fn removal_checks_sync_before_admission_and_recovers_after_restart() {
    let root = tempfile::tempdir().unwrap();
    let management_path = root.path().join("管理 项目");
    fs::create_dir(&management_path).unwrap();
    let project = Project {
        id: ProjectId::from("project:native".to_owned()),
        name: "native".to_owned(),
        source_path: root.path().join("source"),
        sdable_path: root.path().join("source/.sdable"),
        management_path,
        git_status: GitStatus::Existing,
    };
    let database = root.path().join("app.sqlite3");
    initialize_removal_schema(&rusqlite::Connection::open(&database).unwrap()).unwrap();
    let mut store = ProjectRemovalStore::open(&database).unwrap();
    let sync = native_filesystem::prepare_directory_sync(&project.management_path);
    let data = project.management_path.join("data");
    if let Err(error) = sync {
        assert!(cfg!(windows), "missing directory sync: {error}");
        assert!(
            std::env::var_os("SDABLE_REQUIRE_NATIVE_SYNC").is_none(),
            "Native acceptance requires successful directory sync: {error}"
        );
        eprintln!("Checking safe rejection on this filesystem: {error}");
        assert!(PreparedProjectData::create(&project, "create").is_err());
        assert_eq!(fs::read_dir(&project.management_path).unwrap().count(), 0);
        assert!(store.begin(&project, "remove").is_err());
        assert!(store.pending(&project.id).unwrap().is_none());
        return;
    }
    let prepared = PreparedProjectData::create(&project, "create").unwrap();
    ProjectDatabase::create(&prepared.paths().unwrap().database, &project.id).unwrap();
    prepared.seal_and_publish(|_| Ok(())).unwrap();
    store.begin(&project, "remove").unwrap();
    store.confirm_quiesced(&project.id, "remove").unwrap();
    drop(store);
    let mut reopened = ProjectRemovalStore::open(&database).unwrap();
    assert_eq!(
        reopened.remove_data(&project.id, "remove").unwrap().phase,
        RemovalPhase::DataRemoved
    );
    assert!(!data.try_exists().unwrap());
    drop(reopened);
    let mut restarted = ProjectRemovalStore::open(&database).unwrap();
    assert_eq!(
        restarted.complete(&project.id, "remove").unwrap().phase,
        RemovalPhase::Completed
    );
    assert!(restarted.pending(&project.id).unwrap().is_none());
}

#[test]
fn capacity_preflight_distinguishes_insufficient_space_from_an_unknown_volume() {
    let root = tempfile::tempdir().unwrap();
    preflight_storage_space(root.path(), 0).unwrap();
    let error = preflight_storage_space(root.path(), u64::MAX).unwrap_err();
    assert!(matches!(
        error.root_failure(),
        sdable_core::project_storage::ProjectStorageError::Conflict(_)
    ));
    let missing = root.path().join("missing");
    assert!(preflight_storage_space(&missing, 0).is_err());
}
