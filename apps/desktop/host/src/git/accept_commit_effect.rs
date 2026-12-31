use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AcceptCommitEffect {
    pub tree: String,
    pub parent: String,
    pub branch_ref: String,
    pub previous_head: String,
    pub commit: String,
    pub raw: String,
    pub message: String,
}

impl Operation {
    pub(super) fn prepare_accept_commit_effect(
        &self,
        path: &Path,
        parent: &str,
        message: &str,
    ) -> Result<AcceptCommitEffect, GitMaterialError> {
        worktree_git::DirectoryIdentity::require().map_err(cleanup_read_failure)?;
        let before = self.observe_settled_checkout(path)?;
        if !before.conflicts.is_empty() {
            return Err(GitMaterialError::ConflictSource(before.conflicts));
        }
        let branch_ref = operation::managed_branch_ref(&before)?;
        if parent != UNBORN_HEAD {
            let head = before.head.as_deref().ok_or_else(|| {
                GitMaterialError::ReadFailed("managed worktree has no head".into())
            })?;
            if !self.is_ancestor(path, parent, head)? {
                return Err(GitMaterialError::ReadFailed(
                    "managed worktree does not contain the accepted parent".into(),
                ));
            }
        }
        self.observe_settled_branch(path, &branch_ref)?;
        self.verify_flagged_files(path)?;
        self.protect_lfs_files(path, false)?;
        self.stage_candidate(path, None)?;
        let tree = plumbing::write_tree(self, path)?;
        self.check_rule_transition(path, parent, &tree)?;
        self.verify_lfs_checkout(path, &tree)?;
        let commit = self.commit_accept_tree(path, &tree, parent, message)?;
        let raw = git_text(&plumbing::raw_commit(self, path, &commit)?)?.to_owned();
        let previous_head = before.head.unwrap_or_else(|| "0".repeat(commit.len()));
        Ok(AcceptCommitEffect {
            tree,
            parent: parent.into(),
            branch_ref,
            previous_head,
            commit,
            raw,
            message: message.to_string(),
        })
    }

    pub(super) fn exact_accept_commit_parent(
        &self,
        path: &Path,
        commit: &str,
    ) -> Result<String, GitMaterialError> {
        let bytes = plumbing::raw_commit(self, path, commit)?;
        let parents = plumbing::CommitObject::parse(&bytes)
            .ok_or_else(|| GitMaterialError::ReadFailed("invalid commit".into()))?
            .parents;
        match parents.as_slice() {
            [] => Ok(UNBORN_HEAD.into()),
            [parent] if valid_oid(parent) => Ok((*parent).into()),
            _ => Err(GitMaterialError::ReadFailed(
                "accepted commit does not have a single parent".into(),
            )),
        }
    }

    pub(super) fn verify_accept_commit_effect(
        &self,
        path: &Path,
        basis: &AcceptCommitEffect,
    ) -> Result<(), GitMaterialError> {
        let actual = plumbing::raw_commit(self, path, &basis.commit)?;
        if actual != basis.raw.as_bytes() {
            return Err(GitMaterialError::ReadFailed(
                "commit object differs from recorded bytes".into(),
            ));
        }
        self.verify_host_commit(
            path,
            &basis.commit,
            &basis.tree,
            &basis.parent,
            &basis.message,
        )
    }

    pub(super) fn apply_accept_commit_effect(
        &self,
        path: &Path,
        basis: &AcceptCommitEffect,
    ) -> Result<String, GitMaterialError> {
        let proof = plumbing::verify_record(self, path, &basis.commit, basis.raw.as_bytes())?;
        let before = self.observe_settled_checkout(path)?;
        if operation::managed_branch_ref(&before)? != basis.branch_ref {
            return Err(GitMaterialError::ReadFailed(
                "accepted worktree branch changed".into(),
            ));
        }
        let head = before.head.as_deref().unwrap_or("");
        if head != basis.commit
            && head != basis.previous_head
            && !(head.is_empty() && basis.previous_head.chars().all(|c| c == '0'))
        {
            return Err(GitMaterialError::ReadFailed(
                "accepted worktree head changed".into(),
            ));
        }
        plumbing::restore_record(self, path, proof)?;
        self.verify_accept_commit_effect(path, basis)?;
        if head != basis.commit {
            self.verify_flagged_files(path)?;
            let matches = plumbing::index_matches(self, path, &basis.tree)?;
            let untracked = self
                .observe_settled_branch(path, &basis.branch_ref)?
                .untracked;
            if !matches || !untracked.is_empty() {
                return Err(GitMaterialError::BasisChanged(
                    "worktree material changed after commit preparation".into(),
                ));
            }
            self.verify_lfs_checkout(path, &basis.tree)?;
            self.observe_settled_branch(path, &basis.branch_ref)?;
            plumbing::compare_exchange(
                self,
                path,
                plumbing::Reference::Dereference,
                &basis.branch_ref,
                before.head.as_deref(),
                Some(&basis.commit),
            )?;
        }
        let after = self.observe_settled_branch(path, &basis.branch_ref)?;
        if after.dirty() || after.head.as_deref() != Some(basis.commit.as_str()) {
            return Err(GitMaterialError::ReadFailed(
                "accepted commit did not settle on the worktree".into(),
            ));
        }
        self.verify_lfs_checkout(path, &basis.commit)?;
        Ok(basis.commit.clone())
    }
}
