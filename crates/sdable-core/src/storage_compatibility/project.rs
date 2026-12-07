use crate::{
    Project,
    project_storage::{ProjectDataPaths, ProjectDatabase, ProjectStorageError},
};
use std::sync::Arc;
mod diagnostics;
mod recovery;
pub use diagnostics::{CompatibilityClass, ProjectCompatibilityReport, StoreFinding};
use diagnostics::{finding, finding_error};
pub use recovery::observe_project_recovery;

fn invalid_source(error: impl std::error::Error + Send + Sync + 'static) -> ProjectStorageError {
    ProjectStorageError::Cause(Arc::new(error))
}

pub fn preflight_project(
    project: &Project,
) -> Result<ProjectCompatibilityReport, ProjectStorageError> {
    let paths = ProjectDataPaths::for_project(project)?;
    let current = crate::project_storage::PROJECT_LAYOUT_VERSION;
    let mut report = ProjectCompatibilityReport {
        project_id: project.id.clone(),
        class: CompatibilityClass::Missing,
        activation: None,
        stores: vec![],
    };
    let activation = match paths.validate_for_maintenance() {
        Ok(value) => value,
        Err(error @ ProjectStorageError::MaintenancePending { .. }) => {
            report.stores.push(finding_error(
                "project.maintenance",
                CompatibilityClass::Pending,
                None,
                current,
                error,
            ));
            report.class = CompatibilityClass::Pending;
            return Ok(report);
        }
        Err(ProjectStorageError::Missing(path)) if path == paths.database => {
            let split = paths.authority.exists() || paths.sessions.exists();
            report.class = if split {
                CompatibilityClass::Unknown
            } else {
                CompatibilityClass::Missing
            };
            report.stores.push(finding(
                "project.layout",
                report.class,
                None,
                current,
                "Current Project database is missing",
            ));
            return Ok(report);
        }
        Err(ProjectStorageError::NotActivated(_)) if !paths.root.exists() => return Ok(report),
        Err(error) => {
            report.class = CompatibilityClass::Corrupt;
            report.stores.push(finding_error(
                "project.activation",
                CompatibilityClass::Corrupt,
                None,
                current,
                error,
            ));
            return Ok(report);
        }
    };
    report.activation = Some(activation);
    let db = rusqlite::Connection::open_with_flags(
        &paths.database,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(invalid_source)?;
    let version: i64 = db
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(invalid_source)?;
    let source = Some(version.to_string());
    let (class, detail) = if version == current {
        (
            CompatibilityClass::Current,
            ProjectDatabase::verify(&db, &project.id).map(|_| "Verified current Project database"),
        )
    } else if let Some(step) = crate::project_storage::upgrade::step_from(version) {
        (
            CompatibilityClass::Upgradeable,
            crate::project_storage::upgrade::inspect(&db, &project.id, step.from)
                .map(|_| "Verified registered Project upgrade source"),
        )
    } else {
        (
            CompatibilityClass::Unknown,
            Ok("Unrecognized Project database format"),
        )
    };
    let store = match detail {
        Ok(message) => finding("project.layout", class, source, current, message),
        Err(error) => {
            let rejected = if version == current {
                CompatibilityClass::Corrupt
            } else {
                CompatibilityClass::Unknown
            };
            finding_error("project.layout", rejected, source, current, error)
        }
    };
    report.class = store.class;
    report.stores.push(store);
    Ok(report)
}
