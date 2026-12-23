use super::*;

impl PrincipleTransfer {
    pub(crate) fn translated(
        &self,
        source: &PrincipleStore,
        target: &PrincipleStore,
    ) -> (PrincipleRecord, PrincipleRecord) {
        let mut before = self.before.clone();
        let mut after = self.after.clone();
        let migrated = |store: &PrincipleStore| {
            store
                .records()
                .iter()
                .find(|r| r.legacy_key.as_deref() == Some(&self.before.key))
                .map(|r| r.key.clone())
        };
        let old = migrated(source);
        let new = migrated(target);
        if let Some(key) = old.or_else(|| new.clone()) {
            before.legacy_key = Some(self.before.key.clone());
            after.legacy_key = Some(self.after.key.clone());
            after.key = new.unwrap_or_else(|| key.clone());
            before.key = key;
        }
        (before, after)
    }
}

impl BehaviorController {
    pub(super) fn settle_legacy_keys(
        &self,
        project: &ProjectId,
        lifecycle: &std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Result<(), TransferRecoveryFailure> {
        let global = self
            .global_snapshot()
            .map_err(|e| TransferRecoveryFailure::new(PrincipleTransferRecoveryScope::Global, e))?;
        let local = self
            .projects
            .recovery_refresh(project, lifecycle)
            .map_err(|e| {
                TransferRecoveryFailure::new(PrincipleTransferRecoveryScope::Project, e)
            })?;
        for record in local.records() {
            let Some(key) = record.legacy_key.as_deref() else {
                continue;
            };
            let Some(other) = global
                .records()
                .iter()
                .find(|r| r.legacy_key.as_deref() == Some(key))
            else {
                continue;
            };
            let reused = if key.starts_with(&format!("principle:project:{}:", project.as_str()))
                && record.revision == 1
                && other.revision > 1
            {
                record
            } else if key.starts_with("principle:global:")
                && other.revision == 1
                && record.revision > 1
            {
                other
            } else {
                return Err(TransferRecoveryFailure::new(
                    PrincipleTransferRecoveryScope::Project,
                    "Ambiguous historical Principle reference",
                ));
            };
            let mut current = reused.clone();
            current.legacy_key = None;
            self.recovery_update_partition(project, &reused.scope, Some(lifecycle), |store| {
                store
                    .compare_exchange_record(Some(reused), Some(&current))
                    .map_err(ErrorInput::message)
            })
            .map_err(|e| TransferRecoveryFailure::new(transfer_scope(&reused.scope), e))?;
        }
        Ok(())
    }
}
