//! Plumbing for a caller that already owns the repository write lease.
//! These operations never spawn, lock or retry independently of that caller.
use crate::{Access, Failure, Repository, valid_oid};
use std::{path::Path, process::Output};
mod commit;
pub use commit::*;
mod preparation;
pub use preparation::*;

pub trait Executor {
    type Error;
    fn execute(
        &self,
        path: &Path,
        args: &[&str],
        index: Option<&Path>,
        input: Option<&[u8]>,
    ) -> Result<Output, Self::Error>;
    fn failed(verb: &str, output: Output) -> Self::Error;
    fn invalid(reason: &str) -> Self::Error;

    fn checked(
        &self,
        path: &Path,
        args: &[&str],
        input: Option<&[u8]>,
    ) -> Result<Vec<u8>, Self::Error> {
        let out = self.execute(path, args, None, input)?;
        if !out.status.success() {
            return Err(Self::failed(args[0], out));
        }
        Ok(out.stdout)
    }
}

// Kept private so a Repository grant never exposes an arbitrary command runner.
pub(crate) struct Bound<'a>(pub(crate) &'a Repository);
impl Executor for Bound<'_> {
    type Error = Failure;
    fn execute(
        &self,
        path: &Path,
        args: &[&str],
        index: Option<&Path>,
        input: Option<&[u8]>,
    ) -> Result<Output, Failure> {
        if path != self.0.root() {
            return Err(Self::invalid("unexpected working directory"));
        }
        match index {
            None => self.0.output(Access::Write, args, input),
            Some(i) => self.0.with_index(i).output(Access::Write, args, input),
        }
    }
    fn failed(verb: &str, out: Output) -> Failure {
        Failure::exit(verb, out)
    }
    fn invalid(reason: &str) -> Failure {
        Failure::Invalid(reason.into())
    }
}

fn oid<X: Executor>(bytes: &[u8]) -> Result<String, X::Error> {
    let value = std::str::from_utf8(bytes).unwrap_or_default().trim();
    if !valid_oid(value) {
        return Err(X::invalid("invalid Git object identity"));
    }
    Ok(value.into())
}

pub fn write_tree<X: Executor>(git: &X, path: &Path) -> Result<String, X::Error> {
    oid::<X>(&git.checked(path, &["write-tree"], None)?)
}

/// Recreate the logical index, deliberately omitting the live index's extensions.
pub fn snapshot_index<X: Executor>(
    git: &X,
    path: &Path,
    index: &Path,
    entries: &[u8],
    stage: impl FnOnce() -> Result<(), X::Error>,
) -> Result<String, X::Error> {
    if !index.is_absolute() {
        return Err(X::invalid("expected an absolute private index"));
    }
    let run = |args: &[&str], input: Option<&[u8]>| {
        let output = git.execute(path, args, Some(index), input)?;
        if !output.status.success() {
            return Err(X::failed(args[0], output));
        }
        Ok(output.stdout)
    };
    run(&["read-tree", "--empty"], None)?;
    run(&["update-index", "-z", "--index-info"], Some(entries))?;
    stage()?;
    oid::<X>(&run(&["write-tree"], None)?)
}

pub fn index_matches<X: Executor>(git: &X, path: &Path, tree: &str) -> Result<bool, X::Error> {
    let current = write_tree(git, path)?;
    let out = git.execute(path, &["diff", "--quiet", "--"], None, None)?;
    match out.status.code() {
        Some(0) => Ok(current == tree),
        Some(1) => Ok(false),
        _ => Err(X::failed("diff", out)),
    }
}

pub fn retain_blob<X: Executor>(
    git: &X,
    path: &Path,
    namespace: &str,
    bytes: &[u8],
) -> Result<String, X::Error> {
    if !namespace.starts_with("refs/") {
        return Err(X::invalid("invalid ref namespace"));
    }
    let id = oid::<X>(&git.checked(path, &["hash-object", "-w", "--stdin"], Some(bytes))?)?;
    let name = format!("{namespace}/{id}");
    git.checked(path, &["update-ref", "--no-deref", &name, &id], None)?;
    Ok(id)
}

#[derive(Clone, Copy)]
pub enum Reference {
    Direct,
    Dereference,
}

/// A missing old value means a create, never an unconditional overwrite.
/// Direct refs use --no-deref. A checkout update follows the native symref.
pub fn compare_exchange<X: Executor>(
    git: &X,
    path: &Path,
    mode: Reference,
    name: &str,
    old: Option<&str>,
    new: Option<&str>,
) -> Result<(), X::Error> {
    if !name.starts_with("refs/") || old.into_iter().chain(new).any(|v| !valid_oid(v)) {
        return Err(X::invalid(
            "expected a fully qualified ref and exact object ids",
        ));
    }
    let mut args = vec!["update-ref"];
    if matches!(mode, Reference::Direct) {
        args.push("--no-deref");
    }
    match (old, new) {
        (old, Some(id)) => args.extend([name, id, old.unwrap_or("")]),
        (Some(id), None) => args.extend(["-d", name, id]),
        (None, None) => return Ok(()),
    }
    git.checked(path, &args, None)?;
    Ok(())
}

/// The caller must revalidate the checkout contents between publication
/// and reset. A rejected check leaves the published ref visible for recovery.
pub fn install<X: Executor>(
    git: &X,
    path: &Path,
    name: &str,
    old: Option<&str>,
    id: &str,
    revalidate: impl FnOnce() -> Result<(), X::Error>,
) -> Result<(), X::Error> {
    compare_exchange(git, path, Reference::Dereference, name, old, Some(id))?;
    revalidate()?;
    git.checked(path, &["reset", "--hard", id], None)?;
    Ok(())
}

pub fn changed_since_base<X: Executor>(
    git: &X,
    path: &Path,
    left: &str,
    right: &str,
    prefix: &str,
) -> Result<Vec<std::path::PathBuf>, X::Error> {
    if !valid_oid(left) || !valid_oid(right) {
        return Err(X::invalid("expected exact comparison commits"));
    }
    let base = oid::<X>(&git.checked(path, &["merge-base", left, right], None)?)?;
    let out = git.checked(
        path,
        &["diff", "--name-only", "-z", &base, right, "--", prefix],
        None,
    )?;
    out.split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| {
            crate::objects::native_path::<X::Error>(p).map_err(|_| X::invalid("invalid Git path"))
        })
        .collect()
}
