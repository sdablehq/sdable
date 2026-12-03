#![cfg(test)]
use super::*;
use std::fs;

pub(super) fn project(parent: &Path, name: &str) -> Project {
    let management_path = parent.join(format!("management-{name}"));
    let source_path = parent.join(format!("source-{name}"));
    fs::create_dir_all(&management_path).unwrap();
    fs::create_dir_all(&source_path).unwrap();
    fs::write(source_path.join("human.txt"), "preserve source").unwrap();
    Project {
        id: ProjectId::from(format!("project:{name}")),
        name: name.into(),
        sdable_path: source_path.join(".sdable"),
        source_path,
        management_path,
        git_status: crate::GitStatus::Existing,
    }
}
fn fill(prepared: &PreparedProjectData, project: &ProjectId) {
    let paths = prepared.paths().unwrap();
    ProjectDatabase::create(&paths.database, project).unwrap();
    fs::write(paths.resources.join("hash.image"), "original").unwrap();
}
pub(super) fn activate(project: &Project, key: &str) {
    let prepared = PreparedProjectData::create(project, key).unwrap();
    fill(&prepared, &project.id);
    prepared.seal_and_publish(|_| Ok(())).unwrap();
}

#[test]
fn paths_and_runtime_validation_never_initialize_missing_data() {
    let directory = tempfile::tempdir().unwrap();
    let project = project(directory.path(), "missing");
    let paths = ProjectDataPaths::for_project(&project).unwrap();
    assert_eq!(
        paths.root,
        fs::canonicalize(&project.management_path)
            .unwrap()
            .join("data")
    );
    assert!(matches!(
        paths.validate_active(),
        Err(ProjectStorageError::NotActivated(_))
    ));
    assert!(!paths.root.exists());
    assert!(!paths.database.exists());
    assert!(
        paths
            .validate_path(&project.source_path.join("human.txt"), true)
            .is_err()
    );
}

#[test]
fn database_owners_are_explicit_and_cannot_be_rebound() {
    let directory = tempfile::tempdir().unwrap();
    let a = project(directory.path(), "a");
    let b = project(directory.path(), "b");
    let mut db = Connection::open(directory.path().join("owner.sqlite3")).unwrap();
    assert!(validate_owner(&db, &a.id).is_err());
    bind_new_database_owner(&mut db, &a.id).unwrap();
    bind_new_database_owner(&mut db, &a.id).unwrap();
    assert!(matches!(
        bind_new_database_owner(&mut db, &b.id),
        Err(ProjectStorageError::OwnerMismatch { .. })
    ));
    validate_owner(&db, &a.id).unwrap();
    assert!(validate_owner(&db, &b.id).is_err());
}

#[test]
fn two_projects_publish_distinct_databases_and_mutable_bytes_remain_valid() {
    let directory = tempfile::tempdir().unwrap();
    let a = project(directory.path(), "a");
    let b = project(directory.path(), "b");
    activate(&a, "same-request-key");
    activate(&b, "same-request-key");
    let ap = ProjectDataPaths::for_project(&a).unwrap();
    let bp = ProjectDataPaths::for_project(&b).unwrap();
    assert_ne!(ap.database, bp.database);
    assert_ne!(ap.resources, bp.resources);
    let db = Connection::open(&ap.database).unwrap();
    db.execute_batch("VACUUM").unwrap();
    drop(db);
    ap.validate_active().unwrap();
    bp.validate_active().unwrap();
    let mut wrong = ap.clone();
    wrong.project_id = b.id;
    assert!(matches!(
        wrong.validate_active(),
        Err(ProjectStorageError::OwnerMismatch { .. })
    ));
    fs::write(&ap.database, "corrupt database").unwrap();
    assert!(ap.validate_active().is_err());
    bp.validate_active().unwrap();
}

