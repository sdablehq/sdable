use super::*;
use sdable_core::{
    authority::{AttemptId, ChangeId, ReceiptId, WorkspaceId},
    error::ErrorInput,
};
use serde::{Deserialize, Serialize};

mod continuation;
mod execution;
mod material;
mod observation;
mod process;
mod resources;
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecoveryApproval {
    project_id: ProjectId,
    change_id: ChangeId,
    attempt_id: AttemptId,
    workspace_id: WorkspaceId,
    workspace_revision: u64,
    definition_basis: String,
    git: crate::git::WorkspaceRecoveryBasis,
    startup: startup_execution::StartupInput,
    continuation: Option<RecoveryContinuation>,
    superseded_receipt: Option<ReceiptId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecoveryContinuation {
    command_id: String,
    receipt_id: ReceiptId,
    basis: sdable_core::authority::WorkspaceRecoveryBasis,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecoveryIntent {
    command_id: String,
    approval: RecoveryApproval,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionRecoveryObservation {
    change: ChangeRecord,
    operation: &'static str,
    recovery: Option<WorkspaceRecoveryConfirmation>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceRecoveryConfirmation {
    confirmation_basis: String,
    attempt_id: AttemptId,
    workspace_id: WorkspaceId,
    workspace_revision: u64,
    worktree_path: String,
    branch: String,
    commit: String,
    source: crate::git::WorkspaceRecoverySource,
    definition_confirmed: bool,
    loss_explanation: &'static str,
}

#[tauri::command(root = "crate")]
pub async fn get_change_execution_recovery(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
) -> Result<ExecutionRecoveryObservation, crate::response::CommandError> {
    crate::command_error_scope!("get_change_execution_recovery", async {
        observation::read(
            &app.state::<RegistryState>(),
            &project_id.into(),
            &change_id.into(),
        )
        .await
    })
}

#[tauri::command(root = "crate")]
pub async fn recover_change_execution(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    confirmation_basis: String,
    output_locale: sdable_core::session_context::OutputLocale,
    command_id: String,
) -> crate::response::AppResponse {
    let result = execution::run(
        app,
        project_id.into(),
        change_id.into(),
        confirmation_basis,
        output_locale,
        command_id,
    )
    .await;
    crate::response::AppResponse::from_scoped_result(
        sdable_core::error::ErrorScope::named("recover_change_execution"),
        output_locale,
        result,
    )
}

pub(super) fn require_registered(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<(), ErrorInput> {
    state.change.authority.read_owned(project, |authority| {
        authority.require_registered_workspace_recovery(project, change)
    })
}
