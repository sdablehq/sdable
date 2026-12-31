use super::*;

pub(super) fn read_working_file(
    workspace: &Path,
    path: &Path,
    budget: usize,
) -> Result<(GitWorkingFile, Option<Vec<u8>>), GitMaterialError> {
    safe_relative_path(path)?;
    let full = workspace.join(path);
    let metadata = match fs::symlink_metadata(&full) {
        Ok(value) => value,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok((
                GitWorkingFile {
                    path: path.into(),
                    kind: "absent".into(),
                    digest: String::new(),
                    executable: false,
                },
                None,
            ));
        }
        Err(error) => return Err(cleanup_read_failure(error)),
    };
    let value = worktree_git::query::working_bytes::<GitMaterialError>(&full, &metadata, budget)
        .map_err(|e| match e {
            worktree_git::Error::Io(err) => working_entry_read_failure(err),
            other => GitMaterialError::from(other),
        })?;
    Ok((
        GitWorkingFile {
            path: path.into(),
            kind: (if value.symlink { "symlink" } else { "file" }).into(),
            digest: value.digest,
            executable: value.executable,
        },
        value.bytes,
    ))
}

fn working_entry_read_failure(error: std::io::Error) -> GitMaterialError {
    if error.kind() == std::io::ErrorKind::NotFound {
        return exact_material::changed();
    }
    cleanup_read_failure(error)
}

pub(super) fn working_file(
    workspace: &Path,
    path: &Path,
) -> Result<GitWorkingFile, GitMaterialError> {
    read_working_file(workspace, path, 0).map(|(fact, _)| fact)
}

fn material_digest_for_head(head: &str) -> Sha256 {
    let mut digest = Sha256::new();
    digest.update(b"sdable-material-v1\0");
    digest.update(head.as_bytes());
    digest.update([0]);
    digest
}

impl Operation {
    pub(super) fn observe_managed_worktree(
        &self,
        worktree_path: &Path,
    ) -> Result<ManagedWorktreeObservation, GitMaterialError> {
        let git = self.observe(worktree_path)?;
        Ok(ManagedWorktreeObservation {
            path: worktree_path.to_path_buf(),
            git,
        })
    }

    pub(super) fn material_fingerprint_once(
        &self,
        worktree_path: &Path,
        observation: &GitObservation,
    ) -> Result<String, GitMaterialError> {
        let head = observation
            .head
            .clone()
            .unwrap_or_else(|| "<no-head>".to_string());
        let mut digest = material_digest_for_head(&head);
        if observation.head.is_some() {
            digest = worktree_git::query::binary_diff(
                worktree_git::query::Layer::Worktree(Some("HEAD")),
                Some(".sdable"),
                |args| self.hash_diff(worktree_path, args, digest),
            )?;
        }
        for path in observation
            .tracked_changes
            .iter()
            .chain(observation.untracked.iter())
        {
            let safe_path = safe_relative_path(path)?;
            digest.update(safe_path.to_string_lossy().as_bytes());
            digest.update([0]);
            let full_path = worktree_path.join(&safe_path);
            if fs::symlink_metadata(&full_path).is_ok_and(|metadata| metadata.is_dir()) {
                digest.update(b"<deleted>");
            } else {
                let fact = working_file(worktree_path, &safe_path)?;
                match fact.kind.as_str() {
                    "absent" => digest.update(b"<deleted>"),
                    "symlink" => {
                        digest.update(b"symlink\0");
                        digest.update(fact.digest.as_bytes());
                    }
                    _ => digest.update(fact.digest.as_bytes()),
                }
                if fact.executable {
                    digest.update(b"\0executable");
                }
            }
            digest.update([0]);
        }
        Ok(format!("git-material:{:x}", digest.finalize()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GitWorkingFile {
    pub path: PathBuf,
    pub kind: String,
    pub digest: String,
    pub executable: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GitIndexEntry {
    pub path: PathBuf,
    pub mode: String,
    pub object: String,
    pub stage: u8,
}
impl Operation {
    pub(super) fn logical_index(
        &self,
        workspace: &Path,
    ) -> Result<Vec<GitIndexEntry>, GitMaterialError> {
        worktree_git::query::logical_index(&worktree::Runner(self), workspace)?
            .into_iter()
            .map(|entry| {
                Ok(GitIndexEntry {
                    path: safe_relative_path(Path::new(&entry.path))?,
                    mode: entry.mode,
                    object: entry.object,
                    stage: entry.stage,
                })
            })
            .collect()
    }

    pub(super) fn unmerged_paths(
        &self,
        workspace: &Path,
        paths: &[&str],
    ) -> Result<Vec<PathBuf>, GitMaterialError> {
        worktree_git::query::unmerged_paths(&worktree::Runner(self), workspace, paths)?
            .into_iter()
            .map(|name| safe_relative_path(&name))
            .collect()
    }
}
