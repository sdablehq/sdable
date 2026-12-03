use super::*;

pub(super) fn read_working_file(
    workspace: &Path,
    path: &Path,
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
    let (kind, bytes) = if metadata.file_type().is_symlink() {
        (
            "symlink",
            fs::read_link(full)
                .map_err(working_entry_read_failure)?
                .as_os_str()
                .as_encoded_bytes()
                .to_vec(),
        )
    } else if metadata.is_file() {
        ("file", fs::read(full).map_err(working_entry_read_failure)?)
    } else {
        return Err(GitMaterialError::ReadFailed(
            "Selected material contains a non-file entry".into(),
        ));
    };
    #[cfg(unix)]
    let executable = {
        use std::os::unix::fs::PermissionsExt;
        kind == "file" && metadata.permissions().mode() & 0o111 != 0
    };
    #[cfg(not(unix))]
    let executable = false;
    Ok((
        GitWorkingFile {
            path: path.into(),
            kind: kind.into(),
            digest: exact_material::digest(&bytes),
            executable,
        },
        Some(bytes),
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
    read_working_file(workspace, path).map(|(fact, _)| fact)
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
        let diff = if observation.head.is_some() {
            self.run_git(
                worktree_path,
                &[
                    "diff",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--binary",
                    "HEAD",
                    "--",
                    ".",
                    ":(exclude).sdable",
                ],
            )?
            .stdout
        } else {
            Vec::new()
        };
        let mut digest = material_digest_for_head(&head);
        digest.update(diff);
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
        let output = self.run_git(workspace, &["ls-files", "--stage", "-z"])?;
        parse_index_entries(&output.stdout)
    }

    pub(super) fn unmerged_paths(
        &self,
        workspace: &Path,
        paths: &[&str],
    ) -> Result<Vec<PathBuf>, GitMaterialError> {
        let mut args = vec!["--literal-pathspecs", "ls-files", "--unmerged", "-z", "--"];
        args.extend_from_slice(paths);
        let output = self.run_git(workspace, &args)?;
        let paths = parse_index_entries(&output.stdout)?
            .into_iter()
            .map(|entry| entry.path)
            .collect::<std::collections::BTreeSet<_>>();
        Ok(paths.into_iter().collect())
    }
}

fn parse_index_entries(bytes: &[u8]) -> Result<Vec<GitIndexEntry>, GitMaterialError> {
    let mut entries = Vec::new();
    for record in bytes
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
    {
        let tab = record
            .iter()
            .position(|byte| *byte == b'\t')
            .ok_or_else(|| {
                GitMaterialError::ReadFailed("Git index entry has no pathname".into())
            })?;
        let mut fields = git_text(&record[..tab])?.split_whitespace();
        let mode = fields
            .next()
            .ok_or_else(|| GitMaterialError::ReadFailed("Git index mode is missing".into()))?;
        let object = fields
            .next()
            .ok_or_else(|| GitMaterialError::ReadFailed("Git index object is missing".into()))?;
        let stage = fields
            .next()
            .and_then(|stage| stage.parse::<u8>().ok())
            .filter(|stage| *stage <= 3)
            .ok_or_else(|| GitMaterialError::ReadFailed("Git index stage is invalid".into()))?;
        if fields.next().is_some()
            || !valid_oid(object)
            || !matches!(mode, "100644" | "100755" | "120000" | "160000")
        {
            return Err(GitMaterialError::ReadFailed(
                "Git returned an unsupported index entry".into(),
            ));
        }
        let path = PathBuf::from(git_text(&record[tab + 1..])?);
        safe_relative_path(&path)?;
        entries.push(GitIndexEntry {
            path,
            mode: mode.into(),
            object: object.into(),
            stage,
        });
    }
    Ok(entries)
}
