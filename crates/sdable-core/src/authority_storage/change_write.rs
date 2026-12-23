use crate::{
    ProjectId,
    authority::{AuthorityError, ChangeId},
    error::ErrorInput,
    project_storage::ProjectStorageError,
};
use rusqlite::{Connection, OptionalExtension};

pub(crate) fn require_writable_change(
    db: &Connection,
    project: &ProjectId,
    change: &str,
) -> Result<(), ErrorInput> {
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
                serde_json::from_value(super::read::imported_record_from(
                    db,
                    "cleanup_progress",
                    &key,
                    "authority_command_receipts",
                )?)
                .map_err(ErrorInput::source)?;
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
