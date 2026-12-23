use super::*;
pub use worktree_git::GitWorktreeOperation;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceUse {
    Working,
    DefinitionProjection,
    SettledMaterial,
}

pub(super) fn observe_operation_at(
    git_dir: &Path,
) -> Result<GitWorktreeOperation, GitMaterialError> {
    Ok(worktree_git::observe_operation_at::<GitMaterialError>(
        git_dir,
    )?)
}

pub(super) fn managed_branch_ref(observation: &GitObservation) -> Result<String, GitMaterialError> {
    observation
        .branch
        .as_deref()
        .filter(|branch| branch.starts_with("sdable/"))
        .map(|branch| format!("refs/heads/{branch}"))
        .ok_or_else(|| {
            GitMaterialError::ReadFailed(
                "managed worktree branch is outside the sdable namespace".into(),
            )
        })
}

pub(super) fn require_branch_binding(
    actual_short: Option<&str>,
    expected_full: &str,
) -> Result<(), GitMaterialError> {
    let actual = actual_short.map(|branch| format!("refs/heads/{branch}"));
    if actual.as_deref() != Some(expected_full) {
        return Err(GitMaterialError::ReadFailed(format!(
            "Git branch changed: expected {expected_full}, actual {}",
            actual.as_deref().unwrap_or("detached HEAD")
        )));
    }
    Ok(())
}

impl Operation {
    pub(super) fn observe_settled_checkout(
        &self,
        path: &Path,
    ) -> Result<GitObservation, GitMaterialError> {
        let observation = self.observe(path)?;
        let operation = self.observe_worktree_operation(path)?;
        if operation != GitWorktreeOperation::None {
            return Err(GitMaterialError::WorkspaceOperationInProgress(operation));
        }
        Ok(observation)
    }

    pub(super) fn observe_settled_branch(
        &self,
        path: &Path,
        expected_branch: &str,
    ) -> Result<GitObservation, GitMaterialError> {
        let observation = self.observe_settled_checkout(path)?;
        require_branch_binding(observation.branch.as_deref(), expected_branch)?;
        Ok(observation)
    }

    pub(super) fn observe_worktree_operation(
        &self,
        path: &Path,
    ) -> Result<GitWorktreeOperation, GitMaterialError> {
        let git_dir = self.required_git_path(path, &["rev-parse", "--absolute-git-dir"])?;
        observe_operation_at(&git_dir)
    }

    pub(super) fn owned_workspace_branch(
        &self,
        path: &Path,
        workspace_id: &str,
        operation: &GitWorktreeOperation,
    ) -> Result<String, GitMaterialError> {
        let expected = workspace_branch(workspace_id)?;
        let current = self.symbolic_branch(path, true)?;
        if let Some(branch) = &current {
            if branch != &expected {
                return Err(GitMaterialError::WorkspaceIdentityMismatch(format!(
                    "branch {branch} does not equal {expected}"
                )));
            }
        }
        if let GitWorktreeOperation::Rebase {
            branch,
            original_head,
            onto,
        } = operation
        {
            let expected_ref = format!("refs/heads/{expected}");
            if branch != &expected_ref || self.resolve_ref(path, &expected_ref)? != *original_head {
                return Err(GitMaterialError::WorkspaceIdentityMismatch(format!(
                    "rebase origin does not match managed branch {expected_ref} and its original commit"
                )));
            }
            self.verify_exact_commit(path, original_head)?;
            self.verify_exact_commit(path, onto)?;
        } else if current.is_none() {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(format!(
                "detached HEAD without an owned rebase (operation: {})",
                operation.name()
            )));
        }
        Ok(expected)
    }
}

#[cfg(test)]
#[path = "operation/tests.rs"]
mod tests;
