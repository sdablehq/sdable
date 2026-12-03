use super::*;
use crate::git::{GitSession, VerifiedWorkspace, WorkspaceAvailability};
use sdable_core::authority::{
    CommandId, EffectReceipt, ReceiptState, WorkspaceRecoveryBasis, WriterLease,
};

pub(super) fn prepare(
    git: &Arc<crate::git::Git>,
    changes: &ChangeController,
    approval: &RecoveryApproval,
    command: &str,
    lease: &WriterLease,
) -> Result<(WorkspaceRecoveryBasis, EffectReceipt), ErrorInput> {
    if let Some(prior) = &approval.continuation {
        let receipt = changes
            .authority
            .write_owned(&approval.project_id, |authority| {
                authority.resume_workspace_recovery(
                    &approval.project_id,
                    &approval.change_id,
                    &prior.receipt_id,
                    &prior.basis,
                    lease,
                )
            })?;
        if receipt.description != prior.basis.effect_description()
            || receipt.state == ReceiptState::Failed
        {
            return Err("Original recovery effect changed; reread before approval".into());
        }
        if receipt.state == ReceiptState::Prepared {
            git.reserve_workspace_recovery(&approval.project_id, &receipt, &prior.basis)?;
        }
        release_superseded(git, changes, &receipt, &prior.basis)?;
        return Ok((prior.basis.clone(), receipt));
    }
    let basis = WorkspaceRecoveryBasis {
        change_revision: 0,
        attempt_id: approval.attempt_id.clone(),
        workspace_id: approval.workspace_id.clone(),
        workspace_revision: approval.workspace_revision,
        worktree_path: approval.git.path.to_string_lossy().into_owned(),
        branch: approval.git.branch.clone(),
        commit: approval.git.commit.clone(),
        material_basis: serde_json::to_string(&RecoveryIntent {
            command_id: command.into(),
            approval: approval.clone(),
        })
        .map_err(ErrorInput::from)?,
    };
    if let Some(old) = &approval.superseded_receipt {
        let receipt = changes
            .authority
            .read_owned(&approval.project_id, |authority| {
                authority.effect_receipt(old)
            })?
            .ok_or("Superseded recovery effect is missing")?;
        let old_basis = WorkspaceRecoveryBasis::from_effect_receipt(&receipt)?
            .ok_or("Effect is not a workspace recovery")?;
        let receipt = changes
            .authority
            .write_owned(&approval.project_id, |authority| {
                authority.resume_workspace_recovery(
                    &approval.project_id,
                    &approval.change_id,
                    old,
                    &old_basis,
                    lease,
                )
            })?;
        release_superseded(git, changes, &receipt, &old_basis)?;
        if receipt.state == ReceiptState::Prepared {
            git.reserve_workspace_recovery(&approval.project_id, &receipt, &old_basis)?;
            process::Owner::new(
                changes.authority.writer(&approval.project_id)?,
                changes.authority.reader(&approval.project_id)?,
                changes.authority.path(&approval.project_id)?,
                &receipt,
                &old_basis,
            )?
            .recover_process()?;
        }
    }
    let key = CommandId::from(format!("{command}:prepare"));
    let receipt = changes.update_authority(
        &approval.project_id,
        &approval.change_id,
        &[key.clone()],
        &[],
        |authority| {
            if let Some(old) = &approval.superseded_receipt {
                let receipt = authority
                    .effect_receipt(old)
                    .ok_or("Superseded recovery effect is missing")?;
                let old_basis = WorkspaceRecoveryBasis::from_effect_receipt(&receipt)?
                    .ok_or("Effect is not a workspace recovery")?;
                authority.abandon_workspace_recovery(
                    &approval.project_id,
                    &approval.change_id,
                    old,
                    &old_basis,
                    lease,
                )?;
            }
            authority
                .prepare_workspace_recovery(
                    &approval.project_id,
                    &approval.change_id,
                    key,
                    &basis,
                    lease,
                )
                .map_err(ErrorInput::from)
        },
    )?;
    git.reserve_workspace_recovery(&approval.project_id, &receipt, &basis)?;
    release_superseded(git, changes, &receipt, &basis)?;
    Ok((basis, receipt))
}

fn release_superseded(
    git: &Arc<crate::git::Git>,
    changes: &ChangeController,
    receipt: &EffectReceipt,
    basis: &WorkspaceRecoveryBasis,
) -> Result<(), ErrorInput> {
    let intent: RecoveryIntent =
        serde_json::from_str(&basis.material_basis).map_err(ErrorInput::from)?;
    let Some(old) = intent.approval.superseded_receipt else {
        return Ok(());
    };
    let retired = changes
        .authority
        .read_owned(&receipt.project_id, |authority| {
            authority.effect_receipt(&old)
        })?
        .ok_or("Superseded recovery effect is missing")?;
    if retired.project_id != receipt.project_id
        || retired.change_id != receipt.change_id
        || retired.state != ReceiptState::Failed
    {
        return Err(
            "Superseded recovery effect has not been abandoned by its original owner".into(),
        );
    }
    let old_basis = WorkspaceRecoveryBasis::from_effect_receipt(&retired)?
        .ok_or("Superseded effect is not a Workspace recovery")?;
    git.release_workspace_recovery(&receipt.project_id, &retired, &old_basis)
}

