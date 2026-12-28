use super::*;
use worktree_git::Baseline;

fn baseline<'a>(
    execution_commit: &'a str,
    unborn_ref: Option<&'a str>,
) -> Result<Baseline<'a>, GitMaterialError> {
    if execution_commit == UNBORN_HEAD {
        return unborn_ref.map(Baseline::Unborn).ok_or_else(|| {
            GitMaterialError::ReadFailed(
                "an unborn execution requires its symbolic destination ref".into(),
            )
        });
    }
    Ok(Baseline::Commit(execution_commit))
}

impl Operation {
    pub(super) fn verify_exact_commit(
        &self,
        source_path: &Path,
        execution_commit: &str,
    ) -> Result<(), GitMaterialError> {
        if execution_commit == UNBORN_HEAD {
            return Ok(());
        }
        Ok(worktree_git::verify_exact_commit(
            &worktree::Runner(self),
            source_path,
            execution_commit,
        )?)
    }

    pub(super) fn ensure_workspace_at_commit(
        &self,
        source_path: &Path,
        workspace_id: &str,
        execution_commit: &str,
        unborn_ref: Option<&str>,
    ) -> Result<VerifiedWorkspace, GitMaterialError> {
        let target = worktree::target(self, source_path, workspace_id)?;
        self.provider_resources.invalidate(target.path())?;
        let checkout = target.ensure(
            &worktree::Runner(self),
            baseline(execution_commit, unborn_ref)?,
        )?;
        self.verify_lfs_checkout(&checkout.path, execution_commit)?;
        Ok(VerifiedWorkspace {
            id: workspace_id.to_string(),
            path: checkout.path,
            branch: checkout.branch,
            head: checkout.head,
            git_dir: checkout.git_dir,
            common_dir: checkout.common_dir,
        })
    }

    pub(super) fn allocate_worktree_at_commit(
        &self,
        source_path: &Path,
        workspace_id: &str,
        execution_commit: &str,
        unborn_ref: Option<&str>,
    ) -> Result<ManagedWorktree, GitMaterialError> {
        let target = worktree::target(self, source_path, workspace_id)?;
        self.provider_resources.invalidate(target.path())?;
        let checkout = target.create(
            &worktree::Runner(self),
            baseline(execution_commit, unborn_ref)?,
        )?;
        self.verify_lfs_checkout(&checkout.path, execution_commit)?;
        Ok(ManagedWorktree {
            path: workspace_path(source_path, workspace_id)?,
            branch: Some(checkout.branch),
            head: checkout.head,
            target_ref: execution_commit.into(),
        })
    }

    pub(super) fn allocate_ephemeral_worktree(
        &self,
        source_path: &Path,
        workspace_id: &str,
        execution_commit: &str,
        unborn_ref: Option<&str>,
    ) -> Result<ManagedWorktree, GitMaterialError> {
        self.allocate_worktree_at_commit(source_path, workspace_id, execution_commit, unborn_ref)
    }
}
