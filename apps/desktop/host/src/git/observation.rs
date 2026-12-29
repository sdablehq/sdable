use super::*;
pub(super) use worktree_git::WorktreeRegistration;

fn project_status(mut status: worktree_git::Status) -> GitObservation {
    status.tracked_changes.retain(|path| !is_sdable_owned(path));
    status.untracked.retain(|path| !is_sdable_owned(path));
    status.conflicts.retain(|path| !is_sdable_owned(path));
    GitObservation {
        head: status.head,
        branch: status.branch,
        refs: Vec::new(),
        tracked_changes: status.tracked_changes,
        untracked: status.untracked,
        conflicts: status.conflicts,
    }
}

#[cfg(test)]
pub(super) fn parse_status(bytes: &[u8]) -> Result<GitObservation, GitMaterialError> {
    let status = worktree_git::parse_status::<GitMaterialError>(bytes)?;
    Ok(project_status(status))
}

impl Operation {
    pub(super) fn observe(&self, source_path: &Path) -> Result<GitObservation, GitMaterialError> {
        if !source_path.is_dir() {
            return Err(GitMaterialError::SourceMissing(source_path.to_path_buf()));
        }
        let mut observation =
            project_status(worktree_git::status(&worktree::Runner(self), source_path)?);
        let outputs = self.checkout_outputs(source_path, &observation.untracked)?;
        observation
            .untracked
            .retain(|p| outputs.binary_search(p).is_err());
        observation.refs = self.branch_refs(source_path)?;
        Ok(observation)
    }

    pub(super) fn branch_refs(&self, source_path: &Path) -> Result<Vec<String>, GitMaterialError> {
        let refs = self.run_git(
            source_path,
            &[
                "for-each-ref",
                "--format=%(refname:short)",
                "refs/heads",
                "refs/remotes",
            ],
        )?;
        let mut refs: Vec<String> = git_text(&refs.stdout)?
            .lines()
            .map(str::trim)
            .filter(|value| !value.is_empty() && !value.ends_with("/HEAD"))
            .map(ToOwned::to_owned)
            .collect();
        refs.sort();
        refs.dedup();
        Ok(refs)
    }

    pub(super) fn branch_head(
        &self,
        source: &Path,
        reference: &str,
    ) -> Result<Option<String>, GitMaterialError> {
        Ok(worktree_git::branch_head(
            &worktree::Runner(self),
            source,
            reference,
        )?)
    }

    pub(super) fn worktree_registrations(
        &self,
        source: &Path,
    ) -> Result<Vec<WorktreeRegistration>, GitMaterialError> {
        Ok(worktree_git::registrations(
            &worktree::Runner(self),
            source,
        )?)
    }
}
