use super::*;

impl AuthorityStore {
    pub fn current_writer_lease(&self, project: &ProjectId) -> Option<WriterLease> {
        self.leases.get(project).cloned()
    }

    pub fn acquire_writer_lease(
        &mut self,
        project_id: &ProjectId,
        holder: impl Into<String>,
    ) -> Result<WriterLease, AuthorityError> {
        if self.leases.contains_key(project_id) {
            return Err(AuthorityError::LeaseHeld(project_id.clone()));
        }
        let epoch = self.epochs.entry(project_id.clone()).or_insert(0);
        *epoch = epoch.checked_add(1).ok_or_else(|| {
            AuthorityError::Persistence("Project writer epoch is exhausted".into())
        })?;
        let epoch = *epoch;
        let lease = WriterLease {
            project_id: project_id.clone(),
            holder: holder.into(),
            epoch,
            fence: epoch,
        };
        self.leases.insert(project_id.clone(), lease.clone());
        Ok(lease)
    }

    pub fn release_writer_lease(&mut self, lease: &WriterLease) -> Result<(), AuthorityError> {
        self.validate_lease(lease)?;
        self.leases.remove(&lease.project_id);
        Ok(())
    }

    pub fn restart_project(&mut self, project_id: &ProjectId) {
        let epoch = self.epochs.entry(project_id.clone()).or_insert(1);
        *epoch += 1;
        self.leases.remove(project_id);
    }

    pub fn prepare_effect(
        &mut self,
        command_id: CommandId,
        lease: &WriterLease,
        description: String,
    ) -> Result<EffectReceipt, AuthorityError> {
        self.prepare_effect_with_scope(command_id, lease, None, description)
    }

    pub fn prepare_change_effect(
        &mut self,
        command_id: CommandId,
        lease: &WriterLease,
        change_id: &ChangeId,
        description: String,
    ) -> Result<EffectReceipt, AuthorityError> {
        self.ensure_change_mutable(
            change_id,
            crate::authority::cleanup::OrdinaryMutationOperation::Execution,
        )?;
        let change = self
            .changes
            .get(change_id)
            .ok_or_else(|| AuthorityError::ChangeNotFound(change_id.clone()))?;
        if change.project_id != lease.project_id {
            return Err(AuthorityError::ProjectMismatch);
        }
        self.prepare_effect_with_scope(command_id, lease, Some(change_id.clone()), description)
    }

