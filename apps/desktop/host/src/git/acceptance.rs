use super::*;
use std::fs::OpenOptions;

mod reset_basis;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcceptMergeResult {
    Clean {
        tree: String,
    },
    Conflicted {
        paths: Vec<PathBuf>,
        diagnostics: String,
    },
}

fn preparation_error(message: impl Into<String>) -> GitMaterialError {
    GitMaterialError::ReadFailed(message.into())
}

impl Operation {
    pub(super) fn snapshot_accept_material(
        &self,
        worktree_path: &Path,
        expected_material_fingerprint: &str,
        temporary_index: &Path,
    ) -> Result<String, GitMaterialError> {
        let (tree, parent) = self.snapshot_candidate_tree(
            worktree_path,
            expected_material_fingerprint,
            temporary_index,
        )?;
        let commit = self.commit_material_tree(
            worktree_path,
            &tree,
            &parent,
            "Sdable Accept material snapshot",
        )?;
        self.observe_settled_checkout(worktree_path)?;
        Ok(commit)
    }

    pub(super) fn snapshot_candidate_tree(
        &self,
        worktree_path: &Path,
        expected_material_fingerprint: &str,
        temporary_index: &Path,
    ) -> Result<(String, String), GitMaterialError> {
        if !temporary_index.is_absolute() {
            return Err(preparation_error("Accept temporary index must be absolute"));
        }
        let before = self.observe_settled_checkout(worktree_path)?;
        if !before.conflicts.is_empty() {
            return Err(GitMaterialError::ConflictSource(before.conflicts));
        }
        if self.material_fingerprint(worktree_path)? != expected_material_fingerprint {
            return Err(GitMaterialError::BasisChanged(
                "Candidate material changed before Accept snapshot".into(),
            ));
        }
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(temporary_index)
            .map_err(|e| {
                preparation_error(e.to_string())
                    .with_cause(sdable_core::error::ErrorInput::source(e))
            })?;
        let result = (|| {
            fs::remove_file(temporary_index).map_err(|e| {
                preparation_error(e.to_string())
                    .with_cause(sdable_core::error::ErrorInput::source(e))
            })?;
            let entries =
                worktree_git::query::staged_records(&worktree::Runner(self), worktree_path)?;
            let tree =
                plumbing::snapshot_index(self, worktree_path, temporary_index, &entries, || {
                    self.stage_candidate(worktree_path, Some(temporary_index))
                })?;
            if self.material_fingerprint(worktree_path)? != expected_material_fingerprint {
                return Err(GitMaterialError::BasisChanged(
                    "Candidate material changed during Accept snapshot".into(),
                ));
            }
            self.observe_settled_checkout(worktree_path)?;
            self.check_rule_transition(
                worktree_path,
                before.head.as_deref().unwrap_or(UNBORN_HEAD),
                &tree,
            )?;
            self.verify_lfs_checkout(worktree_path, &tree)?;
            Ok((tree, before.head.unwrap_or_else(|| UNBORN_HEAD.to_owned())))
        })();
        match fs::remove_file(temporary_index) {
            Ok(()) => result,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => result,
            Err(e) => match result {
                Ok(_) => Err(preparation_error(e.to_string())
                    .with_cause(sdable_core::error::ErrorInput::source(e))),
                Err(primary) => {
                    Err(primary.with_handling_failure(sdable_core::error::ErrorInput::source(e)))
                }
            },
        }
    }

    pub(super) fn merge_accept_material(
        &self,
        repository: &Path,
        archived_candidate_commit: &str,
        destination_parent: &str,
    ) -> Result<AcceptMergeResult, GitMaterialError> {
        self.verify_exact_commit(repository, archived_candidate_commit)?;
        self.verify_exact_commit(repository, destination_parent)?;
        if destination_parent == UNBORN_HEAD {
            let tree = worktree_git::query::tree_id(
                &worktree::Runner(self),
                repository,
                archived_candidate_commit,
            )?;
            self.check_checkout_filters(repository, &tree)?;
            return Ok(AcceptMergeResult::Clean { tree });
        }
        let result = worktree_git::objects::merge_tree(
            archived_candidate_commit,
            destination_parent,
            |args| {
                let out = self.git_output(repository, args)?;
                if !matches!(out.status.code(), Some(0 | 1)) {
                    return Err(command_failure(&out));
                }
                Ok(out)
            },
        )?;
        if result.conflicted {
            return Ok(AcceptMergeResult::Conflicted {
                paths: result.paths,
                diagnostics: result.diagnostic,
            });
        }
        let tree = result.tree;
        if !worktree_git::query::exact_tree(&worktree::Runner(self), repository, &tree)? {
            return Err(preparation_error("Merge did not return an exact tree"));
        }
        self.check_checkout_filters(repository, &tree)?;
        Ok(AcceptMergeResult::Clean { tree })
    }

