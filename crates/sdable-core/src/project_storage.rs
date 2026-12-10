pub(crate) mod busy;
pub(crate) use busy::BeginWritePolicy;
#[cfg(feature = "test-support")]
pub use busy::after_next_begin_busy_for_test;
#[cfg(feature = "test-support")]
pub use busy::begin_busy_exhausted_deadline_for_test;
pub use busy::is_transient_write_contention;
pub mod observation;
mod read;
pub(crate) use read::read_transaction;
pub(crate) mod service;
#[cfg(test)]
pub(crate) use service::begin_write;
pub(crate) use service::fence_existing;
pub use service::{WriteAdmissionError, activate_project_storage, close_project_storage};
pub(crate) use service::{
    WriteTransaction, admission_closed, begin_write_as_project_expected,
    begin_write_as_project_expected_observed,
};

use crate::{Project, ProjectId, error::ScopedError};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    fmt,
    path::{Path, PathBuf},
    sync::Arc,
};

mod database;
mod filesystem;
pub mod terminal_capture;
mod publication;
mod removal;
mod replacement;
pub use database::{PROJECT_LAYOUT_VERSION, ProjectDatabase, upgrade};
pub use publication::{
    ACTIVATION_SCHEMA_VERSION, ActivationManifest, PreparedProjectData, PublicationKind,
};
pub use removal::{
    ProjectRemovalStore, RemovalPhase, RemovalReceipt, initialize_removal_schema,
    pending_removals_for_maintenance, validate_removal_receipts,
};
#[derive(Debug, Clone)]
pub enum ProjectStorageError {
    NotActivated(PathBuf),
    Missing(PathBuf),
    UnsafePath(PathBuf),
    OwnerMismatch {
        expected: String,
        actual: String,
    },
    MaintenancePending {
        request_id: String,
        phase: replacement::ReplacementPhase,
    },
    Conflict(String),
    Invalid(String),
    Persistence(String),
    Cause(Arc<dyn std::error::Error + Send + Sync>),
    Unsupported(String),
    Callback(ScopedError),
    Caused {
        failure: Box<Self>,
        cause: crate::error::ErrorInput,
    },
}
impl fmt::Display for ProjectStorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotActivated(p) => write!(f, "Project storage is not activated: {}", p.display()),
            Self::Missing(p) => write!(f, "Required Project storage is missing: {}", p.display()),
            Self::UnsafePath(p) => write!(f, "Project storage path is unsafe: {}", p.display()),
            Self::OwnerMismatch { expected, actual } => write!(
                f,
                "Project storage owner mismatch: expected {expected}, got {actual}"
            ),
            Self::MaintenancePending { request_id, phase } => write!(
                f,
                "Project maintenance pending: {request_id} ({phase:?}). Preserve the original files and receipt; settle this request in its original environment."
            ),
            Self::Conflict(s) => write!(f, "Project storage conflict: {s}"),
            Self::Invalid(s) => write!(f, "Invalid Project storage: {s}"),
            Self::Persistence(s) => write!(f, "Project storage persistence failed: {s}"),
            Self::Cause(error) => write!(f, "Project storage persistence failed: {error}"),
            Self::Unsupported(s) => write!(f, "Project storage operation unsupported: {s}"),
            Self::Callback(error) => error.fmt(f),
            Self::Caused { failure, .. } => failure.fmt(f),
        }
    }
}
impl ProjectStorageError {
    pub(crate) fn invalid_input(value: impl Into<crate::error::ErrorInput>) -> Self {
        let cause = value.into();
        if let Some(message) = cause.as_message() {
            return Self::Invalid(message.to_owned());
        }
        if let Some(existing) = cause.find_source::<Self>() {
            return existing.clone();
        }
        Self::Invalid(cause.as_error().to_string()).with_cause(cause)
    }

    pub fn with_cause(self, cause: impl Into<crate::error::ErrorInput>) -> Self {
        Self::Caused {
            failure: Box::new(self),
            cause: cause.into(),
        }
    }

