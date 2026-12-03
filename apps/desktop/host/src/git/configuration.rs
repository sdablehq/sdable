use super::*;

pub(super) struct Configuration(Vec<(String, String)>);

impl Configuration {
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
        let output =
            self.git_configuration_output(&path, &["config", "--null", "--list", "--includes"])?;
        if !output.status.success() {
            return Err(command_failure(&output));
        }
        let values = parse(&output.stdout)?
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

fn parse(bytes: &[u8]) -> Result<Vec<(String, String)>, GitMaterialError> {
    bytes.split(|byte| *byte == 0).filter(|record| !record.is_empty()).map(|record| {
        let text = git_text(record)?;
        let (key, value) = text.split_once('\n').ok_or_else(|| GitMaterialError::UnsupportedExtension {
            operation: "configuration".into(), extension: "valueless configuration cannot be reproduced by the supported command environment".into(),
        })?;
        if key.is_empty() { return Err(unavailable()); }
        Ok((key.to_owned(), value.to_owned()))
    }).collect()
}
