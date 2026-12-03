use super::*;

pub(crate) fn request_ready_capability(
    change: &ChangeRecord,
    attempt: Option<&AttemptRecord>,
    authority: &AuthorityStore,
    active_implementations: Vec<String>,
) -> CapabilityDecision {
    let mut violations = attempt_violations(change, attempt);
    violations.extend(implementation_violations(change, active_implementations));
    if !violations.is_empty() {
        return CapabilityDecision::Blocked {
            reason: ChangeRuntimeBlocker::InconsistentRuntime,
        };
    }
    if let Some(cleanup) = authority.pending_cleanup(&change.id) {
        return ChangeRuntimeCapabilities::during_cleanup(
            cleanup.kind,
            CapabilityDecision::NotApplicable,
        )
        .request_ready;
    }
    if change.stage != Stage::Running {
        return CapabilityDecision::NotApplicable;
    }
    if !matches!(
        crate::authority::pending_workspace_recovery_for(
            change,
            authority
                .receipts_for_change(&change.project_id, &change.id)
                .iter(),
        ),
        Ok(None)
    ) {
        return CapabilityDecision::Blocked {
            reason: ChangeRuntimeBlocker::WorkspaceRecoveryRequired,
        };
    }
    CapabilityDecision::Allowed
}