    pub fn root_failure(&self) -> &Self {
        match self {
            Self::Caused { failure, .. } => failure.root_failure(),
            other => other,
        }
    }
}

impl std::error::Error for ProjectStorageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Callback(error) => Some(error),
            Self::Cause(error) => Some(error.as_ref()),
            Self::Caused { cause, .. } => Some(cause.as_error()),
            _ => None,
        }
    }
}
impl From<crate::managed_storage::StorageError> for ProjectStorageError {
    fn from(error: crate::managed_storage::StorageError) -> Self {
        Self::Cause(Arc::new(error))
    }
}
impl From<std::io::Error> for ProjectStorageError {
    fn from(error: std::io::Error) -> Self {
        Self::Cause(Arc::new(error))
    }
}
pub(super) fn failure(
    error: impl std::error::Error + Send + Sync + 'static,
) -> ProjectStorageError {
    ProjectStorageError::Cause(Arc::new(error))
}
pub(super) type Result<T> = std::result::Result<T, ProjectStorageError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectDataPaths {
    pub database: PathBuf,
    pub project_id: ProjectId,
    pub management_root: PathBuf,
    pub root: PathBuf,
    pub authority: PathBuf,
    pub sessions: PathBuf,
    pub resources: PathBuf,
    pub config: PathBuf,
    pub principles: PathBuf,
    pub guide: PathBuf,
    pub runtime: PathBuf,
    pub action_journal: PathBuf,
    pub activation: PathBuf,
}
impl ProjectDataPaths {
    pub fn validate_for_maintenance(&self) -> Result<ActivationManifest> {
        replacement::refuse_pending(self)?;
        if self.root.try_exists().map_err(failure)? {
            filesystem::check_tree(&self.root)?;
        }
        let activation = publication::validate_active_unfenced(self)?;
        publication::validate_publication_metadata(self, &activation)?;
        Ok(activation)
    }
    pub(crate) fn validate_active_for_observation(&self) -> Result<ActivationManifest> {
        publication::validate_active_unfenced(self)
    }
    pub fn for_project(project: &Project) -> Result<Self> {
        if project.id.as_str().is_empty() {
            return Err(ProjectStorageError::Invalid(
                "Project identity is empty".into(),
            ));
        }
        let management = filesystem::existing_directory(&project.management_path)?;
        Self::at(&project.id, &management, management.join("data"))
    }
    pub(super) fn at(id: &ProjectId, management: &Path, root: PathBuf) -> Result<Self> {
        if root.parent() != Some(management) {
            return Err(ProjectStorageError::UnsafePath(root));
        }
        filesystem::check_path(management, &root, false)?;
        Ok(Self {
            project_id: id.clone(),
            management_root: management.into(),
            database: root.join("project.sqlite3"),
            authority: root.join("authority.sqlite3"),
            sessions: root.join("sessions.sqlite3"),
            resources: root.join("resources"),
            config: root.join("config"),
            principles: root.join("config/principles.json"),
            guide: root.join("config/guides.json"),
            runtime: root.join("config/runtime.json"),
            action_journal: root.join("action-journal"),
            activation: root.join("activation.json"),
            root,
        })
    }
    pub fn validate_active(&self) -> Result<ActivationManifest> {
        publication::validate_active(self)
    }
    pub fn validate_path(&self, path: &Path, must_exist: bool) -> Result<()> {
        filesystem::check_path(&self.management_root, path, must_exist)?;
        if !path.starts_with(&self.root) {
            return Err(ProjectStorageError::UnsafePath(path.into()));
        }
        Ok(())
    }
}

pub fn project_lease_path(project: &Project) -> Result<PathBuf> {
    let paths = ProjectDataPaths::for_project(project)?;
    Ok(paths.management_root.join(".project-data-owner"))
}

