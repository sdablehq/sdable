use super::{ProjectStorageError, Result, bind_new_database_owner, failure, validate_owner};
use crate::ProjectId;
use crate::configuration_storage::ConfigurationIdentity;
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use std::{fs, path::Path, time::Duration};

pub const PROJECT_LAYOUT_VERSION: i64 = upgrade::STEPS[upgrade::STEPS.len() - 1].to as i64;
mod schema;
pub mod upgrade;

pub struct ProjectDatabase;

impl ProjectDatabase {
    pub fn verify_empty_new_project(path: &Path, project: &ProjectId) -> Result<()> {
        let db = Self::open(path, project)?;
        let mut tables = db.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT GLOB 'sqlite_*' ORDER BY name").map_err(failure)?;
        let names = tables
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(failure)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(failure)?;
        for name in names {
            if matches!(
                name.as_str(),
                "project_storage_owner" | "authority_storage_meta" | "configuration_values"
            ) {
                continue;
            }
            let quoted = name.replace('"', "\"\"");
            let occupied: bool = db
                .query_row(
                    &format!("SELECT EXISTS(SELECT 1 FROM \"{quoted}\" LIMIT 1)"),
                    [],
                    |row| row.get(0),
                )
                .map_err(failure)?;
            if occupied {
                return Err(ProjectStorageError::Conflict(format!(
                    "New Project staging contains {name} records"
                )));
            }
        }
        let expected = [
            (
                crate::runtime::RuntimeStore::storage_identity(project),
                serde_json::to_value(crate::runtime::RuntimeStore::default()).map_err(failure)?,
            ),
            (
                crate::principle::PrincipleStore::storage_identity(project),
                serde_json::to_value(crate::principle::PrincipleStore::default())
                    .map_err(failure)?,
            ),
            (
                crate::guide::GuideStore::storage_identity(project),
                serde_json::to_value(crate::guide::GuideStore::default()).map_err(failure)?,
            ),
        ];
        let count: i64 = db
            .query_row("SELECT COUNT(*) FROM configuration_values", [], |row| {
                row.get(0)
            })
            .map_err(failure)?;
        if count != expected.len() as i64 {
            return Err(ProjectStorageError::Conflict(
                "New Project staging configuration set changed".into(),
            ));
        }
        for (identity, value) in expected {
            let stored =
                crate::configuration_storage::read_value(&db, &identity).map_err(failure)?;
            if stored.value != value {
                return Err(ProjectStorageError::Conflict(format!(
                    "New Project staging {} changed",
                    identity.kind
                )));
            }
        }
        Ok(())
    }
    pub fn create(path: &Path, project: &ProjectId) -> Result<()> {
        let values = vec![
            (
                crate::runtime::RuntimeStore::storage_identity(project),
                serde_json::to_value(crate::runtime::RuntimeStore::default()).map_err(failure)?,
            ),
            (
                crate::principle::PrincipleStore::storage_identity(project),
                serde_json::to_value(crate::principle::PrincipleStore::default())
                    .map_err(failure)?,
            ),
            (
                crate::guide::GuideStore::storage_identity(project),
                serde_json::to_value(crate::guide::GuideStore::default()).map_err(failure)?,
            ),
        ];
        Self::create_with_values(path, project, values)
    }

