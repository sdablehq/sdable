use super::*;

pub(super) struct Configuration(Vec<(String, String)>);

impl Configuration {
    pub(super) fn requires_lfs(&self) -> bool {
        self.0
            .iter()
            .any(|(key, value)| key == "filter.lfs.required" && value == "true")
    }

    pub(super) fn apply(&self, command: &mut Command) {
        command
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_COUNT", self.0.len().to_string());
        for (index, (key, value)) in self.0.iter().enumerate() {
            command
                .env(format!("GIT_CONFIG_KEY_{index}"), key)
                .env(format!("GIT_CONFIG_VALUE_{index}"), value);
        }
    }
}

impl Operation {
    pub(super) fn configuration(
        &self,
        path: &Path,
    ) -> Result<Arc<Configuration>, GitMaterialError> {
        let path = path.canonicalize().map_err(cleanup_read_failure)?;
        if let Some(configuration) = self
            .configurations
            .lock()
            .map_err(|_| unavailable())?
            .get(&path)
        {
            return Ok(configuration.clone());
        }
        let extension = self.git_configuration_output(
            &path,
            &[
                "config",
                "--type=bool",
                "--get",
                "extensions.worktreeConfig",
            ],
        )?;
        let worktree_config = match extension.status.code() {
            Some(0) => git_text(&extension.stdout)?.trim() == "true",
            Some(1) => false,
            _ => return Err(command_failure(&extension)),
        };
        let scopes = if worktree_config {
            vec!["--local", "--worktree"]
        } else {
            vec!["--local"]
        };
        for scope in scopes {
            if scope == "--worktree" {
                let resolved = self.git_configuration_output(
                    &path,
                    &["rev-parse", "--git-path", "config.worktree"],
                )?;
                if !resolved.status.success() {
                    return Err(command_failure(&resolved));
                }
                let name = PathBuf::from(git_text(&resolved.stdout)?.trim());
                let file = if name.is_absolute() {
                    name
                } else {
                    path.join(name)
                };
                match fs::symlink_metadata(file) {
                    Ok(_) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(error) => return Err(cleanup_read_failure(error)),
                }
            }
            let output = self.git_configuration_output(
                &path,
                &["config", scope, "--no-includes", "--null", "--list"],
            )?;
            if output.status.success() {
                for (key, _) in parse(&output.stdout)? {
                    if key == "include.path"
                        || (key.starts_with("includeif.") && key.ends_with(".path"))
                    {
                        return Err(GitMaterialError::UnsupportedExtension {
                            operation: "configuration".into(), extension: "repository include configuration is not immutable in the supported execution boundary".into(),
                        });
                    }
                }
            } else if path.join(".git").exists() {
                return Err(command_failure(&output));
            }
        }
        let mut args = vec!["config", "--null", "--list", "--includes"];
        if cfg!(windows) {
            args.push("--show-scope");
        }
        let output = self.git_configuration_output(&path, &args)?;
        if !output.status.success() {
            return Err(command_failure(&output));
        }
        let entries = if cfg!(windows) {
            scoped_configuration(&output.stdout)?
        } else {
            parse(&output.stdout)?
        };
        let values = entries
            .into_iter()
            .filter(|(key, _)| {
                key != "include.path" && !(key.starts_with("includeif.") && key.ends_with(".path"))
            })
            .collect();
        let configuration = Arc::new(Configuration(values));
        let mut configurations = self.configurations.lock().map_err(|_| unavailable())?;
        Ok(configurations.entry(path).or_insert(configuration).clone())
    }
}

fn unavailable() -> GitMaterialError {
    GitMaterialError::ReadFailed("Git operation configuration is unavailable".into())
}

// Git for Windows installs these four system defaults even for non-LFS
// repositories. Configuration::apply disables the system file. Never replay
// its executables, but retain required=true so Git rejects LFS conversions.
// Custom, duplicated or overridden filters still go through extension checks.
fn scoped_configuration(bytes: &[u8]) -> Result<Vec<(String, String)>, GitMaterialError> {
    const DEFAULTS: [&str; 4] = [
        "filter.lfs.clean\ngit-lfs clean -- %f",
        "filter.lfs.smudge\ngit-lfs smudge -- %f",
        "filter.lfs.process\ngit-lfs filter-process",
        "filter.lfs.required\ntrue",
    ];
    let mut records = bytes
        .split_inclusive(|byte| *byte == 0)
        .map(|field| field.strip_suffix(&[0]).ok_or_else(unavailable));
    let mut entries = Vec::new();
    let mut defaults = Vec::new();
    while let Some(scope) = records.next() {
        let scope = scope?;
        let record = records.next().ok_or_else(unavailable)??;
        let entry = parse_record(record)?;
        if entry.0.starts_with("filter.lfs.") {
            defaults.push((scope, record));
        }
        entries.push(entry);
    }
    if defaults.len() == DEFAULTS.len()
        && DEFAULTS
            .iter()
            .all(|line| defaults.contains(&(b"system".as_slice(), line.as_bytes())))
    {
        entries.retain(|(key, _)| {
            !matches!(
                key.as_str(),
                "filter.lfs.clean" | "filter.lfs.smudge" | "filter.lfs.process"
            )
        });
    }
    Ok(entries)
}

fn parse(bytes: &[u8]) -> Result<Vec<(String, String)>, GitMaterialError> {
    bytes
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
        .map(parse_record)
        .collect()
}

fn parse_record(record: &[u8]) -> Result<(String, String), GitMaterialError> {
    let text = git_text(record)?;
    let (key, value) =
        text.split_once('\n')
            .ok_or_else(|| {
                GitMaterialError::UnsupportedExtension {
            operation: "configuration".into(),
            extension:
                "valueless configuration cannot be reproduced by the supported command environment"
                    .into(),
        }
            })?;
    if key.is_empty() {
        return Err(unavailable());
    }
    Ok((key.to_owned(), value.to_owned()))
}

#[cfg(test)]
mod tests;