pub fn validate_owner(db: &Connection, project: &ProjectId) -> Result<()> {
    let owner: String = db
        .query_row(
            "SELECT owner_project_id FROM project_storage_owner WHERE singleton=1",
            [],
            |row| row.get(0),
        )
        .map_err(failure)?;
    if owner != project.as_str() {
        return Err(ProjectStorageError::OwnerMismatch {
            expected: project.as_str().into(),
            actual: owner,
        });
    }
    Ok(())
}

pub(crate) fn require_writable_change(
    db: &Connection,
    project: &ProjectId,
    change: &str,
) -> std::result::Result<(), crate::error::ErrorInput> {
    use crate::authority::{AuthorityError, ChangeId};
    if db.is_autocommit() {
        return Err(
            ProjectStorageError::Invalid("Change write requires a transaction".into()).into(),
        );
    }
    let state: Option<(String, bool)> = db
        .query_row(
            "SELECT c.stage, EXISTS(SELECT 1 FROM change_cleanup_progress p
             WHERE p.project_id=?1 AND p.change_id=c.id AND p.result_json IS NULL)
         FROM changes c JOIN project_storage_owner o ON o.singleton=1
         WHERE o.owner_project_id=?1 AND c.id=?2",
            rusqlite::params![project.as_str(), change],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    match state {
        None => Err(AuthorityError::ChangeNotFound(ChangeId::from(change.to_owned())).into()),
        Some((_, true)) => {
            use crate::authority::cleanup::{
                CleanupConflictAttempt, CleanupProgress, OrdinaryMutationOperation,
            };
            let key: String = db.query_row(
                "SELECT request_key FROM change_cleanup_progress WHERE project_id=?1 AND change_id=?2 AND result_json IS NULL",
                rusqlite::params![project.as_str(), change],
                |row| row.get(0),
            )?;
            let progress: CleanupProgress =
                serde_json::from_value(crate::authority_storage::read::imported_record_from(
                    db,
                    "cleanup_progress",
                    &key,
                    "authority_command_receipts",
                )?)
                .map_err(crate::error::ErrorInput::source)?;
            Err(progress
                .conflict(
                    CleanupConflictAttempt::OrdinaryMutation(OrdinaryMutationOperation::Update),
                    format!("Change cleanup has been accepted for {change}"),
                )
                .into())
        }
        Some((stage, false)) if stage == "Cancelled" => {
            Err(AuthorityError::FrozenChange(ChangeId::from(change.to_owned())).into())
        }
        Some(_) => Ok(()),
    }
}

pub type DatabaseIdentity = (u64, u64);

pub(crate) fn database_identity(path: &Path) -> std::io::Result<DatabaseIdentity> {
    let metadata = std::fs::metadata(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok((metadata.dev(), metadata.ino()))
    }
    #[cfg(not(unix))]
    {
        let modified = metadata
            .modified()?
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
            .try_into()
            .map_err(|_| std::io::Error::other("Project database timestamp is too large"))?;
        Ok((metadata.len(), modified))
    }
}

pub fn bind_new_database_owner(db: &mut Connection, project: &ProjectId) -> Result<()> {
    if project.as_str().is_empty() {
        return Err(ProjectStorageError::Invalid(
            "Project identity is empty".into(),
        ));
    }
    let transaction = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(failure)?;
    transaction
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS project_storage_owner (
           singleton INTEGER PRIMARY KEY CHECK(singleton=1),
           owner_project_id TEXT NOT NULL CHECK(length(owner_project_id)>0)
         );",
        )
        .map_err(failure)?;
    let owner: Option<String> = transaction
        .query_row(
            "SELECT owner_project_id FROM project_storage_owner WHERE singleton=1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(failure)?;
    match owner {
        Some(actual) if actual != project.as_str() => {
            return Err(ProjectStorageError::OwnerMismatch {
                expected: project.as_str().into(),
                actual,
            });
        }
        Some(_) => {}
        None => {
            transaction
                .execute(
                    "INSERT INTO project_storage_owner(singleton,owner_project_id) VALUES(1,?1)",
                    [project.as_str()],
                )
                .map_err(failure)?;
        }
    }
    transaction.commit().map_err(failure)
}

#[cfg(test)]
mod tests;
