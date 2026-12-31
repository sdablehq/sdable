use super::*;

use worktree_git::objects;
pub(crate) use worktree_git::objects::TreeEntry as GitTreeEntry;

impl GitSession {
    pub(crate) fn retain_governance_pin(
        &self,
        source: &Path,
        pin: &str,
    ) -> Result<String, GitMaterialError> {
        self.with_operation("retain_governance_pin")
            .with_write(source, |git| {
                let namespace = format!(
                    "refs/sdable/governance/{}",
                    sdable_core::openspec::SDABLE_SCHEMA_NAME
                );
                plumbing::retain_blob(git, source, &namespace, pin.as_bytes())
            })
    }

    pub(crate) fn read_openspec_tree(
        &self,
        source: &Path,
        commit: &str,
    ) -> Result<Vec<GitTreeEntry>, GitMaterialError> {
        self.read()
            .read_openspec_tree(source, commit)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn read_blob(
        &self,
        source: &Path,
        object: &str,
    ) -> Result<Vec<u8>, GitMaterialError> {
        self.read()
            .read_blob(source, object)
            .map_err(GitMaterialError::classified)
    }
}

impl Operation {
    fn read_openspec_tree(
        &self,
        source: &Path,
        commit: &str,
    ) -> Result<Vec<GitTreeEntry>, GitMaterialError> {
        self.verify_exact_commit(source, commit)?;
        if commit == UNBORN_HEAD {
            return Ok(Vec::new());
        }
        self.read_openspec_entries(source, commit)
    }

    fn read_openspec_entries(
        &self,
        source: &Path,
        commit: &str,
    ) -> Result<Vec<GitTreeEntry>, GitMaterialError> {
        let Some(root) = self
            .list_tree(source, commit, false)?
            .into_iter()
            .find(|entry| entry.path == Path::new("openspec"))
        else {
            return Ok(Vec::new());
        };
        let mut entries = if root.mode == "040000" && root.kind == "tree" {
            self.list_tree(source, &root.object, true)?
                .into_iter()
                .map(|mut entry| {
                    entry.path = root.path.join(entry.path);
                    entry
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        entries.insert(0, root);
        Ok(entries)
    }

    pub(super) fn read_blob(
        &self,
        source: &Path,
        object: &str,
    ) -> Result<Vec<u8>, GitMaterialError> {
        Ok(objects::read_blob(&worktree::Runner(self), source, object)?)
    }

    pub(super) fn entries_at_paths<'a>(
        &self,
        source: &Path,
        commit: &'a str,
        paths: impl IntoIterator<Item = &'a str>,
    ) -> Result<Vec<GitTreeEntry>, GitMaterialError> {
        Ok(objects::entries_at_paths(
            &worktree::Runner(self),
            source,
            commit,
            paths,
        )?)
    }

    pub(super) fn list_tree(
        &self,
        source: &Path,
        tree: &str,
        recursive: bool,
    ) -> Result<Vec<GitTreeEntry>, GitMaterialError> {
        Ok(objects::list_tree(
            &worktree::Runner(self),
            source,
            tree,
            recursive,
        )?)
    }
}
