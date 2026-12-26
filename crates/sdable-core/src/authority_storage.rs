use crate::authority::{AuthorityError, ChangeRecord};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};

mod change_write;
#[cfg(any(test, feature = "test-support"))]
mod import;
mod materials;
#[cfg(any(test, feature = "test-support"))]
mod offline;
pub mod terminal_capture;
pub(crate) mod upgrade_v21;
mod workspace_recovery;

pub(crate) use change_write::require_writable_change;
pub(crate) use workspace_recovery::read_pending_project_workspace_recoveries;

pub(crate) mod read;
mod repository;
pub(crate) mod write;
pub use repository::AuthorityRepository;
pub mod owner;
#[cfg(test)]
pub(crate) use owner::read_lease;
pub(crate) use owner::read_owned_expected;
pub use owner::{OwnerReadError, READ_DEADLINE, read_owned};

pub(crate) fn error(value: impl Into<crate::error::ErrorInput>) -> AuthorityError {
    let cause = value.into();
    if let Some(message) = cause.as_message() {
        AuthorityError::Persistence(message.to_owned())
    } else {
        AuthorityError::Persistence(cause.as_error().to_string()).with_cause(cause)
    }
}

fn json(value: &Value) -> Result<String, AuthorityError> {
    serde_json::to_string(value).map_err(error)
}

pub struct AuthorityReader(Connection);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeSummary {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub stage: String,
    pub execution_state: String,
    pub revision: u64,
}

impl AuthorityReader {
    pub fn open_project(path: &Path, project: &crate::ProjectId) -> Result<Self, AuthorityError> {
        let connection =
            Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(error)?;
        crate::project_storage::ProjectDatabase::verify(&connection, project).map_err(error)?;
        let published: bool = connection
            .query_row(
                "SELECT published FROM authority_storage_meta WHERE singleton=1",
                [],
                |row| row.get(0),
            )
            .map_err(error)?;
        if !published {
            return Err(error("Authority staging data has not been published"));
        }
        Ok(Self(connection))
    }
    pub fn changes_page(
        &self,
        project_id: &str,
        after_id: Option<&str>,
        limit: u32,
    ) -> Result<Vec<ChangeSummary>, AuthorityError> {
        if !(1..=200).contains(&limit) {
            return Err(error("Authority page size must be between 1 and 200"));
        }
        let sql = "SELECT id,?1,title,stage,execution_state,revision FROM changes
             WHERE ?1=(SELECT owner_project_id FROM project_storage_owner WHERE singleton=1)
               AND id>?2 ORDER BY id LIMIT ?3";
        let mut statement = self.0.prepare(sql).map_err(error)?;
        let rows = statement
            .query_map((project_id, after_id.unwrap_or(""), limit), |r| {
                Ok(ChangeSummary {
                    id: r.get(0)?,
                    project_id: r.get(1)?,
                    title: r.get(2)?,
                    stage: r.get(3)?,
                    execution_state: r.get(4)?,
                    revision: {
                        let n: i64 = r.get(5)?;
                        u64::try_from(n)
                            .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(5, n))?
                    },
                })
            })
            .map_err(error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(error)
    }

    pub fn change(&self, id: &str) -> Result<Option<ChangeRecord>, AuthorityError> {
        let transaction = self.0.unchecked_transaction().map_err(error)?;
        let value = read::project_change(&transaction, id)?;
        let result = value
            .map(serde_json::from_value)
            .transpose()
            .map_err(error)?;
        transaction.commit().map_err(error)?;
        Ok(result)
    }

    pub fn cleanup_request(
        &self,
        key: &str,
    ) -> Result<Option<crate::authority::cleanup::CleanupProgress>, AuthorityError> {
        let value = read::object(
            &self.0,
            "change_cleanup_progress",
            write::CLEANUP_FIELDS,
            "request_key",
            key,
        )?;
        let progress: Option<crate::authority::cleanup::CleanupProgress> = value
            .map(serde_json::from_value)
            .transpose()
            .map_err(error)?;
        if let Some(progress) = &progress {
            progress.validate()?;
        }
        Ok(progress)
    }

    pub fn definition(&self, id: &str) -> Result<Option<Value>, AuthorityError> {
        read::definition(&self.0, id)
    }
}

#[cfg(test)]
pub(crate) fn verify_connection(connection: &Connection) -> Result<(), AuthorityError> {
    let version: i64 = connection
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(error)?;
    if version != 6 {
        return Err(error(crate::error::ErrorInput::message(format!(
            "Unsupported Authority schema {version}; stop the app and explicitly convert the complete project data collection before activation"
        ))));
    }
    let imported: i64 = connection
        .query_row(
            "SELECT imported FROM authority_storage_meta WHERE singleton=1",
            [],
            |r| r.get(0),
        )
        .map_err(error)?;
    if imported != 1 {
        return Err(error("Authority import has not been verified"));
    }
    Ok(())
}
