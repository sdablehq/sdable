use super::*;
use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Request {
    #[serde(skip)]
    pub(super) progress: Progress,
    pub action: String,
    pub commit: Option<String>,
    pub path: Option<PathBuf>,
    pub oid: Option<String>,
    pub remote: Option<String>,
    pub remote_name: Option<String>,
    pub request_id: Option<String>,
    pub change_id: Option<String>,
    pub revision: Option<u64>,
}

impl Request {
    pub(crate) fn with_progress(mut self, send: impl Fn(u64) + Send + Sync + 'static) -> Self {
        self.progress = Progress::new(send);
        self
    }
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Inventory {
    pub commit: String,
    pub files: Vec<Resource>,
    pub retained: Vec<Resource>,
    pub retained_unavailable: bool,
    pub remote: Option<String>,
    pub remotes: Vec<super::remotes::Remote>,
    pub history: Vec<String>,
    pub changed: usize,
    pub uploads: std::collections::BTreeMap<String, String>,
}

fn unsafe_input() -> GitMaterialError {
    GitMaterialError::BasisChanged(
        "The selected version or working file changed. Refresh the file list.".into(),
    )
}

impl Operation {
    pub(super) fn inventory(
        &self,
        source: &Path,
        selected: Option<&str>,
        history: bool,
    ) -> Result<Inventory, GitMaterialError> {
        // A list request must not run status/clean on unrelated edits.
        let resolved = self.git_output(source, &["rev-parse", "--verify", "--quiet", "HEAD"])?;
        let head = if resolved.status.success() {
            git_text(&resolved.stdout)?.trim()
        } else if resolved.status.code() == Some(1) && self.observe(source)?.is_unborn() {
            UNBORN_HEAD
        } else {
            return Err(command_failure(&resolved));
        };
        let commit = selected.unwrap_or(head);
        if commit != head {
            if !valid_oid(commit) {
                return Err(unsafe_input());
            }
            // Execution and recovery may select another registered branch.
            if (head == UNBORN_HEAD || !self.is_ancestor(source, commit, head)?)
                && self
                    .run_git(
                        source,
                        &[
                            "for-each-ref",
                            "--count=1",
                            "--format=%(refname)",
                            &format!("--contains={commit}"),
                            "refs/heads",
                            "refs/remotes",
                        ],
                    )?
                    .stdout
                    .is_empty()
            {
                return Err(unsafe_input());
            }
        }
        let mut files = if commit == UNBORN_HEAD {
            vec![]
        } else {
            self.tree_resources(source, commit, &self.list_tree(source, commit, true)?)?
        };
        if head == commit && !files.is_empty() {
            let conflicts = self.unresolved_paths(source)?;
            for file in &mut files {
                if Self::conflict_affects(&conflicts, &file.path) {
                    file.state = "conflict".into();
                    continue;
                }
                file.state = match safe_file(source, &file.path) {
                    Ok(mut input) => {
                        let mut bytes = Vec::new();
                        input
                            .by_ref()
                            .take((LIMIT + 1) as u64)
                            .read_to_end(&mut bytes)
                            .map_err(cleanup_read_failure)?;
                        if self.detect_pointer(source, &bytes)?.as_ref() == Some(&file.pointer()) {
                            "pointer"
                        } else if copy_digest(bytes.as_slice().chain(input), io::sink())
                            .map_err(cleanup_read_failure)?
                            == file.pointer()
                        {
                            "ready"
                        } else {
                            "edited"
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::NotFound => "deleted",
                    Err(_) => "conflict",
                }
                .into();
            }
        }
        let remotes = self.remotes(source, &files)?;
        let remote = remotes.first().and_then(|r| r.download.clone());
        let uploads = remotes
            .first()
            .map(|r| r.uploads.clone())
            .unwrap_or_default();
        let include_retained = history && commit == head;
        let history = if history && head != UNBORN_HEAD {
            let result = self.run_git(source, &["rev-list", "--max-count=100", head, "--"])?;
            git_text(&result.stdout)?
                .lines()
                .map(str::to_string)
                .collect()
        } else {
            Vec::new()
        };
        // A damaged cleanup journal cannot block a different operation.
        let (retained, retained_unavailable) = if include_retained {
            match super::retained::list(&self.git_common_directory(source)?.join("lfs")) {
                Ok(items) => (items, false),
                Err(_) => (Vec::new(), true),
            }
        } else {
            (Vec::new(), false)
        };
        Ok(Inventory {
            retained,
            retained_unavailable,
            uploads,
            commit: commit.into(),
            files,
            remote,
            remotes,
            history,
            changed: 0,
        })
    }

    fn selected_file(
        &self,
        source: &Path,
        request: &Request,
    ) -> Result<(Inventory, Resource), GitMaterialError> {
        let view = self.inventory(
            source,
            Some(request.commit.as_deref().ok_or_else(unsafe_input)?),
            false,
        )?;
        let file = view
            .files
            .iter()
            .find(|f| {
                Some(&f.path) == request.path.as_ref() && Some(&f.oid) == request.oid.as_ref()
            })
            .cloned()
            .ok_or_else(unsafe_input)?;
        Ok((view, file))
    }

    fn fill(&self, source: &Path, commit: &str, item: &Resource) -> Result<(), GitMaterialError> {
        if self.resolve_ref(source, "HEAD")? != commit || item.state != "pointer" {
            return Err(unsafe_input());
        }
        let store = self.lfs_store(source)?;
        let ptr = item.pointer();
        let target = source.join(&item.path);
        let current = safe_file(source, &item.path).map_err(cleanup_read_failure)?;
        let permissions = current
            .metadata()
            .map_err(cleanup_read_failure)?
            .permissions();
        super::require_capacity(source, ptr.size)?;
        let mut tmp = tempfile::NamedTempFile::new_in(target.parent().ok_or_else(unsafe_input)?)
            .map_err(cleanup_read_failure)?;
        let verified = ptr.verified(&store).map_err(cleanup_read_failure)?;
        if copy_digest(verified, &mut tmp).map_err(cleanup_read_failure)? != ptr {
            return Err(unsafe_input());
        }
        tmp.as_file()
            .set_permissions(permissions)
            .map_err(cleanup_read_failure)?;
        tmp.as_file().sync_all().map_err(cleanup_read_failure)?;
        if self.resolve_ref(source, "HEAD")? != commit
            || Self::conflict_affects(&self.unresolved_paths(source)?, &item.path)
            || !self.read_lfs_attributes(source, None, &[&item.path], true)?[0]
            || !self.lfs_attributes(source, None, &[&item.path])?[0]
            || !self.matches_pointer(source, &item.path, &ptr)?
        {
            return Err(unsafe_input());
        }
        tmp.persist(&target)
            .map_err(|e| cleanup_read_failure(e.error))?;
        if copy_digest(
            safe_file(source, &item.path).map_err(cleanup_read_failure)?,
            io::sink(),
        )
        .map_err(cleanup_read_failure)?
            != ptr
        {
            return Err(unsafe_input());
        }
        Ok(())
    }
}
impl Operation {
    fn matches_pointer(
        &self,
        root: &Path,
        path: &Path,
        ptr: &Pointer,
    ) -> Result<bool, GitMaterialError> {
        let mut bytes = Vec::new();
        safe_file(root, path)
            .map_err(cleanup_read_failure)?
            .take((LIMIT + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(cleanup_read_failure)?;
        Ok(self.detect_pointer(root, &bytes)?.as_ref() == Some(ptr))
    }
}

impl GitSession {
    pub(crate) fn resource_action(
        &self,
        source: &Path,
        req: &Request,
        chosen: Option<&Path>,
        stop: Arc<AtomicBool>,
    ) -> Result<Inventory, GitMaterialError> {
        let op = self.read();
        if req.action == "list" {
            return op.inventory(source, req.commit.as_deref(), true);
        }
        let (view, item) = if req.action == "exportRetained" {
            let view = op.inventory(source, None, true)?;
            let item = view
                .retained
                .iter()
                .find(|f| Some(&f.path) == req.path.as_ref() && Some(&f.oid) == req.oid.as_ref())
                .cloned()
                .ok_or_else(unsafe_input)?;
            (view, item)
        } else {
            op.selected_file(source, req)?
        };
        let store = op.lfs_store(source)?;
        let ptr = item.pointer();
        match req.action.as_str() {
            "export" | "exportRetained" => {
                let path = chosen.ok_or_else(unsafe_input)?;
                if path.exists()
                    || path
                        .components()
                        .any(|part| part.as_os_str().eq_ignore_ascii_case(".git"))
                {
                    return Err(unsafe_input());
                }
                let parent = path.parent().ok_or_else(unsafe_input)?;
                let parent = parent.canonicalize().map_err(cleanup_read_failure)?;
                if parent.starts_with(op.git_common_directory(source)?) {
                    return Err(unsafe_input());
                }
                let dest = parent.join(path.file_name().ok_or_else(unsafe_input)?);
                super::require_capacity(&parent, ptr.size)?;
                let mut tmp =
                    tempfile::NamedTempFile::new_in(&parent).map_err(cleanup_read_failure)?;
                let file = if req.action == "exportRetained" {
                    super::retained::read(
                        &op.git_common_directory(source)?.join("lfs"),
                        &item.path,
                        &ptr,
                    )
                } else {
                    ptr.verified(&store)
                }
                .map_err(cleanup_read_failure)?;
                if copy_digest(file, &mut tmp).map_err(cleanup_read_failure)? != ptr {
                    return Err(unsafe_input());
                }
                tmp.as_file().sync_all().map_err(cleanup_read_failure)?;
                tmp.persist_noclobber(dest)
                    .map_err(|err| cleanup_read_failure(err.error))?;
            }
            "fill" | "import" | "retain" => self.with_write(source, |op| {
                let (_, item) = op.selected_file(source, req)?;
                if op.lfs_store(source)? != store {
                    return Err(unsafe_input());
                }
                if req.action == "fill" {
                    return op.fill(source, &view.commit, &item);
                }
                super::require_capacity(store.parent().ok_or_else(unsafe_input)?, ptr.size)?;
                let input = if req.action == "import" {
                    open_file(chosen.ok_or_else(unsafe_input)?)
                } else {
                    safe_file(source, &item.path)
                };
                ptr.save(&store, input.map_err(cleanup_read_failure)?)
                    .map_err(cleanup_read_failure)
            })?,
            "download" | "upload" => {
                let url = req.remote.as_deref().ok_or_else(unsafe_input)?;
                let chosen_remote = view.remotes.iter().find(|r| {
                    if req.remote_name.as_ref().is_some_and(|name| name != &r.name) {
                        return false;
                    }
                    if req.action == "upload" {
                        r.upload.as_deref() == Some(url)
                    } else {
                        r.download.as_deref() == Some(url)
                    }
                });
                if chosen_remote.is_none() {
                    return Err(unsafe_input());
                }
                if req.action == "download" && item.available {
                    return Ok(view);
                }
                let upload = req.action == "upload";
                let staging = std::env::temp_dir();
                let common = store.parent().ok_or_else(unsafe_input)?;
                #[cfg(unix)]
                let shared = {
                    use std::os::unix::fs::MetadataExt;
                    fs::metadata(&staging).map_err(cleanup_read_failure)?.dev()
                        == fs::metadata(common).map_err(cleanup_read_failure)?.dev()
                };
                #[cfg(not(unix))]
                let shared = false;
                super::require_capacity(
                    &staging,
                    if !upload && shared {
                        ptr.size.saturating_mul(2)
                    } else {
                        ptr.size
                    },
                )?;
                if !upload && !shared {
                    super::require_capacity(common, ptr.size)?;
                }
                if upload
                    && !op.is_ancestor(source, &view.commit, &op.resolve_ref(source, "HEAD")?)?
                {
                    return Err(unsafe_input());
                }
                if upload {
                    ptr.verified(&store).map_err(cleanup_read_failure)?;
                    super::receipts::record(&store, url, &ptr, false)
                        .map_err(cleanup_read_failure)?;
                }
                let staging = op.transfer_one(
                    source,
                    &store,
                    &ptr,
                    url,
                    upload,
                    stop.clone(),
                    req.progress.clone(),
                )?;
                if upload {
                    super::receipts::record(&store, url, &ptr, true)
                        .map_err(cleanup_read_failure)?;
                }
                if !upload {
                    self.with_write(source, |op| {
                        let (current, _) = op.selected_file(source, req)?;
                        if !current.remotes.iter().any(|r| {
                            r.download.as_deref() == Some(url)
                                && Some(&r.name) == chosen_remote.map(|v| &v.name)
                        }) || op.lfs_store(source)? != store
                            || stop.load(Ordering::Acquire)
                        {
                            return Err(unsafe_input());
                        }
                        let input = ptr
                            .verified(&staging.path().join(".git/lfs"))
                            .map_err(cleanup_read_failure)?;
                        ptr.save(&store, input).map_err(cleanup_read_failure)
                    })?;
                }
            }
            _ => return Err(unsafe_input()),
        }
        self.read().inventory(source, Some(&view.commit), true)
    }
}

impl GitSession {
    pub(crate) fn resource_summary(
        &self,
        workspace: &Path,
        base: &str,
    ) -> Result<Inventory, GitMaterialError> {
        let op = self.read();
        let mut current = op.inventory(workspace, None, false)?;
        let old = if base == UNBORN_HEAD {
            vec![]
        } else {
            op.tree_resources(workspace, base, &op.list_tree(workspace, base, true)?)?
        };
        let mut changed = std::collections::BTreeSet::new();
        if base != UNBORN_HEAD {
            let diff = op.run_git(
                workspace,
                &[
                    "diff",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--name-only",
                    "--no-renames",
                    "-z",
                    base,
                    "--",
                    ".",
                    ":(exclude).sdable",
                ],
            )?;
            for path in diff.stdout.split(|c| *c == 0).filter(|s| !s.is_empty()) {
                changed.insert(PathBuf::from(git_text(path)?));
            }
        } else {
            changed.extend(op.logical_index(workspace)?.into_iter().map(|f| f.path));
        }
        let observation = op.observe(workspace)?;
        changed.extend(observation.untracked);
        // Git's stat cache can hide paths affected only by a rule change.
        if changed
            .iter()
            .any(|p| p.file_name().is_some_and(|n| n == ".gitattributes"))
        {
            let index = op.logical_index(workspace)?;
            let paths: Vec<_> = index
                .iter()
                .filter(|e| e.stage == 0 && matches!(e.mode.as_str(), "100644" | "100755"))
                .map(|e| e.path.as_path())
                .collect();
            for group in paths.chunks(2048) {
                let before = if base == UNBORN_HEAD {
                    vec![false; group.len()]
                } else {
                    op.lfs_attributes(workspace, Some(base), group)?
                };
                let after = op.lfs_attributes(workspace, None, group)?;
                for ((path, was), now) in group.iter().zip(before).zip(after) {
                    if was != now {
                        changed.insert(path.to_path_buf());
                    }
                }
            }
        }
        let mut result = Vec::new();
        let names: Vec<_> = changed.iter().map(PathBuf::as_path).collect();
        let attrs = op.lfs_attributes(workspace, None, &names)?;
        for (path, tracked) in names.into_iter().zip(attrs) {
            let previous = old.iter().find(|item| item.path == path);
            if !tracked && previous.is_none() {
                continue;
            }
            if let Some(file) = current
                .files
                .iter()
                .find(|item| tracked && item.path == path && item.state == "ready")
            {
                let mut file = file.clone();
                file.state = if previous.is_some() {
                    "modified"
                } else {
                    "added"
                }
                .into();
                result.push(file);
            } else if let Ok(reader) = safe_file(workspace, path) {
                let ptr = copy_digest(reader, io::sink()).map_err(cleanup_read_failure)?;
                result.push(Resource {
                    path: path.into(),
                    oid: ptr.oid,
                    size: ptr.size,
                    available: false,
                    state: if !tracked {
                        "converted"
                    } else if previous.is_none() {
                        "added"
                    } else {
                        "modified"
                    }
                    .into(),
                })
            } else if let Some(prev) = previous {
                let mut file = prev.clone();
                file.state = "deleted".into();
                result.push(file);
            }
        }
        current.changed = changed.len();
        current.files = result;
        Ok(current)
    }
}
