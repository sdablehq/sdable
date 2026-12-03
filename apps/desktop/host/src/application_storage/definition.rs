use super::*;
use crate::storage_upgrade::{StorageUpgradePackage, StorageUpgradeStep};
use rusqlite::{Connection, OpenFlags};

pub(super) const CURRENT_VERSION: u32 = 1;

pub(crate) struct Package<'a> {
    pub path: &'a Path,
    pub generation: &'a str,
}

fn failure(value: impl Into<sdable_core::error::ErrorInput>) -> crate::response::AppError {
    PREPARATION_SCOPE.capture(value)
}

pub(super) fn validate_path(path: &Path, expected: u32) -> Result<String> {
    persistence::regular(path)?;
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(error)?;
    let version = version(&db)?;
    if expected != version {
        return Err("Application layout differs from requested target".into());
    }
    validate_contents(&db)
}

fn version(db: &Connection) -> Result<u32> {
    let layout = db
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(error)?;
    if layout != CURRENT_VERSION {
        return Err(ApplicationStorageFailure::message(format!(
            "Unsupported application database layout {layout}; only the formal v1 baseline is supported"
        )));
    }
    Ok(layout)
}

pub fn validate_current_application(
    db: &Connection,
) -> std::result::Result<(), crate::response::AppError> {
    validate_contents(db).map_err(failure)?;
    configuration::verify_stored_checksums(db).map_err(failure)
}

fn validate_contents(db: &Connection) -> Result<String> {
    sources::validate_schema(db)?;
    let (owner, generation): (String, String) = db
        .query_row(
            "SELECT owner,generation FROM application_layout WHERE singleton=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(error)?;
    if owner != "application" || !valid_request(&generation) {
        return Err("Application database identity mismatch".into());
    }
    let integrity: String = db
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(error)?;
    if integrity != "ok" {
        return Err(ApplicationStorageFailure::message(format!(
            "Application integrity: {integrity}"
        )));
    }
    let count: u32 = db
        .query_row("SELECT count(*) FROM configuration_values", [], |r| {
            r.get(0)
        })
        .map_err(error)?;
    if count != ApplicationStore::ALL.len() as u32 + 1 {
        return Err("Application configuration set is incomplete or unknown".into());
    }
    for store in ApplicationStore::ALL {
        let value = configuration::read_value(db, &store.current_identity())
            .map_err(error)?
            .value;
        store.validate_current(&value)?;
    }
    let value = configuration::read_value(
        db,
        &crate::commands::agent_availability::RuntimeEntries::storage_identity(),
    )
    .map_err(error)?
    .value;
    let decoded: crate::commands::agent_availability::RuntimeEntries =
        serde_json::from_value(value.clone()).map_err(error)?;
    if serde_json::to_value(&decoded).map_err(error)? != value {
        return Err("Incomplete Agent confirmation store".into());
    }
    sdable_core::project_storage::validate_removal_receipts(db).map_err(error)?;
    Ok(generation)
}

impl StorageUpgradePackage for Package<'_> {
    fn object_id(&self) -> &str {
        "application.layout"
    }
    fn target_version(&self) -> u32 {
        CURRENT_VERSION
    }
    fn committed_version(&self) -> PreparationResult<u32> {
        persistence::regular(self.path).map_err(failure)?;
        let db = Connection::open_with_flags(self.path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e| PREPARATION_SCOPE.source(e))?;
        version(&db).map_err(failure)
    }
    fn validate_committed(&self, version: u32) -> PreparationResult<()> {
        if validate_path(self.path, version).map_err(failure)? != self.generation {
            return Err(PREPARATION_SCOPE.message("Application activation generation mismatch"));
        }
        Ok(())
    }
    fn registered_steps(&self) -> PreparationResult<Vec<StorageUpgradeStep>> {
        Ok(Vec::new())
    }
    fn execute_step(
        &self,
        _step: &StorageUpgradeStep,
        _on_phase: &mut dyn FnMut(String) -> PreparationResult<()>,
    ) -> PreparationResult<()> {
        Err(PREPARATION_SCOPE.message("Unregistered application database step"))
    }
}

pub(super) fn manifest() -> serde_json::Value {
    serde_json::json!({
        "kind":"app.layout",
        "scope":"application",
        "currentDataVersion":CURRENT_VERSION,
        "supportedSources":[],
        "steps":[]
    })
}
