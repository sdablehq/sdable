#![cfg(test)]
use super::*;

#[test]
fn failed_startup_cleanup_closes_storage_before_releasing_the_project_lease() {
    let fixture = crate::commands::project_semantics_registry::project_registration::tests::IntakeFixture::new();
    let project = fixture.register(true).unwrap();
    let paths = ProjectDataPaths::for_project(&project).unwrap();
    let lease_path = project_lease_path(&project).unwrap();
    let lease = WriterLease::try_acquire(&lease_path).unwrap();
    sdable_core::project_storage::activate_project_storage(&paths.database).unwrap();
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::preparing();
    lifecycle.set("Activating");
    let owner = ActiveProjectData {
        paths: paths.clone(),
        _lease: Arc::new(lease),
        lifecycle: lifecycle.clone(),
    };
    let projects = Mutex::new(BTreeMap::from([(project.id.clone(), owner)]));
    let store = sdable_core::configuration_storage::SqliteConfiguration::<
        sdable_core::runtime::RuntimeStore,
    >::open(
        paths.database.clone(),
        sdable_core::runtime::RuntimeStore::storage_identity(&project.id),
        |_| Ok(()),
    )
    .unwrap();
    let revision = store.snapshot().unwrap().revision;
    store.update(&revision, |_| Ok(())).unwrap();
    let revision = store.snapshot().unwrap().revision;
    let error = settle_close_failures([
        close_storage(&projects, &project.id, None),
        Err(PREPARATION_SCOPE.message("domain retirement failed")),
    ])
    .unwrap_err();
    assert!(error.to_string().contains("domain retirement failed"));
    assert_eq!(lifecycle.phase(), "Closing");
    assert!(store.update(&revision, |_| Ok(())).is_err());
    assert!(WriterLease::try_acquire(&lease_path).is_err());
    close_storage(&projects, &project.id, Some(&lifecycle)).unwrap();
    drop(projects.lock().unwrap().remove(&project.id));
    assert!(WriterLease::try_acquire(&lease_path).is_ok());
}

#[test]
fn stale_candidate_cannot_fence_current_storage_owner() {
    let fixture = crate::commands::project_semantics_registry::project_registration::tests::IntakeFixture::new();
    let project = fixture.register(true).unwrap();
    let paths = ProjectDataPaths::for_project(&project).unwrap();
    let lease = WriterLease::try_acquire(&project_lease_path(&project).unwrap()).unwrap();
    let current = crate::control_plane::project_handle::ProjectLifecycle::preparing();
    current.set("Activating");
    let stale = crate::control_plane::project_handle::ProjectLifecycle::preparing();
    let mut projects = BTreeMap::new();
    projects.insert(
        project.id.clone(),
        ActiveProjectData {
            paths,
            _lease: Arc::new(lease),
            lifecycle: current.clone(),
        },
    );
    assert!(fence_closing_owner(&mut projects, &project.id, Some(&stale)).is_err());
    assert_eq!(current.phase(), "Activating");
    fence_closing_owner(&mut projects, &project.id, Some(&current)).unwrap();
    assert_eq!(current.phase(), "Closing");
}

