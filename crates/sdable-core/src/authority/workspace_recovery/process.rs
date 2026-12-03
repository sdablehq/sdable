use super::*;
use crate::command_execution::ProcessFact;

const PREFIX: &str = "workspace-recovery-process:";

pub(super) fn encode(process: Option<&ProcessFact>) -> String {
    format!(
        "{PREFIX}{}",
        serde_json::to_string(&process).expect("process fields")
    )
}

impl WorkspaceRecoveryBasis {
    pub fn recorded_process(
        receipt: &EffectReceipt,
    ) -> Result<Option<ProcessFact>, AuthorityError> {
        if !matches!(receipt.state, ReceiptState::Prepared | ReceiptState::Failed)
            || Self::from_effect_receipt(receipt)?.is_none()
        {
            return Err(AuthorityError::WorkspaceRecoveryInvalid(
                "Process observation requires the original recovery process fact".into(),
            ));
        }
        let raw = receipt.result.as_deref().and_then(|value| value.strip_prefix(PREFIX))
            .ok_or_else(|| AuthorityError::WorkspaceRecoveryInvalid(
                "The original recovery has no proven process settlement; retain its unknown result".into(),
            ))?;
        let process: Option<ProcessFact> = serde_json::from_str(raw).map_err(|cause| {
            AuthorityError::WorkspaceRecoveryInvalid(
                "Stored recovery process observation cannot be decoded".into(),
            )
            .with_cause(cause)
        })?;
        if process.as_ref().is_some_and(|value| {
            value.supervisor_pid == 0 || value.supervisor_started_at.is_empty()
        }) {
            return Err(AuthorityError::WorkspaceRecoveryInvalid(
                "Stored recovery process identity is incomplete".into(),
            ));
        }
        Ok(process)
    }

    pub(crate) fn require_process_settled(receipt: &EffectReceipt) -> Result<(), AuthorityError> {
        if Self::recorded_process(receipt)?.is_some() {
            return Err(AuthorityError::WorkspaceRecoveryInvalid(
                "The original recovery process has not been proven closed".into(),
            ));
        }
        Ok(())
    }

    pub fn verify_released_process(receipt: &EffectReceipt) -> Result<(), AuthorityError> {
        let basis = Self::from_effect_receipt(receipt)?.ok_or_else(|| {
            AuthorityError::WorkspaceRecoveryInvalid("Effect is not a Workspace recovery".into())
        })?;
        if !matches!(receipt.state, ReceiptState::Settled | ReceiptState::Failed) {
            return Err(AuthorityError::WorkspaceRecoveryInvalid(
                "Recovery effect has not durably settled".into(),
            ));
        }
        if receipt.result.as_deref() == Some(basis.effect_description().as_str()) {
            return Ok(());
        }
        Self::require_process_settled(receipt)
    }
}

impl AuthorityStore {
    pub fn record_workspace_recovery_process(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        receipt_id: &ReceiptId,
        lease: &WriterLease,
        expected: Option<ProcessFact>,
        process: Option<ProcessFact>,
    ) -> Result<EffectReceipt, AuthorityError> {
        if &lease.project_id != project {
            return Err(AuthorityError::ProjectMismatch);
        }
        if !self.lease_is_current(lease) {
            return Err(AuthorityError::StaleLease);
        }
        let (receipt, _) = self
            .pending_workspace_recovery(project, id)?
            .filter(|(receipt, _)| &receipt.id == receipt_id)
            .ok_or_else(|| {
                AuthorityError::WorkspaceRecoveryInvalid(
                    "Original recovery is no longer pending".into(),
                )
            })?;
        if receipt.lease != *lease {
            return Err(AuthorityError::StaleLease);
        }
        if receipt.state != ReceiptState::Prepared {
            return Err(AuthorityError::ReceiptAlreadySettled(receipt_id.clone()));
        }
        if WorkspaceRecoveryBasis::recorded_process(&receipt)? != expected
            || (expected.is_some() && process.is_some())
            || process.as_ref().is_some_and(|value| {
                value.supervisor_pid == 0 || value.supervisor_started_at.is_empty()
            })
        {
            return Err(AuthorityError::WorkspaceRecoveryInvalid(
                "Original recovery process observation changed; reread before updating".into(),
            ));
        }
        let current = self.receipts.get_mut(receipt_id).expect("read above");
        current.result = Some(encode(process.as_ref()));
        Ok(current.clone())
    }
}
