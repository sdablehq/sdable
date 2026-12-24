use super::*;
use sdable_core::git_material::OwnedWorkspaceCleanup;
use worktree_git::{Basis, Receipt, Stage};

fn exact(commit: &str) -> Basis<'_> {
    Basis::Exact((commit != UNBORN_HEAD).then_some(commit))
}

impl worktree_git::Cleanup for worktree::Runner<'_> {
    fn remove_contents(&self, removal: &worktree_git::Removal) -> Result<(), GitMaterialError> {
        self.0.remove_workspace_contents(removal)
    }
    fn stage(&self, stage: Stage) -> Result<(), GitMaterialError> {
        if let Some(progress) = &self.0.cleanup_progress {
            progress
                .stage(match stage {
                    Stage::GitFinalization => CleanupStage::GitFinalization,
                    Stage::Verification => CleanupStage::Verification,
                    Stage::Complete => CleanupStage::Complete,
                })
                .map_err(execution::owner_failure)?;
        }
        Ok(())
    }
}

impl Operation {
    pub(super) fn verify_workspace_cleanup_eligible(
        &self,
        source: &Path,
        basis: &sdable_core::git_material::WorkspaceCleanupBasis,
    ) -> Result<(), GitMaterialError> {
        self.verify_workspace_basis(source, basis)?;
        Ok(worktree::target(self, source, &basis.workspace_id)?
            .check_release(&worktree::Runner(self), exact(&basis.commit))?)
    }

    pub(super) fn verify_temporary_workspace_removed(
        &self,
        source: &Path,
        basis: &sdable_core::git_material::WorkspaceCleanupBasis,
    ) -> Result<(), GitMaterialError> {
        self.verify_workspace_basis(source, basis)?;
        Ok(worktree::target(self, source, &basis.workspace_id)?
            .verify_removed(&worktree::Runner(self))?)
    }

    pub(super) fn git_common_directory(
        &self,
        source: &Path,
    ) -> Result<std::path::PathBuf, GitMaterialError> {
        self.required_git_path(source, &["rev-parse", "--git-common-dir"])?
            .canonicalize()
            .map_err(cleanup_read_failure)
    }