#[test]
fn close_reports_the_first_failure_and_attaches_later_handling_failures() {
    let primary = PREPARATION_SCOPE.source(std::io::Error::other("session close failed"));
    let secondary = PREPARATION_SCOPE.source(std::io::Error::other("journal close failed"));
    let error = settle_close_failures([
        Ok(()),
        Err(primary.clone()),
        Ok(()),
        Ok(()),
        Ok(()),
        Err(secondary),
    ])
    .unwrap_err();
    assert_eq!(error.code, primary.code);
    assert!(
        error.diagnostic_data()["sources"]
            .to_string()
            .contains("session close failed")
    );
    assert_eq!(
        error.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(
        error.diagnostic_data()["handlingErrors"]
            .to_string()
            .contains("journal close failed")
    );
}
#[test]
fn new_project_retry_reuses_the_original_complete_publication() {
    let root = tempfile::tempdir().unwrap();
    let mut registry = sdable_core::ProjectRegistry::default();
    let project = registry
        .register(crate::commands::project_semantics_registry::project_registration::prepare_registration_resources(&crate::git::test_session(), root.path(), &root.path().join("managed"), true, true).unwrap())
        .unwrap();
    prepare_new(&project).unwrap();
    let paths = ProjectDataPaths::for_project(&project).unwrap();
    let original = paths.validate_active().unwrap();
    prepare_new(&project).unwrap();
    assert_eq!(paths.validate_active().unwrap(), original);
    assert!(
        sdable_core::authority_storage::AuthorityRepository::open_project(
            &paths.database,
            &project.id
        )
        .is_ok()
    );
    assert!(sdable_core::session::SessionStore::load_project(&paths.database, &project.id).is_ok());
    let report = sdable_core::storage_compatibility::preflight_project(&project).unwrap();
    assert_eq!(
        report.class,
        sdable_core::storage_compatibility::CompatibilityClass::Current
    );
    let db =
        sdable_core::project_storage::ProjectDatabase::open(&paths.database, &project.id).unwrap();
    let runtime = sdable_core::configuration_storage::read_value(
        &db,
        &sdable_core::runtime::RuntimeStore::storage_identity(&project.id),
    )
    .unwrap()
    .value;
    assert_eq!(
        runtime,
        serde_json::to_value(sdable_core::runtime::RuntimeStore::default()).unwrap()
    );
}

#[test]
fn open_returns_the_published_project_access_only_after_publication() {
    let root = tempfile::tempdir().unwrap();
    let mut registry = sdable_core::ProjectRegistry::default();
    let project = registry
        .register(crate::commands::project_semantics_registry::project_registration::prepare_registration_resources(&crate::git::test_session(), root.path(), &root.path().join("managed"), true, true).unwrap())
        .unwrap();
    assert!(open(&project).is_err());
    prepare_new(&project).unwrap();
    let opened = open(&project).unwrap();
    assert_eq!(
        opened.paths().database,
        ProjectDataPaths::for_project(&project).unwrap().database
    );
    let db =
        sdable_core::project_storage::ProjectDatabase::open(&opened.paths().database, &project.id)
            .unwrap();
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        sdable_core::project_storage::PROJECT_LAYOUT_VERSION
    );
    drop(db);
    assert!(
        sdable_core::authority_storage::AuthorityRepository::open_project(
            &opened.paths().database,
            &project.id
        )
        .is_ok()
    );
}

#[test]
fn project_writer_lease_blocks_new_publication_without_changing_collection() {
    let root = tempfile::tempdir().unwrap();
    let mut registry = sdable_core::ProjectRegistry::default();
    let project = registry
        .register(crate::commands::project_semantics_registry::project_registration::prepare_registration_resources(&crate::git::test_session(), root.path(), &root.path().join("managed"), true, true).unwrap())
        .unwrap();
    prepare_new(&project).unwrap();
    let paths = ProjectDataPaths::for_project(&project).unwrap();
    let before = std::fs::read(&paths.database).unwrap();
    let owner = WriterLease::try_acquire(&project_lease_path(&project).unwrap()).unwrap();
    assert!(prepare_new(&project).is_err());
    assert_eq!(std::fs::read(&paths.database).unwrap(), before);
    drop(owner);
    prepare_new(&project).unwrap();
}

#[test]
fn new_project_retry_finishes_original_partial_staging_without_overwriting_existing_bytes() {
    for interruption in ["manifest-only", "directories", "database"] {
        let root = tempfile::tempdir().unwrap();
        let mut registry = sdable_core::ProjectRegistry::default();
        let project = registry
            .register(crate::commands::project_semantics_registry::project_registration::prepare_registration_resources(&crate::git::test_session(), root.path(), &root.path().join("managed"), true, true).unwrap())
            .unwrap();
        let publication = format!("new:{}", project.id.as_str());
        let prepared = PreparedProjectData::create(&project, &publication).unwrap();
        let stage = prepared.paths().unwrap();
        if interruption == "manifest-only" {
            for directory in [&stage.resources, &stage.action_journal] {
                std::fs::remove_dir(directory).unwrap();
            }
        }
        if interruption == "database" {
            sdable_core::project_storage::ProjectDatabase::create(&stage.database, &project.id)
                .unwrap();
        }
        prepare_new(&project).unwrap();
        let paths = ProjectDataPaths::for_project(&project).unwrap();
        assert_eq!(paths.validate_active().unwrap().publication_id, publication);
        prepare_new(&project).unwrap();
        assert!(
            sdable_core::session::SessionStore::load_project(&paths.database, &project.id).is_ok()
        );
    }
}

