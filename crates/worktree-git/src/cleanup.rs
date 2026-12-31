use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectoryIdentity {
    pub device: u64,
    pub inode: u64,
}

impl DirectoryIdentity {
    /// Both the checkout and its registration must be identifiable before
    /// starting work that will require a release receipt.
    pub fn require() -> std::io::Result<()> {
        if cfg!(unix) {
            Ok(())
        } else {
            Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "workspace directory identity is unsupported",
            ))
        }
    }
    #[cfg(unix)]
    pub(crate) fn read(metadata: &fs::Metadata) -> std::io::Result<Self> {
        use std::os::unix::fs::MetadataExt;
        Ok(Self {
            device: metadata.dev(),
            inode: metadata.ino(),
        })
    }
    #[cfg(not(unix))]
    pub(crate) fn read(_: &fs::Metadata) -> std::io::Result<Self> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "workspace directory identity is unsupported",
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Receipt {
    pub path: PathBuf,
    pub common_dir: PathBuf,
    pub branch: String,
    pub head: Option<String>,
    pub workspace: Option<DirectoryIdentity>,
    pub registration: Option<DirectoryIdentity>,
}

#[derive(Debug, Clone, Copy)]
pub enum Stage {
    GitFinalization,
    Verification,
    Complete,
}

pub trait Cleanup: Git {
    fn remove_contents(&self, path: &Path, metadata: &fs::Metadata) -> Result<(), Self::Error>;
    fn stage(&self, _stage: Stage) -> Result<(), Self::Error> {
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub enum Basis<'a> {
    Exact(Option<&'a str>),
    Pinned(&'a Receipt),
    Owned(&'a Receipt),
}

impl<'a> Basis<'a> {
    fn head(self) -> Option<&'a str> {
        match self {
            Self::Exact(head) => head,
            Self::Pinned(r) | Self::Owned(r) => r.head.as_deref(),
        }
    }
    fn settled(self) -> bool {
        !matches!(self, Self::Owned(_))
    }
}

struct State {
    registration: Option<Registration>,
    metadata: Option<fs::Metadata>,
    head: Option<String>,
}

impl State {
    fn receipt<E>(&self, target: &Target) -> Result<Receipt, Error<E>> {
        let workspace = self
            .metadata
            .as_ref()
            .map(DirectoryIdentity::read)
            .transpose()?;
        let registration = if let Some(private) = &self.registration {
            let metadata = fs::symlink_metadata(&private.git_dir)?;
            if !metadata.is_dir() {
                return Err(Error::WorktreeCollision(private.git_dir.clone()));
            }
            Some(DirectoryIdentity::read(&metadata)?)
        } else {
            None
        };
        Ok(Receipt {
            path: target.path.clone(),
            common_dir: target.common.clone(),
            branch: target.branch.clone(),
            head: self.head.clone(),
            workspace,
            registration,
        })
    }
}

impl Target {
    fn state<G: Git>(&self, git: &G, basis: Option<Basis<'_>>) -> Result<State, Error<G::Error>> {
        self.check_root(git)?;
        let settled = basis.is_some_and(Basis::settled);
        let Inspection {
            registration,
            listed_head: listed,
        } = self.inspect(git, settled)?;
        let head = branch_head(git, &self.source, &self.reference())?;
        if let Some(basis) = basis {
            let expected = basis.head();
            if expected.is_some_and(|oid| !valid_oid(oid))
                || head.is_some() && head.as_deref() != expected
                || settled
                    && registration.is_some()
                    && (listed.as_deref() != expected || head.as_deref() != expected)
            {
                return Err(Error::WorkspaceIdentityMismatch(
                    "workspace registration or branch differs from the original cleanup basis"
                        .into(),
                ));
            }
        }
        let metadata = entry(&self.path)?;
        let state = State {
            registration,
            metadata,
            head,
        };
        if let Some(Basis::Pinned(original) | Basis::Owned(original)) = basis {
            let current = state.receipt(self)?;
            if current.path != original.path
                || current.common_dir != original.common_dir
                || current.branch != original.branch
                || current.workspace.is_some() && current.workspace != original.workspace
                || current.registration.is_some() && current.registration != original.registration
            {
                return Err(Error::WorkspaceIdentityMismatch(
                    "workspace resource identity differs from its original cleanup receipt".into(),
                ));
            }
        }
        if let Some(metadata) = &state.metadata {
            if !metadata.is_dir() {
                return Err(Error::ManagedPathOutsideRoot(self.path.clone()));
            }
            if let Some(private) = &state.registration {
                if settled {
                    self.verify_material(git, private, state.head.as_deref())?;
                } else {
                    self.verify_backlink(private)?;
                }
            } else if !matches!(basis, Some(Basis::Exact(_)))
                || fs::read_dir(&self.path)?.next().transpose()?.is_some()
            {
                return Err(Error::WorktreeCollision(self.path.clone()));
            }
        }
        Ok(state)
    }

    pub fn receipt<G: Git>(
        &self,
        git: &G,
        checkout: &Checkout,
    ) -> Result<Receipt, Error<G::Error>> {
        let state = self.state(git, Some(Basis::Exact(checkout.head.as_deref())))?;
        if checkout.path != self.path
            || checkout.common_dir != self.common
            || checkout.branch != self.branch
            || state.metadata.is_none()
            || state.registration.as_ref().map(|r| &r.git_dir) != Some(&checkout.git_dir)
        {
            return Err(Error::WorkspaceIdentityMismatch(
                "checkout does not match target".into(),
            ));
        }
        state.receipt(self)
    }

    pub fn reopen<G: Git>(
        &self,
        git: &G,
        commit: &str,
        receipt: &Receipt,
    ) -> Result<(), Error<G::Error>> {
        if receipt.head.as_deref() != Some(commit) {
            return Err(Error::WorkspaceIdentityMismatch(
                "requested commit differs from original allocation".into(),
            ));
        }
        verify_exact_commit(git, &self.source, commit)?;
        let state = self.state(git, Some(Basis::Pinned(receipt)))?;
        if state.metadata.is_none() || state.registration.is_none() {
            return Err(Error::WorkspaceIdentityMismatch(
                "original checkout is missing".into(),
            ));
        }
        Ok(())
    }

    pub fn owned_receipt<G: Git>(
        &self,
        git: &G,
        check_owner: impl FnOnce(&Registration) -> Result<(), G::Error>,
    ) -> Result<Receipt, Error<G::Error>> {
        let mut state = self.state(git, None)?;
        if let Some(registration) = &state.registration {
            check_owner(registration).map_err(Error::Command)?;
        } else {
            state.head = None;
        }
        state.receipt(self)
    }

    pub fn check_release<G: Git>(&self, git: &G, basis: Basis<'_>) -> Result<(), Error<G::Error>> {
        self.state(git, Some(basis))?;
        Ok(())
    }

    pub fn release<G: Cleanup>(
        &self,
        git: &G,
        basis: Basis<'_>,
        authorize: impl FnOnce() -> Result<(), G::Error>,
    ) -> Result<(), Error<G::Error>> {
        authorize().map_err(Error::Command)?;
        let state = self.state(git, Some(basis))?;
        let snapshot = state.receipt(self)?;
        if let Some(metadata) = &state.metadata {
            if state.registration.is_none() {
                fs::remove_dir(&self.path)?;
            } else {
                git.remove_contents(&self.path, metadata)
                    .map_err(Error::Command)?;
            }
        }
        git.stage(Stage::GitFinalization).map_err(Error::Command)?;
        if state.registration.is_some() {
            let after = self.state(git, Some(basis))?;
            if after.registration != state.registration || after.receipt(self)? != snapshot {
                return Err(Error::WorkspaceIdentityMismatch(
                    "workspace registration changed after file deletion".into(),
                ));
            }
        }
        self.finalize(
            git,
            state.registration.as_ref(),
            basis.head(),
            basis.settled(),
            || git.stage(Stage::Verification),
        )?;
        git.stage(Stage::Complete).map_err(Error::Command)
    }

    pub(crate) fn finalize<G: Git>(
        &self,
        git: &G,
        registration: Option<&Registration>,
        head: Option<&str>,
        settled: bool,
        verifying: impl FnOnce() -> Result<(), G::Error>,
    ) -> Result<(), Error<G::Error>> {
        if registration.is_some() {
            if entry(&self.path)?.is_some() {
                for child in fs::read_dir(&self.path)? {
                    if child?.file_name() != ".git" {
                        return Err(Error::WorkspaceIdentityMismatch(
                            "workspace gained content before Git finalization".into(),
                        ));
                    }
                }
            }
            git.run(
                &self.source,
                &["worktree", "remove", "--force", self.path_arg()?],
            )
            .map_err(Error::Command)?;
        }
        if entry(&self.path)?.is_some() || self.inspect(git, settled)?.registration.is_some() {
            return Err(Error::WorkspaceIdentityMismatch(
                "workspace registration remains after removal; retry its original owner".into(),
            ));
        }
        let reference = self.reference();
        if let Some(current) = branch_head(git, &self.source, &reference)? {
            if Some(current.as_str()) != head {
                return Err(Error::WorkspaceIdentityMismatch(
                    "remaining workspace ref ownership is unconfirmed; retaining the ref".into(),
                ));
            }
            git.run(
                &self.source,
                &["update-ref", "--no-deref", "-d", &reference, &current],
            )
            .map_err(Error::Command)?;
        }
        verifying().map_err(Error::Command)?;
        self.verify_removed(git)?;
        let marker = self.allocation_record();
        if entry(&marker)?.is_some() {
            fs::remove_file(marker)?;
        }
        Ok(())
    }

    pub fn verify_removed<G: Git>(&self, git: &G) -> Result<(), Error<G::Error>> {
        self.check_root(git)?;
        if entry(&self.path)?.is_some()
            || self.inspect(git, true)?.registration.is_some()
            || branch_head(git, &self.source, &self.reference())?.is_some()
        {
            return Err(Error::ReadFailed(
                "workspace cleanup is incomplete; retry the same owner and commit".into(),
            ));
        }
        Ok(())
    }
}
