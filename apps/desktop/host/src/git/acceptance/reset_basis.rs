use super::*;
use crate::git::material::{GitIndexEntry, GitWorkingFile};
use crate::git::object_read::GitTreeEntry;
use std::collections::BTreeSet;

pub(super) struct ResetBasis {
    target: Vec<GitTreeEntry>,
    content: CheckoutContent,
}

#[derive(PartialEq, Eq)]
struct CheckoutContent {
    index: Vec<GitIndexEntry>,
    files: Vec<GitWorkingFile>,
    directories: Vec<PathBuf>,
}

impl Operation {
    pub(super) fn capture_reset_basis(
        &self,
        workspace: &Path,
        branch: &str,
        head: &str,
        commit: &str,
        require_clean: bool,
    ) -> Result<ResetBasis, GitMaterialError> {
        let target = self.list_tree(workspace, commit, true)?;
        self.check_tree_filters(workspace, commit, &target)?;
        let content = self.stable_reset_content(workspace, branch, head, &target, require_clean)?;
        Ok(ResetBasis { target, content })
    }

    pub(super) fn verify_reset_basis(
        &self,
        workspace: &Path,
        branch: &str,
        head: &str,
        basis: &ResetBasis,
    ) -> Result<(), GitMaterialError> {
        let actual = self.stable_reset_content(workspace, branch, head, &basis.target, false)?;
        if actual != basis.content {
            return Err(GitMaterialError::BasisChanged(
                "Accept preparation content changed before reset; retain the current material"
                    .into(),
            ));
        }
        Ok(())
    }

    fn stable_reset_content(
        &self,
        workspace: &Path,
        branch: &str,
        head: &str,
        target: &[GitTreeEntry],
        require_clean: bool,
    ) -> Result<CheckoutContent, GitMaterialError> {
        let before = self.reset_content(workspace, branch, head, target, require_clean)?;
        let after = self.reset_content(workspace, branch, head, target, require_clean)?;
        if before != after {
            return Err(exact_material::changed());
        }
        Ok(after)
    }

    fn observe_reset_stage(
        &self,
        workspace: &Path,
        branch: &str,
        head: &str,
        require_clean: bool,
    ) -> Result<GitObservation, GitMaterialError> {
        let observed = self.observe_settled_branch(workspace, branch)?;
        if observed.head.as_deref().unwrap_or(UNBORN_HEAD) != head {
            return Err(preparation_error(format!(
                "Accept preparation HEAD changed: expected {head}, observed {:?}",
                observed.head
            )));
        }
        if require_clean && observed.dirty() {
            return Err(GitMaterialError::DirtySource(observed));
        }
        Ok(observed)
    }

    fn reset_content(
        &self,
        workspace: &Path,
        branch: &str,
        head: &str,
        target: &[GitTreeEntry],
        require_clean: bool,
    ) -> Result<CheckoutContent, GitMaterialError> {
        let before = self.observe_reset_stage(workspace, branch, head, require_clean)?;
        let index = self.logical_index(workspace)?;
        // reset --hard can overwrite untracked paths that obstruct its tree.
        let outputs = self.untracked_outputs(workspace)?;
        if outputs.iter().any(|p| {
            target.iter().any(|entry| {
                entry.path.starts_with(p) || (entry.kind != "tree" && p.starts_with(&entry.path))
            })
        }) {
            return Err(preparation_error(
                "The accepted tree would overwrite a checkout output",
            ));
        }
        let mut paths = BTreeSet::new();
        for path in index
            .iter()
            .map(|entry| &entry.path)
            .chain(before.untracked.iter())
            .chain(target.iter().map(|entry| &entry.path))
        {
            for ancestor in path.ancestors().filter(|path| !path.as_os_str().is_empty()) {
                paths.insert(safe_relative_path(ancestor)?);
            }
        }
        let replacement_files = target
            .iter()
            .filter(|entry| entry.kind == "blob")
            .map(|entry| entry.path.as_path())
            .collect::<BTreeSet<_>>();
        let mut blocked = BTreeSet::new();
        let mut replaced_directories = BTreeSet::new();
        let mut files = Vec::new();
        let mut directories = Vec::new();
        while let Some(path) = paths.pop_first() {
            if path
                .ancestors()
                .skip(1)
                .any(|parent| blocked.contains(parent))
            {
                continue;
            }
            let full = workspace.join(&path);
            match fs::symlink_metadata(&full) {
                Ok(metadata) if metadata.is_dir() => {
                    directories.push(path.clone());
                    if replacement_files.contains(path.as_path())
                        || replaced_directories
                            .iter()
                            .any(|root| path.starts_with(root))
                    {
                        replaced_directories.insert(path.clone());
                        for entry in fs::read_dir(&full).map_err(cleanup_read_failure)? {
                            let entry = entry.map_err(cleanup_read_failure)?;
                            paths.insert(path.join(entry.file_name()));
                        }
                    }
                }
                Ok(_) => {
                    files.push(material::working_file(workspace, &path)?);
                    blocked.insert(path);
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    files.push(material::working_file(workspace, &path)?);
                    blocked.insert(path);
                }
                Err(error) => return Err(cleanup_read_failure(error)),
            }
        }
        let after = self.observe_reset_stage(workspace, branch, head, require_clean)?;
        if before.untracked != after.untracked {
            return Err(exact_material::changed());
        }
        Ok(CheckoutContent {
            index,
            files,
            directories,
        })
    }
}