#[test]
fn new_project_retry_rejects_unknown_staging_configuration_without_overwrite() {
    let root = tempfile::tempdir().unwrap();
    let mut registry = sdable_core::ProjectRegistry::default();
    let project = registry
        .register(crate::commands::project_semantics_registry::project_registration::prepare_registration_resources(&crate::git::test_session(), root.path(), &root.path().join("managed"), true, true).unwrap())
        .unwrap();
    let publication = format!("new:{}", project.id.as_str());
    let prepared = PreparedProjectData::create(&project, &publication).unwrap();
    let stage = prepared.paths().unwrap();
    sdable_core::project_storage::ProjectDatabase::create(&stage.database, &project.id).unwrap();
    let store = sdable_core::configuration_storage::SqliteConfiguration::open(
        &stage.database,
        sdable_core::runtime::RuntimeStore::storage_identity(&project.id),
        {
            let project = project.id.clone();
            move |value: &sdable_core::runtime::RuntimeStore| value.validate_storage(&project)
        },
    )
    .unwrap();
    let current = store.verified_snapshot().unwrap();
    store
        .update(&current.revision, |value| {
            value
                .set_workspace_command(project.id.clone(), "unexpected".into())
                .map_err(|error| error.to_string())?;
            Ok(())
        })
        .unwrap();
    drop(store);
    let before = std::fs::read(&stage.database).unwrap();
    assert!(prepare_new(&project).is_err());
    assert_eq!(std::fs::read(&stage.database).unwrap(), before);
    assert!(
        !ProjectDataPaths::for_project(&project)
            .unwrap()
            .root
            .exists()
    );
}

#[test]
fn new_project_retry_rejects_nonempty_unknown_authority_table() {
    let root = tempfile::tempdir().unwrap();
    let mut registry = sdable_core::ProjectRegistry::default();
    let project = registry
        .register(crate::commands::project_semantics_registry::project_registration::prepare_registration_resources(&crate::git::test_session(), root.path(), &root.path().join("managed"), true, true).unwrap())
        .unwrap();
    let publication = format!("new:{}", project.id.as_str());
    let prepared = PreparedProjectData::create(&project, &publication).unwrap();
    let stage = prepared.paths().unwrap();
    sdable_core::project_storage::ProjectDatabase::create(&stage.database, &project.id).unwrap();
    let db = rusqlite::Connection::open(&stage.database).unwrap();
    db.execute_batch(
        "CREATE TABLE sqliteXpayload(value TEXT); INSERT INTO sqliteXpayload VALUES('keep');",
    )
    .unwrap();
    drop(db);
    assert!(
        prepare_new(&project)
            .unwrap_err()
            .technical_detail
            .contains("sqliteXpayload")
    );
    let db = rusqlite::Connection::open(&stage.database).unwrap();
    let kept: String = db
        .query_row("SELECT value FROM sqliteXpayload", [], |row| row.get(0))
        .unwrap();
    assert_eq!(kept, "keep");
    assert!(
        !ProjectDataPaths::for_project(&project)
            .unwrap()
            .root
            .exists()
    );
}

#[cfg(unix)]
#[test]
fn new_project_retry_rejects_linked_staging_before_external_write() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let sentinel = outside.path().join("runtime.json");
    std::fs::write(&sentinel, b"outside bytes").unwrap();
    let mut registry = sdable_core::ProjectRegistry::default();
    let project = registry
        .register(crate::commands::project_semantics_registry::project_registration::prepare_registration_resources(&crate::git::test_session(), root.path(), &root.path().join("managed"), true, true).unwrap())
        .unwrap();
    let publication = format!("new:{}", project.id.as_str());
    let prepared = PreparedProjectData::create(&project, &publication).unwrap();
    let stage = prepared.paths().unwrap();
    std::fs::remove_dir(&stage.resources).unwrap();
    std::os::unix::fs::symlink(outside.path(), &stage.resources).unwrap();
    assert!(prepare_new(&project).is_err());
    assert_eq!(std::fs::read(&sentinel).unwrap(), b"outside bytes");
    assert!(
        !ProjectDataPaths::for_project(&project)
            .unwrap()
            .root
            .exists()
    );
}