    pub(super) fn commit_material_tree(
        &self,
        repository: &Path,
        tree: &str,
        destination_parent: &str,
        message: &str,
    ) -> Result<String, GitMaterialError> {
        if !worktree_git::query::exact_tree(&worktree::Runner(self), repository, tree)? {
            return Err(preparation_error(
                "Accept requires a complete tree identity",
            ));
        }
        self.verify_exact_commit(repository, destination_parent)?;
        let commit = plumbing::commit_tree(
            self,
            repository,
            tree,
            commit_parent(destination_parent).as_slice(),
            message,
        )?;
        self.verify_exact_commit(repository, &commit)?;
        Ok(commit)
    }

    pub(super) fn current_spec_paths(
        &self,
        repository: &Path,
        candidate_commit: &str,
        destination_parent: &str,
    ) -> Result<Vec<PathBuf>, GitMaterialError> {
        self.verify_exact_commit(repository, candidate_commit)?;
        self.verify_exact_commit(repository, destination_parent)?;
        if destination_parent == UNBORN_HEAD {
            return Ok(Vec::new());
        }
        plumbing::changed_since_base(
            self,
            repository,
            candidate_commit,
            destination_parent,
            "openspec/specs/",
        )?
        .iter()
        .map(|p| safe_relative_path(p))
        .collect()
    }

    pub(super) fn verify_accept_commit(
        &self,
        repository: &Path,
        commit: &str,
        parent: &str,
        tree: &str,
    ) -> Result<(), GitMaterialError> {
        self.verify_exact_commit(repository, commit)?;
        plumbing::verify_lineage(
            self,
            repository,
            commit,
            Some(tree),
            commit_parent(parent).as_slice(),
        )
    }

    pub(super) fn install_accept_commit(
        &self,
        worktree_path: &Path,
        expected_head: &str,
        commit: &str,
    ) -> Result<(), GitMaterialError> {
        let before = self.observe_settled_checkout(worktree_path)?;
        if before.dirty() {
            return Err(GitMaterialError::DirtySource(before));
        }
        if before.head.as_deref().unwrap_or(UNBORN_HEAD) != expected_head {
            return Err(preparation_error("Accept preparation head changed"));
        }
        let branch = operation::managed_branch_ref(&before)?;
        self.verify_exact_commit(worktree_path, commit)?;
        let content =
            self.capture_reset_basis(worktree_path, &branch, expected_head, commit, true)?;
        plumbing::install(
            self,
            worktree_path,
            &branch,
            commit_parent(expected_head),
            commit,
            || self.verify_reset_basis(worktree_path, &branch, commit, &content),
        )?;
        self.verify_lfs_checkout(worktree_path, commit)?;
        let after = self.observe_settled_branch(worktree_path, &branch)?;
        if after.dirty() || after.head.as_deref() != Some(commit) {
            return Err(preparation_error(
                "Accept preparation did not settle on its commit",
            ));
        }
        Ok(())
    }

    pub(super) fn seal_accept_material(
        &self,
        worktree_path: &Path,
        expected_head: &str,
        expected_material_fingerprint: &str,
        commit: &str,
        temporary_index: &Path,
    ) -> Result<(), GitMaterialError> {
        let initial = self.observe_settled_checkout(worktree_path)?;
        let branch = operation::managed_branch_ref(&initial)?;
        let content =
            self.capture_reset_basis(worktree_path, &branch, expected_head, commit, false)?;
        let captured = self.snapshot_accept_material(
            worktree_path,
            expected_material_fingerprint,
            temporary_index,
        )?;
        let tree = |id| worktree_git::query::tree_id(&worktree::Runner(self), worktree_path, id);
        let captured_tree = tree(&captured)?;
        let target_tree = tree(commit)?;
        if captured_tree != target_tree {
            return Err(preparation_error(
                "Archive snapshot differs from preparation material",
            ));
        }
        let before = self.observe_settled_branch(worktree_path, &branch)?;
        if before.head.as_deref().unwrap_or(UNBORN_HEAD) != expected_head
            || self.material_fingerprint(worktree_path)? != expected_material_fingerprint
        {
            return Err(preparation_error(
                "Archive preparation changed before sealing",
            ));
        }
        self.verify_reset_basis(worktree_path, &branch, expected_head, &content)?;
        plumbing::install(
            self,
            worktree_path,
            &branch,
            commit_parent(expected_head),
            commit,
            || self.verify_reset_basis(worktree_path, &branch, commit, &content),
        )?;
        self.verify_lfs_checkout(worktree_path, commit)?;
        let after = self.observe_settled_branch(worktree_path, &branch)?;
        if after.dirty() || after.head.as_deref() != Some(commit) {
            return Err(preparation_error(
                "Archive preparation did not settle on its snapshot",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "acceptance/tests.rs"]
mod tests;
