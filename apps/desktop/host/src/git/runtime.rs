use super::*;
use crate::managed_git::GitRuntimeDescriptor;

/// Application-level source of the Git executable used by every first-party
/// Host operation. The resource layout, identity and companion paths belong to
/// the managed runtime; this type only carries the resolved command boundary.
#[derive(Clone)]
pub(crate) struct GitRuntime(Arc<RuntimeOrigin>);

enum RuntimeOrigin {
    Application(PathBuf),
    /// Test-only fixture source. Production builds contain no system Git path.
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

    pub(super) fn managed(&self) -> bool {
        self.managed
    }

    pub(super) fn bind(&self, command: &mut Command) {
        if let Some(exec_path) = &self.exec_path {
            command.env("GIT_EXEC_PATH", exec_path);
        }
        if let Some(templates) = &self.templates {
            command.env("GIT_TEMPLATE_DIR", templates);
        }
    }
}

#[cfg(test)]
mod tests;
