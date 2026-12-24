use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

mod allocation;
mod cleanup;
mod listing;
mod operation;
mod progress;
mod registration;
mod status;
#[cfg(unix)]
mod worker;
#[cfg(windows)]
#[path = "windows_worker.rs"]
mod worker;
pub use status::{Status, parse_status, status};
pub use worker::monotonic_ns;
pub use worker::remove_contents;

/// Production cleanup always carries the registration observed by the Git owner.
pub fn remove_registered_contents(
    removal: &Removal,
    output: &mut dyn std::io::Write,
) -> std::io::Result<()> {
    let receipt = &removal.receipt;
    let identity = receipt.workspace.ok_or(std::io::ErrorKind::InvalidInput)?;
    #[cfg(windows)]
    {
        let (volume, id) = identity.local()?;
        worker::remove_checked(&receipt.path, volume, id, output, Some(removal))
    }
    #[cfg(unix)]
    remove_bound_contents(&receipt.path, identity, output)
}

pub fn remove_bound_contents(
    path: &Path,
    identity: DirectoryIdentity,
    output: &mut dyn std::io::Write,
) -> std::io::Result<()> {
    let (device, file) = identity.local()?;
    #[cfg(unix)]
    let file = u64::try_from(file).map_err(|_| std::io::ErrorKind::InvalidData)?;
    remove_contents(path, device, file, output)
}

pub use allocation::{Baseline, Checkout, verify_exact_commit};
pub use cleanup::{Basis, Cleanup, DirectoryIdentity, Receipt, Removal, Stage};
pub use listing::{WorktreeRegistration, branch_head, registrations};
pub use operation::{GitWorktreeOperation, observe_operation_at};
pub use registration::{Inspection, Registration, inspect_registration, resolve_cleanup_path};

pub trait Git {
    type Error;
    fn run(&self, cwd: &Path, args: &[&str]) -> Result<Vec<u8>, Self::Error>;
}

#[derive(Debug, thiserror::Error)]
pub enum Error<E> {
    #[error("Git execution failed: {0}")]
    Command(#[source] E),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Text(#[from] std::str::Utf8Error),
    #[error("{0}")]
    ReadFailed(String),
    #[error("{0}")]
    WorkspaceIdentityMismatch(String),
    #[error("worktree collision at {0}")]
    WorktreeCollision(PathBuf),
    #[error("unsafe worktree path {0}")]
    ManagedPathOutsideRoot(PathBuf),
    #[error("expected exact commit {supplied}, resolved {resolved}")]
    InexactCommitIdentity { supplied: String, resolved: String },
    #[error("Git operation in progress: {0:?}")]
    WorkspaceOperationInProgress(GitWorktreeOperation),
}

pub fn valid_oid(value: &str) -> bool {
    matches!(value.len(), 40 | 64)
        && value.bytes().all(|byte| byte.is_ascii_hexdigit())
        && value.bytes().any(|byte| byte != b'0')
}

fn git_path<G: Git>(git: &G, cwd: &Path, flag: &str) -> Result<PathBuf, Error<G::Error>> {
    let output = git.run(cwd, &["rev-parse", flag]).map_err(Error::Command)?;
    let path = std::str::from_utf8(&output)?.trim_end_matches(['\r', '\n']);
    if path.is_empty() {
        return Err(Error::ReadFailed("Git returned an empty path".into()));
    }
    Ok(cwd.join(path).canonicalize()?)
}

fn entry(path: &Path) -> std::io::Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    source: PathBuf,
    common: PathBuf,
    path: PathBuf,
    branch: String,
}

