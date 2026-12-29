use super::*;
use std::io::{self, Read};

impl GitSession {
    pub(crate) fn missing_checkout_files(
        &self,
        source: &Path,
        commit: &str,
        workspace_id: Option<&str>,
    ) -> Result<Vec<String>, GitMaterialError> {
        if commit == UNBORN_HEAD {
            return Ok(Vec::new());
        }
        // A retry can have a different effective filter and LFS storage
        // than the source. Only use a verified, already-bound checkout.
        let existing = if let Some(id) = workspace_id
            && workspace_path(source, id)?
                .try_exists()
                .map_err(cleanup_read_failure)?
        {
            Some(self.verify_workspace(source, id)?)
        } else {
            None
        };
        let source = existing.as_ref().map_or(source, |ws| ws.path.as_path());
        let op = self.read();
        let tree = op.list_tree(source, commit, true)?;
        let missing: Vec<_> = op
            .tree_resources(source, commit, &tree)?
            .into_iter()
            .filter(|file| !file.available)
            .map(|file| file.path.display().to_string())
            .collect();
        if existing.is_none()
            && workspace_id.is_some()
            && !missing.is_empty()
            && op.checkout_config_may_change(source)?
        {
            // No source-only block. Allocation verifies the actual checkout.
            return Ok(Vec::new());
        }
        Ok(missing)
    }

    pub(crate) fn agent_handoff_resources(
        &self,
        cwd: &Path,
        is_change: bool,
    ) -> Result<Option<GitWorkspaceResources>, GitMaterialError> {
        let cached = self.provider_workspace_resources(cwd)?;
        if is_change
            && let Some(bound) = &cached
            && bound.git_dir != bound.common_dir
        {
            // Only a Change checkout is promised complete. Never block ordinary
            // project discussion on a missing file elsewhere in the project.
            let actual = self.workspace_resources(cwd)?;
            if actual != cached {
                return Err(exact_material::changed());
            }
            self.check_workspace_files(&bound.workspace)?;
        }
        Ok(cached)
    }

    #[cfg(test)]
    pub(crate) fn committed_document(
        &self,
        source: &Path,
        commit: &str,
        path: &Path,
        object: &str,
    ) -> Result<Vec<u8>, GitMaterialError> {
        self.read().committed_content(source, commit, path, object)
    }

    pub(crate) fn check_workspace_files(&self, workspace: &Path) -> Result<(), GitMaterialError> {
        let op = self.read();
        op.protect_lfs_files(workspace, false)
    }
}

