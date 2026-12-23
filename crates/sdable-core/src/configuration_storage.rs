use crate::managed_storage::{OwnerScope, Revision, Snapshot, StorageError, WriterLease};
mod envelope;
pub mod historical;
mod projection;
pub use envelope::{ConfigurationIdentity, serialize_current, serialize_with_revision};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

type Result<T> = std::result::Result<T, StorageError>;
type Validator<T> = dyn Fn(&T) -> std::result::Result<(), String> + Send + Sync;

pub fn node_runtime_identity() -> ConfigurationIdentity {
    ConfigurationIdentity::application("app.node-runtime")
}

pub fn initialize_schema(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE configuration_values (
        kind TEXT PRIMARY KEY NOT NULL,
        envelope BLOB NOT NULL,
        checksum TEXT NOT NULL
    ) STRICT;",
    )
    .map_err(sql_error)
}

pub fn insert_initial(
    db: &Connection,
    identity: &ConfigurationIdentity,
    value: &Value,
) -> Result<()> {
    let (_, bytes) = serialize_current(identity, value, |_| Ok(()))?;
    db.execute(
        "INSERT INTO configuration_values(kind,envelope,checksum) VALUES(?1,?2,?3)",
        (&identity.kind, &bytes, checksum(&bytes)),
    )
    .map_err(sql_error)?;
    Ok(())
}

pub fn read_value(db: &Connection, identity: &ConfigurationIdentity) -> Result<Snapshot<Value>> {
    read_typed(db, identity, &|_| Ok(()), &[]).map(|(value, _)| value)
}

pub fn write_snapshot(
    db: &Connection,
    identity: &ConfigurationIdentity,
    snapshot: &Snapshot<Value>,
) -> Result<()> {
    let bytes = serialize_with_revision(identity, &snapshot.value, &snapshot.revision, |_| Ok(()))?;
    let changed = db
        .execute(
            "UPDATE configuration_values SET envelope=?1,checksum=?2 WHERE kind=?3",
            (&bytes, checksum(&bytes), &identity.kind),
        )
        .map_err(sql_error)?;
    if changed != 1 {
        return Err(StorageError::Missing);
    }
    Ok(())
}

pub fn verify_stored_checksums(db: &Connection) -> Result<()> {
    let mut query = db
        .prepare("SELECT kind,envelope,checksum FROM configuration_values")
        .map_err(sql_error)?;
    let mut rows = query.query([]).map_err(sql_error)?;
    while let Some(row) = rows.next().map_err(sql_error)? {
        let bytes: Vec<u8> = row.get(1).map_err(sql_error)?;
        let stored: String = row.get(2).map_err(sql_error)?;
        if checksum(&bytes) != stored {
            let kind: String = row.get(0).map_err(sql_error)?;
            return Err(StorageError::Corrupt(format!(
                "Configuration checksum differs for {kind}"
            )));
        }
    }
    Ok(())
}

