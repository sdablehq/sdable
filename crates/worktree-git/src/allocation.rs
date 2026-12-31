use super::*;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy)]
pub enum Baseline<'a> {
    Commit(&'a str),
    Unborn(&'a str),
}

impl<'a> Baseline<'a> {
    fn head(self) -> Option<&'a str> {
        match self {
            Self::Commit(oid) => Some(oid),
            Self::Unborn(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkout {
    pub path: PathBuf,
    pub branch: String,
    pub head: Option<String>,
    pub git_dir: PathBuf,
    pub common_dir: PathBuf,
    pub dirty: bool,
    tracked_changes: bool,
    pub untracked: Vec<PathBuf>,
    pub conflicts: Vec<PathBuf>,
}

pub fn verify_exact_commit<G: Git>(
    git: &G,
    source: &Path,
    commit: &str,
) -> Result<(), Error<G::Error>> {
    let output = git
        .run(
            source,
            &[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{commit}^{{commit}}"),
            ],
        )
        .map_err(Error::Command)?;
    let resolved = std::str::from_utf8(&output)?.trim();
    if !valid_oid(resolved) {
        return Err(Error::ReadFailed(
            "destination ref did not resolve to an object identity".into(),
        ));
    }
    if resolved != commit {
        return Err(Error::InexactCommitIdentity {
            supplied: commit.into(),
            resolved: resolved.into(),
        });
    }
    Ok(())
}

fn allocation_record(namespace: &str, common: &Path, path: &Path) -> PathBuf {
    // Key the marker by the entire bound path, including non-UTF-8 parents.
    let key = Sha256::digest(path.as_os_str().as_encoded_bytes());
    common.join(format!("{namespace}-initializing-{key:x}"))
}

impl Target {
    pub(crate) fn allocation_record(&self) -> PathBuf {
        allocation_record(&self.marker_namespace, &self.common, &self.path)
    }

    pub fn require_initialized<E>(common: &Path, path: &Path) -> Result<(), Error<E>> {
        Self::require_initialized_in("worktree-git", common, path)
    }
    pub fn require_initialized_in<E>(
        namespace: &str,
        common: &Path,
        path: &Path,
    ) -> Result<(), Error<E>> {
        if path.file_name().is_none()
            || entry(&allocation_record(namespace, common, path))?.is_some()
        {
            return Err(Error::WorkspaceIdentityMismatch(
                "Previous worktree initialization did not finish. Inspect the registered checkout before reuse".into(),
            ));
        }
        Ok(())
    }

    // A nonzero post-checkout can leave a perfectly clean registered tree.
    // Status alone cannot certify successful initialization after a crash.
    pub fn initialize<G: Git>(
        &self,
        git: &G,
        args: &[&str],
        expected: Option<&str>,
    ) -> Result<Checkout, Error<G::Error>> {
        use std::io::Write;
        DirectoryIdentity::require()?;
        let marker = self.allocation_record();
        let mut file = fs::File::create_new(&marker)?;
        writeln!(
            file,
            "{:?}\n{}\n{}",
            self.path,
            self.reference(),
            expected.unwrap_or("unborn")
        )?;
        file.sync_all()?;
        let result = git.run(&self.source, args);
        let observed = self.checkout(git, expected);
        if let Err(primary) = result {
            let complete = observed.as_ref().is_ok_and(|checkout| {
                !checkout.dirty
                    && git.can_reconcile_add(&checkout.path, &primary)
                    && expected.is_none_or(|oid| git.check_checkout(&checkout.path, oid).is_ok())
            });
            if complete
                || observed.is_err()
                    && matches!(entry(&self.path), Ok(None))
                    && self
                        .inspect(git, true)
                        .is_ok_and(|s| s.registration.is_none())
                    && matches!(branch_head(git, &self.source, &self.reference()), Ok(None))
            {
                let _ = fs::remove_file(marker);
            }
            return Err(Error::Command(primary));
        }
        let checkout = observed?;
        if checkout.tracked_changes
            || (!checkout.untracked.is_empty()
                && !git.record_outputs(&checkout).map_err(Error::Command)?)
        {
            return Err(Error::WorkspaceIdentityMismatch(
                "Allocated worktree differs from exact clean commit".into(),
            ));
        }
        if let Some(oid) = expected {
            git.check_checkout(&checkout.path, oid)
                .map_err(Error::Command)?;
        }
        fs::remove_file(marker)?;
        Ok(checkout)
    }

    pub fn ensure<G: Git>(
        &self,
        git: &G,
        baseline: Baseline<'_>,
    ) -> Result<Checkout, Error<G::Error>> {
        self.allocate(git, baseline, true)
    }
    pub fn create<G: Git>(
        &self,
        git: &G,
        baseline: Baseline<'_>,
    ) -> Result<Checkout, Error<G::Error>> {
        self.allocate(git, baseline, false)
    }
    fn allocate<G: Git>(
        &self,
        git: &G,
        baseline: Baseline<'_>,
        reuse: bool,
    ) -> Result<Checkout, Error<G::Error>> {
        self.check_root(git)?;
        if let Baseline::Commit(oid) = baseline {
            verify_exact_commit(git, &self.source, oid)?;
        }
        let exists = entry(&self.path)?.is_some();
        if exists && !reuse {
            return Err(Error::WorktreeCollision(self.path.clone()));
        }
        Self::require_initialized_in(&self.marker_namespace, &self.common, &self.path)?;
        if exists {
            let checkout = self.checkout(git, baseline.head())?;
            if let Baseline::Commit(oid) = baseline {
                git.check_checkout(&checkout.path, oid)
                    .map_err(Error::Command)?;
            }
            return Ok(checkout);
        }
        // Reject before an orphaned registration can be finalized or a
        // parent directory created. Existing checkouts remain observable.
        DirectoryIdentity::require()?;
        if let Baseline::Commit(oid) = baseline {
            git.before_checkout(&self.source, oid)
                .map_err(Error::Command)?;
        }
        if let Baseline::Unborn(reference) = baseline {
            let source = status(git, &self.source)?;
            if source.head.is_some()
                || !source.branch.is_some_and(|b| {
                    reference == "HEAD" || reference == b || reference == format!("refs/heads/{b}")
                })
            {
                return Err(Error::ReadFailed(
                    "the source is not at the requested unborn destination".into(),
                ));
            }
        }
        let Inspection {
            registration,
            listed_head: listed,
        } = self.inspect(git, true)?;
        let branch = branch_head(git, &self.source, &self.reference())?;
        if registration.is_some() || branch.is_some() {
            if !reuse
                || registration.is_some() && listed.as_deref() != baseline.head()
                || branch.as_deref() != baseline.head()
            {
                return Err(Error::WorkspaceIdentityMismatch(
                    "worktree residue differs from the requested baseline".into(),
                ));
            }
            self.finalize(git, registration.as_ref(), baseline.head(), true, || Ok(()))?;
        }
        fs::create_dir_all(self.path.parent().unwrap())?;
        self.check_root(git)?;
        if entry(&self.path)?.is_some() {
            return Err(Error::WorktreeCollision(self.path.clone()));
        }
        let path = self.path_arg()?;
        let args = match baseline {
            Baseline::Commit(oid) => ["worktree", "add", "-b", &self.branch, path, oid],
            Baseline::Unborn(_) => ["worktree", "add", "--orphan", "-b", &self.branch, path],
        };
        self.initialize(git, &args, baseline.head())
    }

    pub fn verify<G: Git>(
        &self,
        git: &G,
        baseline: Baseline<'_>,
    ) -> Result<Checkout, Error<G::Error>> {
        if let Baseline::Commit(oid) = baseline {
            verify_exact_commit(git, &self.source, oid)?;
        }
        Self::require_initialized_in(&self.marker_namespace, &self.common, &self.path)?;
        self.checkout(git, baseline.head())
    }

    pub(crate) fn checkout<G: Git>(
        &self,
        git: &G,
        expected: Option<&str>,
    ) -> Result<Checkout, Error<G::Error>> {
        self.check_root(git)?;
        let Inspection {
            registration,
            listed_head: listed,
        } = self.inspect(git, true)?;
        let registration = registration.ok_or_else(|| {
            Error::WorkspaceIdentityMismatch("path is not registered by git worktree list".into())
        })?;
        if listed.as_deref() != expected
            || branch_head(git, &self.source, &self.reference())?.as_deref() != expected
        {
            return Err(Error::WorkspaceIdentityMismatch(
                "worktree registration or branch differs from baseline".into(),
            ));
        }
        self.verify_material(git, &registration, expected)
    }

    pub(crate) fn verify_material<G: Git>(
        &self,
        git: &G,
        registration: &Registration,
        expected: Option<&str>,
    ) -> Result<Checkout, Error<G::Error>> {
        self.verify_backlink(registration)?;
        if git_path(git, &self.path, "--show-toplevel")? != self.path
            || git_path(git, &self.path, "--absolute-git-dir")? != registration.git_dir
            || git_path(git, &self.path, "--git-common-dir")? != self.common
        {
            return Err(Error::WorkspaceIdentityMismatch(
                "worktree and repository roots differ from registration".into(),
            ));
        }
        let symbolic = git
            .run(&self.path, &["symbolic-ref", "--quiet", "HEAD"])
            .map_err(Error::Command)?;
        let observed = status(git, &self.path)?;
        if std::str::from_utf8(&symbolic)?.trim() != self.reference()
            || observed.branch.as_ref() != Some(&self.branch)
            || observed.head.as_deref() != expected
        {
            return Err(Error::WorkspaceIdentityMismatch(
                "worktree HEAD differs from the requested baseline".into(),
            ));
        }
        let tracked = !observed.tracked_changes.is_empty() || !observed.conflicts.is_empty();
        Ok(Checkout {
            path: self.path.clone(),
            branch: self.branch.clone(),
            head: observed.head,
            git_dir: registration.git_dir.clone(),
            common_dir: self.common.clone(),
            dirty: tracked || !observed.untracked.is_empty(),
            tracked_changes: tracked,
            untracked: observed.untracked,
            conflicts: observed.conflicts,
        })
    }
}