    pub(crate) fn create_with_values(
        path: &Path,
        project: &ProjectId,
        values: Vec<(ConfigurationIdentity, serde_json::Value)>,
    ) -> Result<()> {
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(failure)?;
        let result = (|| {
            let mut db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
                .map_err(failure)?;
            db.busy_timeout(Duration::from_secs(5)).map_err(failure)?;
            db.execute_batch(
                "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;",
            )
            .map_err(failure)?;
            bind_new_database_owner(&mut db, project)?;
            let tx = db
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(failure)?;
            schema::initialize(&tx)?;
            for (identity, value) in values {
                crate::configuration_storage::insert_initial(&tx, &identity, &value)
                    .map_err(failure)?;
            }
            tx.execute_batch(&format!("PRAGMA user_version={PROJECT_LAYOUT_VERSION};"))
                .map_err(failure)?;
            tx.commit().map_err(failure)?;
            db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
                .map_err(failure)?;
            db.close().map_err(|(_, error)| failure(error))?;
            fs::File::open(path)
                .and_then(|file| file.sync_all())
                .map_err(failure)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(path);
        }
        result
    }

    pub fn open(path: &Path, project: &ProjectId) -> Result<Connection> {
        Self::open_version(path, project, PROJECT_LAYOUT_VERSION)
    }

    pub fn open_read(path: &Path, project: &ProjectId) -> Result<Connection> {
        let db = Self::read_connection(path)?;
        Self::verify(&db, project)?;
        Ok(db)
    }

    fn read_connection(path: &Path) -> Result<Connection> {
        Self::validate_database_paths(path)?;
        let db =
            Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(failure)?;
        db.busy_timeout(Duration::from_secs(5)).map_err(failure)?;
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA query_only=ON;")
            .map_err(failure)?;
        Ok(db)
    }

    pub(super) fn validate_database_paths(path: &Path) -> Result<()> {
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let candidate = path.with_file_name(format!(
                "{}{}",
                path.file_name()
                    .and_then(|name| name.to_str())
                    .ok_or_else(|| ProjectStorageError::UnsafePath(path.into()))?,
                suffix
            ));
            match fs::symlink_metadata(&candidate) {
                Ok(meta) if meta.is_file() && !meta.file_type().is_symlink() => {}
                Ok(_) => return Err(ProjectStorageError::UnsafePath(candidate)),
                Err(error)
                    if !suffix.is_empty() && error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) if suffix.is_empty() && error.kind() == std::io::ErrorKind::NotFound => {
                    return Err(ProjectStorageError::Missing(candidate));
                }
                Err(error) => return Err(failure(error)),
            }
        }
        Ok(())
    }

    fn open_version(path: &Path, project: &ProjectId, version: i64) -> Result<Connection> {
        Self::validate_database_paths(path)?;
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(failure)?;
        db.busy_timeout(Duration::from_secs(5)).map_err(failure)?;
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;")
            .map_err(failure)?;
        Self::verify_version(&db, project, version)?;
        db.execute_batch("PRAGMA journal_mode=WAL;")
            .map_err(failure)?;
        Ok(db)
    }

    pub fn verify(db: &Connection, project: &ProjectId) -> Result<()> {
        Self::verify_version(db, project, PROJECT_LAYOUT_VERSION)
    }

    fn verify_version(db: &Connection, project: &ProjectId, expected_version: i64) -> Result<()> {
        let version: i64 = db
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(failure)?;
        if version != expected_version {
            return Err(ProjectStorageError::Unsupported(format!(
                "Project database layout {version} is not the supported formal format {expected_version}"
            )));
        }
        Self::verify_format(db, project)
    }

    pub(crate) fn verify_format(db: &Connection, project: &ProjectId) -> Result<()> {
        validate_owner(db, project)?;
        for table in [
            "authority_command_receipts",
            "session_command_receipts",
            "configuration_values",
        ] {
            let exists: bool = db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
                    [table],
                    |row| row.get(0),
                )
                .map_err(failure)?;
            if !exists {
                return Err(ProjectStorageError::Invalid(format!(
                    "Missing Project table {table}"
                )));
            }
        }
        schema::verify(db)?;
        let config_columns = db
            .prepare("PRAGMA table_info(configuration_values)")
            .map_err(failure)?
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, bool>(3)?,
                    row.get::<_, i64>(5)?,
                ))
            })
            .map_err(failure)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(failure)?;
        if config_columns
            != [
                ("kind".into(), "TEXT".into(), true, 1),
                ("envelope".into(), "BLOB".into(), true, 0),
                ("checksum".into(), "TEXT".into(), true, 0),
            ]
        {
            return Err(ProjectStorageError::Invalid(
                "Project configuration columns or key constraint changed".into(),
            ));
        }
        let configured: i64 = db
            .query_row("SELECT COUNT(*) FROM configuration_values", [], |row| {
                row.get(0)
            })
            .map_err(failure)?;
        if configured != 3 {
            return Err(ProjectStorageError::Invalid(
                "Project configuration row set differs from the registered domains".into(),
            ));
        }
        crate::storage_compatibility::project_current::validate_configurations(db, project)?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../../../quality/cases/rust/sdable-core/project_storage/database/tests.rs"]
mod tests;
