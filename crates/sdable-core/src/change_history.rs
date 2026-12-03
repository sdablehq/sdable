use crate::authority_storage::error;
use crate::{
    ProjectId,
    authority::{AuthorityError, ChangeId},
};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

mod model;
mod paging;
mod producers;
mod query;
mod read_projection;
mod storage;
mod stream;
mod work;
pub use model::*;
pub use paging::*;
pub use producers::{action_facts, created_fact};
pub use query::{detail, query};
pub use read_projection::*;
pub use storage::{append, delete, import_fact, initialize_schema, remove};
pub use work::append_work_changes;

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_PAGE_SIZE: u32 = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryCursor {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub history_version: u64,
    pub after_sequence: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryQuery {
    pub limit: u32,
    pub cursor: Option<HistoryCursor>,
}
impl Default for HistoryQuery {
    fn default() -> Self {
        Self {
            limit: 30,
            cursor: None,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistorySummary {
    pub event_id: String,
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub sequence: u64,
    pub kind: String,
    pub schema_version: u32,
    pub source: HistorySource,
    pub occurred_at_ms: Option<u64>,
    pub recorded_at_ms: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEvent {
    pub history_version: u64,
    #[serde(flatten)]
    pub summary: HistorySummary,
    pub data: HistoryData,
    pub applicability: HistoryApplicability,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HistoryApplicability {
    Current,
    Historical,
    Unknown,
    NotApplicable,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPage {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub history_version: u64,
    pub complete_from_sequence: Option<u64>,
    pub has_earlier_gap: bool,
    pub items: Vec<HistorySummary>,
    pub observed_last_sequence: u64,
    pub has_raw_events: bool,
    pub end_cursor: Option<HistoryCursor>,
    pub next_cursor: Option<HistoryCursor>,
    pub current_revision: u64,
    pub current_definition_revision: Option<u64>,
    pub current_candidate_basis: Option<String>,
}

fn transaction_required(db: &Connection) -> Result<(), AuthorityError> {
    if db.is_autocommit() {
        return Err(error(
            "History mutation requires the owning SQL transaction",
        ));
    }
    Ok(())
}
fn now_ms() -> Result<u64, AuthorityError> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(error)?;
    u64::try_from(now.as_millis()).map_err(error)
}
fn identity(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<String, AuthorityError> {
    let row: Option<(String, String)> = db
        .query_row(
            &format!(
                "SELECT {},stage FROM changes WHERE id=?1",
                crate::authority_storage::read::PROJECT_OWNER
            ),
            [change.as_str()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(error)?;
    let Some((owner, stage)) = row else {
        return Err(AuthorityError::ChangeNotFound(change.clone()));
    };
    if owner != project.as_str() {
        return Err(AuthorityError::ProjectMismatch);
    }
    Ok(stage)
}
fn json(value: &impl Serialize) -> Result<String, AuthorityError> {
    serde_json::to_string(value).map_err(error)
}
fn sql_number(value: u64) -> Result<i64, AuthorityError> {
    i64::try_from(value).map_err(error)
}

#[cfg(test)]
mod tests;
