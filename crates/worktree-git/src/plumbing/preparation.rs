use super::*;
use crate::{DirectoryIdentity, Error, Git, Registration, branch_head};
use std::{fs, path::PathBuf};

#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PreparationOwner {
    path: PathBuf,
    directory: DirectoryIdentity,
    registration: Registration,
}

/// Each failed probe stays unknown, even when a different probe found no residue.
#[derive(Debug, thiserror::Error)]
#[error(
    "Inspect commit preparation {path:?} ({reference}), directory {present:?}, registration {registered:?}, branch {head:?}"
)]
pub struct PreparationObservation {
    pub path: PathBuf,
    pub reference: String,
    pub present: Option<bool>,
    pub registered: Option<bool>,
    pub head: Option<Option<String>>,
}

pub struct Preparation<'a> {
    pub source: &'a Path,
    pub checkout: &'a Path,
    pub branch: &'a str,
    pub parent: Option<&'a str>,
    pub tree: &'a str,
}

impl Preparation<'_> {
    pub fn inspect<G: Git>(&self, git: &G) -> PreparationObservation {
        let reference = format!("refs/heads/{}", self.branch);
        let head = branch_head(git, self.source, &reference).ok();
        let registered = crate::query::registered(git, self.source, self.checkout)
            .ok()
            .map(|r| r.is_some());
        let present = crate::entry(self.checkout)
            .ok()
            .map(|entry| entry.is_some());
        PreparationObservation {
            path: self.checkout.into(),
            reference,
            present,
            registered,
            head,
        }
    }

    fn binding<G: Git>(
        &self,
        git: &G,
    ) -> Result<(PreparationOwner, Option<String>), Error<G::Error>> {
        let mismatch =
            || Error::WorkspaceIdentityMismatch("commit preparation changed ownership".into());
        let metadata = fs::symlink_metadata(self.checkout)?;
        if !metadata.is_dir() || self.checkout.canonicalize()? != self.checkout {
            return Err(mismatch());
        }
        let directory = DirectoryIdentity::read(&metadata)?;
        let common = crate::git_path(git, self.source, "--git-common-dir")?;
        let inspection = crate::inspect_registration(
            git,
            self.source,
            &common,
            self.checkout,
            self.branch,
            true,
        )?;
        let registration = inspection.registration.ok_or_else(mismatch)?;
        if registration.identity.is_none()
            || crate::git_path(git, self.checkout, "--git-common-dir")? != common
            || crate::git_path(git, self.checkout, "--absolute-git-dir")? != registration.git_dir
            || !fs::symlink_metadata(self.checkout.join(".git"))?.is_file()
        {
            return Err(mismatch());
        }
        let head = branch_head(git, self.source, &format!("refs/heads/{}", self.branch))?;
        if head != inspection.listed_head
            || DirectoryIdentity::read(&fs::symlink_metadata(self.checkout)?)? != directory
            || Some(DirectoryIdentity::read(&fs::symlink_metadata(
                &registration.git_dir,
            )?)?)
                != registration.identity
        {
            return Err(mismatch());
        }
        Ok((
            PreparationOwner {
                path: self.checkout.into(),
                directory,
                registration,
            },
            head,
        ))
    }

    pub fn require_owner<G: Git>(
        &self,
        git: &G,
        owner: &PreparationOwner,
        expected: Option<&str>,
    ) -> Result<(), Error<G::Error>> {
        let (current, head) = self.binding(git)?;
        if current != *owner || head.as_deref() != expected {
            return Err(Error::WorkspaceIdentityMismatch(
                "commit preparation changed before dispatch".into(),
            ));
        }
        Ok(())
    }

    /// Call inspect on any failure, including a lost response. Never clean up
    /// an unconfirmed add or reuse a checkout without its original binding.
    pub fn prepare<X: Executor, G: Git<Error = X::Error>>(
        &self,
        git: &X,
        reader: &G,
        check_files: impl FnOnce() -> Result<(), X::Error>,
    ) -> Result<PreparationOwner, Error<X::Error>> {
        DirectoryIdentity::require()?;
        let path = self
            .checkout
            .to_str()
            .filter(|_| self.checkout.is_absolute())
            .ok_or_else(|| Error::ReadFailed("invalid checkout path".into()))?;
        if !valid_oid(self.tree)
            || self.parent.is_some_and(|p| !valid_oid(p))
            || self.branch.starts_with('-')
            || crate::entry(self.checkout)?.is_some()
        {
            return Err(Error::ReadFailed("invalid checkout basis".into()));
        }
        if let Some(parent) = self.parent {
            git.checked(
                self.source,
                &[
                    "worktree",
                    "add",
                    "--no-checkout",
                    "-b",
                    self.branch,
                    path,
                    parent,
                ],
                None,
            )
            .map_err(Error::Command)?;
        } else {
            git.checked(
                self.source,
                &["worktree", "add", "--orphan", "-b", self.branch, path],
                None,
            )
            .map_err(Error::Command)?;
        }

        let (owner, head) = self.binding(reader)?;
        if head.as_deref() != self.parent {
            return Err(Error::WorkspaceIdentityMismatch(
                "checkout parent changed".into(),
            ));
        }
        git.checked(
            self.checkout,
            &["read-tree", "--reset", "-u", self.tree],
            None,
        )
        .map_err(Error::Command)?;
        check_files().map_err(Error::Command)?;
        if write_tree(git, self.checkout).map_err(Error::Command)? != self.tree {
            return Err(Error::ReadFailed(
                "prepared index differs from requested tree".into(),
            ));
        }
        self.require_owner(reader, &owner, self.parent)?;
        Ok(owner)
    }

    /// An older intent may still be inspected, but is never a removal permit.
    pub fn result<G: Git>(
        &self,
        git: &G,
        owner: Option<&PreparationOwner>,
    ) -> Result<String, Error<G::Error>> {
        let (current, head) = self.binding(git)?;
        if owner.is_some_and(|expected| expected != &current) {
            return Err(Error::WorkspaceIdentityMismatch(
                "commit preparation replaced".into(),
            ));
        }
        head.filter(|id| Some(id.as_str()) != self.parent)
            .ok_or_else(|| {
                Error::ReadFailed(
                    "native commit outcome unknown, inspect preparation before retrying".into(),
                )
            })
    }
    pub fn verify<X: Executor>(
        &self,
        git: &X,
        id: &str,
        message: &str,
        signers: &Signers,
        changed: impl Fn(&str) -> X::Error,
    ) -> Result<(), X::Error> {
        if !valid_oid(id) || Some(id) == self.parent {
            return Err(changed(
                "native commit outcome unknown, inspect preparation before retrying",
            ));
        }
        let raw = raw_commit(git, self.source, id)?;
        let object =
            CommitObject::parse(&raw).ok_or_else(|| X::invalid("missing commit header"))?;
        if !object.matches(self.tree, self.parent.as_slice(), message) {
            return Err(X::invalid(
                "native commit differs from its exact tree, parent or message",
            ));
        }
        if !object.signed_as(signers) {
            return Err(changed(
                "prepared commit identity or signature differs from the expected identity",
            ));
        }
        Ok(())
    }

    pub fn release<X: Executor, G: Git<Error = X::Error>>(
        &self,
        git: &X,
        reader: &G,
        owner: &PreparationOwner,
        id: &str,
    ) -> Result<(), Error<X::Error>> {
        if !valid_oid(id) || Some(id) == self.parent {
            return Err(Error::ReadFailed("invalid preparation result".into()));
        }
        self.require_owner(reader, owner, Some(id))?;
        if git
            .checked(self.checkout, &["ls-files", "--others", "-z"], None)
            .map_err(Error::Command)?
            .is_empty()
        {
            let path = self
                .checkout
                .to_str()
                .ok_or_else(|| Error::ReadFailed("invalid checkout path".into()))?;
            self.require_owner(reader, owner, Some(id))?;
            git.checked(self.source, &["worktree", "remove", path], None)
                .map_err(Error::Command)?;
            compare_exchange(
                git,
                self.source,
                Reference::Direct,
                &format!("refs/heads/{}", self.branch),
                Some(id),
                None,
            )
            .map_err(Error::Command)?;
        }
        Ok(())
    }
}
