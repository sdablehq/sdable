use super::*;
use crate::storage_upgrade::{StorageUpgradePackage, StorageUpgradeStep};
use rusqlite::{Connection, OpenFlags};
use sdable_core::principle::{PrincipleScope, migration};

pub(super) const CURRENT_VERSION: u32 = 2;
fn principle_step() -> StorageUpgradeStep {
    StorageUpgradeStep {
        id: "app.layout.1-to-2".into(),
        source_version: 1,
        target_version: 2,
    }
}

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
    validate_contents(&db, version)
}

fn version(db: &Connection) -> Result<u32> {
    let layout = db
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(error)?;
    if !matches!(layout, 1..=CURRENT_VERSION) {
        return Err(ApplicationStorageFailure::message(format!(
            "Unsupported application database layout {layout}; supported versions are 1 through {CURRENT_VERSION}"
        )));
    }
    Ok(layout)
}

pub fn validate_current_application(
    db: &Connection,
) -> std::result::Result<(), crate::response::AppError> {
    if version(db).map_err(failure)? != CURRENT_VERSION {
        return Err(failure("Application upgrade required"));
    }
    validate_contents(db, CURRENT_VERSION).map_err(failure)?;
    configuration::verify_stored_checksums(db).map_err(failure)
}

fn validate_contents(db: &Connection, layout: u32) -> Result<String> {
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
        if layout == 1 && store == ApplicationStore::Principles {
            migration::inspect(&value, &PrincipleScope::Global)?;
        } else {
            store.validate_current(&value)?;
        }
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
        Ok(vec![principle_step()])
    }
    fn execute_step(
        &self,
        step: &StorageUpgradeStep,
        on_phase: &mut dyn FnMut(String) -> PreparationResult<()>,
    ) -> PreparationResult<()> {
        if step != &principle_step() {
            return Err(failure("Unregistered application database step"));
        }
        on_phase("Backup".into())?;
        let parent = self
            .path
            .parent()
            .ok_or_else(|| failure("Missing application directory"))?;
        let mut db = Connection::open_with_flags(self.path, OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(|e| PREPARATION_SCOPE.source(e))?;
        let backup = parent.join(format!(
            "app-before-upgrade-{}.sqlite3",
            uuid::Uuid::new_v4()
        ));
        let staged =
            tempfile::NamedTempFile::new_in(parent).map_err(|e| PREPARATION_SCOPE.source(e))?;
        persistence::backup_database(&db, staged.path()).map_err(failure)?;
        staged
            .persist_noclobber(backup)
            .map_err(|e| PREPARATION_SCOPE.source(e))?;
        native_filesystem::sync_directory(parent)
            .map_err(error)
            .map_err(failure)?;
        on_phase("Convert".into())?;
        db.execute_batch("PRAGMA synchronous=FULL;")
            .map_err(|e| PREPARATION_SCOPE.source(e))?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| PREPARATION_SCOPE.source(e))?;
        if version(&tx).map_err(failure)? != step.source_version
            || validate_contents(&tx, step.source_version).map_err(failure)? != self.generation
        {
            return Err(failure("Application source changed before upgrade"));
        }
        migration::convert(&tx, &PrincipleScope::Global).map_err(failure)?;
        tx.pragma_update(None, "user_version", step.target_version)
            .map_err(|e| PREPARATION_SCOPE.source(e))?;
        validate_current_application(&tx)?;
        tx.commit().map_err(|e| PREPARATION_SCOPE.source(e))
    }
}

pub(super) fn manifest() -> serde_json::Value {
    let step = principle_step();
    serde_json::json!({
        "kind":"app.layout",
        "scope":"application",
        "currentDataVersion":CURRENT_VERSION,
        "supportedSources":[step.source_version],
        "steps":[{"id":step.id,"from":step.source_version,"to":step.target_version}]
    })
}
