use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

pub mod command;
pub mod edit;
pub mod inspect;
pub mod lfs;
pub mod native;
pub mod objects;
pub mod plumbing;
pub mod probe;
pub mod query;
pub mod recovery;
pub mod refs;
pub mod remote;
pub mod sync;
pub mod transition;
pub use native::{Access, Failure, Repository, Runtime};
mod allocation;
mod cleanup;
mod listing;
mod operation;
mod registration;
mod status;
#[cfg(unix)]
mod worker;
pub use status::{Status, parse_status, status};
#[cfg(unix)]
pub use worker::remove_contents;

pub use allocation::{Baseline, Checkout, verify_exact_commit};
pub use cleanup::{Basis, Cleanup, DirectoryIdentity, Receipt, Stage};
pub use listing::{WorktreeRegistration, branch_head, registrations};
pub use operation::{GitWorktreeOperation, observe_operation_at};
pub use registration::{Inspection, Registration, inspect_registration, resolve_cleanup_path};

pub trait Git {
    type Error;

    /// Check prerequisites before creation and in the actual checkout
    /// once its worktree and branch-specific configuration is available.
    fn check_checkout(&self, _source: &Path, _commit: &str) -> Result<(), Self::Error> {
        Ok(())
    }

    /// A source checkout can only predict prerequisites that do not
    /// depend on the target's branch or private worktree configuration.
    fn before_checkout(&self, source: &Path, commit: &str) -> Result<(), Self::Error> {
        self.check_checkout(source, commit)
    }

    /// Called only after a successful fresh checkout with a clean index
    /// and tracked files. Never adopt new files on retry or lost results.
    fn record_outputs(&self, _checkout: &Checkout) -> Result<bool, Self::Error> {
        Ok(false)
    }

    /// Only a lost command response with no unverified initialization
    /// side effect can be reconciled by inspecting an exact checkout.
    fn can_reconcile_add(&self, _path: &Path, _error: &Self::Error) -> bool {
        false
    }

    fn marker_namespace(&self) -> &str {
        "worktree-git"
    }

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
    marker_namespace: String,
    source: PathBuf,
    common: PathBuf,
    path: PathBuf,
    branch: String,
}

impl Target {
    pub fn bind<G: Git>(
        git: &G,
        source: &Path,
        relative_root: &Path,
        id: &str,
        branch: &str,
    ) -> Result<Self, Error<G::Error>> {
        let source = source.canonicalize()?;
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
                .any(|c| {
                    c.as_os_str()
                        .as_encoded_bytes()
                        .eq_ignore_ascii_case(b".git")
                })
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
        let namespace = git.marker_namespace();
        if namespace.is_empty()
            || !namespace
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(Error::ReadFailed("invalid marker namespace".into()));
        }
        let target = Self {
            marker_namespace: namespace.into(),
            source,
            common,
            path,
            branch: branch.into(),
        };
        target.check_root(git)?;
        Ok(target)
    }

    fn check_root<G: Git>(&self, git: &G) -> Result<(), Error<G::Error>> {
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
                if metadata.is_symlink() {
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
    fn path_arg<E>(&self) -> Result<&str, Error<E>> {
        self.path
            .to_str()
            .ok_or_else(|| Error::ManagedPathOutsideRoot(self.path.clone()))
    }
}
