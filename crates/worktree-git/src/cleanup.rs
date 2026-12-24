use super::*;

pub use native_filesystem::DirectoryIdentity;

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

/// Ephemeral authorization for one removal pass. Never persisted as a receipt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Removal {
    pub receipt: Receipt,
    pub checkout_head: String,
    pub operation: GitWorktreeOperation,
}

impl Removal {
    fn capture<E>(receipt: &Receipt, admin: &Path, settled: bool) -> Result<Self, Error<E>> {
        let checkout_head = registration::read_state::<E>(&admin.join("HEAD"))?
            .trim_end_matches(['\r', '\n'])
            .to_owned();
        let operation = observe_operation_at(admin)?;
        let reference = format!("refs/heads/{}", receipt.branch);
        let attached = checkout_head == format!("ref: {reference}");
        let authorized = match &operation {
            GitWorktreeOperation::Rebase {
                branch,
                original_head,
                ..
            } => {
                !settled
                    && branch == &reference
                    && Some(original_head) == receipt.head.as_ref()
                    && (attached || valid_oid(&checkout_head))
            }
            GitWorktreeOperation::None => attached,
            _ => !settled && attached,
        };
        if !authorized {
            return Err(Error::WorkspaceIdentityMismatch(
                "checkout state no longer matches cleanup authorization".into(),
            ));
        }
        Ok(Self {
            receipt: receipt.clone(),
            checkout_head,
            operation,
        })
    }
}

pub trait Cleanup: Git {
    fn remove_contents(&self, removal: &Removal) -> Result<(), Self::Error>;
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
    workspace: Option<DirectoryIdentity>,
    admin: Option<DirectoryIdentity>,
    head: Option<String>,
}

impl State {
    fn receipt<E>(&self, target: &Target) -> Result<Receipt, Error<E>> {
        Ok(Receipt {
            path: target.path.clone(),
            common_dir: target.common.clone(),
            branch: target.branch.clone(),
            head: self.head.clone(),
            workspace: self.workspace,
            registration: self.admin,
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
        let workspace = match entry(&self.path)? {
            None => None,
            Some(meta) if meta.is_dir() && !native_filesystem::is_link(&meta) => {
                Some(DirectoryIdentity::read(&self.path)?)
            }
            Some(_) => return Err(Error::ManagedPathOutsideRoot(self.path.clone())),
        };
        let admin = registration
            .as_ref()
            .map(|private| DirectoryIdentity::read(&private.git_dir))
            .transpose()?;
        let state = State {
            registration,
            workspace,
            admin,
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
        if state.workspace.is_some() {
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
            || state.workspace.is_none()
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
        if state.workspace.is_none() || state.registration.is_none() {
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
        let removal = state
            .registration
            .as_ref()
            .filter(|_| state.workspace.is_some())
            .map(|private| Removal::capture(&snapshot, &private.git_dir, basis.settled()))
            .transpose()?;
        if let Some(identity) = state.workspace {
            if DirectoryIdentity::read(&self.path)? != identity {
                return Err(Error::WorkspaceIdentityMismatch(
                    "workspace changed before deletion".into(),
                ));
            }
            if let Some(authorization) = &removal {
                git.remove_contents(authorization).map_err(Error::Command)?;
            } else {
                fs::remove_dir(&self.path)?;
            }
        }
        git.stage(Stage::GitFinalization).map_err(Error::Command)?;
        if state.registration.is_some() {
            let after = self.state(git, Some(basis))?;
            if let (Some(original), Some(current)) = (&removal, &after.registration)
                && Removal::capture(&snapshot, &current.git_dir, basis.settled())? != *original
            {
                return Err(Error::WorkspaceIdentityMismatch(
                    "checkout state changed during deletion".into(),
                ));
            }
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
                &["worktree", "remove", "--force", &self.path_arg()?],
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
        self.verify_removed(git)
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