fn checksum(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn sql_error(error: rusqlite::Error) -> StorageError {
    match &error {
        rusqlite::Error::SqliteFailure(code, _)
            if matches!(
                code.code,
                rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
            ) =>
        {
            StorageError::Busy.with_cause(error)
        }
        _ => {
            StorageError::Corrupt("configuration SQLite operation failed".into()).with_cause(error)
        }
    }
}
fn project_owner_error(error: crate::error::ErrorInput) -> StorageError {
    let owner_error = error.find_source::<crate::authority_storage::OwnerReadError>();
    if owner_error.is_some_and(|error| *error == crate::authority_storage::OwnerReadError::Busy) {
        StorageError::Busy.with_cause(error)
    } else if owner_error
        .is_some_and(|error| *error == crate::authority_storage::OwnerReadError::Closed)
        || matches!(
            error.find_source::<crate::project_storage::ProjectStorageError>(),
            Some(
                crate::project_storage::ProjectStorageError::Conflict(_)
                    | crate::project_storage::ProjectStorageError::OwnerMismatch { .. }
                    | crate::project_storage::ProjectStorageError::Unsupported(_)
                    | crate::project_storage::ProjectStorageError::NotActivated(_)
            )
        )
    {
        StorageError::Fenced.with_cause(error)
    } else {
        StorageError::Corrupt("Project configuration owner read failed".into()).with_cause(error)
    }
}
fn project_write_error(error: crate::error::ErrorInput) -> StorageError {
    let admission = error.find_source::<crate::project_storage::service::WriteAdmissionError>();
    if crate::project_storage::is_transient_write_contention(&error) {
        StorageError::Busy.with_cause(error)
    } else if matches!(
        admission,
        Some(
            crate::project_storage::service::WriteAdmissionError::Closed
                | crate::project_storage::service::WriteAdmissionError::Poisoned
        )
    ) || matches!(
        error.find_source::<crate::project_storage::ProjectStorageError>(),
        Some(
            crate::project_storage::ProjectStorageError::Conflict(_)
                | crate::project_storage::ProjectStorageError::OwnerMismatch { .. }
        )
    ) {
        StorageError::Fenced.with_cause(error)
    } else {
        StorageError::Corrupt("configuration SQLite operation failed".into()).with_cause(error)
    }
}
fn read_project_value<T: Serialize + DeserializeOwned>(
    path: &Path,
    project: &crate::ProjectId,
    identity: &ConfigurationIdentity,
    validate: &dyn Fn(&T) -> std::result::Result<(), String>,
    retired_fields: &[&str],
) -> Result<(Snapshot<T>, Vec<u8>)> {
    crate::authority_storage::read_owned(
        path,
        project,
        crate::authority_storage::READ_DEADLINE,
        |repository| {
            Ok(read_typed::<T>(
                &repository.db,
                identity,
                validate,
                retired_fields,
            ))
        },
    )
    .map_err(project_owner_error)?
}

fn read_typed<T: Serialize + DeserializeOwned>(
    db: &Connection,
    identity: &ConfigurationIdentity,
    validate: &dyn Fn(&T) -> std::result::Result<(), String>,
    retired_fields: &[&str],
) -> Result<(Snapshot<T>, Vec<u8>)> {
    let bytes: Option<Vec<u8>> = db
        .query_row(
            "SELECT envelope FROM configuration_values WHERE kind=?1",
            [&identity.kind],
            |row| row.get(0),
        )
        .optional()
        .map_err(sql_error)?;
    let bytes = bytes.ok_or(StorageError::Missing)?;
    let snapshot = envelope::decode_retiring(&bytes, identity, validate, retired_fields)?;
    Ok((snapshot, bytes))
}

pub fn acquire_writer(path: &Path, identity: &ConfigurationIdentity) -> Result<WriterLease> {
    let filename = path.file_name().ok_or(StorageError::InvalidIdentity)?;
    let mut lease_key = Sha256::new();
    lease_key.update(filename.as_encoded_bytes());
    lease_key.update([0]);
    lease_key.update(identity.kind.as_bytes());
    let logical_path = path.with_file_name(format!(".configuration-{:x}", lease_key.finalize()));
    WriterLease::try_acquire(&logical_path)
}

enum State {
    Application(Connection),
    Project,
}
pub struct SqliteConfiguration<T> {
    path: PathBuf,
    file_identity: (u64, u64),
    identity: ConfigurationIdentity,
    validate: Box<Validator<T>>,
    retired_fields: &'static [&'static str],
    state: Mutex<State>,
    _lease: WriterLease,
    fenced: AtomicBool,
}
impl<T: Clone + Serialize + DeserializeOwned> SqliteConfiguration<T> {
    pub fn open(
        path: impl Into<PathBuf>,
        identity: ConfigurationIdentity,
        validate: impl Fn(&T) -> std::result::Result<(), String> + Send + Sync + 'static,
    ) -> Result<Self> {
        Self::open_with_retired(path, identity, validate, &[])
    }
    pub fn open_with_retired(
        path: impl Into<PathBuf>,
        identity: ConfigurationIdentity,
        validate: impl Fn(&T) -> std::result::Result<(), String> + Send + Sync + 'static,
        retired_fields: &'static [&'static str],
    ) -> Result<Self> {
        let path = path.into();
        let file_identity = file_identity(&path)?;
        let lease = acquire_writer(&path, &identity)?;
        let project = matches!(
            identity.owner,
            crate::managed_storage::OwnerScope::Project { .. }
        );
        let state = if project {
            let project = match &identity.owner {
                OwnerScope::Project { project_id } => crate::ProjectId::from(project_id.clone()),
                _ => return Err(StorageError::InvalidIdentity),
            };
            read_project_value::<T>(&path, &project, &identity, &validate, retired_fields)?;
            State::Project
        } else {
            let db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_WRITE)
                .map_err(sql_error)?;
            db.busy_timeout(Duration::from_secs(5)).map_err(sql_error)?;
            db.execute_batch(
                "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;",
            )
            .map_err(sql_error)?;
            read_typed::<T>(&db, &identity, &validate, retired_fields)?;
            State::Application(db)
        };
        Ok(Self {
            fenced: AtomicBool::new(false),
            path,
            file_identity,
            identity,
            validate: Box::new(validate),
            retired_fields,
            state: Mutex::new(state),
            _lease: lease,
        })
    }
    pub fn snapshot(&self) -> Result<Snapshot<T>> {
        self.verified_snapshot()
    }
    pub fn verified_snapshot(&self) -> Result<Snapshot<T>> {
        self.check_generation()?;
        let snapshot = if let OwnerScope::Project { project_id } = &self.identity.owner {
            let project = crate::ProjectId::from(project_id.clone());
            read_project_value::<T>(
                &self.path,
                &project,
                &self.identity,
                &*self.validate,
                self.retired_fields,
            )
            .map(|(snapshot, _)| snapshot)?
        } else {
            let db = Connection::open_with_flags(&self.path, OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(sql_error)?;
            read_typed(&db, &self.identity, &*self.validate, self.retired_fields)?.0
        };
        self.check_generation()?;
        Ok(snapshot)
    }
    pub fn update(
        &self,
        expected: &Revision,
        mutate: impl FnOnce(&mut T) -> std::result::Result<(), String>,
    ) -> Result<Snapshot<T>> {
        let mut state = self.state.lock().map_err(|_| StorageError::Poisoned)?;
        self.check_generation()?;
        let (current, before) = match &*state {
            State::Application(db) => {
                read_typed(db, &self.identity, &*self.validate, self.retired_fields)?
            }
            State::Project => {
                let project = match &self.identity.owner {
                    OwnerScope::Project { project_id } => {
                        crate::ProjectId::from(project_id.clone())
                    }
                    _ => return Err(StorageError::InvalidIdentity),
                };
                read_project_value::<T>(
                    &self.path,
                    &project,
                    &self.identity,
                    &*self.validate,
                    self.retired_fields,
                )?
            }
        };
        if current.revision != *expected {
            return Err(StorageError::Conflict);
        }
        let mut value = current.value;
        mutate(&mut value).map_err(StorageError::Mutation)?;
        let (candidate, bytes) = serialize_current(&self.identity, &value, &*self.validate)?;
        let tx = match &mut *state {
            State::Application(db) => crate::project_storage::WriteTransaction::Local(
                db.transaction_with_behavior(TransactionBehavior::Immediate)
                    .map_err(sql_error)?,
            ),
            State::Project => {
                let project = match &self.identity.owner {
                    OwnerScope::Project { project_id } => {
                        crate::ProjectId::from(project_id.clone())
                    }
                    _ => return Err(StorageError::InvalidIdentity),
                };
                crate::project_storage::begin_write_as_project_expected(
                    &self.path,
                    &project,
                    self.file_identity,
                    crate::project_storage::BeginWritePolicy::ORDINARY.for_domain(
                        match self.identity.kind.as_str() {
                            "project.runtime" => "runtime",
                            "project.guides" => "guide",
                            "project.principles" => "behavior",
                            _ => "configuration",
                        },
                    ),
                )
                .map_err(project_write_error)?
            }
        };
        let changed = tx.execute(
            "UPDATE configuration_values SET envelope=?1,checksum=?2 WHERE kind=?3 AND envelope=?4",
            (&bytes, checksum(&bytes), &self.identity.kind, &before),
        ).map_err(sql_error)?;
        if changed != 1 {
            return Err(StorageError::Conflict);
        }
        if let Err(error) = tx.commit() {
            self.fenced.store(true, Ordering::Release);
            return Err(
                StorageError::CommitUncertain("configuration SQLite commit failed".into())
                    .with_cause(error),
            );
        }
        if file_identity(&self.path)? != self.file_identity {
            self.fenced.store(true, Ordering::Release);
            return Err(StorageError::Fenced);
        }
        Ok(candidate)
    }
    fn check_generation(&self) -> Result<()> {
        if self.fenced.load(Ordering::Acquire) || file_identity(&self.path)? != self.file_identity {
            return Err(StorageError::Fenced);
        }
        Ok(())
    }
}
fn file_identity(path: &Path) -> Result<(u64, u64)> {
    let metadata = std::fs::symlink_metadata(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            StorageError::Missing
        } else {
            StorageError::Io(error)
        }
    })?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(StorageError::InvalidIdentity);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok((metadata.dev(), metadata.ino()))
    }
    #[cfg(not(unix))]
    {
        Err(StorageError::UnsupportedPlatform)
    }
}

#[cfg(test)]
mod tests;
