//! Native branch transitions inside the caller's existing write boundary.
use crate::{GitWorktreeOperation, valid_oid};
use std::{path::Path, process::Output};

pub fn ancestor<E>(
    old: &str,
    new: &str,
    run: impl FnOnce(&[&str]) -> Result<Output, E>,
    failed: impl FnOnce(Output) -> E,
) -> Result<bool, E> {
    let out = run(&["merge-base", "--is-ancestor", old, new])?;
    match out.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(failed(out)),
    }
}

pub fn destination_matches(destination: &str, short: Option<&str>) -> bool {
    short.is_some_and(|b| {
        destination == "HEAD" || destination == b || destination == format!("refs/heads/{b}")
    })
}

pub struct FastForward<'a> {
    pub branch: Option<&'a str>,
    pub target: &'a str,
}

impl FastForward<'_> {
    /// Protected refreshes forbid autostash and ignored-file overwrite.
    /// Interactive merges must continue to honor the repository's defaults.
    pub fn run<T, E>(
        &self,
        protect: bool,
        invalid: impl FnOnce() -> E,
        dispatch: impl FnOnce(&[&str]) -> Result<T, E>,
    ) -> Result<T, E> {
        if !valid_oid(self.target) {
            return Err(invalid());
        }
        if protect {
            dispatch(&[
                "merge",
                "--ff-only",
                "--no-autostash",
                "--no-overwrite-ignore",
                self.target,
            ])
        } else {
            dispatch(&["merge", "--ff-only", self.target])
        }
    }

    /// An already-ahead merge is valid only for a caller that proved it
    /// independently. Exact publication always requires the requested head.
    pub fn landed(&self, branch: Option<&str>, head: Option<&str>) -> bool {
        self.branch == branch && head == Some(self.target)
    }
}

#[derive(Clone, Copy)]
pub enum Rebase<'a> {
    Start {
        onto: &'a str,
        from: Option<&'a str>,
        autostash: bool,
    },
    Continue,
    Abort,
    Skip,
    Quit,
}

impl Rebase<'_> {
    pub fn run<T, E>(
        self,
        invalid: impl FnOnce() -> E,
        dispatch: impl FnOnce(&[&str]) -> Result<T, E>,
    ) -> Result<T, E> {
        let mut args = vec!["rebase"];
        match self {
            Self::Start {
                onto,
                from,
                autostash,
            } => {
                if !valid_oid(onto) || from.is_some_and(|s| !valid_oid(s)) {
                    return Err(invalid());
                }
                if autostash {
                    args.push("--autostash")
                }
                if let Some(base) = from {
                    args.extend(["--onto", onto, base])
                } else {
                    args.push(onto)
                }
            }
            Self::Continue => args.push("--continue"),
            Self::Abort => args.push("--abort"),
            Self::Skip => args.push("--skip"),
            Self::Quit => args.push("--quit"),
        }
        dispatch(&args)
    }
}

pub fn paused_at(
    operation: &GitWorktreeOperation,
    short: &str,
    original: Option<&str>,
    target: &str,
) -> bool {
    matches!(operation,GitWorktreeOperation::Rebase{branch,original_head,onto}
        if (branch==short||branch==&format!("refs/heads/{short}")) && Some(original_head.as_str())==original && onto==target)
}

pub const AUTOSTASH: [&str; 2] = ["rebase-merge/autostash", "rebase-apply/autostash"];
pub fn has_autostash(dir: &Path) -> std::io::Result<bool> {
    for file in AUTOSTASH {
        if crate::entry(&dir.join(file))?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// A managed start may distinguish an actual conflict from a generic Git
/// failure. Inspect only on exit 1 and keep both errors if observation fails.
pub fn start_rebase<E, T>(
    onto: &str,
    invalid: impl FnOnce() -> E,
    run: impl FnOnce(&[&str]) -> Result<Output, E>,
    failed: impl FnOnce(Output) -> E,
    inspect: impl FnOnce() -> Result<(GitWorktreeOperation, Vec<T>), E>,
    conflict: impl FnOnce(E, Vec<T>) -> E,
    handling: impl FnOnce(E, E) -> E,
) -> Result<(), E> {
    let out = Rebase::Start {
        onto,
        from: None,
        autostash: false,
    }
    .run(invalid, run)?;
    if out.status.success() {
        return Ok(());
    }
    let code = out.status.code();
    let primary = failed(out);
    if code == Some(1) {
        match inspect() {
            Err(error) => return Err(handling(primary, error)),
            Ok((operation, paths)) if rebase_conflict(code, &operation, !paths.is_empty()) => {
                return Err(conflict(primary, paths));
            }
            _ => (),
        }
    }
    Err(primary)
}

/// Exit 1 alone cannot prove a conflict. Require unresolved paths and
/// the actual sequencer operation from a fresh observation.
fn rebase_conflict(code: Option<i32>, operation: &GitWorktreeOperation, unresolved: bool) -> bool {
    code == Some(1) && unresolved && matches!(operation, GitWorktreeOperation::Rebase { .. })
}

pub fn rebase_landed<E>(
    operation: &GitWorktreeOperation,
    head: Option<&str>,
    target: Option<&str>,
    contains: impl FnOnce(&str, &str) -> Result<bool, E>,
) -> Result<bool, E> {
    if *operation != GitWorktreeOperation::None {
        return Ok(false);
    }
    match (target, head) {
        (Some(target), Some(head)) => contains(target, head),
        (None, None) => Ok(true),
        _ => Ok(false),
    }
}
