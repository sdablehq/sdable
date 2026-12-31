use super::*;
use std::{ffi::OsStr, path::Path, time::UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SequenceOutcome {
    Completed,
    LandedWithWarning,
    /// A confirmed empty pick or revert was closed.
    Empty,
    /// A rebase still at this step needs an explicit decision.
    EmptyStep,
    Stopped,
    Conflicted,
    AutostashConflict,
    Failed,
    Unknown,
}

/// Opaque identity of a single native run. Material equality alone cannot
/// distinguish a replacement operation with the same head and target.
#[derive(Debug, PartialEq, Eq)]
pub struct RebaseRun(Vec<u8>);

pub fn rebase_run(dir: &Path) -> Result<Option<RebaseRun>> {
    let kind = crate::observe_operation_at::<Failure>(dir).map_err(crate::query::native_error)?;
    match kind {
        GitWorktreeOperation::None => Ok(None),
        GitWorktreeOperation::Rebase { .. } => Ok(Some(RebaseRun(run_identity(dir, &kind)?))),
        _ => Err(invalid("another operation is active")),
    }
}

fn run_identity(dir: &Path, kind: &GitWorktreeOperation) -> Result<Vec<u8>> {
    use GitWorktreeOperation::*;
    let candidates: &[&str] = match kind {
        Merge => &["MERGE_HEAD", "MERGE_AUTOSTASH"],
        CherryPick => &["CHERRY_PICK_HEAD", "sequencer/head"],
        Revert => &["REVERT_HEAD", "sequencer/head"],
        Rebase { .. } | ApplyPatch => &["rebase-merge", "rebase-apply"],
        Sequencer => &["sequencer/head"],
        Bisect => &["BISECT_START"],
        None => return Ok(vec![]),
    };
    for name in candidates {
        let path = dir.join(name);
        let Some(meta) = crate::entry(&path)? else {
            continue;
        };
        let directory = matches!(kind, Rebase { .. } | ApplyPatch);
        if (directory && !meta.is_dir()) || (!directory && !meta.is_file()) {
            return Err(invalid("invalid operation marker"));
        }
        let created = meta
            .created()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |s| s.as_nanos());
        let mut id = format!("{name}:{created}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            id.push_str(&format!(":{}:{}", meta.dev(), meta.ino()));
            // Steps add and remove files in a rebase directory. On filesystems
            // without birth times use the file written once at run creation.
            if !directory || created == 0 {
                let file = if directory {
                    fs::symlink_metadata(path.join("head-name"))?
                } else {
                    meta
                };
                if !file.is_file()
                    || (created == 0 && file.ctime_nsec() == 0 && file.mtime_nsec() == 0)
                {
                    return Err(invalid("operation identity unavailable"));
                }
                id.push_str(&format!(
                    ":{}:{}:{}:{}:{}",
                    file.ino(),
                    file.ctime(),
                    file.ctime_nsec(),
                    file.mtime(),
                    file.mtime_nsec()
                ));
            }
        }
        #[cfg(not(unix))]
        if created % 1_000_000_000 == 0 {
            return Err(invalid("operation creation time unavailable"));
        }
        return Ok(id.into_bytes());
    }
    Err(invalid("operation marker disappeared"))
}

fn marker(verb: &str) -> Option<&'static str> {
    match verb {
        "cherry-pick" => Some("CHERRY_PICK_HEAD"),
        "revert" => Some("REVERT_HEAD"),
        _ => None,
    }
}

