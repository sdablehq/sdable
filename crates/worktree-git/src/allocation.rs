use super::*;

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

impl Target {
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
        if let Baseline::Commit(oid) = baseline {
            git.check_checkout(&self.source, oid)
                .map_err(Error::Command)?;
        }
        if exists {
            return self.checkout(git, baseline.head());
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
        git.run(&self.source, &args).map_err(Error::Command)?;
        let checkout = self.checkout(git, baseline.head())?;
        if checkout.dirty {
            return Err(Error::WorkspaceIdentityMismatch(
                "Allocated worktree differs from exact clean commit".into(),
            ));
        }
        Ok(checkout)
    }

    pub fn verify<G: Git>(
        &self,
        git: &G,
        baseline: Baseline<'_>,
    ) -> Result<Checkout, Error<G::Error>> {
        if let Baseline::Commit(oid) = baseline {
            verify_exact_commit(git, &self.source, oid)?;
        }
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
        Ok(Checkout {
            path: self.path.clone(),
            branch: self.branch.clone(),
            head: observed.head,
            git_dir: registration.git_dir.clone(),
            common_dir: self.common.clone(),
            dirty: !observed.tracked_changes.is_empty()
                || !observed.untracked.is_empty()
                || !observed.conflicts.is_empty(),
            conflicts: observed.conflicts,
        })
    }
}
