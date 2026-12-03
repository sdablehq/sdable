use super::*;
use std::{fs, path::Path};

fn workspace_head_matches(workspace: &VerifiedWorkspace, execution_commit: &str) -> bool {
    match execution_commit {
        UNBORN_HEAD => workspace.head.is_none(),
        expected => workspace.head.as_deref() == Some(expected),
    }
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
        let resolved = self.resolve_ref(source_path, &format!("{execution_commit}^{{commit}}"))?;
        if resolved != execution_commit {
            return Err(GitMaterialError::ReadFailed(format!(
                "execution commit is not a complete commit identity: expected {execution_commit}, resolved {resolved}"
            )));
        }
        Ok(())
    }

    pub(super) fn ensure_workspace_at_commit(
        &self,
        source_path: &Path,
        workspace_id: &str,
        execution_commit: &str,
        unborn_ref: Option<&str>,
    ) -> Result<VerifiedWorkspace, GitMaterialError> {
        validate_attempt_id(workspace_id)?;
        self.verify_exact_commit(source_path, execution_commit)?;
        let path = workspace_path(source_path, workspace_id)?;
        if path.exists() {
            match self.verify_workspace(source_path, workspace_id) {
                Ok(existing) if workspace_head_matches(&existing, execution_commit) => {
                    return Ok(existing);
                }
                Ok(existing) => {
                    return Err(GitMaterialError::WorkspaceIdentityMismatch(format!(
                        "existing managed worktree head {:?} does not equal execution commit {execution_commit}",
                        existing.head
                    )));
                }
                Err(original) => return Err(original),
            }
        }
        self.remove_temporary_workspace(source_path, workspace_id, execution_commit)?;
        self.allocate_worktree_at_commit(source_path, workspace_id, execution_commit, unborn_ref)?;
        let workspace = self.verify_workspace(source_path, workspace_id)?;
        if !workspace_head_matches(&workspace, execution_commit) {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(format!(
                "new managed worktree head does not equal execution commit {execution_commit}"
            )));
        }
        Ok(workspace)
    }

    pub(super) fn allocate_worktree_at_commit(
        &self,
        source_path: &Path,
        workspace_id: &str,
        execution_commit: &str,
        unborn_ref: Option<&str>,
    ) -> Result<ManagedWorktree, GitMaterialError> {
        validate_attempt_id(workspace_id)?;
        self.verify_exact_commit(source_path, execution_commit)?;
        self.allocate_branch_worktree(source_path, workspace_id, execution_commit, unborn_ref)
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

    pub(super) fn allocate_branch_worktree(
        &self,
        source_path: &Path,
        workspace_id: &str,
        execution_commit: &str,
        unborn_ref: Option<&str>,
    ) -> Result<ManagedWorktree, GitMaterialError> {
        let worktree_path = if definition_generation(workspace_id)?.is_some() {
            worktree::validated_paths(self, source_path, workspace_id)?.1
        } else {
            workspace_path(source_path, workspace_id)?
        };
        if worktree_path.exists() {
            return Err(GitMaterialError::WorktreeCollision(worktree_path));
        }
        self.provider_resources.invalidate(&worktree_path)?;
        let branch = workspace_branch(workspace_id)?;
        fs::create_dir_all(
            worktree_path.parent().ok_or_else(|| {
                GitMaterialError::ReadFailed("worktree has no parent".to_string())
            })?,
        )
        .map_err(|error| {
            GitMaterialError::ReadFailed(error.to_string())
                .with_cause(sdable_core::error::ErrorInput::source(error))
        })?;
        let observation = self.observe(source_path)?;
        let worktree_path_arg = worktree_path.to_string_lossy().to_string();
        if execution_commit == UNBORN_HEAD {
            let unborn_ref = unborn_ref.ok_or_else(|| {
                GitMaterialError::ReadFailed(
                    "an unborn execution requires its symbolic destination ref".to_string(),
                )
            })?;
            if !observation.is_unborn() || !matches_unborn_ref(&observation, unborn_ref) {
                return Err(GitMaterialError::ReadFailed(
                    "the source is not at the requested unborn destination".to_string(),
                ));
            }
            self.run_git(
                source_path,
                &[
                    "worktree",
                    "add",
                    "--orphan",
                    "-b",
                    &branch,
                    &worktree_path_arg,
                ],
            )?;
        } else {
            self.run_git(
                source_path,
                &[
                    "worktree",
                    "add",
                    "-b",
                    &branch,
                    &worktree_path_arg,
                    execution_commit,
                ],
            )?;
        }
        let worktree_observation = self.observe(&worktree_path)?;
        if worktree_observation.dirty()
            || worktree_observation.head.as_deref().unwrap_or(UNBORN_HEAD) != execution_commit
        {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "Allocated worktree differs from exact clean commit".into(),
            ));
        }
        Ok(ManagedWorktree {
            path: worktree_path,
            branch: worktree_observation.branch,
            target_ref: execution_commit.to_string(),
            head: worktree_observation.head,
        })
    }
}
