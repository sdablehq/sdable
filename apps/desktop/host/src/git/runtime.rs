use super::*;
use crate::managed_git::GitRuntimeDescriptor;

#[derive(Clone)]
pub(crate) struct GitRuntime(Arc<RuntimeOrigin>);

enum RuntimeOrigin {
    Application(PathBuf),
    #[cfg(test)]
    HostToolchain,
}

#[derive(Clone)]
pub(super) struct GitCommand {
    program: PathBuf,
    exec_path: Option<PathBuf>,
    templates: Option<PathBuf>,
    managed: bool,
}

impl GitRuntime {
    pub(crate) fn application(resource_root: PathBuf) -> Self {
        Self(Arc::new(RuntimeOrigin::Application(resource_root)))
    }

    #[cfg(test)]
    pub(super) fn test_host_toolchain() -> Self {
        Self(Arc::new(RuntimeOrigin::HostToolchain))
    }

    pub(super) fn resolve(&self) -> Result<GitCommand, GitMaterialError> {
        match self.0.as_ref() {
            RuntimeOrigin::Application(resource_root) => {
                let descriptor = GitRuntimeDescriptor::locate(resource_root)
                    .map_err(GitMaterialError::RuntimeUnavailable)?;
                Ok(GitCommand {
                    program: descriptor.entry().to_path_buf(),
                    exec_path: Some(descriptor.exec_path().to_path_buf()),
                    templates: Some(descriptor.templates().to_path_buf()),
                    managed: true,
                })
            }
            #[cfg(test)]
            RuntimeOrigin::HostToolchain => Ok(GitCommand {
                program: PathBuf::from("git"),
                exec_path: None,
                templates: None,
                managed: false,
            }),
        }
    }
}

impl GitCommand {
    pub(super) fn program(&self) -> &Path {
        &self.program
    }

    pub(super) fn lfs_client(&self) -> Result<PathBuf, GitMaterialError> {
        let unavailable = || {
            GitMaterialError::FileUnavailable(
            "The managed Git LFS component is unavailable. Repair the installation or select a local copy.".into()
        )
        };
        let entry = self
            .exec_path
            .as_ref()
            .ok_or_else(unavailable)?
            .join("git-lfs");
        let meta = fs::symlink_metadata(&entry).map_err(|_| unavailable())?;
        if !meta.is_file() {
            return Err(unavailable());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if meta.permissions().mode() & 0o111 == 0 {
                return Err(unavailable());
            }
        }
        Ok(entry)
    }

    pub(super) fn managed(&self) -> bool {
        self.managed
    }

    pub(super) fn bind(&self, command: &mut Command) {
        if let Some(exec_path) = &self.exec_path {
            command.env("GIT_EXEC_PATH", exec_path);
            // Git LFS calls Git by name. Finder launches do not include the
            // bundled bin directory, and may have no developer tools at all.
            let system = std::env::var_os("PATH").unwrap_or_default();
            if let Some(bin) = self.program.parent()
                && let Ok(path) = std::env::join_paths(
                    [bin.to_owned(), exec_path.clone()]
                        .into_iter()
                        .chain(std::env::split_paths(&system)),
                )
            {
                command.env("PATH", path);
            }
        }
        if let Some(templates) = &self.templates {
            command.env("GIT_TEMPLATE_DIR", templates);
        }
    }
}

#[cfg(test)]
mod tests;
