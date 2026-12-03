use super::*;
use sdable_core::{
    authority::{EffectReceipt, ReceiptState, Stage},
    change_runtime::ChangeRuntime,
};
use sha2::{Digest, Sha256};

pub(super) fn definition_basis(change: &ChangeRecord) -> Result<String, ErrorInput> {
    super::super::definition_documents::recovery::confirmed_files(change)?;
    let bytes = serde_json::to_vec(&(
        &change.title,
        &change.description,
        &change.frozen_definition,
        &change.definition_fingerprint,
        &change.open_spec_change_name,
        &change.workspace.base_ref,
        &change.workspace.base_head,
    ))
    .map_err(ErrorInput::from)?;
    Ok(format!("sha256:{:x}", Sha256::digest(bytes)))
}

pub(super) fn qualify(runtime: &ChangeRuntime) -> Result<(), ErrorInput> {
    if !runtime.integrity.is_healthy()
        || runtime.cleanup_progress.is_some()
        || runtime
            .accept_progress
            .as_ref()
            .is_some_and(|progress| !progress.done)
        || runtime
            .change
            .definition_revision
            .as_ref()
            .is_some_and(|revision| revision.approved)
    {
        return Err("Workspace recovery requires a healthy binding without pending Accept, cleanup or approved Definition projection".into());
    }
    require_change_capability("Workspace recovery", runtime.workspace_recovery_admission())
}

pub(super) fn pending(
    state: &RegistryState,
    runtime: &ChangeRuntime,
) -> Result<
    Option<(
        EffectReceipt,
        RecoveryIntent,
        sdable_core::authority::WorkspaceRecoveryBasis,
    )>,
    ErrorInput,
> {
    let Some((receipt, basis)) =
        state
            .change
            .authority
            .read_owned(&runtime.change.project_id, |authority| {
                authority.pending_workspace_recovery(&runtime.change.project_id, &runtime.change.id)
            })?
    else {
        return Ok(None);
    };
    let intent: RecoveryIntent =
        serde_json::from_str(&basis.material_basis).map_err(ErrorInput::from)?;
    if intent.approval.change_id != runtime.change.id
        || intent.approval.project_id != runtime.change.project_id
        || intent.approval.attempt_id != basis.attempt_id
        || intent.approval.workspace_id != basis.workspace_id
        || intent.approval.workspace_revision != basis.workspace_revision
        || intent.approval.git.commit != basis.commit
        || intent.approval.git.branch != basis.branch
        || intent.approval.git.path.to_string_lossy() != basis.worktree_path
    {
        return Err("Recovery effect does not match its original approval".into());
    }
    Ok(Some((receipt, intent, basis)))
}

pub(super) fn pending_materials(
    git_session: &crate::git::GitSession,
    source: &std::path::Path,
    approved_commit: &str,
    observed: crate::git::WorkspaceAvailability,
    receipt: EffectReceipt,
    intent: RecoveryIntent,
    basis: sdable_core::authority::WorkspaceRecoveryBasis,
) -> Result<
    (
        crate::git::WorkspaceRecoveryBasis,
        Option<RecoveryContinuation>,
        Option<ReceiptId>,
    ),
    ErrorInput,
> {
    let mut superseded = None;
    let git = match observed {
        crate::git::WorkspaceAvailability::Available(_) => {
            if receipt.state == ReceiptState::Settled {
                material::verify_settled(git_session, source, &intent.approval)?;
            } else {
                git_session
                    .verify_recovered_workspace(source, &intent.approval.git)
                    .map_err(ErrorInput::source)?;
            }
            intent.approval.git.clone()
        }
        crate::git::WorkspaceAvailability::Missing { .. } => {
            let actual = git_session
                .prepare_workspace_recovery(source, basis.workspace_id.as_str(), approved_commit)
                .map_err(ErrorInput::source)?;
            if actual != intent.approval.git || receipt.state == ReceiptState::Settled {
                superseded = Some(receipt.id.clone());
            }
            actual
        }
    };
    let continuation = superseded.is_none().then(|| RecoveryContinuation {
        command_id: intent.command_id,
        receipt_id: receipt.id,
        basis,
    });
    Ok((git, continuation, superseded))
}

