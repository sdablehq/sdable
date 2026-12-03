#![cfg(test)]
use super::*;
use sdable_core::configuration_storage::SqliteConfiguration;
use std::fs;

fn register(root: &Path, name: &str) -> Project {
    let source = root.join(name);
    let project = Project {
        id: name.to_owned().into(),
        name: name.to_owned(),
        sdable_path: source.join(".sdable"),
        source_path: source,
        management_path: root.join("projects").join(name),
        git_status: sdable_core::GitStatus::Existing,
    };
    fs::create_dir_all(&project.source_path).unwrap();
    fs::create_dir_all(&project.management_path).unwrap();
    let registry = SqliteConfiguration::open(
        &application_storage::database_path(root),
        ProjectRegistry::storage_identity(),
        ProjectRegistry::validate_storage,
    )
    .unwrap();
    registry
        .update(&registry.snapshot().unwrap().revision, |registry| {
            registry
                .register(project.clone())
                .map(|_| ())
                .map_err(|error| error.to_string())
        })
        .unwrap();
    project
}

#[test]
fn blocked_activation_keeps_independent_removal_and_named_project_results() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    application_storage::prepare_application(root, &mut |_| Ok(())).unwrap();
    let healthy = register(root, "Healthy");
    crate::project_data::prepare_new(&healthy).unwrap();
    let missing = register(root, "Missing");
    let path = application_storage::database_path(root);
    let mut removal = project_storage::ProjectRemovalStore::open(&path).unwrap();
    let original = removal.begin(&missing, "remove-original").unwrap();
    let barrier = super::super::apps::ApplicationStore::Projects.path(root);
    fs::write(&barrier, b"unreadable original barrier").unwrap();
    let receipt = root.join("state/migrations/application.json");
    let project_database = project_storage::ProjectDataPaths::for_project(&healthy)
        .unwrap()
        .database;
    let paths = [&barrier, &receipt, &path, &project_database];
    let before = paths.map(|path| fs::read(path).unwrap());

    let report = inspect(root);
    assert!(
        report
            .iter()
            .any(|row| row.scope == "application" && row.error.is_some())
    );
    assert!(
        report
            .iter()
            .any(|row| row.scope == "removal" && row.status == Some(CompatibilityClass::Pending))
    );
    assert!(
        report
            .iter()
            .any(|row| row.project_name.as_deref() == Some("Healthy")
                && row.status == Some(CompatibilityClass::Current))
    );
    assert!(
        report
            .iter()
            .any(|row| row.project_name.as_deref() == Some("Missing")
                && row.status == Some(CompatibilityClass::Missing))
    );
    assert_eq!(before, paths.map(|path| fs::read(path).unwrap()));
    assert_eq!(removal.pending(&missing.id).unwrap(), Some(original));
    assert!(!missing.management_path.join("data").exists());
}

#[test]
fn empty_and_legacy_only_roots_are_observed_without_creating_formal_data() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    assert!(
        inspect(root)
            .iter()
            .all(|row| row.status == Some(CompatibilityClass::Missing))
    );
    assert_eq!(fs::read_dir(root).unwrap().count(), 0);
    let old = root.join("project-removals.sqlite3");
    fs::write(&old, b"original standalone removal").unwrap();
    let report = inspect(root);
    assert!(
        report
            .iter()
            .any(|row| row.scope == "application" && row.error.is_some())
    );
    assert!(
        report
            .iter()
            .any(|row| row.path == old && row.status == Some(CompatibilityClass::Unknown))
    );
    assert_eq!(fs::read(old).unwrap(), b"original standalone removal");
    assert_eq!(fs::read_dir(root).unwrap().count(), 1);
}

#[test]
fn damaged_completed_removal_keeps_its_own_diagnostic() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    application_storage::prepare_application(root, &mut |_| Ok(())).unwrap();
    let path = application_storage::database_path(root);
    let db = Connection::open(&path).unwrap();
    db.execute(
        "INSERT INTO project_removal_requests VALUES ('A','removal','completed','{}')",
        [],
    )
    .unwrap();
    drop(db);
    let before = fs::read(&path).unwrap();
    let report = inspect(root);
    assert!(
        report
            .iter()
            .any(|row| row.scope == "removal" && row.error.is_some())
    );
    assert!(
        report
            .iter()
            .any(|row| row.scope == "registry" && row.status == Some(CompatibilityClass::Current))
    );
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn app_reopen_inspection_and_current_validation_require_a_readable_removal_receipt() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    application_storage::prepare_application(root, &mut |_| Ok(())).unwrap();
    let project = register(root, "Removal");
    let path = application_storage::database_path(root);
    let mut removals = project_storage::ProjectRemovalStore::open(&path).unwrap();
    let original = removals.begin(&project, "original").unwrap();
    assert_eq!(removals.pending(&project.id).unwrap(), Some(original));
    drop(removals);

    application_storage::prepare_application(root, &mut |_| Ok(())).unwrap();
    let report = inspect(root);
    assert!(
        report.iter().any(
            |row| row.scope == "application" && row.status == Some(CompatibilityClass::Current)
        )
    );
    assert!(
        report
            .iter()
            .any(|row| row.scope == "removal" && row.status == Some(CompatibilityClass::Pending))
    );
    let db = Connection::open(&path).unwrap();
    crate::validate_current_application(&db).unwrap();
    db.execute(
        "UPDATE project_removal_requests SET receipt=json_set(receipt,'$.managementRoot','relative') WHERE request_id='original'",
        [],
    ).unwrap();
    drop(db);

    let before = fs::read(&path).unwrap();
    assert!(application_storage::prepare_application(root, &mut |_| Ok(())).is_err());
    let report = inspect(root);
    for scope in ["application", "removal"] {
        assert!(
            report
                .iter()
                .any(|row| row.scope == scope && row.error.is_some())
        );
    }
    let db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    assert!(crate::validate_current_application(&db).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
}
