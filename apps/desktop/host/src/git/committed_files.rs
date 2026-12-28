use super::*;
use std::{collections::BTreeMap, path::Component};

impl GitSession {
    pub(crate) fn read_selected_commit_files(
        &self,
        source: &Path,
        commit: &str,
        paths: &[String],
    ) -> Result<BTreeMap<PathBuf, Vec<u8>>, GitMaterialError> {
        self.read()
            .read_selected_commit_files(source, commit, paths)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn read_commit_files(
        &self,
        source: &Path,
        commit: &str,
        directory: &Path,
    ) -> Result<BTreeMap<PathBuf, Vec<u8>>, GitMaterialError> {
        self.read()
            .read_commit_files(source, commit, directory)
            .map_err(GitMaterialError::classified)
    }
}

impl Operation {
    fn read_selected_commit_files(
        &self,
        source: &Path,
        commit: &str,
        paths: &[String],
    ) -> Result<BTreeMap<PathBuf, Vec<u8>>, GitMaterialError> {
        self.verify_exact_commit(source, commit)?;
        let mut files = BTreeMap::new();
        if commit == UNBORN_HEAD || paths.is_empty() {
            return Ok(files);
        }
        for path in paths {
            checked_path(Path::new(path))?;
        }
        for entry in self.entries_at_paths(source, commit, paths.iter().map(String::as_str))? {
            if !matches!(entry.mode.as_str(), "100644" | "100755") || entry.kind != "blob" {
                return Err(non_regular(&entry.path));
            }
            let bytes=self.committed_content(source,commit,&entry.path,&entry.object)?;
            files.insert(entry.path, bytes);
        }
        for path in paths
            .iter()
            .filter(|path| !files.contains_key(Path::new(path)))
        {
            let mut parent = path.as_str();
            while let Some((ancestor, _)) = parent.rsplit_once('/') {
                if let Some(entry) = self.entries_at_paths(source, commit, [ancestor])?.first() {
                    if entry.kind != "tree" {
                        return Err(non_regular(&entry.path));
                    }
                    break;
                }
                parent = ancestor;
            }
        }
        Ok(files)
    }

    pub(super) fn read_commit_files(
        &self,
        source: &Path,
        commit: &str,
        directory: &Path,
    ) -> Result<BTreeMap<PathBuf, Vec<u8>>, GitMaterialError> {
        checked_path(directory)?;
        if !valid_oid(commit) {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "committed material requires a complete commit identity".into(),
            ));
        }
        self.verify_exact_commit(source, commit)?;
        let mut tree = commit.to_owned();
        let mut prefix = PathBuf::new();
        for component in directory.components() {
            let Component::Normal(name) = component else {
                return Err(GitMaterialError::UnsafeMaterialPath(
                    directory.to_path_buf(),
                ));
            };
            prefix.push(name);
            let entries = self.list_tree(source, &tree, false)?;
            for entry in &entries {
                checked_path(&entry.path)?;
            }
            let Some(entry) = entries
                .into_iter()
                .find(|entry| entry.path == Path::new(name))
            else {
                return Ok(BTreeMap::new());
            };
            if entry.mode != "040000" || entry.kind != "tree" {
                return Err(non_regular(&prefix));
            }
            tree = entry.object;
        }
        let mut files = BTreeMap::new();
        for entry in self.list_tree(source, &tree, true)? {
            checked_path(&entry.path)?;
            let path = prefix.join(entry.path);
            match (entry.mode.as_str(), entry.kind.as_str()) {
                ("040000", "tree") => continue,
                ("100644" | "100755", "blob") => {}
                _ => return Err(non_regular(&path)),
            }
            let bytes = self.committed_content(source,commit,&path,&entry.object)?;
            if files.insert(path, bytes).is_some() {
                return Err(GitMaterialError::ReadFailed(
                    "Git tree contains duplicate material paths".into(),
                ));
            }
        }
        Ok(files)
    }
}

fn checked_path(path: &Path) -> Result<(), GitMaterialError> {
    safe_relative_path(path)?;
    if path.as_os_str().is_empty()
        || path.components().any(|part| match part {
            Component::Normal(name) => name
                .to_str()
                .is_some_and(|name| name.eq_ignore_ascii_case(".git")),
            _ => true,
        })
    {
        return Err(GitMaterialError::UnsafeMaterialPath(path.to_path_buf()));
    }
    Ok(())
}

fn non_regular(path: &Path) -> GitMaterialError {
    GitMaterialError::WorkspaceIdentityMismatch(format!(
        "committed material is not a regular directory or file (symlinks and gitlinks are not followed): {}",
        path.display()
    ))
}

#[cfg(test)]
mod tests;
