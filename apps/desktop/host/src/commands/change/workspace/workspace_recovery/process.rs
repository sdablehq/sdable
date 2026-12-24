use super::*;
use crate::control_plane::{
    change::ProjectWriter, process::effect::EffectOwner, project_handle::ProjectHandle,
};
use crate::resource_owner::ProcessIdentity;
use sdable_core::{
    authority::{EffectReceipt, ReceiptState, WorkspaceRecoveryBasis, WriterLease},
    command_execution::ProcessFact,
};

pub(super) struct Owner {
    repository: ProjectWriter,
    gate: ProjectHandle<()>,
    path: std::path::PathBuf,
    project: ProjectId,
    change: ChangeId,
    receipt: ReceiptId,
    lease: WriterLease,
    basis: WorkspaceRecoveryBasis,
}

impl Owner {
    pub(super) fn new(
        repository: ProjectWriter,
        gate: ProjectHandle<()>,
        path: std::path::PathBuf,
        receipt: &EffectReceipt,
        basis: &WorkspaceRecoveryBasis,
    ) -> Result<Arc<Self>, ErrorInput> {
        if cfg!(windows) {
            return Err("Workspace recovery requires persistent Windows Job verification".into());
        }
        Ok(Arc::new(Self {
            repository,
            gate,
            path,
            project: receipt.project_id.clone(),
            change: receipt
                .change_id
                .clone()
                .ok_or("Recovery receipt has no Change")?,
            receipt: receipt.id.clone(),
            lease: receipt.lease.clone(),
            basis: basis.clone(),
        }))
    }

    pub(super) fn current(&self) -> Result<EffectReceipt, ErrorInput> {
        self.gate.check_available()?;
        sdable_core::authority_storage::read_owned(
            &self.path,
            &self.project,
            sdable_core::authority_storage::READ_DEADLINE,
            |repository| {
                repository.with_read_snapshot(|repository| {
                    let receipt = repository
                        .effect_receipt(&self.receipt)?
                        .ok_or("Original Workspace recovery receipt is unavailable")?;
                    if receipt.project_id != self.project
                        || receipt.change_id.as_ref() != Some(&self.change)
                        || receipt.lease != self.lease
                        || !repository.lease_is_current(&self.lease)?
                        || receipt.state != ReceiptState::Prepared
                        || WorkspaceRecoveryBasis::from_effect_receipt(&receipt)?.as_ref()
                            != Some(&self.basis)
                    {
                        return Err(pending("Original Workspace recovery ownership changed"));
                    }
                    Ok(receipt)
                })
            },
        )
    }

    fn record(
        &self,
        expected: Option<ProcessFact>,
        process: Option<ProcessFact>,
    ) -> Result<(), ErrorInput> {
        self.repository.write(|repository| {
            repository.record_workspace_recovery_process(
                &self.project,
                &self.change,
                &self.receipt,
                &self.lease,
                expected,
                process,
            )?;
            Ok(())
        })
    }

    pub(super) fn recover_process(&self) -> Result<(), ErrorInput> {
        let receipt = self.current()?;
        let Some(process) = WorkspaceRecoveryBasis::recorded_process(&receipt)? else {
            return Ok(());
        };
        let identity = ProcessIdentity {
            supervisor_pid: process.supervisor_pid,
            supervisor_started_at: process.supervisor_started_at.clone(),
        };
        if !crate::resource_owner::owned_group_members(&identity)?.is_empty() {
            return Err(pending(
                "Original Workspace recovery process is still present",
            ));
        }
        self.record(Some(process), None)
    }
}

impl EffectOwner for Owner {
    fn check(&self) -> Result<(), ErrorInput> {
        WorkspaceRecoveryBasis::recorded_process(&self.current()?)?;
        Ok(())
    }

    fn process(&self, identity: Option<ProcessIdentity>) -> Result<bool, ErrorInput> {
        let observed = WorkspaceRecoveryBasis::recorded_process(&self.current()?)?;
        let next = identity.map(|process| ProcessFact {
            supervisor_pid: process.supervisor_pid,
            supervisor_started_at: process.supervisor_started_at,
        });
        self.record(observed, next)?;
        Ok(true)
    }

    fn policy(&self) -> (&'static str, sdable_core::error::ErrorScope) {
        (
            "Git operation",
            sdable_core::error::ErrorScope::named("gitOperationCancelled"),
        )
    }
    fn unsettled(&self) -> ErrorInput {
        pending(
            "The original Git process is still closing; its receipt and repository exclusion remain held",
        )
    }
}

fn pending(message: &str) -> ErrorInput {
    sdable_core::error::ErrorScope::named("gitOperationPending")
        .message(message)
        .into()
}