impl Repository {
    pub fn operation_state(&self) -> Result<OperationState> {
        let mut kind = crate::observe_operation_at::<Failure>(self.git_dir())
            .map_err(|e| Failure::Invalid(e.to_string()))?;
        if kind == GitWorktreeOperation::Sequencer {
            let todo = self.git_dir().join("sequencer/todo");
            if todo.try_exists()? {
                kind = match fs::read_to_string(todo)?.split_whitespace().next() {
                    Some("pick" | "p") => GitWorktreeOperation::CherryPick,
                    Some("revert") => GitWorktreeOperation::Revert,
                    _ => GitWorktreeOperation::Sequencer,
                };
            }
        }
        let stamp = run_identity(self.git_dir(), &kind)?;
        let mut hash = Sha256::new();
        hash.update(format!(
            "{:?}:{kind:?}:{:?}",
            self.branch_state()?,
            self.git_dir()
        ));
        hash.update(&stamp);
        let mut autostash = None;
        let mut step = None;
        for name in [
            "MERGE_HEAD",
            "MERGE_AUTOSTASH",
            "CHERRY_PICK_HEAD",
            "REVERT_HEAD",
            "sequencer/head",
            "sequencer/todo",
            "rebase-merge/orig-head",
            "rebase-apply/orig-head",
            "rebase-merge/stopped-sha",
            "rebase-apply/next",
            "rebase-merge/msgnum",
            crate::transition::AUTOSTASH[0],
            crate::transition::AUTOSTASH[1],
        ] {
            let path = self.git_dir().join(name);
            let Some(meta) = crate::entry(&path)? else {
                continue;
            };
            if !meta.is_file() {
                return Err(invalid("expected a regular operation marker"));
            }
            let bytes = fs::read(path)?;
            hash.update(name);
            hash.update(Sha256::digest(&bytes));
            if name.to_ascii_lowercase().ends_with("autostash") {
                autostash = Some(std::str::from_utf8(&bytes)?.trim().to_string());
            }
            if name.ends_with("next") || name.ends_with("msgnum") {
                step = std::str::from_utf8(&bytes)?.trim().parse::<u64>().ok();
            }
        }
        if matches!(kind, GitWorktreeOperation::Rebase { .. }) && step.is_none() {
            return Err(invalid("rebase step unavailable"));
        }
        if stamp != run_identity(self.git_dir(), &kind)? {
            return Err(invalid("operation changed during observation"));
        }
        Ok(OperationState {
            kind,
            token: format!("{:x}", hash.finalize()),
            autostash,
        })
    }