#[test]
fn preparation_reopens_v1_with_original_receipt_and_leaves_split_sources_untouched() {
    use crate::storage_compatibility::{PreparationPhase, prepare_project};
    use sha2::{Digest, Sha256};

    let directory = tempfile::tempdir().unwrap();
    let project = project(directory.path(), "cutover");
    activate(&project, "original");
    let paths = ProjectDataPaths::for_project(&project).unwrap();
    let activation = paths.validate_active().unwrap();
    let request = "development-upgrade";
    let receipt_path = paths.management_root.join(format!(
        ".data-maintenance-{:x}.json",
        Sha256::digest(request.as_bytes())
    ));
    let mut receipt = serde_json::json!({
        "requestId": request, "projectId": project.id,
        "source": activation, "target": activation,
        "sourceChecksum": "historical", "plan": {"executor":"retired"}, "phase":"completed"
    });
    let original = serde_json::to_vec(&receipt).unwrap();
    fs::write(&receipt_path, &original).unwrap();
    fs::write(&paths.authority, b"original Authority source").unwrap();
    fs::write(&paths.sessions, b"original Session source").unwrap();
    fs::create_dir(&paths.config).unwrap();
    fs::write(&paths.runtime, b"original runtime source").unwrap();
    let mut phases = Vec::new();
    prepare_project(&project, &mut |phase| {
        phases.push(phase);
        Ok(())
    })
    .unwrap();
    assert_eq!(phases, [PreparationPhase::Inspect, PreparationPhase::Open]);
    assert_eq!(paths.validate_active().unwrap(), activation);
    assert_eq!(fs::read(&receipt_path).unwrap(), original);
    receipt["phase"] = serde_json::json!("sealed");
    let pending = serde_json::to_vec(&receipt).unwrap();
    fs::write(&receipt_path, &pending).unwrap();
    assert!(prepare_project(&project, &mut |_| Ok(())).is_err());
    assert_eq!(fs::read(&receipt_path).unwrap(), pending);

    fs::write(&receipt_path, &original).unwrap();
    fs::rename(&paths.database, directory.path().join("converted-copy")).unwrap();
    assert!(prepare_project(&project, &mut |_| Ok(())).is_err());
    assert!(!paths.database.exists());
    assert_eq!(
        fs::read(&paths.authority).unwrap(),
        b"original Authority source"
    );
    assert_eq!(
        fs::read(&paths.sessions).unwrap(),
        b"original Session source"
    );
    assert_eq!(
        fs::read(&paths.runtime).unwrap(),
        b"original runtime source"
    );
    assert_eq!(fs::read(&receipt_path).unwrap(), original);
}

#[test]
fn partial_collection_stays_unactivated_and_explicit_resume_publishes() {
    let directory = tempfile::tempdir().unwrap();
    let project = project(directory.path(), "partial");
    let prepared = PreparedProjectData::create(&project, "new").unwrap();
    let paths = prepared.paths().unwrap().clone();
    fs::write(paths.resources.join("hash.image"), "incomplete").unwrap();
    assert!(prepared.seal_and_publish(|_| Ok(())).is_err());
    assert!(
        !ProjectDataPaths::for_project(&project)
            .unwrap()
            .root
            .exists()
    );
    drop(prepared);
    let resumed = PreparedProjectData::resume(&project, "new").unwrap();
    fill(&resumed, &project.id);
    assert!(
        resumed
            .seal_and_publish(|_| Err(ProjectStorageError::Invalid("domain records differ".into())))
            .is_err()
    );
    assert!(
        !ProjectDataPaths::for_project(&project)
            .unwrap()
            .root
            .exists()
    );
    resumed.seal_and_publish(|_| Ok(())).unwrap();
    let replay = PreparedProjectData::resume(&project, "new").unwrap();
    assert!(replay.is_published().unwrap());
    assert!(replay.paths().is_err());
    replay
        .seal_and_publish(|_| panic!("completed publication must not be rerun"))
        .unwrap();
    assert!(PreparedProjectData::resume(&project, "other-request").is_err());
}

#[test]
fn wrong_owner_or_broken_foreign_key_never_publishes() {
    let directory = tempfile::tempdir().unwrap();
    let a = project(directory.path(), "a");
    let b = project(directory.path(), "b");
    let prepared = PreparedProjectData::create(&a, "wrong-owner").unwrap();
    let paths = prepared.paths().unwrap();
    ProjectDatabase::create(&paths.database, &b.id).unwrap();
    assert!(prepared.seal_and_publish(|_| Ok(())).is_err());
    assert!(!ProjectDataPaths::for_project(&a).unwrap().root.exists());
    let prepared = PreparedProjectData::create(&b, "broken-fk").unwrap();
    fill(&prepared, &b.id);
    let db = Connection::open(&prepared.paths().unwrap().database).unwrap();
    db.execute_batch("PRAGMA foreign_keys=OFF; CREATE TABLE parent(id PRIMARY KEY); CREATE TABLE child(parent REFERENCES parent(id)); INSERT INTO child VALUES(9)").unwrap();
    drop(db);
    assert!(prepared.seal_and_publish(|_| Ok(())).is_err());
}

#[test]
fn publication_never_overwrites_an_existing_empty_destination() {
    let directory = tempfile::tempdir().unwrap();
    let project = project(directory.path(), "conflict");
    let prepared = PreparedProjectData::create(&project, "new").unwrap();
    fill(&prepared, &project.id);
    let paths = ProjectDataPaths::for_project(&project).unwrap();
    fs::create_dir(&paths.root).unwrap();
    assert!(prepared.seal_and_publish(|_| Ok(())).is_err());
    assert!(paths.root.read_dir().unwrap().next().is_none());
    let source = directory.path().join("rename-source");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("keep"), "untouched").unwrap();
    assert!(filesystem::rename_exclusive(&source, &paths.root).is_err());
    assert!(source.join("keep").exists());
}

