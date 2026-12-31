//! Local proofs and guarded branch updates. Remote observations refer to the
//! last fetch, never to the current contents of a server.
use crate::{
    native::*,
    refs::{BranchState, RefEdit, exact},
};
use Access::{Read, Write};
use std::{fs, path::PathBuf};
mod proof;

#[derive(Debug, PartialEq, Eq)]
pub enum Integration {
    Ancestor,
    SameTree,
    CleanReplay,
    EquivalentPatches,
    Unproven,
}

#[derive(Debug)]
pub struct Backup {
    pub branch: String,
    pub backup: String,
    pub old: String,
    pub new: String,
}

impl Repository {
    pub fn counts(&self, left: &str, right: &str) -> Result<(u64, u64)> {
        let range = format!("{}...{}", self.resolve(left)?, self.resolve(right)?);
        let counts = self.text(Read, &["rev-list", "--left-right", "--count", &range, "--"])?;
        let mut numbers = counts.split_whitespace().map(|s| s.parse::<u64>());
        match (numbers.next(), numbers.next(), numbers.next()) {
            (Some(Ok(a)), Some(Ok(b)), None) => Ok((a, b)),
            _ => Err(invalid("invalid ahead/behind count")),
        }
    }
    pub fn merge_bases(&self, left: &str, right: &str) -> Result<Vec<String>> {
        let out = self.output(
            Read,
            &[
                "merge-base",
                "--all",
                &self.resolve(left)?,
                &self.resolve(right)?,
            ],
            None,
        )?;
        match out.status.code() {
            Some(1) => Ok(Vec::new()),
            Some(0) => std::str::from_utf8(&out.stdout)?
                .lines()
                .map(|s| {
                    exact(s)?;
                    Ok(s.into())
                })
                .collect(),
            _ => Err(Failure::exit("merge-base", out)),
        }
    }
    pub fn ancestor(&self, left: &str, right: &str) -> Result<bool> {
        self.exact_ancestor(&self.resolve(left)?, &self.resolve(right)?)
    }
    pub(crate) fn exact_ancestor(&self, old: &str, new: &str) -> Result<bool> {
        exact(old)?;
        exact(new)?;
        crate::transition::ancestor(
            old,
            new,
            |args| self.output(Read, args, None),
            |out| Failure::exit("merge-base", out),
        )
    }
    pub fn containing(&self, commit: &str, remote_only: bool) -> Result<Vec<String>> {
        let prefix = if remote_only {
            "refs/remotes/"
        } else {
            "refs/"
        };
        let s = self.text(
            Read,
            &[
                "for-each-ref",
                "--contains",
                &self.resolve(commit)?,
                "--format=%(refname)",
                prefix,
            ],
        )?;
        Ok(s.lines().map(str::to_owned).collect())
    }
    pub fn published(&self, head: &str, upstream: &str) -> Result<bool> {
        exact(head)?;
        self.check_tracking(upstream)?;
        if !self.containing(head, true)?.is_empty() {
            return Ok(true);
        }
        Ok(self
            .text(Read, &["log", "-g", "--format=%H", upstream, "--"])?
            .lines()
            .any(|s| s == head))
    }
    fn check_tracking(&self, upstream: &str) -> Result<()> {
        self.check_ref(upstream)?;
        if !upstream.starts_with("refs/remotes/") {
            return Err(invalid("remote tracking ref required"));
        }
        Ok(())
    }
    /// A content proof does not imply that the original commits are reachable.
    pub fn integration_proof(&self, source: &str, target: &str) -> Result<Integration> {
        let source = self.resolve(source)?;
        let target = self.resolve(target)?;
        if self.ancestor(&source, &target)? {
            return Ok(Integration::Ancestor);
        }
        let _guard = self.lock()?;
        self.prove_edits(&source, &target)
    }
    fn check_sync(&self, b: &Backup, remote: &str) -> Result<()> {
        self.check_tracking(remote)?;
        self.check_ref(&b.branch)?;
        self.check_ref(&b.backup)?;
        exact(&b.old)?;
        exact(&b.new)?;
        if !b.branch.starts_with("refs/heads/")
            || !b.backup.starts_with("refs/heads/")
            || self.direct_ref(&b.backup)?.is_some()
            || self.occupied(&b.backup)?
            || self.direct_ref(remote)?.as_ref() != Some(&b.new)
            || self.direct_ref(&b.branch)?.as_ref() != Some(&b.old)
            || self.text(Read, &["rev-parse", "--is-shallow-repository"])? != "false"
        {
            return Err(invalid(
                "unsafe backup, incomplete history or changed synchronization inputs",
            ));
        }
        Ok(())
    }
    pub fn synced(&self, b: &Backup) -> Result<bool> {
        Ok(self.direct_ref(&b.branch)?.as_ref() == Some(&b.new)
            && self.direct_ref(&b.backup)?.as_ref() == Some(&b.old))
    }
    pub fn sync_unoccupied(&self, b: &Backup, remote: &str) -> Result<()> {
        let _g = self.lock()?;
        self.check_sync(b, remote)?;
        if self.counts(&b.old, &b.new)?.0 == 0 {
            return Err(invalid("no local-only history to back up"));
        }
        self.transaction_inner(&[
            RefEdit::Verify(remote, &b.new),
            RefEdit::Create(&b.backup, &b.old),
            RefEdit::Update(&b.branch, &b.old, &b.new),
        ])
    }
    pub fn undo_sync(&self, b: &Backup) -> Result<()> {
        if !b.branch.starts_with("refs/heads/") || !b.backup.starts_with("refs/heads/") {
            return Err(invalid("branch names required"));
        }
        self.transaction(&[
            RefEdit::Update(&b.branch, &b.new, &b.old),
            RefEdit::Delete(&b.backup, &b.old),
        ])
    }

