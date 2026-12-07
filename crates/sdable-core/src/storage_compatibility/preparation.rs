use super::{CompatibilityClass, ProjectCompatibilityReport, StoreFinding, preflight_project};
use crate::{
    Project,
    error::{ErrorScope, ScopedError},
};
use std::{error::Error, fmt};

const SCOPE: ErrorScope = ErrorScope::named("projectPreparation");

#[derive(Debug)]
struct RejectedStore(StoreFinding);
impl fmt::Display for RejectedStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.0.store, self.0.detail)
    }
}
impl Error for RejectedStore {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.0.cause.as_ref().map(|cause| cause as &dyn Error)
    }
}

#[derive(Debug)]
struct PreparationRejection {
    class: CompatibilityClass,
    store: Option<RejectedStore>,
}
impl fmt::Display for PreparationRejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Project storage is not eligible for automatic preparation: {:?}",
            self.class
        )
    }
}
impl Error for PreparationRejection {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.store.as_ref().map(|store| store as &dyn Error)
    }
}

fn project_preparation_error(report: &ProjectCompatibilityReport) -> ScopedError {
    let store = report
        .stores
        .iter()
        .find(|store| store.class != CompatibilityClass::Current)
        .cloned()
        .map(RejectedStore);
    let mut error = SCOPE.source(PreparationRejection {
        class: report.class,
        store,
    });
    error.context = serde_json::json!({
        "projectId": report.project_id,
        "class": report.class,
        "stores": report.stores,
    });
    error
}

pub fn project_requires_upgrade(project: &Project) -> Result<bool, ScopedError> {
    let report = preflight_project(project).map_err(|error| SCOPE.source(error))?;
    match report.class {
        CompatibilityClass::Current => Ok(false),
        CompatibilityClass::Upgradeable => Ok(true),
        _ => Err(project_preparation_error(&report)),
    }
}