    fn prepare_effect_with_scope(
        &mut self,
        command_id: CommandId,
        lease: &WriterLease,
        change_id: Option<ChangeId>,
        description: String,
    ) -> Result<EffectReceipt, AuthorityError> {
        self.validate_lease(lease)?;
        let payload = change_id.as_ref().map_or_else(
            || description.clone(),
            |change_id| format!("change:{}|{description}", change_id.as_str()),
        );
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                CommandOutcome::Receipt(receipt) => Ok(receipt),
                _ => Err(AuthorityError::DuplicateCommand(command_id)),
            };
        }
        let receipt = EffectReceipt {
            id: ReceiptId::from(stable_id("receipt", payload.as_str())),
            project_id: lease.project_id.clone(),
            change_id,
            lease: lease.clone(),
            description,
            state: ReceiptState::Prepared,
            result: None,
        };
        self.receipts.insert(receipt.id.clone(), receipt.clone());
        self.record_command(
            command_id,
            &payload,
            CommandOutcome::Receipt(receipt.clone()),
        );
        Ok(receipt)
    }

    pub fn settle_effect(
        &mut self,
        receipt_id: &ReceiptId,
        lease: &WriterLease,
        state: ReceiptState,
        result: Option<String>,
    ) -> Result<EffectReceipt, AuthorityError> {
        self.validate_lease(lease)?;
        let receipt = self
            .receipts
            .get_mut(receipt_id)
            .ok_or_else(|| AuthorityError::ReceiptNotFound(receipt_id.clone()))?;
        if receipt.state != ReceiptState::Prepared {
            return Err(AuthorityError::ReceiptAlreadySettled(receipt_id.clone()));
        }
        if WorkspaceRecoveryBasis::from_effect_receipt(receipt)?.is_some() {
            if receipt.lease != *lease {
                return Err(AuthorityError::StaleLease);
            }
            WorkspaceRecoveryBasis::require_process_settled(receipt)?;
        }
        receipt.state = state;
        receipt.result = result;
        Ok(receipt.clone())
    }

    pub fn settle_change_effect(
        &mut self,
        receipt_id: &ReceiptId,
        lease: &WriterLease,
        change_id: &ChangeId,
        state: ReceiptState,
        result: Option<String>,
    ) -> Result<EffectReceipt, AuthorityError> {
        let receipt = self
            .receipts
            .get(receipt_id)
            .ok_or_else(|| AuthorityError::ReceiptNotFound(receipt_id.clone()))?;
        if receipt.project_id != lease.project_id || receipt.change_id.as_ref() != Some(change_id) {
            return Err(AuthorityError::ReceiptChangeMismatch(receipt_id.clone()));
        }
        self.settle_effect(receipt_id, lease, state, result)
    }

    pub fn unresolved_receipts(&self) -> impl Iterator<Item = &EffectReceipt> {
        self.receipts
            .values()
            .filter(|receipt| receipt.state == ReceiptState::Prepared)
    }

    pub fn unresolved_receipts_for_project(&self, project_id: &ProjectId) -> Vec<EffectReceipt> {
        self.unresolved_receipts()
            .filter(|receipt| &receipt.project_id == project_id)
            .cloned()
            .collect()
    }

    pub fn effect_receipt(&self, receipt_id: &ReceiptId) -> Option<EffectReceipt> {
        self.receipts.get(receipt_id).cloned()
    }

    pub fn receipts_for_change(
        &self,
        project_id: &ProjectId,
        change_id: &ChangeId,
    ) -> Vec<EffectReceipt> {
        self.receipts
            .values()
            .filter(|receipt| {
                &receipt.project_id == project_id && receipt.change_id.as_ref() == Some(change_id)
            })
            .cloned()
            .collect()
    }

    pub fn unresolved_receipts_for_change(
        &self,
        project_id: &ProjectId,
        change_id: &ChangeId,
    ) -> Vec<EffectReceipt> {
        self.receipts_for_change(project_id, change_id)
            .into_iter()
            .filter(|receipt| receipt.state == ReceiptState::Prepared)
            .collect()
    }

    pub fn lease_is_current(&self, lease: &WriterLease) -> bool {
        self.leases.get(&lease.project_id) == Some(lease)
    }

    pub fn accept_progress(&self, change_id: &ChangeId) -> Option<AcceptProgress> {
        self.accept_progress.get(change_id).cloned()
    }

    pub fn accept_progress_for_project(&self, project_id: &ProjectId) -> Vec<AcceptProgress> {
        self.accept_progress
            .values()
            .filter(|progress| &progress.project_id == project_id)
            .cloned()
            .collect()
    }

    pub fn set_accept_progress(&mut self, progress: AcceptProgress) -> Result<(), AuthorityError> {
        self.require_cleanup_handoff(
            &progress,
            crate::authority::cleanup::RecoveryOperation::SetAcceptProgress,
        )?;
        self.store_accept_progress(progress)
    }

    pub fn record_accept_failure(
        &mut self,
        id: &ChangeId,
        reason: String,
    ) -> Result<AcceptProgress, AuthorityError> {
        let mut progress = self
            .accept_progress(id)
            .ok_or_else(|| AuthorityError::Persistence("Accept progress is missing".into()))?;
        self.require_cleanup_handoff(
            &progress,
            crate::authority::cleanup::RecoveryOperation::FailAcceptProgress,
        )?;
        if !progress.done {
            progress.failed = true;
            progress.failure = Some(reason);
            self.store_accept_progress(progress.clone())?;
        }
        Ok(progress)
    }

    pub fn settle_accept_step(
        &mut self,
        id: &ChangeId,
        lease: &WriterLease,
        step: crate::acceptance::AcceptStep,
        state: ReceiptState,
        result: Option<String>,
        diagnostic: Option<String>,
        detail: Option<serde_json::Value>,
    ) -> Result<AcceptProgress, AuthorityError> {
        use crate::acceptance::AcceptStepState;
        let mut progress = self
            .accept_progress(id)
            .ok_or_else(|| AuthorityError::Persistence("Accept progress is missing".into()))?;
        if let Some(cleanup) = self.pending_cleanup(id) {
            self.require_cleanup_handoff(
                &progress,
                crate::authority::cleanup::RecoveryOperation::SettleAcceptStep,
            )?;
            if progress
                .step(step)
                .is_none_or(|item| item.state != AcceptStepState::Active)
            {
                return Err(cleanup.conflict(
                    crate::authority::cleanup::CleanupConflictAttempt::OriginalRecovery(
                        crate::authority::cleanup::RecoveryOperation::SettleAcceptStep,
                    ),
                    "Only an issued acceptance effect can settle during deletion",
                ));
            }
        }
        let item = progress
            .step_mut(step)
            .ok_or_else(|| AuthorityError::Persistence("Accept step is missing".into()))?;
        let receipt = item.receipt_id.as_ref().ok_or_else(|| {
            AuthorityError::Persistence("Accept step has no effect receipt".into())
        })?;
        self.settle_change_effect(receipt, lease, id, state, result.clone())?;
        item.state = if state == ReceiptState::Settled {
            AcceptStepState::Completed
        } else {
            AcceptStepState::Failed
        };
        item.result = result;
        item.error = diagnostic.clone();
        if detail.is_some() {
            item.diagnostic = detail;
        }
        if state == ReceiptState::Failed {
            progress.failed = true;
            progress.failure = diagnostic;
        }
        self.store_accept_progress(progress.clone())?;
        Ok(progress)
    }

    fn store_accept_progress(&mut self, progress: AcceptProgress) -> Result<(), AuthorityError> {
        let recovering = self
            .accept_progress
            .get(&progress.change_id)
            .is_some_and(|current| current.command_id == progress.command_id);
        if !recovering
            && progress
                .presented_basis
                .as_ref()
                .is_none_or(|basis| basis.final_commit_message.is_none())
        {
            return Err(AuthorityError::CandidateReviewInvalid(
                "A new Accept requires the reviewed commit message; use Rework for a historical Ready".into(),
            ));
        }
        if let Some(basis) = progress
            .presented_basis
            .as_ref()
            .and_then(|presented| presented.integration.as_ref())
            .and_then(|integration| integration.original_workspace_cleanup.as_ref())
        {
            basis
                .validate()
                .map_err(AuthorityError::CandidateReviewInvalid)?;
            let change = self
                .changes
                .get(&progress.change_id)
                .ok_or_else(|| AuthorityError::ChangeNotFound(progress.change_id.clone()))?;
            if change.workspace.id.as_ref().map(|id| id.as_str())
                != Some(basis.workspace_id.as_str())
            {
                return Err(AuthorityError::CandidateReviewInvalid(
                    "Prepared Accept cleanup differs from the original Workspace".into(),
                ));
            }
        }
        if let Some(current) = self.accept_progress.get(&progress.change_id) {
            if current.project_id != progress.project_id
                || current.change_id != progress.change_id
                || (current.command_id == progress.command_id
                    && current.revision != progress.revision)
            {
                return Err(AuthorityError::CandidateReviewInvalid(
                    "Accept recovery cannot change its original identity".into(),
                ));
            }
            if current.command_id == progress.command_id
                && current.presented_basis != progress.presented_basis
            {
                return Err(AuthorityError::CandidateReviewInvalid(
                    "Accept cannot change the presented basis during recovery".into(),
                ));
            }
            if current.command_id != progress.command_id && progress.presented_basis.is_none() {
                return Err(AuthorityError::CandidateReviewInvalid(
                    "A new Accept requires its exact presented review basis".into(),
                ));
            }
            if !current.done
                && current.finalization_started_at_ms.is_some()
                && (current.command_id != progress.command_id
                    || current.revision != progress.revision
                    || current.finalization_started_at_ms != progress.finalization_started_at_ms
                    || current.steps != progress.steps)
            {
                return Err(AuthorityError::AcceptFinalizationPending(
                    progress.change_id.clone(),
                ));
            }
        } else if progress.presented_basis.is_none() {
            return Err(AuthorityError::CandidateReviewInvalid(
                "Accept requires its exact presented review basis".into(),
            ));
        }
        self.accept_progress
            .insert(progress.change_id.clone(), progress);
        Ok(())
    }

    fn validate_lease(&self, lease: &WriterLease) -> Result<(), AuthorityError> {
        let current = self
            .leases
            .get(&lease.project_id)
            .ok_or_else(|| AuthorityError::LeaseNotFound(lease.project_id.clone()))?;
        if current != lease {
            return Err(AuthorityError::StaleLease);
        }
        Ok(())
    }

    pub(super) fn existing_command(
        &self,
        command_id: &CommandId,
        payload: &str,
    ) -> Result<Option<CommandOutcome>, AuthorityError> {
        let payload_hash = stable_id("payload", payload);
        match self.command_payloads.get(command_id) {
            None => Ok(None),
            Some(previous) if previous == &payload_hash => Ok(self
                .command_outcomes
                .get(command_id)
                .cloned()
                .map(CommandOutcome::runtime_projection)),
            Some(_) => Err(AuthorityError::CommandPayloadMismatch(command_id.clone())),
        }
    }

    pub(super) fn record_command(
        &mut self,
        command_id: CommandId,
        payload: &str,
        outcome: CommandOutcome,
    ) {
        self.command_payloads
            .insert(command_id.clone(), stable_id("payload", payload));
        self.command_outcomes.insert(command_id, outcome);
    }
}

#[cfg(test)]
mod tests;

impl CommandOutcome {
    fn runtime_projection(mut self) -> Self {
        let normalize = |change: &mut ChangeRecord| {
            if change.execution_state == ExecutionState::AwaitRun {
                change.execution_state = ExecutionState::Idle;
            }
        };
        match &mut self {
            Self::Change(change) => normalize(change),
            Self::Changes(changes) => {
                for change in changes {
                    normalize(change);
                }
            }
            Self::AttentionResolution(receipt) => normalize(&mut receipt.change),
            Self::Receipt(_) | Self::Attempt(_) => {}
        }
        self
    }
}
