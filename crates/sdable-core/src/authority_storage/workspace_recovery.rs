use super::*;
use crate::{
    ProjectId,
    authority::{
        AttemptId, ChangeId, EffectReceipt, WorkspaceId, WorkspaceRecoveryBasis,
        WorkspaceRecoveryScope,
    },
};
use rusqlite::OptionalExtension;

impl AuthorityReader {
    pub fn pending_workspace_recoveries(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<(EffectReceipt, WorkspaceRecoveryBasis)>, AuthorityError> {
        pending_workspace_recoveries(&self.0, project, read::PROJECT_OWNER)
    }
}

pub(crate) fn read_pending_project_workspace_recoveries(
    db: &Connection,
    project: &ProjectId,
) -> Result<Vec<(EffectReceipt, WorkspaceRecoveryBasis)>, AuthorityError> {
    let published: bool = db
        .query_row(
            "SELECT published FROM authority_storage_meta WHERE singleton=1",
            [],
            |row| row.get(0),
        )
        .map_err(error)?;
    if !published {
        return Err(error("Authority staging data has not been published"));
    }
    pending_workspace_recoveries(db, project, read::PROJECT_OWNER)
}

fn pending_workspace_recoveries(
    db: &Connection,
    project: &ProjectId,
    owner: &str,
) -> Result<Vec<(EffectReceipt, WorkspaceRecoveryBasis)>, AuthorityError> {
    let tx = db.unchecked_transaction().map_err(error)?;
    let mut statement = tx
        .prepare("SELECT id FROM effect_receipts WHERE project_id=?1 ORDER BY id")
        .map_err(error)?;
    let ids = statement
        .query_map([project.as_str()], |row| row.get::<_, String>(0))
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    drop(statement);
    let mut by_change: BTreeMap<String, Vec<EffectReceipt>> = BTreeMap::new();
    for id in ids {
        let value = read::object(&tx, "effect_receipts", write::EFFECT_FIELDS, "id", &id)?
            .ok_or_else(|| error("Recovery receipt disappeared from its read snapshot"))?;
        let receipt: EffectReceipt = serde_json::from_value(value).map_err(error)?;
        if receipt.state == crate::authority::ReceiptState::Failed
            || WorkspaceRecoveryBasis::from_effect_receipt(&receipt)?.is_none()
        {
            continue;
        }
        let change = receipt
            .change_id
            .as_ref()
            .ok_or_else(|| AuthorityError::ReceiptChangeMismatch(receipt.id.clone()))?;
        by_change
            .entry(change.as_str().to_owned())
            .or_default()
            .push(receipt);
    }
    let mut result = Vec::new();
    let scope_sql = format!(
        "SELECT {owner}, workspace_id, workspace_revision, current_attempt_id
        FROM changes WHERE id=?1"
    );
    for (id, receipts) in by_change {
        let change = ChangeId::from(id);
        let (stored_project, workspace, workspace_revision, attempt) = tx
            .query_row(&scope_sql, [change.as_str()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    WorkspaceId::from(row.get::<_, String>(1)?),
                    row.get::<_, i64>(2)?,
                    row.get::<_, Option<String>>(3)?.map(AttemptId::from),
                ))
            })
            .optional()
            .map_err(error)?
            .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
        if stored_project != project.as_str() {
            return Err(AuthorityError::ProjectMismatch);
        }
        let scope = WorkspaceRecoveryScope {
            project,
            change: &change,
            workspace: Some(&workspace),
            workspace_revision: u64::try_from(workspace_revision).map_err(error)?,
            attempt: attempt.as_ref(),
        };
        if let Some(pending) =
            crate::authority::pending_workspace_recovery_for(scope, receipts.iter())?
        {
            result.push(pending);
        }
    }
    tx.commit().map_err(error)?;
    Ok(result)
}
