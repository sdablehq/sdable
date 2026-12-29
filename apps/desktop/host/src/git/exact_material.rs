use super::*;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MaterialRead {
    pub reference: String,
    #[serde(skip)]
    pub material_fingerprint: String,
    pub workspace: PathBuf,
    pub head: Option<String>,
    pub branch: Option<String>,
    pub index: Option<String>,
    pub operation: GitWorktreeOperation,
    pub operation_reference: String,
    pub conflicts: Vec<PathBuf>,
    pub changed_paths: Vec<PathBuf>,
    pub staged_diff: String,
    pub working_diff: String,
    pub untracked: Vec<UntrackedRead>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UntrackedRead {
    path: PathBuf,
    kind: String,
    executable: bool,
    digest: String,
    content: Option<String>,
}

#[derive(PartialEq, Eq)]
struct Point {
    head: Option<String>,
    branch: Option<String>,
    index: Option<String>,
    operation: GitWorktreeOperation,
    operation_digest: String,
    material: String,
    tracked_changes: Vec<PathBuf>,
    untracked: Vec<PathBuf>,
    conflicts: Vec<PathBuf>,
}

pub(super) fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(super) fn index_bytes(path: &Path) -> Result<Option<Vec<u8>>, GitMaterialError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(cleanup_read_failure(error)),
    }
}

impl GitSession {
    pub(crate) fn observe_material(
        &self,
        workspace: &Path,
    ) -> Result<(GitObservation, String), GitMaterialError> {
        self.read()
            .observe_material(workspace)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn read_material(&self, workspace: &Path) -> Result<MaterialRead, GitMaterialError> {
        self.read()
            .read_material(workspace)
            .map_err(GitMaterialError::classified)
    }
}

impl Operation {
    pub(super) fn verify_flagged_files(&self, path: &Path) -> Result<(), GitMaterialError> {
        let output = self.run_git(path, &["ls-files", "--stage", "-v", "-z"])?;
        for record in output.stdout.split(|b| *b == 0).filter(|r| {
            r.first()
                .is_some_and(|c| c.is_ascii_lowercase() || *c == b'S')
        }) {
            let (header, name) = git_text(record)?.split_once('\t').ok_or_else(changed)?;
            let mut fields = header.split_ascii_whitespace();
            let flag = fields.next().ok_or_else(changed)?;
            let mode = fields.next().ok_or_else(changed)?;
            let oid = fields.next().ok_or_else(changed)?;
            if !matches!(mode, "100644" | "100755") {
                continue;
            }
            let relative = safe_relative_path(Path::new(name))?;
            match fs::symlink_metadata(path.join(&relative)) {
                Err(e)
                    if e.kind() == std::io::ErrorKind::NotFound
                        && flag.eq_ignore_ascii_case("S") =>
                {
                    continue;
                }
                Ok(m) if m.is_file() => {}
                _ => return Err(changed()),
            }
            let _file = lfs::safe_file(path, &relative).map_err(cleanup_read_failure)?;
            if self
                .git_value(path, &["hash-object", "--", name])?
                .as_deref()
                != Some(oid)
            {
                return Err(GitMaterialError::BasisChanged(format!(
                    "Index flags hide local changes at {name}"
                )));
            }
        }
        Ok(())
    }
    fn material_point(
        &self,
        workspace: &Path,
        git_dir: &Path,
    ) -> Result<(Point, GitObservation), GitMaterialError> {
        let observation = self.observe(workspace)?;
        if observation.conflicts.is_empty() {
            self.verify_flagged_files(workspace)?;
            self.protect_lfs_files(workspace, false)?;
        }
        let operation = operation::observe_operation_at(git_dir)?;
        let point = Point {
            head: observation.head.clone(),
            branch: observation.branch.clone(),
            index: index_bytes(&git_dir.join("index"))?.map(|bytes| digest(&bytes)),
            operation,
            operation_digest: operation_digest(git_dir)?,
            material: self.material_fingerprint_once(workspace, &observation)?,
            tracked_changes: observation.tracked_changes.clone(),
            untracked: observation.untracked.clone(),
            conflicts: observation.conflicts.clone(),
        };
        Ok((point, observation))
    }

    pub(super) fn material_fingerprint(
        &self,
        workspace: &Path,
    ) -> Result<String, GitMaterialError> {
        self.observe_material(workspace)
            .map(|(_, fingerprint)| fingerprint)
    }

    fn observe_material(
        &self,
        workspace: &Path,
    ) -> Result<(GitObservation, String), GitMaterialError> {
        let git_dir = self.required_git_path(workspace, &["rev-parse", "--absolute-git-dir"])?;
        let (before, _) = self.material_point(workspace, &git_dir)?;
        let (after, current_status) = self.material_point(workspace, &git_dir)?;
        if before != after {
            return Err(point_changed(&before, &after));
        }
        Ok((current_status, after.material))
    }

