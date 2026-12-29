use super::*;
use std::collections::BTreeMap;

impl Operation {
    pub(in crate::git) fn config_value(
        &self,
        path: &Path,
        key: &str,
    ) -> Result<Option<String>, GitMaterialError> {
        let result = self.git_output(path, &["config", "--null", "--get", key])?;
        match result.status.code() {
            Some(0) => Ok(Some(
                git_text(&result.stdout)?.trim_end_matches('\0').to_owned(),
            )),
            Some(1) => Ok(None),
            _ => Err(command_failure(&result)),
        }
    }

    fn filter_settings(&self, path: &Path) -> Result<BTreeMap<String, String>, GitMaterialError> {
        let output = self.git_output(
            path,
            &[
                "config",
                "--null",
                "--get-regexp",
                r"^filter\..*\.(clean|smudge|process|required)$",
            ],
        )?;
        if output.status.code() == Some(1) {
            return Ok(BTreeMap::new());
        }
        if !output.status.success() {
            return Err(command_failure(&output));
        }
        let mut settings = BTreeMap::new();
        for record in output.stdout.split(|b| *b == 0).filter(|r| !r.is_empty()) {
            let Ok(record) = std::str::from_utf8(record) else {
                continue;
            };
            let (k, v) = record.split_once('\n').unwrap_or((record, ""));
            settings.insert(k.to_owned(), v.to_owned());
        }
        Ok(settings)
    }

    pub(super) fn lfs_aliases(&self, path: &Path) -> Result<Vec<String>, GitMaterialError> {
        let mut names = Vec::new();
        for (key, cmd) in self.filter_settings(path)? {
            if native_lfs(&cmd).is_some()
                && let Some((name, _)) =
                    key.strip_prefix("filter.").and_then(|k| k.rsplit_once('.'))
            {
                names.push(name.to_owned());
            }
        }
        Ok(names)
    }

