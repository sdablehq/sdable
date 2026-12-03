use super::*;
mod pending;
mod process;
pub(crate) use pending::{
    RecoveryFact, RecoveryScope, pending_for, pending_for_scope, pending_from_facts,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceRecoveryBasis {
    #[serde(default, skip_serializing_if = "revision_is_zero")]
    pub change_revision: Revision,
    pub attempt_id: AttemptId,
    pub workspace_id: WorkspaceId,
    pub workspace_revision: Revision,
    pub worktree_path: String,
    pub branch: String,
    pub commit: String,
    pub material_basis: String,
}

fn revision_is_zero(revision: &Revision) -> bool {
    *revision == 0
}

impl WorkspaceRecoveryBasis {
    pub fn from_effect_receipt(receipt: &EffectReceipt) -> Result<Option<Self>, AuthorityError> {
        Self::from_description(&receipt.description)
    }

    pub(crate) fn from_description(description: &str) -> Result<Option<Self>, AuthorityError> {
        let Some(raw) = description.strip_prefix("workspace-recovery:") else {
            return Ok(None);
        };
        serde_json::from_str(raw).map(Some).map_err(|cause| {
            AuthorityError::WorkspaceRecoveryInvalid(
                "Stored Workspace recovery basis cannot be decoded".into(),
            )
            .with_cause(cause)
        })
    }

    pub fn effect_description(&self) -> String {
        format!(
            "workspace-recovery:{}",
            serde_json::to_string(self).expect("string fields")
        )
    }
}

impl AuthorityStore {
    fn check_workspace_recovery(
        &self,
        project: &ProjectId,
        id: &ChangeId,
        basis: &WorkspaceRecoveryBasis,
    ) -> Result<(), AuthorityError> {
        self.ensure_change_mutable(
            id,
            crate::authority::cleanup::OrdinaryMutationOperation::WorkspaceRecovery,
        )?;
        let change = self
            .changes
            .get(id)
            .ok_or_else(|| AuthorityError::ChangeNotFound(id.clone()))?;
        if &change.project_id != project {
            return Err(AuthorityError::ProjectMismatch);
        }
        if change.stage != Stage::Running {
            return Err(AuthorityError::InvalidTransition {
                from: change.stage,
                to: Stage::Running,
            });
        }
        let attempt = self
            .attempts
            .get(&basis.attempt_id)
            .ok_or_else(|| AuthorityError::AttemptNotFound(basis.attempt_id.clone()))?;
        if change.attempt_id.as_ref() != Some(&basis.attempt_id)
            || attempt.project_id != *project
            || attempt.change_id != *id
            || attempt.state != AttemptState::Bound
            || attempt.workspace_id.as_ref() != Some(&basis.workspace_id)
            || change.workspace.id.as_ref() != Some(&basis.workspace_id)
            || change.workspace.state != WorkspaceState::Active
            || change.workspace.revision != basis.workspace_revision
        {
            return Err(AuthorityError::AttemptConflict(basis.attempt_id.clone()));
        }
        if change.frozen_definition.is_none() || change.workspace.base_head.is_none() {
            return Err(AuthorityError::ExecutionNotPrepared(id.clone()));
        }
        if !Path::new(&basis.worktree_path).is_absolute()
            || basis.branch.is_empty()
            || basis.material_basis.is_empty()
            || !matches!(basis.commit.len(), 40 | 64)
            || !basis.commit.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return Err(AuthorityError::WorkspaceRecoveryInvalid(
                "Workspace recovery requires a fixed path, branch and full commit".into(),
            ));
        }
        Ok(())
    }

    pub fn prepare_workspace_recovery(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        command: CommandId,
        basis: &WorkspaceRecoveryBasis,
        lease: &WriterLease,
    ) -> Result<EffectReceipt, AuthorityError> {
        if &lease.project_id != project {
            return Err(AuthorityError::ProjectMismatch);
        }
        if !self.lease_is_current(lease) {
            return Err(AuthorityError::StaleLease);
        }
        let description = basis.effect_description();
        let payload = format!("change:{}|{description}", id.as_str());
        if let Some(outcome) = self.existing_command(&command, &payload)? {
            return match outcome {
                CommandOutcome::Receipt(receipt) => Ok(receipt),
                _ => Err(AuthorityError::DuplicateCommand(command)),
            };
        }
        self.check_workspace_recovery(project, id, basis)?;
        if let Some((receipt, current_basis)) = self.pending_workspace_recovery(project, id)? {
            if current_basis != *basis {
                return Err(AuthorityError::WorkspaceRecoveryInvalid(
                    "Another recovery already owns this Workspace basis".into(),
                ));
            }
            self.record_command(command, &payload, CommandOutcome::Receipt(receipt.clone()));
            return Ok(receipt);
        }
        if !self.unresolved_receipts_for_change(project, id).is_empty() {
            return Err(AuthorityError::WorkspaceRecoveryInvalid(
                "Change has an unresolved external effect".into(),
            ));
        }
        let mut receipt = self.prepare_change_effect(command.clone(), lease, id, description)?;
        receipt.result = Some(process::encode(None));
        self.receipts.insert(receipt.id.clone(), receipt.clone());
        self.record_command(command, &payload, CommandOutcome::Receipt(receipt.clone()));
        Ok(receipt)
    }

    pub fn resume_workspace_recovery(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        receipt_id: &ReceiptId,
        basis: &WorkspaceRecoveryBasis,
        lease: &WriterLease,
    ) -> Result<EffectReceipt, AuthorityError> {
        if &lease.project_id != project {
            return Err(AuthorityError::ProjectMismatch);
        }
        if !self.lease_is_current(lease) {
            return Err(AuthorityError::StaleLease);
        }
        self.check_workspace_recovery(project, id, basis)?;
        let (receipt, _) = self
            .pending_workspace_recovery(project, id)?
            .filter(|(receipt, original)| &receipt.id == receipt_id && original == basis)
            .ok_or_else(|| {
                AuthorityError::WorkspaceRecoveryInvalid(
                    "Original recovery is not pending on its approved basis".into(),
                )
            })?;
        let current = self.receipts.get_mut(&receipt.id).expect("read above");
        current.lease = lease.clone();
        Ok(current.clone())
    }

    pub fn abandon_workspace_recovery(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        receipt_id: &ReceiptId,
        basis: &WorkspaceRecoveryBasis,
        lease: &WriterLease,
    ) -> Result<EffectReceipt, AuthorityError> {
        if &lease.project_id != project {
            return Err(AuthorityError::ProjectMismatch);
        }
        if !self.lease_is_current(lease) {
            return Err(AuthorityError::StaleLease);
        }
        self.check_workspace_recovery(project, id, basis)?;
        let (receipt, _) = self
            .pending_workspace_recovery(project, id)?
            .filter(|(receipt, original)| &receipt.id == receipt_id && original == basis)
            .ok_or_else(|| {
                AuthorityError::WorkspaceRecoveryInvalid(
                    "Original recovery is not pending on its approved basis".into(),
                )
            })?;
        let current = self.receipts.get_mut(&receipt.id).expect("read above");
        if current.state == ReceiptState::Prepared {
            WorkspaceRecoveryBasis::require_process_settled(current)?;
        }
        current.state = ReceiptState::Failed;
        Ok(current.clone())
    }

    pub fn workspace_recovery_result(
        &self,
        project: &ProjectId,
        id: &ChangeId,
        command: &CommandId,
        basis: &WorkspaceRecoveryBasis,
        receipt_id: &ReceiptId,
    ) -> Result<Option<ChangeRecord>, AuthorityError> {
        if !self.command_outcomes.contains_key(command) {
            return Ok(None);
        }
        let payload = completion_payload(project, id, basis, receipt_id);
        match self.existing_command(command, &payload) {
            Ok(None) => Ok(None),
            Ok(Some(CommandOutcome::Change(change))) => Ok(Some(change)),
            Ok(Some(_)) => Err(AuthorityError::DuplicateCommand(command.clone())),
            Err(error) => Err(error),
        }
    }

    pub fn complete_workspace_recovery(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        command: CommandId,
        basis: &WorkspaceRecoveryBasis,
        lease: &WriterLease,
        receipt_id: &ReceiptId,
    ) -> Result<ChangeRecord, AuthorityError> {
        let payload = completion_payload(project, id, basis, receipt_id);
        if let Some(result) = self.existing_command(&command, &payload)? {
            return match result {
                CommandOutcome::Change(change) => Ok(change),
                _ => Err(AuthorityError::DuplicateCommand(command)),
            };
        }
        if &lease.project_id != project {
            return Err(AuthorityError::ProjectMismatch);
        }
        if !self.lease_is_current(lease) {
            return Err(AuthorityError::StaleLease);
        }
        self.check_workspace_recovery(project, id, basis)?;
        let receipt = self
            .effect_receipt(receipt_id)
            .ok_or_else(|| AuthorityError::ReceiptNotFound(receipt_id.clone()))?;
        if receipt.project_id != *project || receipt.change_id.as_ref() != Some(id) {
            return Err(AuthorityError::ReceiptChangeMismatch(receipt_id.clone()));
        }
        if receipt.lease != *lease {
            return Err(AuthorityError::StaleLease);
        }
        let description = basis.effect_description();
        if receipt.state != ReceiptState::Settled
            || receipt.description != description
            || receipt.result.as_deref() != Some(&description)
        {
            return Err(AuthorityError::WorkspaceRecoveryInvalid("Workspace reconstruction postconditions have not been verified for the approved basis".into()));
        }
        let change = self.changes.get_mut(id).expect("validated change");
        let next_workspace =
            change.workspace.revision.checked_add(1).ok_or_else(|| {
                AuthorityError::Persistence("Workspace revision exhausted".into())
            })?;
        change.workspace.revision = next_workspace;
        let result = change.clone();
        self.record_command(command, &payload, CommandOutcome::Change(result.clone()));
        Ok(result)
    }
}

fn completion_payload(
    project: &ProjectId,
    id: &ChangeId,
    basis: &WorkspaceRecoveryBasis,
    receipt: &ReceiptId,
) -> String {
    serde_json::to_string(&("complete-workspace-recovery", project, id, basis, receipt))
        .expect("string fields")
}

#[cfg(test)]
mod tests;