impl Operation {
    fn checkout_config_may_change(&self, path: &Path) -> Result<bool, GitMaterialError> {
        if !self.runtime()?.managed() {
            return Ok(false);
        }
        let out = self.git_output(
            path,
            &[
                "config",
                "--includes",
                "--name-only",
                "--get-regexp",
                r"^(includeif\.(onbranch|gitdir|gitdir/i):.*\.path|extensions\.worktreeconfig)$",
            ],
        )?;
        match out.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(command_failure(&out)),
        }
    }

    pub(in crate::git) fn check_checkout_source(
        &self,
        source: &Path,
        commit: &str,
    ) -> Result<(), GitMaterialError> {
        match self.check_checkout_filters(source, commit) {
            Err(GitMaterialError::FileUnavailable(_))
                if self.checkout_config_may_change(source)? =>
            {
                Ok(())
            }
            result => result,
        }
    }

    pub(super) fn unresolved_paths(
        &self,
        workspace: &Path,
    ) -> Result<Vec<PathBuf>, GitMaterialError> {
        let output = self.run_git(workspace, &["ls-files", "--unmerged", "--full-name", "-z"])?;
        let mut names = std::collections::BTreeSet::new();
        for record in output.stdout.split(|b| *b == 0).filter(|s| !s.is_empty()) {
            let (_, name) = git_text(record)?
                .split_once('\t')
                .ok_or_else(exact_material::changed)?;
            names.insert(PathBuf::from(name));
        }
        Ok(names.into_iter().collect())
    }

    pub(super) fn conflict_affects(conflicts: &[PathBuf], path: &Path) -> bool {
        conflicts.iter().any(|p| {
            p == path
                || (p.file_name().is_some_and(|n| n == ".gitattributes")
                    && p.parent().is_some_and(|dir| path.starts_with(dir)))
        })
    }

    pub(in crate::git) fn committed_content(
        &self,
        source: &Path,
        commit: &str,
        path: &Path,
        object: &str,
    ) -> Result<Vec<u8>, GitMaterialError> {
        let bytes = self.read_blob(source, object)?;
        if !bytes.starts_with(b"version ")
            || !self.lfs_attributes(source, Some(commit), &[path])?[0]
        {
            return Ok(bytes);
        }
        let ptr = self
            .detect_pointer(source, &bytes)?
            .ok_or_else(|| unavailable(format!("Invalid file reference at {path:?}")))?;
        // These callers consume in-memory definition documents and evidence,
        // not streamed exports. Refuse oversized material before allocating it.
        if ptr.size > 32 * 1024 * 1024 {
            return Err(unavailable(format!(
                "File {path:?} exceeds the in-memory material limit. Export it in Storage & resources."
            )));
        }
        let input = ptr.verified(&self.lfs_store(source)?).map_err(|_| {
            unavailable(format!(
                "Prepare {path:?} for {commit} in Storage & resources and retry."
            ))
        })?;
        let mut output = Vec::new();
        if copy_digest(input.take(ptr.size + 1), &mut output).map_err(cleanup_read_failure)? != ptr
        {
            return Err(GitMaterialError::BasisChanged(
                "File content changed while reading".into(),
            ));
        }
        Ok(output)
    }

    // Git can reuse a blob without rerunning clean when only attributes
    // change. A formerly managed pointer must not become the delivered file.
    // Ordinary pointer-like text with no managed origin remains ordinary.
    pub(in crate::git) fn check_rule_transition(
        &self,
        source: &Path,
        parent: &str,
        next: &str,
    ) -> Result<(), GitMaterialError> {
        if parent == UNBORN_HEAD || !self.runtime()?.managed() {
            return Ok(());
        }
        let previous = self.list_tree(source, parent, true)?;
        let target = self.list_tree(source, next, true)?;
        let regular = |e: &&GitTreeEntry| matches!(e.mode.as_str(), "100644" | "100755");
        let mut managed = std::collections::BTreeMap::new();
        let prior: Vec<_> = previous.iter().filter(regular).collect();
        for group in prior.chunks(2048) {
            let paths: Vec<_> = group.iter().map(|e| e.path.as_path()).collect();
            for (e, tracked) in
                group
                    .iter()
                    .zip(self.lfs_attributes(source, Some(parent), &paths)?)
            {
                if tracked {
                    managed.insert(&e.object, &e.path);
                }
            }
        }
        if managed.is_empty() {
            return Ok(());
        }
        let candidates: Vec<_> = target
            .iter()
            .filter(regular)
            .filter(|e| managed.contains_key(&e.object))
            .collect();
        for group in candidates.chunks(2048) {
            let paths: Vec<_> = group.iter().map(|e| e.path.as_path()).collect();
            for (e, tracked) in group
                .iter()
                .zip(self.lfs_attributes(source, Some(next), &paths)?)
            {
                if tracked {
                    continue;
                }
                if previous
                    .iter()
                    .any(|p| p.path == e.path && p.object == e.object)
                    && !self.lfs_attributes(source, Some(parent), &[&e.path])?[0]
                {
                    continue;
                }
                let size = self
                    .git_value(source, &["cat-file", "-s", &e.object])?
                    .and_then(|s| s.parse::<usize>().ok())
                    .ok_or_else(|| GitMaterialError::ReadFailed("Invalid blob length".into()))?;
                if size <= LIMIT
                    && self
                        .detect_pointer(source, &self.read_blob(source, &e.object)?)?
                        .is_some()
                {
                    return Err(unavailable(format!(
                        "The file rule changed for {:?}, but only a placeholder remains. Restore the rule or stage the full file and review again.",
                        e.path
                    )));
                }
            }
        }
        Ok(())
    }

    pub(in crate::git) fn check_retained_files(
        &self,
        source: &Path,
        parent: &str,
        next: &str,
    ) -> Result<(), GitMaterialError> {
        if parent == UNBORN_HEAD || !self.runtime()?.managed() {
            return Ok(());
        }
        let next_tree = self.list_tree(source, next, true)?;
        let files = self.tree_resources(source, next, &next_tree)?;
        if files.is_empty() {
            return Ok(());
        }
        let previous = self.list_tree(source, parent, true)?;
        for file in files {
            let same = previous
                .iter()
                .find(|e| e.path == file.path)
                .is_some_and(|old| {
                    next_tree
                        .iter()
                        .any(|new| new.path == file.path && old.object == new.object)
                });
            if same
                && copy_digest(
                    safe_file(source, &file.path).map_err(cleanup_read_failure)?,
                    io::sink(),
                )
                .map_err(cleanup_read_failure)?
                    != file.pointer()
            {
                return Err(unavailable(format!(
                    "Fill {:?} in Storage & resources before acceptance.",
                    file.path
                )));
            }
        }
        Ok(())
    }

    // Git considers an unexpanded pointer identical to the same clean-filter
    // result. A clean status alone therefore cannot authorize a hand-off.
    pub(in crate::git) fn protect_lfs_files(
        &self,
        workspace: &Path,
        releasing: bool,
    ) -> Result<(), GitMaterialError> {
        if !self.runtime()?.managed() {
            return Ok(());
        }
        let mut args = vec!["ls-files", "-z", "--cached", "--others"];
        // Cleanup walks the entire directory, including ignored files. A rule
        // can disappear from disk while it still protects an ignored payload.
        if !releasing {
            args.push("--exclude-standard");
        }
        args.extend(["--", ".", ":(exclude).sdable"]);
        let listed = self.run_git(workspace, &args)?;
        let mut names = listed
            .stdout
            .split(|byte| *byte == 0)
            .filter(|s| !s.is_empty())
            .map(|name| git_text(name).map(Path::new))
            .collect::<Result<Vec<_>, _>>()?;
        names.sort_unstable();
        names.dedup();
        if names.is_empty() {
            return Ok(());
        }
        let head = self.git_output(workspace, &["rev-parse", "--verify", "--quiet", "HEAD"])?;
        let commit = if head.status.success() {
            Some(git_text(&head.stdout)?.trim())
        } else if head.status.code() == Some(1) {
            None
        } else {
            return Err(command_failure(&head));
        };
        let conflicts = self.unresolved_paths(workspace)?;
        let mut stored = None;
        for paths in names.chunks(2048) {
            let mut attrs = self.lfs_attributes(workspace, None, paths)?;
            let cached = self.read_lfs_attributes(workspace, None, paths, true)?;
            let prior = if let Some(commit) = commit {
                self.lfs_attributes(workspace, Some(commit), paths)?
            } else {
                vec![false; paths.len()]
            };
            for (i, tracked) in attrs.iter_mut().enumerate() {
                *tracked |= cached[i] || prior[i];
            }
            for (path, tracked) in paths.iter().copied().zip(attrs) {
                if !tracked {
                    continue;
                }
                if Self::conflict_affects(&conflicts, path) {
                    // An unmerged index may hold three distinct versions. Do not
                    // mistake conflict markers for a new version during release.
                    return Err(GitMaterialError::ConflictSource(vec![path.to_owned()]));
                }
                match fs::symlink_metadata(workspace.join(path)) {
                    Ok(meta) if !meta.is_file() || meta.len() == 0 => continue,
                    Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                    Err(e) => return Err(cleanup_read_failure(e)),
                    _ => {}
                }
                let mut file = safe_file(workspace, path).map_err(cleanup_read_failure)?;
                let mut prefix = Vec::new();
                file.by_ref()
                    .take((LIMIT + 1) as u64)
                    .read_to_end(&mut prefix)
                    .map_err(cleanup_read_failure)?;
                if let Some(ptr) = self.detect_pointer(workspace, &prefix)? {
                    if releasing && ptr.verified(&self.lfs_store(workspace)?).is_ok() {
                        continue;
                    }
                    return Err(unavailable(format!(
                        "File {path:?} is a placeholder. Prepare and fill it in Storage & resources, then retry."
                    )));
                }
                if releasing {
                    let store = self.lfs_store(workspace)?;
                    let ptr = copy_digest(prefix.as_slice().chain(file), io::sink())
                        .map_err(cleanup_read_failure)?;
                    if stored.is_none() {
                        let mut files = std::collections::BTreeMap::new();
                        if let Some(commit) = commit {
                            let tree = self.list_tree(workspace, commit, true)?;
                            for item in self.tree_resources(workspace, commit, &tree)? {
                                files.insert(item.path.clone(), item.pointer());
                            }
                        }
                        stored = Some(files);
                    }
                    if stored.as_ref().and_then(|m| m.get(path)) == Some(&ptr) {
                        ptr.save(
                            &store,
                            safe_file(workspace, path).map_err(cleanup_read_failure)?,
                        )
                        .map_err(cleanup_read_failure)?;
                    } else {
                        super::retained::retain(
                            &self.git_common_directory(workspace)?.join("lfs"),
                            workspace,
                            path,
                            &ptr,
                        )?;
                    }
                    if copy_digest(
                        safe_file(workspace, path).map_err(cleanup_read_failure)?,
                        io::sink(),
                    )
                    .map_err(cleanup_read_failure)?
                        != ptr
                    {
                        return Err(exact_material::changed());
                    }
                }
            }
        }
        Ok(())
    }
}