    fn index_empty_at_head(&self) -> Result<bool> {
        if !self.run(Read, &["ls-files", "-u", "-z"], None)?.is_empty() {
            return Ok(false);
        }
        let out = self.output(
            Read,
            &[
                "diff-index",
                "--quiet",
                "--cached",
                "--ignore-submodules=none",
                "HEAD",
                "--",
            ],
            None,
        )?;
        match out.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(Failure::exit("diff-index", out)),
        }
    }

    fn empty_evidence(
        &self,
        op: &OperationState,
        before: &BranchState,
        target: Option<&str>,
    ) -> Result<bool> {
        let entries = || self.run(Read, &["ls-files", "--stage", "-z"], None);
        let initial = entries()?;
        if !self.index_empty_at_head()? {
            return Ok(false);
        }
        if let Some(id) = target {
            let changes = self.run(
                Read,
                &[
                    "diff-tree",
                    "--root",
                    "-r",
                    "-m",
                    "--no-commit-id",
                    "--name-only",
                    "--no-renames",
                    "--ignore-submodules=none",
                    "-z",
                    id,
                    "--",
                ],
                None,
            )?;
            let paths: Vec<_> = std::str::from_utf8(&changes)?
                .split_terminator('\0')
                .collect();
            for chunk in paths.chunks(128) {
                let mut args = vec![
                    "diff-files",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--quiet",
                    "--ignore-submodules=none",
                    "--",
                ];
                for path in chunk {
                    relative(path)?;
                    args.push(path);
                }
                if !self.output(Write, &args, None)?.status.success() {
                    return Ok(false);
                }
            }
        }
        Ok(entries()? == initial
            && self.branch_state()? == *before
            && self.operation_state()? == *op)
    }

    /// Called with the repository write guard held. Only an observed nonzero
    /// exit can enter empty-step recovery. Never retry on interruption.
    pub(super) fn sequence_change(
        &self,
        args: &[&str],
        expected: Option<&OperationState>,
        initial: Option<&str>,
    ) -> Result<Effect> {
        use SequenceOutcome::*;
        let verb = args[0];
        let continuing = args.get(1) == Some(&"--continue");
        let before = self.branch_state()?;
        let mut source = initial.map(str::to_owned);
        if continuing && let Some(name) = marker(verb) {
            if self.git_dir().join(name).try_exists()? {
                source = Some(self.resolve(name)?);
            } else {
                let safety = fs::read_to_string(self.git_dir().join("sequencer/abort-safety"))?;
                if before.head.as_deref() == Some(safety.trim()) {
                    return Err(invalid("the sequencer has not applied this step"));
                }
            }
        }
        let runner = self
            .with_env("GIT_EDITOR", OsStr::new(":"))
            .with_env("LC_ALL", OsStr::new("C"));
        if let Some(expected) = expected
            && self.operation_state()? != *expected
        {
            return Err(invalid("operation changed before dispatch"));
        }
        let out = match runner.output(Write, args, None) {
            Ok(out) => out,
            Err(e) => {
                let mut effect = self.effects(before, Err(e))?;
                effect.sequence = Some(Unknown);
                return Ok(effect);
            }
        };
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
        .to_ascii_lowercase();
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let stash_conflict = words.contains("applying autostash resulted in conflicts")
            || words
                .contains("local changes are stashed, however applying them resulted in conflicts")
            || words.contains("could not apply autostash");
        let empty = text.lines().any(|s| {
            [
                "nothing to commit",
                "nothing added to commit",
                "no changes added to commit",
            ]
            .iter()
            .any(|t| s.starts_with(t))
        }) || words.contains("the previous cherry-pick is now empty")
            || words.contains("no changes - did you forget to use 'git add'");
        let success = out.status.success();
        let known = out.status.code().is_some();
        let command = if success {
            Ok(())
        } else {
            Err(Failure::exit(verb, out))
        };
        let mut result = self.effects(before, command)?;
        let settled = result.operation.kind == GitWorktreeOperation::None;
        let same = result.before == result.after;
        let mut outcome = if !known {
            Unknown
        } else if settled && stash_conflict {
            AutostashConflict
        } else if result.status.conflicts > 0 {
            Conflicted
        } else if success && !settled {
            Stopped
        } else if success {
            Completed
        } else if marker(verb).is_some() && !same && settled {
            LandedWithWarning
        } else {
            Failed
        };
        if outcome == Failed && same && empty && result.status.staged == 0 {
            if verb == "rebase"
                && continuing
                && expected == Some(&result.operation)
                && self
                    .empty_evidence(&result.operation, &result.before, None)
                    .unwrap_or(false)
            {
                outcome = EmptyStep;
            } else if let Some(name) = marker(verb)
                && let Some(id) = source.as_deref()
            {
                let paused = result.operation.kind.name() == verb
                    && self.resolve(name).is_ok_and(|s| s == id);
                let no_marker = settled
                    && verb == "revert"
                    && initial.is_some()
                    && matches!(self.git_dir().join("sequencer").try_exists(), Ok(false));
                if (paused || no_marker)
                    && self
                        .empty_evidence(&result.operation, &result.before, Some(id))
                        .unwrap_or(false)
                {
                    if paused {
                        let skip = runner.run(Write, &[verb, "--skip"], None).map(drop);
                        result = self.effects(result.before, skip)?;
                        outcome = if result.command.is_ok()
                            && result.operation.kind == GitWorktreeOperation::None
                            && result.status.conflicts == 0
                        {
                            Empty
                        } else if result.status.conflicts > 0 {
                            Conflicted
                        } else if result.command.is_ok() {
                            Stopped
                        } else {
                            Failed
                        };
                    } else {
                        result.command = Ok(());
                        outcome = Empty;
                    }
                }
            }
        }
        result.sequence = Some(outcome);
        Ok(result)
    }
}
