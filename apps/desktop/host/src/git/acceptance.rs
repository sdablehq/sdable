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
    pub(super) fn git_with_index(
        &self,
        path: &Path,
        index: &Path,
        args: &[&str],
    ) -> Result<Vec<u8>, GitMaterialError> {
        let output = self.git_output_index(path, index, args, None)?;
        if !output.status.success() {
            return Err(GitMaterialError::CommandFailed(
                String::from_utf8_lossy(&output.stderr).trim().into(),
            ));
        }
        Ok(output.stdout)
    }

    pub(super) fn seed_private_index(
        &self,
        path: &Path,
        index: &Path,
        entries: &[u8],
    ) -> Result<(), GitMaterialError> {
        let output = self.git_output_index(
            path,
            index,
            &["update-index", "-z", "--index-info"],
            Some(entries.to_vec()),
        )?;
        if !output.status.success() {
            return Err(GitMaterialError::CommandFailed(
                String::from_utf8_lossy(&output.stderr).trim().into(),
            ));
        }
        Ok(())
    }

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
        let commit = self.commit_accept_tree(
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
            return Err(GitMaterialError::BasisChanged("Candidate material changed before Accept snapshot".into()));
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
            let entries = self
                .run_git(
                    worktree_path,
                    &["--no-optional-locks", "ls-files", "--stage", "-z"],
                )?
                .stdout;
            self.git_with_index(worktree_path, temporary_index, &["read-tree", "--empty"])?;
            self.seed_private_index(worktree_path, temporary_index, &entries)?;
            self.git_with_index(
                worktree_path,
                temporary_index,
                &["add", "--all", "--", ".", ":(exclude).sdable"],
            )?;
            let tree = String::from_utf8_lossy(&self.git_with_index(
                worktree_path,
                temporary_index,
                &["write-tree"],
            )?)
            .trim()
            .to_owned();
            if self.material_fingerprint(worktree_path)? != expected_material_fingerprint {
                return Err(GitMaterialError::BasisChanged("Candidate material changed during Accept snapshot".into()));
            }
            self.observe_settled_checkout(worktree_path)?;
            self.check_rule_transition(worktree_path, before.head.as_deref().unwrap_or(UNBORN_HEAD), &tree)?;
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
            let tree =
                self.resolve_ref(repository, &format!("{archived_candidate_commit}^{{tree}}"))?;
            self.check_checkout_filters(repository, &tree)?;
            return Ok(AcceptMergeResult::Clean { tree });
        }
        let output = self.git_output(
            repository,
            &[
                "merge-tree",
                "--write-tree",
                "--name-only",
                "-z",
                archived_candidate_commit,
                destination_parent,
            ],
        )?;
        let mut fields = output.stdout.split(|b| *b == 0);
        let tree = String::from_utf8_lossy(fields.next().unwrap_or_default())
            .trim()
            .to_owned();
        match output.status.code() {
            Some(0) => {
                let resolved = self.resolve_ref(repository, &format!("{tree}^{{tree}}"))?;
                if resolved != tree {
                    return Err(preparation_error("Merge did not return an exact tree"));
                }
                self.check_checkout_filters(repository, &tree)?;
                Ok(AcceptMergeResult::Clean { tree })
            }
            Some(1) => {
                let mut paths = Vec::new();
                for field in fields {
                    if field.is_empty() {
                        break;
                    }
                    #[cfg(unix)]
                    let path = {
                        use std::os::unix::ffi::OsStringExt;
                        PathBuf::from(std::ffi::OsString::from_vec(field.to_vec()))
                    };
                    #[cfg(not(unix))]
                    let path = PathBuf::from(String::from_utf8_lossy(field).into_owned());
                    paths.push(safe_relative_path(&path)?);
                }
                Ok(AcceptMergeResult::Conflicted {
                    paths,
                    diagnostics: format!(
                        "{}{}",
                        String::from_utf8_lossy(&output.stdout),
                        String::from_utf8_lossy(&output.stderr)
                    ),
                })
            }
            _ => Err(GitMaterialError::CommandFailed(
                String::from_utf8_lossy(&output.stderr).trim().into(),
            )),
        }
    }

    pub(super) fn commit_accept_tree(
        &self,
        repository: &Path,
        tree: &str,
        destination_parent: &str,
        message: &str,
    ) -> Result<String, GitMaterialError> {
        if self.resolve_ref(repository, &format!("{tree}^{{tree}}"))? != tree {
            return Err(preparation_error(
                "Accept requires a complete tree identity",
            ));
        }
        self.verify_exact_commit(repository, destination_parent)?;
        let mut args = vec!["commit-tree", tree];
        if destination_parent != UNBORN_HEAD {
            args.extend(["-p", destination_parent]);
        }
        args.extend(["-F", "-"]);
        let commit = String::from_utf8_lossy(&self.git_input(
            repository,
            &args,
            Self::commit_tree_message(message),
        )?)
        .trim()
        .to_owned();
        self.verify_exact_commit(repository, &commit)?;
        self.verify_host_commit(repository, &commit, tree, destination_parent, message)?;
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
        let base = String::from_utf8_lossy(
            &self
                .run_git(
                    repository,
                    &["merge-base", candidate_commit, destination_parent],
                )?
                .stdout,
        )
        .trim()
        .to_owned();
        if base.is_empty() {
            return Err(preparation_error(
                "Cannot prove the Candidate/target common ancestor",
            ));
        }
        let output = self.run_git(
            repository,
            &[
                "diff",
                "--name-only",
                "-z",
                &base,
                destination_parent,
                "--",
                "openspec/specs/",
            ],
        )?;
        output
            .stdout
            .split(|b| *b == 0)
            .filter(|b| !b.is_empty())
            .map(|b| {
                #[cfg(unix)]
                let p = {
                    use std::os::unix::ffi::OsStringExt;
                    PathBuf::from(std::ffi::OsString::from_vec(b.to_vec()))
                };
                #[cfg(not(unix))]
                let p = PathBuf::from(String::from_utf8_lossy(b).into_owned());
                safe_relative_path(&p)
            })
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
        let actual_tree = self.resolve_ref(repository, &format!("{commit}^{{tree}}"))?;
        let parents = String::from_utf8_lossy(
            &self
                .run_git(repository, &["show", "-s", "--format=%P", commit])?
                .stdout,
        )
        .trim()
        .to_owned();
        let expected = if parent == UNBORN_HEAD { "" } else { parent };
        if actual_tree != tree || parents != expected {
            return Err(preparation_error(
                "Accept commit differs from its exact parent or final tree",
            ));
        }
        Ok(())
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
        let expected = if expected_head == UNBORN_HEAD {
            ""
        } else {
            expected_head
        };
        self.run_git(worktree_path, &["update-ref", &branch, commit, expected])?;
        self.verify_reset_basis(worktree_path, &branch, commit, &content)?;
        self.run_git(worktree_path, &["reset", "--hard", commit])?;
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
        let captured_tree = self.resolve_ref(worktree_path, &format!("{captured}^{{tree}}"))?;
        let target_tree = self.resolve_ref(worktree_path, &format!("{commit}^{{tree}}"))?;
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
        self.run_git(
            worktree_path,
            &["update-ref", &branch, commit, expected_head],
        )?;
        self.verify_reset_basis(worktree_path, &branch, commit, &content)?;
        self.run_git(worktree_path, &["reset", "--hard", commit])?;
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
