use crate::{
    application_storage,
    response::{AppError, CommandError},
};
use rusqlite::{Connection, OpenFlags};
use sdable_core::{
    Project, ProjectRegistry, configuration_storage,
    error::ErrorScope,
    project_storage,
    storage_compatibility::{CompatibilityClass, StoreFinding, preflight_project},
};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::Manager;

const SCOPE: ErrorScope = ErrorScope::named("storageMaintenance");

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Finding {
    scope: &'static str,
    path: PathBuf,
    project_id: Option<String>,
    project_name: Option<String>,
    status: Option<CompatibilityClass>,
    version: Option<i64>,
    error: Option<CommandError>,
    #[serde(skip_serializing_if = "Option::is_none")]
    original_request: Option<application_storage::OriginalRequest>,
    stores: Vec<StoreFinding>,
}

impl Finding {
    fn new(scope: &'static str, path: &Path, result: Result<CompatibilityClass, AppError>) -> Self {
        let (status, error) = match result {
            Ok(status) => (Some(status), None),
            Err(error) => (None, Some(CommandError::Failure(error))),
        };
        Self {
            scope,
            path: path.into(),
            project_id: None,
            project_name: None,
            status,
            version: None,
            error,
            original_request: None,
            stores: Vec::new(),
        }
    }
}

fn project_finding(project: &Project) -> Finding {
    let report = preflight_project(project).map_err(|error| SCOPE.source(error));
    let stores = report
        .as_ref()
        .map(|report| report.stores.clone())
        .unwrap_or_default();
    let mut finding = Finding::new(
        "project",
        &project.management_path,
        report.map(|report| report.class),
    );
    finding.project_id = Some(project.id.as_str().to_owned());
    finding.project_name = Some(project.name.clone());
    finding.stores = stores;
    finding
}

pub(crate) fn read_registry(db: &Connection) -> Result<ProjectRegistry, AppError> {
    let stored = configuration_storage::read_value(db, &ProjectRegistry::storage_identity())
        .map_err(|error| SCOPE.source(error))?;
    let registry: ProjectRegistry =
        serde_json::from_value(stored.value).map_err(|error| SCOPE.source(error))?;
    registry
        .validate_storage()
        .map_err(|error| SCOPE.message(error))?;
    Ok(registry)
}

fn removal_status(db: &Connection) -> Result<CompatibilityClass, AppError> {
    project_storage::validate_removal_receipts(db).map_err(|error| SCOPE.source(error))?;
    let pending = project_storage::pending_removals_for_maintenance(db)
        .map_err(|error| SCOPE.source(error))?;
    Ok(if pending.is_empty() {
        CompatibilityClass::Current
    } else {
        CompatibilityClass::Pending
    })
}

fn read_database(path: &Path) -> Result<Option<(Connection, i64)>, AppError> {
    match std::fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(SCOPE.source(error)),
        Ok(metadata) if !metadata.is_file() => {
            return Err(SCOPE.message("Application database is not a regular file"));
        }
        Ok(_) => {}
    }
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| SCOPE.source(error))?;
    let version = db
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|error| SCOPE.source(error))?;
    Ok(Some((db, version)))
}

fn inspect(root: &Path) -> Vec<Finding> {
    use CompatibilityClass::{Current, Missing, Unknown};
    let path = application_storage::database_path(root);
    let mut application = match application_storage::inspect_activation(root) {
        Err(application_storage::ActivationError::Original(request)) => {
            let mut finding = Finding::new("application", &path, Err(request.diagnostic()));
            finding.original_request = Some(request);
            finding
        }
        result => Finding::new("application", &path, result.map_err(Into::into)),
    };
    let (db, version) = match read_database(&path) {
        Ok(Some(database)) => database,
        Ok(None) => {
            let legacy = root.join("project-removals.sqlite3");
            let removal = match legacy.try_exists() {
                Ok(true) => Finding::new("removal", &legacy, Ok(Unknown)),
                Ok(false) => Finding::new("removal", &path, Ok(Missing)),
                Err(error) => Finding::new("removal", &legacy, Err(SCOPE.source(error))),
            };
            return vec![
                application,
                removal,
                Finding::new("registry", &path, Ok(Missing)),
            ];
        }
        Err(error) => {
            return vec![
                application,
                Finding::new("removal", &path, Err(error.clone())),
                Finding::new("registry", &path, Err(error)),
            ];
        }
    };
    application.version = Some(version);
    let target = i64::from(application_storage::CURRENT_VERSION);
    if version != target && application.status != Some(CompatibilityClass::Upgradeable) {
        application.status = Some(Unknown);
        let mut removal = Finding::new("removal", &path, Ok(Unknown));
        removal.version = Some(version);
        return vec![
            application,
            removal,
            Finding::new("registry", &path, Ok(Unknown)),
        ];
    }
    let mut removal = Finding::new("removal", &path, removal_status(&db));
    removal.version = Some(version);
    let mut findings = vec![application, removal];
    match read_registry(&db) {
        Ok(registry) if registry.projects().is_empty() => {
            findings.push(Finding::new("registry", &path, Ok(Current)))
        }
        Ok(registry) => findings.extend(registry.projects().iter().map(project_finding)),
        Err(error) => findings.push(Finding::new("registry", &path, Err(error))),
    }
    findings
}

#[tauri::command(root = "crate")]
pub(crate) async fn inspect_storage_status(
    app: tauri::AppHandle,
) -> Result<Vec<Finding>, CommandError> {
    crate::command_error_scope!("storageMaintenance", async {
        let root = app
            .path()
            .app_data_dir()
            .map_err(sdable_core::error::ErrorInput::source)?;
        crate::control_plane::blocking::run("Inspect formal storage", move || Ok(inspect(&root)))
            .await
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod source_tests;
