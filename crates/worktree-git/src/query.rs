//! Shared Git operations for callers with an existing execution owner.
//! Callbacks run in that owner's process and repository lease.
use crate::{Error, Git, WorktreeRegistration, native::Failure};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Output,
};

mod index;
mod material;
pub use index::*;
pub use material::*;

pub(crate) fn native_error(e: Error<Failure>) -> Failure {
    match e {
        Error::Command(e) => e,
        Error::Io(e) => Failure::Io(e),
        Error::Text(e) => Failure::Utf8(e),
        other => Failure::Invalid(other.to_string()),
    }
}

impl crate::Target {
    /// Recreate a missing checkout under the same branch and registration
    /// that were observed before recovery. Never force an unrelated entry.
    pub fn recover_checkout<G: Git>(
        &self,
        git: &G,
        commit: &str,
        create_branch: bool,
        registration: Option<&crate::Registration>,
    ) -> Result<crate::Checkout, Error<G::Error>> {
        crate::DirectoryIdentity::require()?;
        self.check_root(git)?;
        crate::verify_exact_commit(git, &self.source, commit)?;
        git.before_checkout(&self.source, commit)
            .map_err(Error::Command)?;
        let expected = (!create_branch).then_some(commit);
        if crate::entry(&self.path)?.is_some()
            || crate::branch_head(git, &self.source, &self.reference())?.as_deref() != expected
            || self.inspect(git, true)?.registration.as_ref() != registration
        {
            return Err(Error::WorktreeCollision(self.path.clone()));
        }
        let path = self.path_arg()?;
        fs::create_dir_all(self.path.parent().unwrap())?;
        self.check_root(git)?;
        if crate::entry(&self.path)?.is_some()
            || registration.is_some_and(|r| r.identity.is_none())
            || self.inspect(git, true)?.registration.as_ref() != registration
            || crate::branch_head(git, &self.source, &self.reference())?.as_deref() != expected
        {
            return Err(Error::WorktreeCollision(self.path.clone()));
        }
        let mut args = vec!["worktree", "add", "--no-guess-remote"];
        if registration.is_some() {
            args.push("--force");
        }
        if create_branch {
            args.extend(["-b", self.branch.as_str(), path, commit]);
        } else {
            args.extend([path, self.branch.as_str()]);
        }
        self.initialize(git, &args, Some(commit))
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Directory {
    Root,
    Admin,
    Common,
}
pub fn directory<G: Git>(
    git: &G,
    cwd: &Path,
    which: Directory,
) -> Result<PathBuf, Error<G::Error>> {
    crate::git_path(
        git,
        cwd,
        match which {
            Directory::Root => "--show-toplevel",
            Directory::Admin => "--absolute-git-dir",
            Directory::Common => "--git-common-dir",
        },
    )
}

pub struct CheckoutPaths {
    pub workspace: PathBuf,
    pub entry: PathBuf,
    pub git_dir: PathBuf,
    pub common_dir: PathBuf,
}

pub fn registered<G: Git>(
    git: &G,
    source: &Path,
    path: &Path,
) -> Result<Option<WorktreeRegistration>, Error<G::Error>> {
    let mut registrations = crate::registrations(git, source)?;
    if let Some(position) = registrations.iter().position(|r| r.path == path) {
        return Ok(Some(registrations.swap_remove(position)));
    }
    for entry in registrations {
        match entry.path.canonicalize() {
            Ok(p) if p == path => return Ok(Some(entry)),
            Ok(_) => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(None)
}

/// Resolve the actual checkout containing a directory. An existing broken
/// marker is an error, not permission to treat its files as unversioned.
pub fn locate_checkout<G: Git>(
    git: &G,
    cwd: &Path,
) -> Result<Option<CheckoutPaths>, Error<G::Error>> {
    let path = cwd.canonicalize()?;
    let mut found = false;
    for ancestor in path.ancestors() {
        if crate::entry(&ancestor.join(".git"))?.is_some() {
            found = true;
            break;
        }
    }
    if !found {
        if path.join("HEAD").exists() && path.join("objects").is_dir() {
            return Err(Error::WorkspaceIdentityMismatch(
                "bare repository has no working directory".into(),
            ));
        }
        return Ok(None);
    }
    let workspace = directory(git, &path, Directory::Root)?;
    let common_dir = directory(git, &workspace, Directory::Common)?;
    let git_dir = directory(git, &workspace, Directory::Admin)?;
    if registered(git, &workspace, &workspace)?.is_none() {
        return Err(Error::WorkspaceIdentityMismatch(
            "execution path is not a registered Git worktree".into(),
        ));
    }
    let entry = workspace.join(".git");
    fs::symlink_metadata(&entry)?;
    Ok(Some(CheckoutPaths {
        workspace,
        entry,
        git_dir,
        common_dir,
    }))
}

pub fn tree_id<G: Git>(git: &G, cwd: &Path, id: &str) -> Result<String, Error<G::Error>> {
    if !crate::valid_oid(id) {
        return Err(Error::ReadFailed("expected exact tree or commit".into()));
    }
    resolve_object(git, cwd, &format!("{id}^{{tree}}"))
}

pub fn exact_tree<G: Git>(git: &G, cwd: &Path, id: &str) -> Result<bool, Error<G::Error>> {
    Ok(crate::valid_oid(id) && tree_id(git, cwd, id)? == id)
}

pub fn resolve_object<G: Git>(
    git: &G,
    cwd: &Path,
    revision: &str,
) -> Result<String, Error<G::Error>> {
    resolve_checked(git, cwd, revision, false)
}
pub(crate) fn resolve_checked<G: Git>(
    git: &G,
    cwd: &Path,
    revision: &str,
    commit: bool,
) -> Result<String, Error<G::Error>> {
    if revision.trim().is_empty() || revision.starts_with('-') || revision.contains('\0') {
        return Err(Error::ReadFailed("invalid Git revision".into()));
    }
    let output = if commit {
        git.run(
            cwd,
            &[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{revision}^{{commit}}"),
            ],
        )
    } else {
        git.run(cwd, &["rev-parse", "--verify", revision])
    }
    .map_err(Error::Command)?;
    object_id(&output)
}

pub(super) fn object_id<E>(bytes: &[u8]) -> Result<String, Error<E>> {
    let s = std::str::from_utf8(bytes)?.trim();
    if !crate::valid_oid(s) {
        return Err(Error::ReadFailed("expected one Git object identity".into()));
    }
    Ok(s.to_owned())
}

pub fn symbolic_head<E>(
    short: bool,
    run: impl FnOnce(&[&str]) -> Result<Output, E>,
    failed: impl FnOnce(Output) -> E,
) -> Result<Option<String>, Error<E>> {
    let mut args = vec!["symbolic-ref", "--quiet"];
    if short {
        args.push("--short");
    }
    args.push("HEAD");
    let out = run(&args).map_err(Error::Command)?;
    match out.status.code() {
        Some(0) => {
            let branch = std::str::from_utf8(&out.stdout)?.trim_end_matches(['\n', '\r']);
            if branch.is_empty() || branch.bytes().any(|b| b == 0 || b.is_ascii_whitespace()) {
                return Err(Error::ReadFailed(
                    "Git returned an invalid symbolic HEAD".into(),
                ));
            }
            Ok(Some(branch.to_owned()))
        }
        Some(1) => Ok(None),
        _ => Err(Error::Command(failed(out))),
    }
}

pub fn checkout_hook<E>(
    cwd: &Path,
    legacy: bool,
    mut run: impl FnMut(&[&str]) -> Result<Output, E>,
) -> Result<Option<bool>, Error<E>> {
    let hooks = run(&["hook", "list", "-z", "post-checkout"]).map_err(Error::Command)?;
    match hooks.status.code() {
        Some(0) if !hooks.stdout.is_empty() => Ok(Some(true)),
        Some(1) if hooks.stdout.is_empty() => Ok(Some(false)),
        Some(129) if legacy => {
            let path =
                run(&["rev-parse", "--git-path", "hooks/post-checkout"]).map_err(Error::Command)?;
            if !path.status.success() {
                return Ok(None);
            }
            let path = std::str::from_utf8(&path.stdout)?.trim_end_matches(['\r', '\n']);
            if path.is_empty() {
                return Ok(None);
            }
            Ok(Some(cwd.join(path).try_exists()?))
        }
        _ => Ok(None),
    }
}

/// The caller holds the initialization permit and owns repository cache
/// invalidation. Existing checkouts are reused only with explicit permission.
pub fn initialize<E>(
    path: &Path,
    branch: Option<&str>,
    bare: bool,
    allow_create: bool,
    reuse: bool,
    run: impl FnOnce(&[&str]) -> Result<(), E>,
) -> Result<bool, Error<E>> {
    let unsafe_path =
        || Error::ReadFailed("unsafe initialization or repository already exists".into());
    match crate::entry(path)? {
        None if allow_create => fs::create_dir(path)?,
        Some(m) if m.is_dir() => (),
        _ => return Err(unsafe_path()),
    }
    if crate::entry(&path.join(".git"))?.is_some() {
        if reuse && !bare {
            return Ok(false);
        }
        return Err(unsafe_path());
    }
    if !allow_create {
        return Err(Error::ReadFailed(
            "missing repository and initialization was not requested".into(),
        ));
    }
    if (crate::entry(&path.join("HEAD"))?.is_some() && (bare || path.join("objects").exists()))
        || (bare && fs::read_dir(path)?.next().is_some())
    {
        return Err(unsafe_path());
    }
    let mut args = vec!["init"];
    if bare {
        args.push("--bare");
    }
    if let Some(b) = branch {
        if b.is_empty() || b.starts_with('-') || b.contains('\0') {
            return Err(Error::ReadFailed("invalid initial branch".into()));
        }
        args.extend(["--initial-branch", b]);
    }
    run(&args).map_err(Error::Command)?;
    Ok(true)
}

/// Prepare an exact, line-preserving edit. Publication remains with the
/// caller's existing lock and atomic writer.
pub fn append_rule<E>(bytes: &mut Vec<u8>, pattern: &str) -> Result<bool, Error<E>> {
    if pattern.trim().is_empty() || pattern.contains(['\n', '\r', '\0']) {
        return Err(Error::ReadFailed("invalid ignore pattern".into()));
    }
    if bytes
        .split(|b| *b == b'\n')
        .any(|s| s.strip_suffix(b"\r").unwrap_or(s) == pattern.as_bytes())
    {
        return Ok(false);
    }
    if !bytes.is_empty() && !bytes.ends_with(b"\n") {
        bytes.push(b'\n');
    }
    bytes.extend_from_slice(pattern.as_bytes());
    bytes.push(b'\n');
    Ok(true)
}
