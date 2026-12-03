use super::*;
use sdable_core::error::{ErrorInput, ErrorScope};

pub(super) fn finish_definition(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    id: &str,
    permit: &crate::control_plane::project_handle::ProjectContinuation,
) {
    let result = control_plane::now_ms().and_then(|at| {
        state
            .change
            .reconcile_owned_definition_action(project, change, id, at, permit)
    });
    match result {
        Ok(changed) => notify_receipts(state, changed, Some(permit)),
        Err(error) => crate::control_plane::task_supervisor::report(
            &state.app_handle,
            ErrorScope::named("confirm_definition_review").capture(error),
        ),
    }
}

pub(super) fn finish_turn(
    state: &RegistryState,
    owner: &agent_runtime::SessionTurnGuard,
    action: &str,
) {
    let result: Result<_, ErrorInput> = state.change.settle_owned_turn_receipt(owner, action);
    match result {
        Ok(changed) => notify_receipts(state, changed, Some(owner.continuation())),
        Err(error) => crate::control_plane::task_supervisor::report(
            &state.app_handle,
            ErrorScope::named("agentTurnFailed").capture(error),
        ),
    }
}

fn notify_receipts(
    state: &RegistryState,
    changed: Vec<sdable_core::action::ActionExecution>,
    permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
) {
    for receipt in changed {
        let result = match permit {
            Some(permit) => {
                state
                    .action_journal
                    .append_continuation(&receipt.project_id, &receipt, permit)
            }
            None => state.action_journal.append(&receipt),
        };
        if let Err(error) = result {
            crate::control_plane::task_supervisor::report(
                &state.app_handle,
                ErrorScope::named("errorHandlingFailed").capture(error),
            );
        }
        let _ = state
            .app_handle
            .emit("sdable-action-execution-progress", &receipt);
        emit_domain_projection_invalidation(
            state,
            receipt.domain,
            receipt.project_id.clone(),
            receipt.change_id.as_ref().map(|id| id.as_str().to_owned()),
        );
        if let Some(change_id) = receipt.change_id.as_ref() {
            state.publish_change_summaries(&receipt.project_id, std::slice::from_ref(change_id));
        }
    }
}

#[cfg(test)]
mod tests;
