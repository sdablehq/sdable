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
        self.protect_lfs_files(path, false)?;
        self.run_git(path, &["add", "--all"])?;
        let tree = self
            .git_value(path, &["write-tree"])?
            .filter(|oid| valid_oid(oid))
            .ok_or_else(|| GitMaterialError::ReadFailed("accepted tree is unavailable".into()))?;
        self.check_rule_transition(path, parent, &tree)?;
        self.verify_lfs_checkout(path, &tree)?;
        let author = self
            .git_value(path, &["var", "GIT_AUTHOR_IDENT"])?
            .ok_or_else(|| {
                GitMaterialError::ReadFailed("Git did not resolve an author identity".into())
            })?;
        let committer = self
            .git_value(path, &["var", "GIT_COMMITTER_IDENT"])?
            .ok_or_else(|| {
                GitMaterialError::ReadFailed("Git did not resolve a committer identity".into())
            })?;
        let parent_line = if parent == UNBORN_HEAD {
            String::new()
        } else {
            format!("parent {parent}\n")
        };
        let raw = format!(
            "tree {tree}\n{parent_line}author {author}\ncommitter {committer}\n\n{}",
            String::from_utf8(Self::commit_tree_message(message))
                .map_err(|error| GitMaterialError::ReadFailed(error.to_string()))?
        );
        let commit = git_text(&self.git_input(
            path,
            &["hash-object", "-t", "commit", "--stdin"],
            raw.as_bytes().to_vec(),
        )?)?
        .trim()
        .to_owned();
        if !valid_oid(&commit) {
            return Err(GitMaterialError::ReadFailed(
                "accepted commit identity is invalid".into(),
            ));
        }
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
        let bytes = self.run_git(path, &["cat-file", "commit", commit])?.stdout;
        let header_end = bytes
            .windows(2)
            .position(|part| part == b"\n\n")
            .ok_or_else(|| GitMaterialError::ReadFailed("commit has no message boundary".into()))?;
        let header = git_text(&bytes[..header_end])?;
        let parents: Vec<_> = header
            .lines()
            .filter_map(|line| line.strip_prefix("parent "))
            .collect();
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
        let actual = self
            .run_git(path, &["cat-file", "commit", &basis.commit])?
            .stdout;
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
        let calculated = git_text(&self.git_input(
            path,
            &["hash-object", "-t", "commit", "--stdin"],
            basis.raw.as_bytes().to_vec(),
        )?)?
        .trim()
        .to_owned();
        if calculated != basis.commit {
            return Err(GitMaterialError::ReadFailed(
                "recorded commit bytes do not match their identity".into(),
            ));
        }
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
        let query = self.git_input(
            path,
            &["cat-file", "--batch-check"],
            format!("{}\n", basis.commit).into_bytes(),
        )?;
        let query = git_text(&query)?.trim();
        if query == format!("{} missing", basis.commit) {
            let written = git_text(&self.git_input(
                path,
                &["hash-object", "-t", "commit", "-w", "--stdin"],
                basis.raw.as_bytes().to_vec(),
            )?)?
            .trim()
            .to_owned();
            if written != basis.commit {
                return Err(GitMaterialError::ReadFailed(
                    "written commit differs from recorded identity".into(),
                ));
            }
        } else if !query.starts_with(&format!("{} commit ", basis.commit)) {
            return Err(GitMaterialError::ReadFailed(
                "recorded object is not a commit".into(),
            ));
        }
        let actual = self
            .run_git(path, &["cat-file", "commit", &basis.commit])?
            .stdout;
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
        )?;
        if head != basis.commit {
            let tree = self.git_value(path, &["write-tree"])?.ok_or_else(|| {
                GitMaterialError::ReadFailed("worktree index is unavailable".into())
            })?;
            let unstaged = self.git_output(path, &["diff", "--quiet", "--"])?;
            if !matches!(unstaged.status.code(), Some(0 | 1)) {
                return Err(GitMaterialError::CommandFailed(
                    String::from_utf8_lossy(&unstaged.stderr).into_owned(),
                ));
            }
            let untracked = self
                .run_git(path, &["ls-files", "--others", "--exclude-standard", "-z"])?
                .stdout;
            if tree != basis.tree || !unstaged.status.success() || !untracked.is_empty() {
                return Err(GitMaterialError::BasisChanged(
                    "worktree material changed after commit preparation".into(),
                ));
            }
            self.verify_lfs_checkout(path, &basis.tree)?;
            self.observe_settled_branch(path, &basis.branch_ref)?;
            self.run_git(
                path,
                &[
                    "update-ref",
                    &basis.branch_ref,
                    &basis.commit,
                    &basis.previous_head,
                ],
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