    pub(super) fn read_material(&self, workspace: &Path) -> Result<MaterialRead, GitMaterialError> {
        let workspace = workspace.canonicalize().map_err(cleanup_read_failure)?;
        let common = self.git_common_directory(&workspace)?;
        let git_dir = self.required_git_path(&workspace, &["rev-parse", "--absolute-git-dir"])?;
        let (before, _) = self.material_point(&workspace, &git_dir)?;
        let status = self.observe(&workspace)?;
        let mut args = vec![
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--binary",
            "--cached",
        ];
        if let Some(head) = &before.head {
            args.push(head);
        }
        args.extend(["--", ".", ":(exclude).sdable"]);
        let staged = self.preview_diff(&workspace, &args)?;
        let working = self.preview_diff(
            &workspace,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--binary",
                "--",
                ".",
                ":(exclude).sdable",
            ],
        )?;
        let mut truncated = false;
        let mut budget = 256 * 1024;
        let mut untracked = Vec::new();
        for path in &status.untracked {
            safe_relative_path(path)?;
            let (fact, bytes) = material::read_working_file(&workspace, path, budget)?;
            if fact.kind == "absent" {
                return Err(changed());
            }
            let content = if let Some(bytes) = bytes.filter(|bytes| bytes.len() <= budget) {
                budget -= bytes.len();
                String::from_utf8(bytes).ok()
            } else {
                truncated = true;
                None
            };
            untracked.push(UntrackedRead {
                path: path.clone(),
                kind: fact.kind,
                executable: fact.executable,
                digest: fact.digest,
                content,
            });
        }
        let (after, current_status) = self.material_point(&workspace, &git_dir)?;
        if before != after {
            return Err(point_changed(&before, &after));
        }
        if status.head != current_status.head
            || status.branch != current_status.branch
            || status.tracked_changes != current_status.tracked_changes
            || status.untracked != current_status.untracked
            || status.conflicts != current_status.conflicts
        {
            return Err(changed());
        }
        let mut hash = Sha256::new();
        for bytes in [
            workspace.as_os_str().as_encoded_bytes(),
            common.as_os_str().as_encoded_bytes(),
            before.material.as_bytes(),
            before.index.as_deref().unwrap_or("<absent>").as_bytes(),
            before.branch.as_deref().unwrap_or("<detached>").as_bytes(),
            before.operation_digest.as_bytes(),
        ] {
            hash.update(bytes);
            hash.update([0]);
        }
        let bounded = |bytes: Vec<u8>, truncated: &mut bool| {
            if bytes.len() > 256 * 1024 {
                *truncated = true;
            }
            String::from_utf8_lossy(&bytes[..bytes.len().min(256 * 1024)]).into_owned()
        };
        let mut changed_paths = status.tracked_changes;
        changed_paths.extend(status.untracked);
        changed_paths.sort();
        changed_paths.dedup();
        let mut operation_hash = Sha256::new();
        operation_hash.update(git_dir.as_os_str().as_encoded_bytes());
        operation_hash.update([0]);
        operation_hash.update(before.operation_digest.as_bytes());
        Ok(MaterialRead {
            reference: format!("git-observation:{:x}", hash.finalize()),
            material_fingerprint: before.material,
            workspace,
            operation_reference: format!("git-operation:{:x}", operation_hash.finalize()),
            head: before.head,
            branch: before.branch,
            index: before.index,
            operation: before.operation,
            conflicts: status.conflicts,
            changed_paths,
            staged_diff: bounded(staged, &mut truncated),
            working_diff: bounded(working, &mut truncated),
            untracked,
            truncated,
        })
    }
}

pub(super) fn changed() -> GitMaterialError {
    GitMaterialError::BasisChanged("Git material changed during or after observation; read current material and select it again".into())
}

fn point_changed(before: &Point, after: &Point) -> GitMaterialError {
    let mut changed = Vec::new();
    if before.head != after.head {
        changed.push("HEAD");
    }
    if before.branch != after.branch {
        changed.push("branch");
    }
    if before.index != after.index {
        changed.push("index");
    }
    if before.operation != after.operation || before.operation_digest != after.operation_digest {
        changed.push("operation");
    }
    if before.material != after.material {
        changed.push("working material");
    }
    if changed.is_empty() {
        changed.push("working status");
    }
    GitMaterialError::BasisChanged(format!(
        "Changed during observation: {}; read again",
        changed.join(", ")
    ))
}

fn operation_digest(git_dir: &Path) -> Result<String, GitMaterialError> {
    let mut hash = Sha256::new();
    let mut budget = 4 * 1024 * 1024;
    for name in [
        "rebase-merge",
        "rebase-apply",
        "REBASE_HEAD",
        "sequencer",
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "BISECT_START",
    ] {
        hash.update(name.as_bytes());
        hash_state(&git_dir.join(name), &mut hash, &mut budget)?;
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn hash_state(path: &Path, hash: &mut Sha256, budget: &mut usize) -> Result<(), GitMaterialError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(value) => value,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            hash.update(b"absent\0");
            return Ok(());
        }
        Err(error) => return Err(cleanup_read_failure(error)),
    };
    if metadata.file_type().is_symlink() {
        return Err(GitMaterialError::ReadFailed(
            "Git operation metadata contains an unsupported symbolic link".into(),
        ));
    }
    if metadata.is_dir() {
        let mut entries = fs::read_dir(path)
            .map_err(cleanup_read_failure)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(cleanup_read_failure)?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            hash.update(entry.file_name().as_encoded_bytes());
            hash_state(&entry.path(), hash, budget)?;
        }
    } else {
        let bytes = fs::read(path).map_err(cleanup_read_failure)?;
        *budget = budget.checked_sub(bytes.len()).ok_or_else(|| {
            GitMaterialError::ReadFailed("Git operation metadata exceeds observation limit".into())
        })?;
        hash.update(bytes);
    }
    hash.update([0]);
    Ok(())
}

#[cfg(test)]
mod tests;