#[cfg(unix)]
#[test]
fn symbolic_links_are_rejected_for_roots_databases_and_nested_materials() {
    use std::os::unix::fs::symlink;
    let directory = tempfile::tempdir().unwrap();
    let project = project(directory.path(), "links");
    let paths = ProjectDataPaths::for_project(&project).unwrap();
    symlink(&project.source_path, &paths.root).unwrap();
    assert!(ProjectDataPaths::for_project(&project).is_err());
    fs::remove_file(&paths.root).unwrap();
    let prepared = PreparedProjectData::create(&project, "links").unwrap();
    fill(&prepared, &project.id);
    let paths = prepared.paths().unwrap();
    symlink(&project.source_path, paths.resources.join("escape")).unwrap();
    assert!(prepared.seal_and_publish(|_| Ok(())).is_err());
    fs::remove_file(paths.resources.join("escape")).unwrap();
    fs::remove_file(&paths.database).unwrap();
    symlink(&project.source_path, &paths.database).unwrap();
    assert!(prepared.seal_and_publish(|_| Ok(())).is_err());
    assert_eq!(
        fs::read_to_string(project.source_path.join("human.txt")).unwrap(),
        "preserve source"
    );
}

#[test]
fn project_removal_requires_quiescence_and_preserves_another_project() {
    let directory = tempfile::tempdir().unwrap();
    let a = project(directory.path(), "a");
    let b = project(directory.path(), "b");
    activate(&a, "a-v1");
    activate(&b, "b-v1");
    let ap = ProjectDataPaths::for_project(&a).unwrap();
    let bp = ProjectDataPaths::for_project(&b).unwrap();
    let original_b = fs::read(&bp.database).unwrap();
    let mut store = ProjectRemovalStore::open_or_create(directory.path()).unwrap();
    let receipt = store.begin(&a, "remove-a").unwrap();
    assert_eq!(store.begin(&a, "remove-a").unwrap(), receipt);
    assert!(store.begin(&a, "different-pending").is_err());
    assert!(store.remove_data(&a.id, "remove-a").is_err());
    assert!(store.complete(&a.id, "remove-a").is_err());
    assert!(ap.root.exists());
    store.confirm_quiesced(&a.id, "remove-a").unwrap();
    drop(store);
    let mut store = ProjectRemovalStore::open_or_create(directory.path()).unwrap();
    assert_eq!(store.pending_page(None, 10).unwrap().len(), 1);
    assert_eq!(
        store.remove_data(&a.id, "remove-a").unwrap().phase,
        RemovalPhase::DataRemoved
    );
    assert_eq!(
        store.remove_data(&a.id, "remove-a").unwrap().phase,
        RemovalPhase::DataRemoved
    );
    store.complete(&a.id, "remove-a").unwrap();
    assert!(store.pending(&a.id).unwrap().is_none());
    assert!(!ap.root.exists());
    assert_eq!(fs::read(bp.database).unwrap(), original_b);
    assert_eq!(
        fs::read_to_string(a.source_path.join("human.txt")).unwrap(),
        "preserve source"
    );
    let json = serde_json::to_string(&store.receipt(&a.id, "remove-a").unwrap()).unwrap();
    assert!(!json.contains("hash.image"));
}

#[test]
fn old_removal_retry_cannot_delete_newly_registered_data() {
    let directory = tempfile::tempdir().unwrap();
    let project = project(directory.path(), "again");
    activate(&project, "first");
    let mut store = ProjectRemovalStore::open_or_create(directory.path()).unwrap();
    store.begin(&project, "remove-first").unwrap();
    store.confirm_quiesced(&project.id, "remove-first").unwrap();
    store.remove_data(&project.id, "remove-first").unwrap();
    store.complete(&project.id, "remove-first").unwrap();
    activate(&project, "second");
    assert_eq!(
        store.begin(&project, "remove-first").unwrap().phase,
        RemovalPhase::Completed
    );
    store.remove_data(&project.id, "remove-first").unwrap();
    ProjectDataPaths::for_project(&project)
        .unwrap()
        .validate_active()
        .unwrap();
    store.begin(&project, "remove-second").unwrap();
}

#[test]
fn cleanup_rejects_a_replaced_data_incarnation_and_nested_receipt_storage() {
    let directory = tempfile::tempdir().unwrap();
    let project = project(directory.path(), "incarnation");
    activate(&project, "first");
    let paths = ProjectDataPaths::for_project(&project).unwrap();
    let mut store = ProjectRemovalStore::open_or_create(directory.path()).unwrap();
    store.begin(&project, "remove").unwrap();
    store.confirm_quiesced(&project.id, "remove").unwrap();
    fs::rename(&paths.root, project.management_path.join("saved-first")).unwrap();
    activate(&project, "second");
    assert!(store.remove_data(&project.id, "remove").is_err());
    paths.validate_active().unwrap();
    let mut nested = ProjectRemovalStore::open_or_create(&project.management_path).unwrap();
    assert!(nested.begin(&project, "nested").is_err());
}
