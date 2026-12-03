use super::*;
use sdable_core::authority::{
    EffectReceipt, ReceiptState, WorkspaceRecoveryBasis as CoreRecoveryBasis,
};

pub(crate) fn workspace_recovery_owner(
    project: &ProjectId,
    receipt: &EffectReceipt,
) -> ReceiptOwner {
    ReceiptOwner {
        project_id: project.clone(),
        command_id: format!("workspace-recovery:{}", receipt.id.as_str()),
    }
}

#[derive(Deserialize)]
struct RecoveryMaterial {
    approval: RecoveryApproval,
}

#[derive(Deserialize)]
struct RecoveryApproval {
    git: WorkspaceRecoveryBasis,
}

impl Git {
    pub(crate) fn reserve_workspace_recovery(
        self: &Arc<Self>,
        project: &ProjectId,
        receipt: &EffectReceipt,
        basis: &CoreRecoveryBasis,
    ) -> Result<(), ErrorInput> {
        let result = (|| {
            if receipt.state != ReceiptState::Prepared {
                return Err(mismatch(
                    "Only a Prepared reconstruction effect retains Git exclusion",
                ));
            }
            let git = self.workspace_recovery_material(project, receipt, basis)?;
            self.reserve_effect(
                &git.common_dir,
                workspace_recovery_owner(project, receipt),
                Some(git.path),
            )?;
            self.repositories.describe_receipt(
                &git.common_dir,
                &workspace_recovery_owner(project, receipt),
                coordination::WriteContext {
                    project_id: Some(project.clone()),
                    change_id: receipt.change_id.clone(),
                    operation: Some("workspaceRecovery".into()),
                    step: Some(receipt.id.as_str().into()),
                },
            )
        })();
        result.map_err(|error: GitMaterialError| ErrorInput::source(error.classified()))
    }

    pub(crate) fn release_workspace_recovery(
        self: &Arc<Self>,
        project: &ProjectId,
        receipt: &EffectReceipt,
        basis: &CoreRecoveryBasis,
    ) -> Result<(), ErrorInput> {
        let result = (|| {
            CoreRecoveryBasis::verify_released_process(receipt).map_err(|error| {
                mismatch("Reconstruction exclusion requires its original Core process settlement")
                    .with_cause(ErrorInput::source(error))
            })?;
            let git = self.workspace_recovery_material(project, receipt, basis)?;
            self.release(&git.common_dir, &workspace_recovery_owner(project, receipt))
        })();
        result.map_err(|error: GitMaterialError| ErrorInput::source(error.classified()))
    }

    pub(super) fn restore_workspace_recoveries(
        self: &Arc<Self>,
        project: &Project,
    ) -> Result<(), ErrorInput> {
        for (receipt, basis) in
            sdable_core::storage_compatibility::observe_project_recovery(project)
                .map_err(ErrorInput::source)?
        {
            if receipt.state == ReceiptState::Prepared {
                self.reserve_workspace_recovery(&project.id, &receipt, &basis)?;
            }
        }
        Ok(())
    }

    fn workspace_recovery_material(
        self: &Arc<Self>,
        project: &ProjectId,
        receipt: &EffectReceipt,
        basis: &CoreRecoveryBasis,
    ) -> Result<WorkspaceRecoveryBasis, GitMaterialError> {
        if receipt.project_id != *project
            || receipt.lease.project_id != *project
            || receipt.id.as_str().is_empty()
            || receipt.change_id.is_none()
        {
            return Err(mismatch(
                "Reconstruction receipt belongs to a different or incomplete owner",
            ));
        }
        let original = CoreRecoveryBasis::from_effect_receipt(receipt).map_err(|error| {
            mismatch("Reconstruction receipt basis cannot be read")
                .with_cause(ErrorInput::source(error))
        })?;
        if original.as_ref() != Some(basis) {
            return Err(mismatch(
                "Reconstruction exclusion does not match the original Core effect",
            ));
        }
        let material: RecoveryMaterial =
            serde_json::from_str(&basis.material_basis).map_err(|error| {
                mismatch("Reconstruction Git basis cannot be decoded")
                    .with_cause(ErrorInput::source(error))
            })?;
        let git = material.approval.git;
        if git.workspace_id != basis.workspace_id.as_str()
            || git.path != Path::new(&basis.worktree_path)
            || git.branch != basis.branch
            || git.commit != basis.commit
            || !valid_oid(&git.commit)
        {
            return Err(mismatch(
                "Core and Git reconstruction materials name different Workspaces or commits",
            ));
        }
        let source = git
            .source_path
            .canonicalize()
            .map_err(cleanup_read_failure)?;
        let common = git
            .common_dir
            .canonicalize()
            .map_err(cleanup_read_failure)?;
        let operation = self.session().read();
        if source != git.source_path
            || common != git.common_dir
            || operation
                .required_git_path(&source, &["rev-parse", "--show-toplevel"])?
                .canonicalize()
                .map_err(cleanup_read_failure)?
                != source
            || operation.git_common_directory(&source)? != common
            || workspace_path(&source, &git.workspace_id)? != git.path
            || workspace_branch(&git.workspace_id)? != git.branch
            || resolve_cleanup_path(&git.path)? != git.path
        {
            return Err(mismatch(
                "Reconstruction repository or fixed Workspace identity changed",
            ));
        }
        Ok(git)
    }
}

fn mismatch(message: &str) -> GitMaterialError {
    GitMaterialError::WorkspaceIdentityMismatch(message.into())
}