pub(super) async fn read(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<ExecutionRecoveryObservation, ErrorInput> {
    let git_owner = state.git.clone();
    let fact_app = state.app_handle.clone();
    let fact_project = project.clone();
    let fact_change = change.clone();
    let (runtime, operation, source, workspace, attempt, prior, registered) =
        control_plane::blocking::run("Workspace recovery facts", move || {
            let state = fact_app.state::<RegistryState>();
            ensure_registered_project(&state, &fact_project)?;
            let runtime = load_change_runtime(&state, &fact_project, &fact_change)?;
            qualify(&runtime)?;
            let operation = if runtime.change.stage == Stage::Ready {
                "rework"
            } else {
                "resume"
            };
            let source = registered_project_source(&state, &fact_project)?;
            let workspace = runtime
                .change
                .workspace
                .id
                .clone()
                .ok_or("Change has no Workspace binding")?;
            let attempt = runtime
                .attempt
                .as_ref()
                .ok_or("Change has no bound Attempt")?
                .clone();
            let prior = pending(&state, &runtime)?;
            let registered = if prior.is_none() {
                super::continuation::registered_startup(&state, &runtime)?
            } else {
                None
            };
            Ok((
                runtime, operation, source, workspace, attempt, prior, registered,
            ))
        })
        .await?;
    let material_runtime = runtime.clone();
    let material_workspace = workspace.clone();
    let materials = control_plane::blocking::run("Workspace recovery observation", move || {
        git_owner.execute_sync(|git_session| {
            let runtime = material_runtime;
            let workspace = material_workspace;
            let observed = git_session
                .observe_workspace_availability(&source, workspace.as_str())
                .map_err(ErrorInput::source)?;
            if matches!(observed, crate::git::WorkspaceAvailability::Available(_))
                && prior.is_none()
                && registered.is_none()
            {
                return Ok(None);
            }
            if runtime.effect_receipts.iter().any(|receipt| {
                receipt.state == ReceiptState::Prepared
                    && prior
                        .as_ref()
                        .is_none_or(|(own, _, _)| receipt.id != own.id)
            }) {
                return Err(
                    "Change has another unfinished effect; finish its original recovery first"
                        .into(),
                );
            }
            let definition_basis = definition_basis(&runtime.change)?;
            let approved_commit = runtime
                .change
                .workspace
                .base_head
                .as_deref()
                .ok_or("Original approved execution commit is unavailable")?;
            let mut continuation = None;
            let mut superseded_receipt = None;
            let mut registered_startup = false;
            let git = if let (
                Some((original, original_approval)),
                crate::git::WorkspaceAvailability::Available(actual),
            ) = (&registered, &observed)
            {
                continuation = Some(original.clone());
                registered_startup = true;
                let mut git = original_approval.git.clone();
                git.commit = actual
                    .head
                    .clone()
                    .ok_or("Recovered Workspace has no commit")?;
                git.branch = actual.branch.clone();
                git.source = crate::git::WorkspaceRecoverySource::ManagedBranch;
                git
            } else if let Some((receipt, intent, basis)) = prior {
                let (git, original, superseded) = pending_materials(
                    &git_session,
                    &source,
                    approved_commit,
                    observed,
                    receipt,
                    intent,
                    basis,
                )?;
                continuation = original;
                superseded_receipt = superseded;
                git
            } else {
                git_session
                    .prepare_workspace_recovery(&source, workspace.as_str(), approved_commit)
                    .map_err(ErrorInput::source)?
            };
            if !registered_startup {
                super::super::definition_documents::recovery::inspect_commit(
                    &git_session,
                    &source,
                    &git.commit,
                    &runtime.change,
                )?;
            }
            Ok(Some((
                definition_basis,
                git,
                continuation,
                superseded_receipt,
                registered_startup,
            )))
        })
    })
    .await?;
    let Some((definition_basis, git, continuation, superseded_receipt, registered_startup)) =
        materials
    else {
        return Ok(ExecutionRecoveryObservation {
            change: runtime.change,
            operation,
            recovery: None,
        });
    };
    let mut startup = match startup_execution::capture(state, project, change.as_str())
        .await
        .map_err(|failure| ErrorInput::from(failure.0))?
    {
        startup_execution::StartupOutcome::Started(input) => input,
        startup_execution::StartupOutcome::Unready { unready } => {
            let mut error = sdable_core::error::ErrorScope::named("changeStartupFailed").message("Recovery startup components are unavailable; prepare them in Settings and explicitly reread");
            error.context = serde_json::json!({"unready": unready});
            return Err(error.into());
        }
    };
    let runtime_app = state.app_handle.clone();
    let runtime_project = project.clone();
    startup.workspace_command = Some(
        control_plane::blocking::run("Workspace recovery runtime observation", move || {
            runtime_app
                .state::<RegistryState>()
                .runtime
                .snapshot(&runtime_project)
                .map(|runtime| runtime.workspace_command(&runtime_project))
        })
        .await?,
    );
    startup.reuse_runtime = registered_startup;
    let approval = RecoveryApproval {
        project_id: project.clone(),
        change_id: change.clone(),
        attempt_id: attempt.id.clone(),
        workspace_id: workspace.clone(),
        workspace_revision: runtime.change.workspace.revision,
        definition_basis: definition_basis.clone(),
        git: git.clone(),
        startup,
        continuation,
        superseded_receipt,
    };
    let current_app = state.app_handle.clone();
    let current_project = project.clone();
    let current_change = change.clone();
    let current = control_plane::blocking::run("Workspace recovery revision check", move || {
        load_change_runtime(
            &current_app.state::<RegistryState>(),
            &current_project,
            &current_change,
        )
    })
    .await?;
    if self::definition_basis(&current.change)? != definition_basis {
        return Err(
            "Confirmed Definition changed while reading recovery materials; reread before approval"
                .into(),
        );
    }
    let recovery = WorkspaceRecoveryConfirmation {
        confirmation_basis: serde_json::to_string(&approval).map_err(ErrorInput::from)?,
        attempt_id: attempt.id.clone(),
        workspace_id: workspace,
        workspace_revision: approval.workspace_revision,
        worktree_path: git.path.to_string_lossy().into_owned(),
        branch: git.branch,
        commit: git.commit,
        source: git.source,
        definition_confirmed: runtime.change.frozen_definition.is_some(),
        loss_explanation: if registered_startup {
            "工作区重建与修订登记已完成。本次只核验并继续未完成的启动步骤，不再次重建；已接纳的 Agent 派发沿用原 Session，其真实失败或未知结果保留在原记录中。"
        } else {
            "只能恢复所展示提交中的文件及持久保存的已确认方案。误删前未提交、未跟踪的文件和本地准备产物不保证找回；若原托管分支也已丢失，原批准基础不包含后续工作。"
        },
    };
    Ok(ExecutionRecoveryObservation {
        change: runtime.change,
        operation,
        recovery: Some(recovery),
    })
}
