//! Worktree lifecycle, layered recovery and portable handoff.
//! All destination paths and preservation refs are chosen by the caller.
use crate::native::{Access, Failure, Repository, Result, argument, relative};
use crate::valid_oid;
use Access::{Network, Read, Write};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

mod checkpoint;
mod content;
mod handoff;
mod restore;
mod worktree;
pub(crate) use checkpoint::private_ref as check_private_ref;
pub use checkpoint::*;
pub use content::*;
pub use handoff::*;
pub use restore::*;
pub use worktree::*;

fn invalid(s: impl Into<String>) -> Failure {
    Failure::Invalid(s.into())
}

fn ensure(condition: bool, message: &str) -> Result<()> {
    if !condition {
        return Err(invalid(message));
    }
    Ok(())
}

fn path_str(p: &Path) -> Result<&str> {
    p.to_str().ok_or_else(|| invalid("non-UTF-8 Git path"))
}

fn records(bytes: &[u8]) -> Result<Vec<&str>> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let bytes = bytes
        .strip_suffix(&[0])
        .ok_or_else(|| invalid("truncated NUL records"))?;
    Ok(std::str::from_utf8(bytes)?.split('\0').collect())
}

fn absent(p: &Path) -> Result<bool> {
    Ok(crate::entry(p)?.is_none())
}

fn bounded(root: &Path, name: &str) -> Result<PathBuf> {
    relative(name)?;
    let path = root.join(name);
    let mut parent = root.to_owned();
    for segment in Path::new(name)
        .parent()
        .ok_or_else(|| invalid("missing parent"))?
        .components()
    {
        parent.push(segment);
        if let Some(meta) = crate::entry(&parent)? {
            ensure(meta.is_dir(), "non-directory or symlink in path")?;
        }
    }
    Ok(path)
}

fn exact(oid: &str) -> Result<()> {
    ensure(valid_oid(oid), "expected exact object id")
}

impl Repository {
    fn recovery_ref(&self, name: &str) -> Result<Option<String>> {
        ensure(
            name.starts_with("refs/"),
            "expected fully qualified reference",
        )?;
        self.run(Read, &["check-ref-format", name], None)?;
        crate::branch_head(&self.runner(), self.root(), name).map_err(|e| invalid(e.to_string()))
    }

    fn recovery_cas(&self, name: &str, old: Option<&str>, new: Option<&str>) -> Result<()> {
        ensure(
            self.recovery_ref(name)?.as_deref() == old,
            "reference moved",
        )?;
        crate::plumbing::compare_exchange(
            &crate::plumbing::Bound(self),
            self.root(),
            crate::plumbing::Reference::Direct,
            name,
            old,
            new,
        )?;
        ensure(
            self.recovery_ref(name)?.as_deref() == new,
            "reference postcondition unknown",
        )
    }

    fn recovery_branch(&self, name: &str) -> Result<String> {
        argument(name)?;
        let full = format!("refs/heads/{name}");
        self.run(Read, &["check-ref-format", &full], None)?;
        Ok(full)
    }

    fn recovery_ancestor(&self, old: &str, new: &str) -> Result<bool> {
        self.exact_ancestor(old, new)
    }
}
