use super::*;
use crate::error::ErrorInput;

impl AuthorityRepository {
    pub fn record_workspace_recovery_process(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        receipt: &ReceiptId,
        lease: &WriterLease,
        expected: Option<crate::command_execution::ProcessFact>,
        process: Option<crate::command_execution::ProcessFact>,
    ) -> Result<EffectReceipt, ErrorInput> {
        self.update_change(project, id, &[], &[], |store| {
            store
                .record_workspace_recovery_process(project, id, receipt, lease, expected, process)
                .map_err(ErrorInput::from)
        })
    }

    pub fn prepare_workspace_recovery(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        command: CommandId,
        basis: &WorkspaceRecoveryBasis,
        lease: &WriterLease,
    ) -> Result<EffectReceipt, ErrorInput> {
        self.update_change(project, id, &[command.clone()], &[], |store| {
            store
                .prepare_workspace_recovery(project, id, command, basis, lease)
                .map_err(ErrorInput::from)
        })
    }

    pub fn resume_workspace_recovery(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        receipt: &ReceiptId,
        basis: &WorkspaceRecoveryBasis,
        lease: &WriterLease,
    ) -> Result<EffectReceipt, ErrorInput> {
        self.update_change(project, id, &[], &[], |store| {
            store
                .resume_workspace_recovery(project, id, receipt, basis, lease)
                .map_err(ErrorInput::from)
        })
    }

    pub fn running_change_needs_resume(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<bool, ErrorInput> {
        use crate::authority::workspace_recovery::{RecoveryScope, pending_for_scope};
        let (idle, attempt, workspace, revision) = self.db.query_row(
            "SELECT execution_state='idle', current_attempt_id, workspace_id, workspace_revision
             FROM changes WHERE id=?1 AND stage='Running'",
            [change.as_str()],
            |row| Ok((row.get::<_, bool>(0)?, row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?, row.get::<_, i64>(3)?)),
        ).optional()?.ok_or("Change is no longer Running")?;
        if idle {
            return Ok(true);
        }
        let attempt = attempt.map(AttemptId::from);
        let workspace = WorkspaceId::from(workspace);
        let scope = RecoveryScope {
            project,
            change,
            attempt: attempt.as_ref(),
            workspace: Some(&workspace),
            workspace_revision: revision as u64,
        };
        let mut statement = self.db.prepare(
            "SELECT id, state, description FROM effect_receipts
             WHERE project_id=?1 AND change_id=?2 AND state<>'Failed'
               AND description GLOB 'workspace-recovery:*'",
        )?;
        let rows = statement.query_map((project.as_str(), change.as_str()), |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        let receipts = rows
            .map(|row| {
                let (id, state, description) = row?;
                let state = serde_json::from_value(Value::String(state))?;
                Ok((ReceiptId::from(id), state, description))
            })
            .collect::<Result<Vec<_>, ErrorInput>>()?;
        pending_for_scope(
            &scope,
            receipts.iter().map(|(id, state, description)| {
                crate::authority::WorkspaceRecoveryFact {
                    id,
                    project_id: project,
                    change_id: Some(change),
                    state: *state,
                    description,
                }
            }),
        )
        .map_err(ErrorInput::from)
    }

    pub fn pending_workspace_recovery(
        &self,
        project: &ProjectId,
        id: &ChangeId,
    ) -> Result<Option<(EffectReceipt, WorkspaceRecoveryBasis)>, ErrorInput> {
        self.change_snapshot(project, id)?
            .pending_workspace_recovery(project, id)
            .map_err(ErrorInput::from)
    }

    pub fn require_registered_workspace_recovery(
        &self,
        project: &ProjectId,
        id: &ChangeId,
    ) -> Result<(), ErrorInput> {
        self.change_snapshot(project, id)?
            .require_registered_workspace_recovery(project, id)
            .map_err(ErrorInput::from)
    }

    pub fn workspace_recovery_result(
        &self,
        project: &ProjectId,
        id: &ChangeId,
        command: &CommandId,
        basis: &WorkspaceRecoveryBasis,
        receipt: &ReceiptId,
    ) -> Result<Option<ChangeRecord>, ErrorInput> {
        let tx = crate::project_storage::read_transaction(&self.db).map_err(ErrorInput::from)?;
        let store = hydrate::change(&tx, project, id, std::slice::from_ref(command), &[])?;
        let result = store.workspace_recovery_result(project, id, command, basis, receipt)?;
        tx.commit().map_err(ErrorInput::from)?;
        Ok(result)
    }

    pub fn complete_workspace_recovery(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        command: CommandId,
        basis: &WorkspaceRecoveryBasis,
        lease: &WriterLease,
        receipt: &ReceiptId,
    ) -> Result<ChangeRecord, ErrorInput> {
        self.update_change(project, id, &[command.clone()], &[], |store| {
            store
                .complete_workspace_recovery(project, id, command, basis, lease, receipt)
                .map_err(ErrorInput::from)
        })
    }
}
