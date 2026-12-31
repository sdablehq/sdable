use super::*;

impl Operation {
    pub(crate) fn common_directory(&self, source: &Path) -> Result<PathBuf, GitMaterialError> {
        self.git_common_directory(source)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn remove_workspace_with_basis(
        &self,
        source: &Path,
        basis: &sdable_core::git_material::WorkspaceCleanupBasis,
    ) -> Result<(), GitMaterialError> {
        (|| {
            self.verify_workspace_basis(source, basis)?;
            self.remove_temporary_workspace(source, &basis.workspace_id, &basis.commit)
        })()
        .map_err(GitMaterialError::classified)
    }
}

impl GitSession {
    #[cfg(test)]
    pub(crate) fn historical_accept_message(
        &self,
        path: &Path,
        commit: &str,
    ) -> Result<String, GitMaterialError> {
        self.read()
            .commit_message(path, commit)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn prepare_accept_commit_effect(
        &self,
        path: &Path,
        parent: &str,
        message: &str,
    ) -> Result<AcceptCommitEffect, GitMaterialError> {
        self.with_operation("prepare_accept_commit_effect")
            .with_write(path, |operation| {
                operation.prepare_accept_commit_effect(path, parent, message)
            })
    }

    pub(crate) fn apply_accept_commit_effect(
        &self,
        path: &Path,
        basis: &AcceptCommitEffect,
    ) -> Result<String, GitMaterialError> {
        self.with_operation("apply_accept_commit_effect")
            .with_write(path, |operation| {
                operation.apply_accept_commit_effect(path, basis)
            })
    }

    pub(crate) fn verify_accept_commit_effect(
        &self,
        path: &Path,
        basis: &AcceptCommitEffect,
    ) -> Result<(), GitMaterialError> {
        self.read()
            .verify_accept_commit_effect(path, basis)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn exact_accept_commit_parent(
        &self,
        path: &Path,
        commit: &str,
    ) -> Result<String, GitMaterialError> {
        self.read()
            .exact_accept_commit_parent(path, commit)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn snapshot_accept_material(
        &self,
        worktree_path: &Path,
        expected_material_fingerprint: &str,
        temporary_index: &Path,
    ) -> Result<String, GitMaterialError> {
        self.with_operation("snapshot_accept_material")
            .with_write(worktree_path, |operation| {
                operation.snapshot_accept_material(
                    worktree_path,
                    expected_material_fingerprint,
                    temporary_index,
                )
            })
    }

    pub(crate) fn merge_accept_material(
        &self,
        repository: &Path,
        archived_candidate_commit: &str,
        destination_parent: &str,
    ) -> Result<AcceptMergeResult, GitMaterialError> {
        self.with_operation("merge_accept_material")
            .with_write(repository, |operation| {
                operation.merge_accept_material(
                    repository,
                    archived_candidate_commit,
                    destination_parent,
                )
            })
    }

    pub(crate) fn commit_material_tree(
        &self,
        repository: &Path,
        tree: &str,
        destination_parent: &str,
        message: &str,
    ) -> Result<String, GitMaterialError> {
        self.with_operation("commit_material_tree")
            .with_write(repository, |operation| {
                operation.commit_material_tree(repository, tree, destination_parent, message)
            })
    }

    pub(crate) fn commit_accept_tree(
        &self,
        repository: &Path,
        tree: &str,
        destination_parent: &str,
        message: &str,
    ) -> Result<String, GitMaterialError> {
        self.with_operation("commit_accept_tree")
            .with_write(repository, |operation| {
                operation.commit_accept_tree(repository, tree, destination_parent, message)
            })
    }

    pub(crate) fn current_spec_paths(
        &self,
        repository: &Path,
        candidate_commit: &str,
        destination_parent: &str,
    ) -> Result<Vec<PathBuf>, GitMaterialError> {
        self.read()
            .current_spec_paths(repository, candidate_commit, destination_parent)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn verify_commit_parent(
        &self,
        repository: &Path,
        commit: &str,
        parent: &str,
    ) -> Result<(), GitMaterialError> {
        plumbing::verify_lineage(
            &self.read(),
            repository,
            commit,
            None,
            commit_parent(parent).as_slice(),
        )
        .map_err(GitMaterialError::classified)
    }

    pub(crate) fn verify_accept_commit(
        &self,
        repository: &Path,
        commit: &str,
        parent: &str,
        tree: &str,
    ) -> Result<(), GitMaterialError> {
        self.read()
            .verify_accept_commit(repository, commit, parent, tree)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn verify_host_commit(
        &self,
        repository: &Path,
        commit: &str,
        tree: &str,
        parent: &str,
        message: &str,
    ) -> Result<(), GitMaterialError> {
        self.read()
            .verify_host_commit(repository, commit, tree, parent, message)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn install_accept_commit(
        &self,
        worktree_path: &Path,
        expected_head: &str,
        commit: &str,
    ) -> Result<(), GitMaterialError> {
        self.with_operation("install_accept_commit")
            .with_write(worktree_path, |operation| {
                operation.install_accept_commit(worktree_path, expected_head, commit)
            })
    }

    pub(crate) fn seal_accept_material(
        &self,
        worktree_path: &Path,
        expected_head: &str,
        expected_material_fingerprint: &str,
        commit: &str,
        temporary_index: &Path,
    ) -> Result<(), GitMaterialError> {
        self.with_operation("seal_accept_material")
            .with_write(worktree_path, |operation| {
                operation.seal_accept_material(
                    worktree_path,
                    expected_head,
                    expected_material_fingerprint,
                    commit,
                    temporary_index,
                )
            })
    }

    pub(crate) fn verify_exact_commit(
        &self,
        source_path: &Path,
        execution_commit: &str,
    ) -> Result<(), GitMaterialError> {
        self.read()
            .verify_exact_commit(source_path, execution_commit)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn ensure_workspace_at_commit(
        &self,
        source_path: &Path,
        workspace_id: &str,
        execution_commit: &str,
        unborn_ref: Option<&str>,
    ) -> Result<VerifiedWorkspace, GitMaterialError> {
        self.with_operation("ensure_workspace_at_commit")
            .with_write(source_path, |operation| {
                operation.ensure_workspace_at_commit(
                    source_path,
                    workspace_id,
                    execution_commit,
                    unborn_ref,
                )
            })
    }

    #[cfg(test)]
    pub(crate) fn allocate_worktree_at_commit(
        &self,
        source_path: &Path,
        workspace_id: &str,
        execution_commit: &str,
        unborn_ref: Option<&str>,
    ) -> Result<ManagedWorktree, GitMaterialError> {
        self.with_operation("allocate_worktree_at_commit")
            .with_write(source_path, |operation| {
                operation.allocate_worktree_at_commit(
                    source_path,
                    workspace_id,
                    execution_commit,
                    unborn_ref,
                )
            })
    }

    #[cfg(test)]
    pub(crate) fn allocate_ephemeral_worktree(
        &self,
        source_path: &Path,
        workspace_id: &str,
        execution_commit: &str,
        unborn_ref: Option<&str>,
    ) -> Result<ManagedWorktree, GitMaterialError> {
        self.with_operation("allocate_ephemeral_worktree")
            .with_write(source_path, |operation| {
                operation.allocate_ephemeral_worktree(
                    source_path,
                    workspace_id,
                    execution_commit,
                    unborn_ref,
                )
            })
    }

    pub(crate) fn allocate_ephemeral_worktree_with_basis(
        &self,
        source: &Path,
        basis: &sdable_core::git_material::WorkspaceCleanupBasis,
        unborn_ref: Option<&str>,
    ) -> Result<ManagedWorktree, GitMaterialError> {
        self.with_operation("allocate_ephemeral_worktree_with_basis")
            .with_write(source, |operation| {
                operation.verify_workspace_basis(source, basis)?;
                operation.allocate_ephemeral_worktree(
                    source,
                    &basis.workspace_id,
                    &basis.commit,
                    unborn_ref,
                )
            })
    }

    pub(crate) fn fast_forward_managed_branch(
        &self,
        source_path: &Path,
        branch: &str,
        destination_ref: &str,
        expected_parent: &str,
        expected_candidate: &str,
    ) -> Result<String, GitMaterialError> {
        let mut issued = false;
        self.with_operation("fast_forward_managed_branch")
            .with_write(source_path, |operation| {
                operation.fast_forward_managed_branch(
                    source_path,
                    branch,
                    destination_ref,
                    expected_parent,
                    expected_candidate,
                    &mut issued,
                )
            })
            .map_err(|error| {
                if issued {
                    error
                } else {
                    GitMaterialError::TargetWriteNotIssued(Box::new(error))
                }
            })
    }

    pub(crate) fn observe(&self, source_path: &Path) -> Result<GitObservation, GitMaterialError> {
        self.read()
            .observe(source_path)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn unmerged_paths(
        &self,
        workspace: &Path,
        paths: &[&str],
    ) -> Result<Vec<PathBuf>, GitMaterialError> {
        self.read()
            .unmerged_paths(workspace, paths)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn local_branch_head(
        &self,
        source: &Path,
        reference: &str,
    ) -> Result<String, GitMaterialError> {
        self.read()
            .branch_head(source, reference)
            .map_err(GitMaterialError::classified)?
            .ok_or_else(|| GitMaterialError::ReadFailed(format!("Missing branch {reference}")))
    }

    pub(crate) fn branch_refs(&self, source_path: &Path) -> Result<Vec<String>, GitMaterialError> {
        self.read()
            .branch_refs(source_path)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn observe_settled_checkout(
        &self,
        source_path: &Path,
    ) -> Result<GitObservation, GitMaterialError> {
        self.read()
            .observe_settled_checkout(source_path)
            .map_err(GitMaterialError::classified)
    }

    #[cfg(test)]
    pub(crate) fn observe_worktree_operation(
        &self,
        path: &Path,
    ) -> Result<GitWorktreeOperation, GitMaterialError> {
        self.read()
            .observe_worktree_operation(path)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn is_ancestor(
        &self,
        repository_path: &Path,
        ancestor: &str,
        descendant: &str,
    ) -> Result<bool, GitMaterialError> {
        self.read()
            .is_ancestor(repository_path, ancestor, descendant)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn candidate_contains_destination(
        &self,
        repository_path: &Path,
        destination_head: &str,
        candidate_head: Option<&str>,
    ) -> Result<bool, GitMaterialError> {
        self.read()
            .candidate_contains_destination(repository_path, destination_head, candidate_head)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn git_common_directory(
        &self,
        source: &Path,
    ) -> Result<std::path::PathBuf, GitMaterialError> {
        self.read()
            .git_common_directory(source)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn remove_temporary_workspace(
        &self,
        source: &Path,
        id: &str,
        commit: &str,
    ) -> Result<(), GitMaterialError> {
        self.with_operation("remove_temporary_workspace")
            .cleanup(source, |operation| {
                operation.remove_temporary_workspace(source, id, commit)
            })
    }

    pub(crate) fn remove_workspace_with_basis(
        &self,
        source: &Path,
        basis: &sdable_core::git_material::WorkspaceCleanupBasis,
    ) -> Result<(), GitMaterialError> {
        self.with_operation("remove_workspace_with_basis")
            .cleanup(source, |operation| {
                operation.remove_workspace_with_basis(source, basis)
            })
    }

    pub(crate) fn owned_cleanup_basis(
        &self,
        source: &Path,
        id: &str,
    ) -> Result<sdable_core::git_material::OwnedWorkspaceCleanup, GitMaterialError> {
        self.read()
            .owned_cleanup_basis(source, id)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn remove_owned_workspace(
        &self,
        source: &Path,
        basis: &sdable_core::git_material::OwnedWorkspaceCleanup,
    ) -> Result<(), GitMaterialError> {
        self.with_operation("remove_owned_workspace")
            .cleanup(source, |operation| {
                operation.remove_owned_workspace(source, basis)
            })
    }

    pub(crate) fn verify_workspace_removed_with_basis(
        &self,
        source: &Path,
        basis: &sdable_core::git_material::WorkspaceCleanupBasis,
    ) -> Result<(), GitMaterialError> {
        self.read()
            .verify_temporary_workspace_removed(source, basis)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn verify_workspace_cleanup_eligible(
        &self,
        source: &Path,
        basis: &sdable_core::git_material::WorkspaceCleanupBasis,
    ) -> Result<(), GitMaterialError> {
        self.read()
            .verify_workspace_cleanup_eligible(source, basis)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn resolve_ref(
        &self,
        source_path: &Path,
        reference: &str,
    ) -> Result<String, GitMaterialError> {
        self.read()
            .resolve_ref(source_path, reference)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn resolve_ref_or_unborn(
        &self,
        source_path: &Path,
        reference: &str,
    ) -> Result<String, GitMaterialError> {
        self.read()
            .resolve_ref_or_unborn(source_path, reference)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn observe_managed_worktree(
        &self,
        worktree_path: &Path,
    ) -> Result<ManagedWorktreeObservation, GitMaterialError> {
        self.read()
            .observe_managed_worktree(worktree_path)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn material_fingerprint(
        &self,
        worktree_path: &Path,
    ) -> Result<String, GitMaterialError> {
        self.read()
            .material_fingerprint(worktree_path)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn verify_workspace(
        &self,
        source_path: &Path,
        workspace_id: &str,
    ) -> Result<VerifiedWorkspace, GitMaterialError> {
        self.read()
            .verify_workspace(source_path, workspace_id)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn verify_workspace_for(
        &self,
        source_path: &Path,
        workspace_id: &str,
        usage: WorkspaceUse,
    ) -> Result<VerifiedWorkspace, GitMaterialError> {
        self.read()
            .verify_workspace_for(source_path, workspace_id, usage)
            .map_err(GitMaterialError::classified)
    }
}
