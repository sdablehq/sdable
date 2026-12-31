use super::*;
use crate::storage_maintenance::apps::ApplicationStore;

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