pub(super) fn verify_settled(
    git: &GitSession,
    source: &std::path::Path,
    approval: &RecoveryApproval,
) -> Result<VerifiedWorkspace, ErrorInput> {
    let workspace = git
        .verify_workspace(source, approval.workspace_id.as_str())
        .map_err(ErrorInput::source)?;
    if workspace.path != approval.git.path
        || workspace.head.as_deref() != Some(&approval.git.commit)
        || workspace.branch != approval.git.branch
        || workspace.common_dir != approval.git.common_dir
    {
        return Err("Recovered Workspace identity or HEAD changed after verification".into());
    }
    Ok(workspace)
}

pub(super) fn rebuild(
    git_owner: &Arc<crate::git::Git>,
    changes: &ChangeController,
    source: &std::path::Path,
    approval: &RecoveryApproval,
    basis: &WorkspaceRecoveryBasis,
    receipt: &EffectReceipt,
    lease: &WriterLease,
) -> Result<(), ErrorInput> {
    git_owner.execute_sync(|session| {
        let git = session.with_business_scope(
            approval.project_id.clone(),
            Some(approval.change_id.clone()),
        );
        changes.retire_workspace(&approval.project_id, &approval.change_id, || {
            let workspace = if receipt.state == ReceiptState::Settled {
                if receipt.result.as_deref() != Some(&basis.effect_description()) {
                    return Err("Original reconstruction result was not verified".into());
                }
                let workspace = verify_settled(&git, &source, approval)?;
                git_owner.release_workspace_recovery(&approval.project_id, receipt, basis)?;
                workspace
            } else {
                let owner = process::Owner::new(
                    changes.authority.writer(&approval.project_id)?,
                    changes.authority.reader(&approval.project_id)?,
                    changes.authority.path(&approval.project_id)?,
                    receipt,
                    basis,
                )?;
                owner.recover_process()?;
                let effect_git = git
                    .with_receipt_owner(crate::git::workspace_recovery_owner(
                        &approval.project_id,
                        receipt,
                    ))
                    .with_executor(control_plane::process::effect::executor(owner));
                let workspace = match effect_git
                    .observe_workspace_availability(&source, approval.workspace_id.as_str())
                    .map_err(ErrorInput::source)?
                {
                    WorkspaceAvailability::Missing { .. } => {
                        effect_git.recover_workspace(&source, &approval.git)
                    }
                    WorkspaceAvailability::Available(_) => {
                        effect_git.verify_recovered_workspace(&source, &approval.git)
                    }
                }
                .map_err(ErrorInput::source)?;
                let settled = changes.update_authority(
                    &approval.project_id,
                    &approval.change_id,
                    &[],
                    &[],
                    |authority| {
                        authority
                            .settle_change_effect(
                                &receipt.id,
                                lease,
                                &approval.change_id,
                                ReceiptState::Settled,
                                Some(basis.effect_description()),
                            )
                            .map_err(ErrorInput::from)
                    },
                )?;
                git_owner.release_workspace_recovery(&approval.project_id, &settled, basis)?;
                workspace
            };
            let change = changes
                .authority
                .read_owned(&approval.project_id, |authority| {
                    authority
                        .change(&approval.project_id, &approval.change_id)
                        .map_err(ErrorInput::from)
                })?;
            if observation::definition_basis(&change)? != approval.definition_basis {
                return Err("Confirmed Definition changed during workspace recovery".into());
            }
            super::super::definition_documents::recovery::restore(&git, &workspace.path, &change)
        })
    })
}

pub(super) fn commit(
    git: &GitSession,
    changes: &ChangeController,
    source: &std::path::Path,
    approval: &RecoveryApproval,
    command: &str,
    basis: &WorkspaceRecoveryBasis,
    receipt: &EffectReceipt,
    lease: &WriterLease,
) -> Result<ChangeRecord, ErrorInput> {
    let workspace = verify_settled(git, &source, approval)?;
    let change = changes
        .authority
        .read_owned(&approval.project_id, |authority| {
            authority
                .change(&approval.project_id, &approval.change_id)
                .map_err(ErrorInput::from)
        })?;
    super::super::definition_documents::recovery::restore(git, &workspace.path, &change)?;
    changes
        .authority
        .write_owned(&approval.project_id, |authority| {
            authority.complete_workspace_recovery(
                &approval.project_id,
                &approval.change_id,
                format!("{command}:commit").into(),
                basis,
                lease,
                &receipt.id,
            )
        })
}