    pub(super) fn verify_workspace_basis(
        &self,
        source: &Path,
        basis: &sdable_core::git_material::WorkspaceCleanupBasis,
    ) -> Result<(), GitMaterialError> {
        basis
            .validate()
            .map_err(GitMaterialError::WorkspaceIdentityMismatch)?;
        if self.git_common_directory(source)? != basis.common_directory {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "workspace repository differs from its original owner".into(),
            ));
        }
        Ok(())
    }

    pub(super) fn remove_temporary_workspace(
        &self,
        source: &Path,
        id: &str,
        commit: &str,
    ) -> Result<(), GitMaterialError> {
        let target = worktree::target(self, source, id)?;
        Ok(target.release(&worktree::Runner(self), exact(commit), || {
            self.provider_resources.invalidate(target.path())
        })?)
    }

    pub(super) fn owned_cleanup_basis(
        &self,
        source: &Path,
        id: &str,
    ) -> Result<OwnedWorkspaceCleanup, GitMaterialError> {
        let target = worktree::target(self, source, id)?;
        let receipt = target.owned_receipt(&worktree::Runner(self), |private| {
            if self
                .registration(target.source(), target.path())?
                .is_some_and(|(reference, _)| {
                    reference == format!("refs/heads/{}", target.branch())
                })
            {
                return Ok(());
            }
            if let operation @ GitWorktreeOperation::Rebase { .. } =
                operation::observe_operation_at(&private.git_dir)?
            {
                self.owned_workspace_branch(target.path(), id, &operation)?;
                return Ok(());
            }
            Err(GitMaterialError::WorkspaceIdentityMismatch(
                "original workspace registration ownership is unconfirmed".into(),
            ))
        })?;
        Ok(OwnedWorkspaceCleanup {
            workspace_id: id.to_owned(),
            common_directory: receipt.common_dir,
            workspace: receipt.workspace,
            registration: receipt.registration,
            branch_head: receipt.head,
            remaining_failure: None,
        })
    }

    pub(super) fn remove_owned_workspace(
        &self,
        source: &Path,
        basis: &OwnedWorkspaceCleanup,
    ) -> Result<(), GitMaterialError> {
        let target = worktree::target(self, source, &basis.workspace_id)?;
        let receipt = Receipt {
            path: target.path().to_owned(),
            branch: target.branch().to_owned(),
            common_dir: basis.common_directory.clone(),
            workspace: basis.workspace,
            registration: basis.registration,
            head: basis.branch_head.clone(),
        };
        Ok(
            target.release(&worktree::Runner(self), Basis::Owned(&receipt), || {
                self.provider_resources.invalidate(target.path())
            })?,
        )
    }

    fn remove_workspace_contents(
        &self,
        removal: &worktree_git::Removal,
    ) -> Result<(), GitMaterialError> {
        use sdable_core::command_execution::CommandObserver;
        let path = &removal.receipt.path;
        let identity = removal.receipt.workspace.ok_or_else(|| {
            GitMaterialError::WorkspaceIdentityMismatch("missing checkout identity".into())
        })?;
        let (device, file) = identity.local().map_err(cleanup_read_failure)?;
        let progress = self.cleanup_progress.clone().ok_or_else(|| {
            GitMaterialError::ReadFailed("cleanup requires an observed execution owner".into())
        })?;
        progress
            .stage(CleanupStage::Deleting)
            .map_err(execution::owner_failure)?;
        progress.check().map_err(execution::owner_failure)?;
        (self.check)().map_err(execution::owner_failure)?;
        let timeout = self
            .deadline
            .checked_duration_since(Instant::now())
            .ok_or(GitMaterialError::TimedOut("cleanup"))?;
        let mut command = Command::new(std::env::current_exe().map_err(cleanup_read_failure)?);
        #[cfg(test)]
        if std::env::var_os("SDABLE_CLEANUP_WORKER_BIN").is_none() {
            command
                .args([
                    "--exact",
                    "git::cleanup_worker::tests::worker_subprocess",
                    "--nocapture",
                    "--quiet",
                ])
                .env("SDABLE_TEST_CLEANUP_CHILD", "1")
                .env("SDABLE_TEST_CLEANUP_PATH", path)
                .env("SDABLE_TEST_CLEANUP_DEV", device.to_string())
                .env("SDABLE_TEST_CLEANUP_INO", file.to_string());
        } else {
            command
                .arg("--sdable-cleanup-worker")
                .arg(path)
                .arg(device.to_string())
                .arg(file.to_string());
        }
        #[cfg(not(test))]
        command
            .arg("--sdable-cleanup-worker")
            .arg(path)
            .arg(device.to_string())
            .arg(file.to_string());
        #[cfg(windows)]
        command.arg(
            serde_json::to_string(removal)
                .map_err(|error| GitMaterialError::ReadFailed(error.to_string()))?,
        );
        let output = self
            .executor
            .output_observed(
                command,
                None,
                timeout,
                Box::new((self.permit.clone(), self.workspace_write.clone())),
                progress.clone(),
            )
            .map_err(|error| execution::owner_failure(progress.stop(error)))?;
        if !output.status.success() {
            return Err(GitMaterialError::CommandFailed(format!(
                "workspace cleanup worker failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        (self.check)().map_err(execution::owner_failure)?;
        progress
            .finish_deletion()
            .map_err(execution::owner_failure)?;
        Ok(())
    }

    pub(super) fn registration(
        &self,
        source: &Path,
        path: &Path,
    ) -> Result<Option<(String, Option<String>)>, GitMaterialError> {
        let mut found = None;
        for entry in self.worktree_registrations(source)? {
            if resolve_cleanup_path(&entry.path)? != path {
                continue;
            }
            if found.is_some() {
                return Err(GitMaterialError::WorkspaceIdentityMismatch(
                    "multiple Git registrations claim the cleanup path".into(),
                ));
            }
            found = Some((entry.branch.unwrap_or_default(), entry.head));
        }
        Ok(found)
    }
}

#[cfg(test)]
#[path = "temporary_cleanup/tests.rs"]
mod tests;
