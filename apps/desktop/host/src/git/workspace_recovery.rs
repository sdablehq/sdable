use super::*;

use super::worktree::{
    WorktreeRegistrationIdentity as RecoveryRegistration,
    inspect_workspace_registration as inspect_recovery_registration, validated_paths,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceAvailability {
    Available(VerifiedWorkspace),
    Missing { path: PathBuf },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WorkspaceRecoverySource {
    ManagedBranch,
    ApprovedExecutionCommit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRecoveryBasis {
    pub source_path: PathBuf,
    pub common_dir: PathBuf,
    pub workspace_id: String,
    pub path: PathBuf,
    pub branch: String,
    pub commit: String,
    pub source: WorkspaceRecoverySource,
    pub approved_execution_commit: String,
    registration: Option<RecoveryRegistration>,
}

impl GitSession {
    pub(crate) fn observe_workspace_availability(
        &self,
        source: &Path,
        workspace_id: &str,
    ) -> Result<WorkspaceAvailability, GitMaterialError> {
        self.read()
            .observe_workspace_availability(source, workspace_id)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn prepare_workspace_recovery(
        &self,
        source: &Path,
        workspace_id: &str,
        approved_execution_commit: &str,
    ) -> Result<WorkspaceRecoveryBasis, GitMaterialError> {
        self.read()
            .prepare_workspace_recovery(source, workspace_id, approved_execution_commit)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn recover_workspace(
        &self,
        source: &Path,
        approved: &WorkspaceRecoveryBasis,
    ) -> Result<VerifiedWorkspace, GitMaterialError> {
        self.with_operation("recover_workspace")
            .with_write(source, |operation| {
                operation.recover_workspace(source, approved)
            })
    }

    pub(crate) fn verify_recovered_workspace(
        &self,
        source: &Path,
        approved: &WorkspaceRecoveryBasis,
    ) -> Result<VerifiedWorkspace, GitMaterialError> {
        self.read()
            .verify_recovered_workspace(source, approved)
            .map_err(GitMaterialError::classified)
    }
}

impl Operation {
    pub(super) fn observe_workspace_availability(
        &self,
        source_path: &Path,
        workspace_id: &str,
    ) -> Result<WorkspaceAvailability, GitMaterialError> {
        let (source, path, _) = validated_paths(self, source_path, workspace_id)?;
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => self
                .verify_workspace_for(&source, workspace_id, WorkspaceUse::Working)
                .map(WorkspaceAvailability::Available),
            Ok(_) => Err(GitMaterialError::WorktreeCollision(path)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Ok(WorkspaceAvailability::Missing { path })
            }
            Err(error) => Err(cleanup_read_failure(error)),
        }
    }

    pub(super) fn prepare_workspace_recovery(
        &self,
        source_path: &Path,
        workspace_id: &str,
        approved_execution_commit: &str,
    ) -> Result<WorkspaceRecoveryBasis, GitMaterialError> {
        let (source_path, path, common_dir) = validated_paths(self, source_path, workspace_id)?;
        if !matches!(
            self.observe_workspace_availability(&source_path, workspace_id)?,
            WorkspaceAvailability::Missing { .. }
        ) {
            return Err(GitMaterialError::WorktreeCollision(path));
        }
        let branch = workspace_branch(workspace_id)?;
        let reference = format!("refs/heads/{branch}");
        let retained = self.branch_head(&source_path, &reference)?;
        let (source, commit) = match retained {
            Some(commit) => (WorkspaceRecoverySource::ManagedBranch, commit),
            None => (
                WorkspaceRecoverySource::ApprovedExecutionCommit,
                approved_execution_commit.to_owned(),
            ),
        };
        if !valid_oid(&commit) {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "workspace recovery requires a complete committed object identity".into(),
            ));
        }
        self.verify_exact_commit(&source_path, &commit)?;
        let registration =
            inspect_recovery_registration(self, &source_path, &common_dir, &path, &branch)?;
        Ok(WorkspaceRecoveryBasis {
            source_path,
            common_dir,
            workspace_id: workspace_id.to_owned(),
            path,
            branch,
            commit,
            source,
            approved_execution_commit: approved_execution_commit.to_owned(),
            registration,
        })
    }

    pub(super) fn recover_workspace(
        &self,
        source_path: &Path,
        approved: &WorkspaceRecoveryBasis,
    ) -> Result<VerifiedWorkspace, GitMaterialError> {
        let current = self.prepare_workspace_recovery(
            source_path,
            &approved.workspace_id,
            &approved.approved_execution_commit,
        )?;
        if current.source_path == approved.source_path
            && current.common_dir == approved.common_dir
            && current.workspace_id == approved.workspace_id
            && current.path == approved.path
            && current.branch == approved.branch
        {
            GitMaterialError::check_material_basis(
                &approved.commit,
                &current.commit,
                "The recovery branch changed after approval",
            )?;
        }
        if &current != approved {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "workspace recovery materials changed since approval; approval must be renewed"
                    .into(),
            ));
        }
        let parent = approved
            .path
            .parent()
            .ok_or_else(|| GitMaterialError::ManagedPathOutsideRoot(approved.path.clone()))?;
        fs::create_dir_all(parent).map_err(cleanup_read_failure)?;
        // Use the same repository-relative form as worktree-git allocation.
        // Git for Windows cannot create a checkout under a verbatim DOS path.
        let relative = approved
            .path
            .strip_prefix(&approved.source_path)
            .map_err(|_| GitMaterialError::ManagedPathOutsideRoot(approved.path.clone()))?;
        let relative = relative
            .to_str()
            .ok_or_else(|| GitMaterialError::UnsafeMaterialPath(approved.path.clone()))?;
        let path_arg = format!("./{relative}");
        let mut args = vec!["worktree", "add", "--no-guess-remote"];
        if approved.registration.is_some() {
            args.push("--force");
        }
        match approved.source {
            WorkspaceRecoverySource::ManagedBranch => {
                args.extend([path_arg.as_str(), &approved.branch]);
            }
            WorkspaceRecoverySource::ApprovedExecutionCommit => {
                args.extend(["-b", &approved.branch, &path_arg, &approved.commit]);
            }
        }
        self.run_git(&approved.source_path, &args)?;
        self.verify_recovered_workspace(source_path, approved)
    }

    pub(super) fn verify_recovered_workspace(
        &self,
        source_path: &Path,
        approved: &WorkspaceRecoveryBasis,
    ) -> Result<VerifiedWorkspace, GitMaterialError> {
        let (source, path, common) = validated_paths(self, source_path, &approved.workspace_id)?;
        if source != approved.source_path
            || path != approved.path
            || common != approved.common_dir
            || workspace_branch(&approved.workspace_id)? != approved.branch
        {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "recovered workspace binding differs from the approved Git basis".into(),
            ));
        }
        let workspace = self.verify_workspace(&source, &approved.workspace_id)?;
        if workspace.head.as_deref() != Some(approved.commit.as_str()) {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(format!(
                "recovered workspace HEAD {:?} differs from approved commit {}",
                workspace.head, approved.commit
            )));
        }
        if self.observe(&workspace.path)?.dirty() {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "recovered workspace is not a complete clean checkout of the approved commit"
                    .into(),
            ));
        }
        let registration =
            inspect_recovery_registration(self, &source, &common, &path, &approved.branch)?
                .ok_or_else(|| {
                    GitMaterialError::WorkspaceIdentityMismatch(
                        "recovered workspace has no private Git registration".into(),
                    )
                })?;
        if workspace
            .git_dir
            .canonicalize()
            .map_err(cleanup_read_failure)?
            != registration.git_dir
        {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "recovered workspace Git pointer differs from its registration backlink".into(),
            ));
        }
        Ok(workspace)
    }
}

#[cfg(test)]
mod tests;
