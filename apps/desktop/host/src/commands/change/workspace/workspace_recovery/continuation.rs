use super::*;
use sdable_core::{
    action::{ActionKey, ActionStatus},
    authority::{ReceiptState, Stage, WorkspaceRecoveryBasis},
    change_runtime::ChangeRuntime,
};

pub(super) fn registered_startup(
    state: &RegistryState,
    runtime: &ChangeRuntime,
) -> Result<Option<(RecoveryContinuation, RecoveryApproval)>, ErrorInput> {
    if runtime.change.stage != Stage::Running {
        return Ok(None);
    }
    let Some(action) = runtime
        .action_executions
        .iter()
        .filter(|action| {
            matches!(
                action.kind,
                ActionKey::ApproveAndRun | ActionKey::ResumeChange
            )
        })
        .max_by_key(|action| action.started_at_ms)
    else {
        return Ok(None);
    };
    if action.status == ActionStatus::Completed {
        return Ok(None);
    }
    let Some(request) = action
        .result_summary
        .as_ref()
        .and_then(|summary| summary.get("startupRequest"))
    else {
        return Ok(None);
    };
    let Some(command) = request["recoveryCommandId"].as_str() else {
        return Ok(None);
    };
    let mut found = None;
    for receipt in &runtime.effect_receipts {
        let Some(basis) = WorkspaceRecoveryBasis::from_effect_receipt(receipt)? else {
            continue;
        };
        if receipt.state != ReceiptState::Settled
            || runtime.change.workspace.id.as_ref() != Some(&basis.workspace_id)
            || runtime.change.attempt_id.as_ref() != Some(&basis.attempt_id)
            || basis.workspace_revision.checked_add(1) != Some(runtime.change.workspace.revision)
        {
            continue;
        }
        let intent: RecoveryIntent =
            serde_json::from_str(&basis.material_basis).map_err(ErrorInput::from)?;
        if intent.command_id != command {
            continue;
        }
        let continuation = RecoveryContinuation {
            command_id: command.into(),
            receipt_id: receipt.id.clone(),
            basis,
        };
        if registered_result(state, &runtime.change, &continuation)?.is_none() {
            continue;
        }
        if found.is_some() {
            return Err("Recovery startup has ambiguous committed material receipts".into());
        }
        found = Some((continuation, intent.approval));
    }
    Ok(found)
}

fn registered_result(
    state: &RegistryState,
    current: &ChangeRecord,
    continuation: &RecoveryContinuation,
) -> Result<Option<ChangeRecord>, ErrorInput> {
    let result = state
        .change
        .authority
        .read_owned(&current.project_id, |authority| {
            authority.workspace_recovery_result(
                &current.project_id,
                &current.id,
                &format!("{}:commit", continuation.command_id).into(),
                &continuation.basis,
                &continuation.receipt_id,
            )
        })?;
    if result.as_ref().is_some_and(|result| {
        result.workspace.id != current.workspace.id
            || result.workspace.revision != current.workspace.revision
            || result.attempt_id != current.attempt_id
    }) {
        return Err("Registered recovery belongs to an earlier Workspace or Attempt".into());
    }
    Ok(result)
}

pub(super) fn registered(
    state: &RegistryState,
    approval: &RecoveryApproval,
) -> Result<Option<ChangeRecord>, ErrorInput> {
    let Some(prior) = &approval.continuation else {
        return Ok(None);
    };
    if approval.workspace_revision == prior.basis.workspace_revision {
        return Ok(None);
    }
    let current = state
        .change
        .authority
        .read_owned(&approval.project_id, |authority| {
            authority
                .change(&approval.project_id, &approval.change_id)
                .map_err(ErrorInput::from)
        })?;
    if super::observation::definition_basis(&current)? != approval.definition_basis
        || current.workspace.revision != approval.workspace_revision
    {
        return Err("Change changed after recovery continuation was approved".into());
    }
    registered_result(state, &current, prior)?
        .ok_or("Workspace revision has no matching atomic recovery result")?;
    Ok(Some(current))
}