    // Restrict the LFS client's implicit hook installer, never the parent Git
    // command. A local-only endpoint prevents a cache miss from fetching.
    pub(in crate::git) fn bind_native_filters(
        &self,
        cmd: &mut Command,
        path: &Path,
        verb: &str,
    ) -> Result<Option<tempfile::TempDir>, GitMaterialError> {
        let observing = matches!(
            verb,
            "status" | "diff" | "diff-index" | "write-tree" | "hash-object"
        );
        if !observing
            && !matches!(
                verb,
                "add"
                    | "worktree"
                    | "checkout"
                    | "reset"
                    | "switch"
                    | "restore"
                    | "merge"
                    | "rebase"
                    | "commit"
                    | "merge-tree"
                    | "read-tree"
                    | "update-index"
                    | "checkout-index"
                    | "revert"
                    | "cherry-pick"
                    | "am"
            )
        {
            return Ok(None);
        }
        let settings = self.filter_settings(path)?;
        let managed = self.runtime()?.managed();
        let mut drivers = Vec::new();
        for (key, value) in &settings {
            if key.ends_with(".required") || key.contains('=') {
                continue;
            }
            if let Some(tail) = native_lfs(value) {
                if managed {
                    drivers.push((key.as_str(), tail));
                }
            } else if observing && self.permit.is_none() && !value.is_empty() {
                // A raw-byte comparison must not masquerade as the clean result.
                let driver = key.rsplit_once('.').unwrap().0;
                cmd.arg("-c")
                    .arg(format!("{key}=false"))
                    .arg("-c")
                    .arg(format!("{driver}.required=true"));
            }
        }
        if managed
            && self.lfs_material.load(std::sync::atomic::Ordering::Relaxed)
            && !settings
                .keys()
                .any(|k| k.starts_with("filter.lfs.") && !k.ends_with(".required"))
        {
            drivers.push(("filter.lfs.process", "filter-process"));
        }
        if drivers.is_empty() {
            return Ok(None);
        }
        if self.runtime()?.lfs_client().is_err() {
            for (key, _) in drivers {
                cmd.arg("-c").arg(format!(
                    "{key}=echo 'Bundled Git LFS unavailable' >&2; exit 1"
                ));
            }
            return Ok(None);
        }
        let local = self.git_output(
            path,
            &["config", "--local", "--get", "lfs.repositoryformatversion"],
        )?;
        let first = match local.status.code() {
            Some(0) => local.stdout == b"\n",
            Some(1) => true,
            _ => return Err(command_failure(&local)),
        };
        let scratch = if observing || first {
            Some(
                tempfile::Builder::new()
                    .prefix("sdable-lfs-")
                    .tempdir()
                    .map_err(cleanup_read_failure)?,
            )
        } else {
            None
        };
        let mut git = "git".to_owned();
        if let Some(dir) = &scratch {
            if observing {
                cmd.arg("-c")
                    .arg(format!("lfs.storage={}", dir.path().join("data").display()));
            }
            if first {
                // 3.8.1 writes repositoryformatversion via git config --local,
                // even with -c. Only the first filter needs private metadata.
                let metadata = dir.path().join("metadata");
                self.run_git(
                    dir.path(),
                    &["init", "--quiet", "--bare", "--template=", "metadata"],
                )?;
                // worktree add starts its filter in the new checkout. Query
                // the client's effective storage there before switching to
                // private metadata. Preserve spaces in the reported path.
                let locate = if verb == "worktree" {
                    r#"SDABLE_LFS_MEDIA=$(git lfs env | /usr/bin/sed -n 's|^LocalMediaDir=\(/.*\)/objects$|\1|p') && test -n "$SDABLE_LFS_MEDIA" && "#
                } else {
                    let store = if observing {
                        dir.path().join("data")
                    } else {
                        self.lfs_store(path)?
                    };
                    cmd.env("SDABLE_LFS_MEDIA", store);
                    ""
                };
                cmd.env("SDABLE_LFS_METADATA", &metadata).env(
                    "SDABLE_LFS_CONFIG",
                    self.git_common_directory(path)?.join("config"),
                );
                git = format!(
                    r#"{locate}unset GIT_COMMON_DIR GIT_INDEX_FILE && GIT_DIR="$SDABLE_LFS_METADATA" GIT_WORK_TREE="$PWD" git -c "include.path=$SDABLE_LFS_CONFIG" -c "lfs.storage=$SDABLE_LFS_MEDIA""#
                );
            }
        }
        for (key, tail) in drivers {
            cmd.arg("-c").arg(format!("{key}={git} -c core.hooksPath=/dev/null -c lfs.url=file:///dev/null -c lfs.remote.autodetect=false -c lfs.remote.searchall=false lfs {tail}"));
        }
        Ok(scratch)
    }

    pub(super) fn lfs_store(&self, path: &Path) -> Result<PathBuf, GitMaterialError> {
        if self.runtime()?.managed() {
            self.runtime()?.lfs_client()?;
            let env = self.run_git(path, &["lfs", "env"])?;
            let media = git_text(&env.stdout)?
                .lines()
                .find_map(|line| line.strip_prefix("LocalMediaDir="))
                .ok_or_else(|| unavailable("Git LFS did not report its object store"))?;
            let objects = Path::new(media);
            if objects.is_absolute()
                && objects.file_name().is_some_and(|n| n == "objects")
                && let Some(parent) = objects.parent()
            {
                return Ok(parent.canonicalize().unwrap_or_else(|_| parent.to_owned()));
            }
            return Err(unavailable("Invalid Git LFS object directory"));
        }
        Ok(self.git_common_directory(path)?.join(
            self.config_value(path, "lfs.storage")?
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "lfs".into()),
        ))
    }
}

fn native_lfs(value: &str) -> Option<&str> {
    let tail = value
        .strip_prefix("git-lfs ")
        .or_else(|| value.strip_prefix("git lfs "))?;
    matches!(
        tail,
        "filter-process"
            | "filter-process --skip"
            | "clean -- %f"
            | "smudge -- %f"
            | "smudge --skip -- %f"
    )
    .then_some(tail)
}
