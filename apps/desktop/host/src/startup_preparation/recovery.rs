use super::*;
use crate::storage_maintenance::apps::ApplicationStore;

#[cfg(feature = "native-acceptance-test-support")]
pub(super) mod probe;

pub(super) fn discover_registered(
    root: &std::path::Path,
    git: &Arc<crate::git::Git>,
    diagnostics: &mut Vec<startup::StartupDiagnostic>,
) -> Result<(), AppError> {
    let database = crate::application_storage::database_path(root);
    let db = rusqlite::Connection::open_with_flags(
        &database,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|error| APP_SCOPE.source(error))?;
    let identity = ApplicationStore::Projects.current_identity();
    let stored = sdable_core::configuration_storage::read_value(&db, &identity)
        .map_err(|error| APP_SCOPE.source(error))?;
    let registry: sdable_core::ProjectRegistry =
        serde_json::from_value(stored.value).map_err(|error| APP_SCOPE.source(error))?;
    registry
        .validate_storage()
        .map_err(|error| APP_SCOPE.message(error))?;
    let removals = sdable_core::project_storage::pending_removals_for_maintenance(&db)
        .map_err(|error| APP_SCOPE.source(error))?;
    drop(db);
    for project in registry.projects() {
        let removal = removals
            .iter()
            .find(|receipt| receipt.project_id == project.id);
        if let Err(error) = git.discover_registered_project(project, removal) {
            startup::push_diagnostic(
                diagnostics,
                project.id.as_str(),
                "Project recovery observation is incomplete; writes for this Project remain blocked",
                error,
                ErrorScope::named("startupOperationFailed"),
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unreadable_registered_project_keeps_diagnostic_without_blocking_startup() {
        let root = tempfile::tempdir().unwrap();
        crate::application_storage::prepare_application(root.path(), &mut |_| Ok(())).unwrap();
        let database = crate::application_storage::database_path(root.path());
        let registry = sdable_core::configuration_storage::SqliteConfiguration::open(
            &database,
            sdable_core::ProjectRegistry::storage_identity(),
            sdable_core::ProjectRegistry::validate_storage,
        )
        .unwrap();
        let source = root.path().join("source");
        std::fs::create_dir_all(&source).unwrap();
        let management = root.path().join("projects");
        std::fs::create_dir_all(&management).unwrap();
        let project = sdable_core::Project {
            id: "unreadable".to_owned().into(),
            name: "unreadable".into(),
            sdable_path: source.join(".sdable"),
            source_path: source,
            management_path: management.join("unreadable"),
            git_status: sdable_core::GitStatus::Existing,
        };
        std::fs::create_dir_all(&project.management_path).unwrap();
        let revision = registry.snapshot().unwrap().revision;
        registry
            .update(&revision, |value| {
                value
                    .register(project.clone())
                    .map(|_| ())
                    .map_err(|error| error.to_string())
            })
            .unwrap();
        let git = crate::git::Git::new(crate::control_plane::process::command_executor());
        let mut diagnostics = Vec::new();
        discover_registered(root.path(), &git, &mut diagnostics).unwrap();
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].component, "unreadable");
        assert!(diagnostics[0].summary.contains("recovery observation"));
        assert_ne!(diagnostics[0].scenario, "gitOperationFailed");
    }

    #[test]
    fn prepared_registered_project_is_observed_without_activation_or_upgrade() {
        let root = tempfile::tempdir().unwrap();
        crate::application_storage::prepare_application(root.path(), &mut |_| Ok(())).unwrap();
        let database = crate::application_storage::database_path(root.path());
        let registry = sdable_core::configuration_storage::SqliteConfiguration::open(
            &database,
            sdable_core::ProjectRegistry::storage_identity(),
            sdable_core::ProjectRegistry::validate_storage,
        )
        .unwrap();
        let source = root.path().join("source");
        std::fs::create_dir_all(&source).unwrap();
        let management = root.path().join("projects");
        std::fs::create_dir_all(&management).unwrap();
        let project = sdable_core::Project {
            id: "prepared".to_owned().into(),
            name: "prepared".into(),
            sdable_path: source.join(".sdable"),
            source_path: source,
            management_path: management.join("prepared"),
            git_status: sdable_core::GitStatus::Existing,
        };
        std::fs::create_dir_all(&project.management_path).unwrap();
        crate::project_data::prepare_new(&project).unwrap();
        let paths = sdable_core::project_storage::ProjectDataPaths::for_project(&project).unwrap();
        let version_before = {
            let db = rusqlite::Connection::open_with_flags(
                &paths.database,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .unwrap();
            db.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
                .unwrap()
        };
        let bytes_before = std::fs::read(&paths.database).unwrap();
        let revision = registry.snapshot().unwrap().revision;
        registry
            .update(&revision, |value| {
                value
                    .register(project.clone())
                    .map(|_| ())
                    .map_err(|error| error.to_string())
            })
            .unwrap();
        let git = crate::git::Git::new(crate::control_plane::process::command_executor());
        let mut diagnostics = Vec::new();
        discover_registered(root.path(), &git, &mut diagnostics).unwrap();
        assert!(diagnostics.is_empty());
        assert_eq!(std::fs::read(&paths.database).unwrap(), bytes_before);
        let db = rusqlite::Connection::open_with_flags(
            &paths.database,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        assert_eq!(
            db.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
                .unwrap(),
            version_before
        );
    }
}