fn valid_component(name: &std::ffi::OsStr) -> bool {
    if name.eq_ignore_ascii_case(std::ffi::OsStr::new(".git")) {
        return false;
    }
    #[cfg(windows)]
    {
        let Some(name) = name.to_str() else {
            return false;
        };
        if name.ends_with([' ', '.'])
            || name.contains([':', '*', '?', '"', '<', '>', '|'])
            || name.chars().any(char::is_control)
        {
            return false;
        }
        let stem = name
            .split('.')
            .next()
            .unwrap_or_default()
            .trim_end()
            .to_ascii_uppercase();
        if matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "GIT~1"
        ) || stem
            .strip_prefix("COM")
            .or_else(|| stem.strip_prefix("LPT"))
            .is_some_and(|d| {
                matches!(
                    d,
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        {
            return false;
        }
    }
    true
}

impl Target {
    pub fn bind<G: Git>(
        git: &G,
        source: &Path,
        relative_root: &Path,
        id: &str,
        branch: &str,
    ) -> Result<Self, Error<G::Error>> {
        #[cfg(windows)]
        worker::require_native_path(source)?;
        let source = source.canonicalize()?;
        #[cfg(windows)]
        worker::require_native_path(&source)?;
        if relative_root.as_os_str().is_empty()
            || relative_root
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
            || Path::new(id).file_name() != Some(id.as_ref())
            || id.is_empty()
            || id.contains(['\\', '\0'])
            || relative_root
                .components()
                .chain(Path::new(id).components())
                .any(|c| !valid_component(c.as_os_str()))
        {
            return Err(Error::ManagedPathOutsideRoot(relative_root.join(id)));
        }
        if branch.is_empty()
            || branch.starts_with('-')
            || branch.contains(['\0', '\\', '~', '^', ':', '?', '*', '[', ' '])
            || branch.contains("..")
            || branch.contains("@{")
            || branch.ends_with('.')
            || branch.chars().any(char::is_control)
            || branch
                .split('/')
                .any(|p| p.is_empty() || p.starts_with('.') || p.ends_with(".lock"))
        {
            return Err(Error::WorkspaceIdentityMismatch(
                "invalid worktree branch".into(),
            ));
        }
        let path = source.join(relative_root).join(id);
        let common = git_path(git, &source, "--git-common-dir")?;
        let target = Self {
            source,
            common,
            path,
            branch: branch.into(),
        };
        target.check_root(git)?;
        Ok(target)
    }

    fn check_root<G: Git>(&self, git: &G) -> Result<(), Error<G::Error>> {
        #[cfg(windows)]
        for path in [&self.source, &self.path, &self.common] {
            worker::require_native_path(path)?;
        }
        if git_path(git, &self.source, "--show-toplevel")? != self.source
            || git_path(git, &self.source, "--git-common-dir")? != self.common
            || self.path.starts_with(&self.common)
        {
            return Err(Error::WorkspaceIdentityMismatch(
                "workspace source is not the bound repository root".into(),
            ));
        }
        let mut boundary = self.source.clone();
        for component in self
            .path
            .parent()
            .unwrap()
            .strip_prefix(&self.source)
            .unwrap()
            .components()
        {
            boundary.push(component);
            if let Some(metadata) = entry(&boundary)? {
                if native_filesystem::is_link(&metadata) {
                    return Err(Error::ManagedPathOutsideRoot(boundary));
                }
                if !metadata.is_dir() {
                    fs::read_dir(&boundary)?;
                    return Err(Error::ManagedPathOutsideRoot(boundary));
                }
            }
        }
        Ok(())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn source(&self) -> &Path {
        &self.source
    }
    pub fn common_dir(&self) -> &Path {
        &self.common
    }
    pub fn branch(&self) -> &str {
        &self.branch
    }
    fn reference(&self) -> String {
        format!("refs/heads/{}", self.branch)
    }
    fn path_arg<E>(&self) -> Result<String, Error<E>> {
        let relative = self
            .path
            .strip_prefix(&self.source)
            .ok()
            .and_then(Path::to_str)
            .ok_or_else(|| Error::ManagedPathOutsideRoot(self.path.clone()))?;
        Ok(format!("./{relative}"))
    }
}