    /// Pass the exact upstream observation from before fetching, when available.
    /// Keep the old tip even for a fast-forward. A partial error requires inspection.
    pub fn refresh_checked_out(
        &self,
        b: &Backup,
        remote: &str,
        previous_upstream: Option<&str>,
    ) -> Result<BranchState> {
        let _g = self.lock()?;
        self.check_sync(b, remote)?;
        let state = BranchState {
            head: Some(b.old.clone()),
            branch: Some(b.branch.clone()),
        };
        self.require_state(&state)?;
        if !self
            .refs("", 0, usize::MAX, None)?
            .entries
            .iter()
            .any(|r| r.name == b.branch && r.upstream.as_deref() == Some(remote))
            || (!self.ancestor(&b.old, &b.new)?
                && previous_upstream != Some(&b.old)
                && !self.published(&b.old, remote)?)
        {
            return Err(invalid("unrelated upstream or unpublished local tip"));
        }
        let index = self.git_dir().join("index");
        let lock = self.git_dir().join("index.lock");
        fs::File::create_new(&lock)?;
        let mut lease = IndexLock(Some(lock.clone()));
        if !fs::symlink_metadata(&index)?.is_file() || !self.site_risks()?.sync_safe() {
            return Err(invalid("checkout is not clean"));
        }
        fs::copy(&index, &lock)?;
        self.require_state(&state)?;
        let staged = self.with_index(&lock);
        let result = (|| {
            staged.run(Write, &["read-tree", "-m", "-u", &b.old, &b.new], None)?;
            self.require_state(&state)?;
            let tx = format!(
                "start\nsymref-verify HEAD {}\nverify {remote} {}\ncreate {} {}\nupdate {} {} {}\nprepare\ncommit\n",
                b.branch, b.new, b.backup, b.old, b.branch, b.new, b.old
            );
            let command = self.run(
                Write,
                &["update-ref", "--no-deref", "--stdin"],
                Some(tx.as_bytes()),
            );
            if command.is_err()
                && self.branch_state()? == state
                && self.direct_ref(&b.backup)?.is_none()
            {
                staged.run(Write, &["read-tree", "-m", "-u", &b.new, &b.old], None)?;
                return command.map(|_| state.clone());
            }
            if !self.synced(b)? {
                return Err(invalid("branch synchronization outcome uncertain"));
            }
            fs::rename(&lock, &index)?;
            lease.0 = None;
            command?;
            let after = BranchState {
                head: Some(b.new.clone()),
                branch: Some(b.branch.clone()),
            };
            self.require_state(&after)?;
            if !self.site_risks()?.sync_safe() {
                return Err(invalid("unexpected changes after synchronization"));
            }
            Ok(after)
        })();
        result.map_err(|cause| Failure::Partial {
            stage: "checked out branch refresh".into(),
            cause: Box::new(cause),
            head: self.head().ok().flatten(),
        })
    }
}
struct IndexLock(Option<PathBuf>);
impl Drop for IndexLock {
    fn drop(&mut self) {
        if let Some(path) = &self.0 {
            let _ = fs::remove_file(path);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Maintenance {
    References,
    PackIndex,
    GeometricRepack,
}
#[derive(Clone, Copy, Debug)]
pub enum Outcome {
    Done,
    Deferred,
    Disabled,
}
impl Repository {
    pub fn maintain(&self, task: Maintenance) -> Result<Outcome> {
        if self.busy() || self.queued() != 0 {
            return Ok(Outcome::Deferred);
        }
        let _g = self.lock()?;
        let packs = self.common().join("objects/pack");
        for file in [
            self.git_dir().join("index.lock"),
            self.common().join("packed-refs.lock"),
            self.common().join("objects/maintenance.lock"),
            packs.join("multi-pack-index.lock"),
        ] {
            if file.try_exists()? {
                return Ok(Outcome::Deferred);
            }
        }
        let (key, args): (&str, &[&str]) = match task {
            Maintenance::References => (
                "maintenance.pack-refs.enabled",
                &["pack-refs", "--all", "--prune"],
            ),
            Maintenance::PackIndex => (
                "maintenance.incremental-repack.enabled",
                &["multi-pack-index", "write"],
            ),
            Maintenance::GeometricRepack => {
                if self.config("extensions.partialClone")?.is_some() {
                    return Ok(Outcome::Disabled);
                }
                for entry in fs::read_dir(packs)? {
                    if entry?
                        .path()
                        .extension()
                        .is_some_and(|ext| ext == "promisor")
                    {
                        return Ok(Outcome::Disabled);
                    }
                }
                (
                    "maintenance.incremental-repack.enabled",
                    &["repack", "--geometric=2", "-d", "--write-midx"],
                )
            }
        };
        if self.config(key)?.is_some()
            && self.text(Read, &["config", "--bool", "--get", key])? == "false"
        {
            return Ok(Outcome::Disabled);
        }
        if self.queued() != 0 {
            return Ok(Outcome::Deferred);
        }
        self.run(Write, args, None)?;
        Ok(Outcome::Done)
    }
}
