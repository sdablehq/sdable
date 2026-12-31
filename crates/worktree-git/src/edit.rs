//! Changes are serialized by the common Git directory, not by branch name.
use crate::{
    GitWorktreeOperation,
    inspect::{StatusQuery, WorkStatus},
    native::*,
    refs::{BranchState, exact},
};
use Access::{Read, Write};
use sha2::{Digest, Sha256};
use std::fs;
mod commit;
mod discard;
mod sequence;
pub use discard::DiscardStaged;
pub use sequence::{RebaseRun, SequenceOutcome, rebase_run};

#[derive(Debug)]
pub struct Effect {
    pub before: BranchState,
    pub after: BranchState,
    pub operation: OperationState,
    pub status: WorkStatus,
    /// A failed native action may still have changed the checkout.
    pub command: Result<()>,
    pub sequence: Option<SequenceOutcome>,
}
impl Effect {
    pub fn completed(&self) -> bool {
        self.command.is_ok()
            && self.sequence != Some(SequenceOutcome::AutostashConflict)
            && self.operation.kind == GitWorktreeOperation::None
            && self.status.conflicts == 0
    }
}
#[derive(Clone, Copy)]
pub enum Stage {
    All,
    Tracked,
    Paths,
    Unstage,
}
#[derive(Clone, Copy)]
pub enum Restore<'a> {
    Index,
    Commit(&'a str),
    Unstage,
    HeadBoth,
    Clean { ignored: bool },
}
#[derive(Clone, Copy)]
pub enum Reset {
    Soft,
    Mixed,
    Hard,
    Keep,
}
#[derive(Clone, Copy)]
pub enum Patch {
    Worktree,
    Stage,
    Unstage,
}
#[derive(Clone, Copy)]
pub enum Selection<'a> {
    Index,
    All,
    Only(&'a [&'a str]),
}
pub struct Commit<'a> {
    pub message: &'a str,
    pub selection: Selection<'a>,
    pub amend: bool,
    pub signoff: bool,
    pub allow_empty: bool,
    pub no_verify: bool,
    pub author: Option<&'a str>,
}
impl<'a> Commit<'a> {
    pub fn staged(message: &'a str) -> Self {
        Self {
            message,
            selection: Selection::Index,
            amend: false,
            signoff: false,
            allow_empty: false,
            no_verify: false,
            author: None,
        }
    }
}
#[derive(Debug)]
pub struct MessageContext {
    pub template: Option<Vec<u8>>,
    pub merge: Option<Vec<u8>>,
    pub prepared: Option<Vec<u8>>,
    pub staged_patch: Vec<u8>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationState {
    pub kind: GitWorktreeOperation,
    pub token: String,
    pub autostash: Option<String>,
}
#[derive(Clone, Copy)]
pub enum Resume {
    Continue,
    Abort,
    Skip,
}
#[derive(Clone, Copy)]
pub enum Action<'a> {
    Pick(&'a str),
    Revert(&'a str),
    Merge(&'a str),
    FastForward(&'a str),
    Rebase {
        onto: &'a str,
        from: Option<&'a str>,
        autostash: bool,
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StashEntry {
    pub index: usize,
    pub oid: String,
    pub timestamp: i64,
    pub message: String,
}
pub enum Save<'a> {
    All,
    Tracked,
    Staged,
    Paths(&'a [&'a str]),
}
pub enum UseStash {
    Apply,
    Pop,
    Drop,
}
#[derive(Debug)]
pub struct Conflict {
    pub range: std::ops::Range<usize>,
    pub ours: Vec<u8>,
    pub theirs: Vec<u8>,
}
pub enum Choice {
    Ours,
    Theirs,
    Both,
}
impl Conflict {
    pub fn select(&self, choice: Choice) -> Vec<u8> {
        match choice {
            Choice::Ours => self.ours.clone(),
            Choice::Theirs => self.theirs.clone(),
            Choice::Both => [self.ours.as_slice(), self.theirs.as_slice()].concat(),
        }
    }
}

/// Byte ranges are suitable for editing an unsaved buffer, including diff3 markers.
pub fn conflicts(bytes: &[u8], width: usize) -> Result<Vec<Conflict>> {
    if width == 0 {
        return Err(invalid("empty marker"));
    }
    let mut pos = 0;
    let mut start = None;
    let mut end_ours = None;
    let mut theirs = None;
    let mut result = Vec::new();
    for line in bytes.split_inclusive(|b| *b == b'\n') {
        let mark = |c| {
            line.len() >= width
                && line[..width].iter().all(|&b| b == c)
                && line.get(width).is_none_or(u8::is_ascii_whitespace)
        };
        let next = pos + line.len();
        if mark(b'<') {
            if start.is_some() {
                return Err(invalid("overlapping conflict markers"));
            }
            start = Some((pos, next));
        } else if start.is_some() && mark(b'|') {
            end_ours = Some(pos);
        } else if start.is_some() && mark(b'=') {
            end_ours.get_or_insert(pos);
            theirs = Some(next);
        } else if mark(b'>')
            && let Some((first, content)) = start.take()
        {
            let middle = end_ours
                .take()
                .ok_or_else(|| invalid("missing separator"))?;
            let last = theirs
                .take()
                .ok_or_else(|| invalid("missing second side"))?;
            result.push(Conflict {
                range: first..next,
                ours: bytes[content..middle].to_vec(),
                theirs: bytes[last..pos].to_vec(),
            });
        }
        pos = next;
    }
    if start.is_some() {
        return Err(invalid("unterminated conflict"));
    }
    Ok(result)
}
fn path_input(paths: &[&str]) -> Result<Vec<u8>> {
    if paths.is_empty() {
        return Err(invalid("empty selection"));
    }
    let mut bytes = Vec::new();
    for p in paths {
        relative(p)?;
        bytes.extend_from_slice(p.as_bytes());
        bytes.push(0);
    }
    Ok(bytes)
}
impl Repository {
    pub(crate) fn effects(&self, before: BranchState, command: Result<()>) -> Result<Effect> {
        let read = || {
            Ok((
                self.branch_state()?,
                self.operation_state()?,
                self.inspect_status(StatusQuery::default())?,
            ))
        };
        match read() {
            Ok((after, operation, status)) => Ok(Effect {
                before,
                after,
                operation,
                status,
                command,
                sequence: None,
            }),
            Err(e) => Err(Failure::Partial {
                stage: "postcondition unknown".into(),
                cause: Box::new(command.err().unwrap_or(e)),
                head: self.head().ok().flatten(),
            }),
        }
    }
    fn change(&self, args: &[&str], input: Option<&[u8]>) -> Result<Effect> {
        let before = self.branch_state()?;
        self.effects(before, self.run(Write, args, input).map(drop))
    }
    pub fn stage(&self, mode: Stage, paths: &[&str]) -> Result<Effect> {
        let _g = self.lock()?;
        match mode {
            Stage::All | Stage::Tracked => {
                if !paths.is_empty() {
                    return Err(invalid("whole-tree action with path selection"));
                }
                if matches!(mode, Stage::All) {
                    crate::query::stage_all_except(None, &[], |args, data| {
                        self.change(args, data.as_deref())
                    })
                    .map_err(crate::query::native_error)
                } else {
                    self.change(&["add", "-u"], None)
                }
            }
            Stage::Paths | Stage::Unstage => {
                let data = path_input(paths)?;
                let args = if matches!(mode, Stage::Paths) {
                    vec!["add"]
                } else {
                    vec!["reset", "-q"]
                };
                self.path_change(args, &data)
            }
        }
    }
    fn path_change(&self, mut args: Vec<&str>, input: &[u8]) -> Result<Effect> {
        args.extend(["--pathspec-from-file=-", "--pathspec-file-nul"]);
        self.change(&args, Some(input))
    }
    pub fn apply_patch(&self, patch: &[u8], mode: Patch, strip: Option<u16>) -> Result<Effect> {
        let _g = self.lock()?;
        let mut a = vec!["apply"];
        let prefix = strip.map(|n| format!("-p{n}"));
        if let Some(p) = &prefix {
            a.push(p);
        }
        match mode {
            Patch::Worktree => (),
            Patch::Stage => a.push("--cached"),
            Patch::Unstage => a.extend(["--cached", "--reverse"]),
        }
        a.push("-");
        self.change(&a, Some(patch))
    }
    pub fn set_index(&self, path: &str, bytes: Option<&[u8]>, executable: bool) -> Result<Effect> {
        relative(path)?;
        let _g = self.lock()?;
        if let Some(data) = bytes {
            let id = String::from_utf8(self.run(
                Write,
                &["hash-object", "-w", "--stdin", "--path", path],
                Some(data),
            )?)?;
            exact(id.trim())?;
            self.change(
                &[
                    "update-index",
                    "--add",
                    "--cacheinfo",
                    if executable { "100755" } else { "100644" },
                    id.trim(),
                    path,
                ],
                None,
            )
        } else {
            self.change(&["update-index", "--force-remove", "--", path], None)
        }
    }
    pub fn restore_paths(
        &self,
        kind: Restore<'_>,
        paths: &[&str],
        recursive: bool,
    ) -> Result<Effect> {
        let data = path_input(paths)?;
        let _g = self.lock()?;
        let mut args = vec![
            "restore",
            if recursive {
                "--recurse-submodules"
            } else {
                "--no-recurse-submodules"
            },
        ];
        let source;
        match kind {
            Restore::Index => args.push("--worktree"),
            Restore::Commit(rev) => {
                source = self.resolve(rev)?;
                args.extend(["--source", &source, "--staged", "--worktree"]);
            }
            Restore::Unstage => return self.path_change(vec!["reset", "-q"], &data),
            Restore::HeadBoth => args.extend(["--source=HEAD", "--staged", "--worktree"]),
            Restore::Clean { ignored } => {
                let mut clean = vec!["clean", if ignored { "-fdx" } else { "-fd" }, "--"];
                clean.extend(paths);
                return self.change(&clean, None);
            }
        }
        self.path_change(args, &data)
    }
    pub fn reset_to(&self, expected: &BranchState, target: &str, mode: Reset) -> Result<Effect> {
        let _g = self.lock()?;
        let oid = self.resolve(target)?;
        self.require_state(expected)?;
        let flag = match mode {
            Reset::Soft => "--soft",
            Reset::Mixed => "--mixed",
            Reset::Hard => "--hard",
            Reset::Keep => "--keep",
        };
        let mut result = self.change(&["reset", flag, &oid, "--"], None)?;
        if result.command.is_ok() && result.after.head.as_ref() != Some(&oid) {
            result.command = Err(invalid("reset target changed"))
        }
        Ok(result)
    }
    pub fn message_context(&self) -> Result<MessageContext> {
        let template = self.output(
            Read,
            &["config", "--path", "--get", "commit.template"],
            None,
        )?;
        let template = match template.status.code() {
            Some(0) => {
                let path = self
                    .root()
                    .join(String::from_utf8(template.stdout)?.trim_end_matches('\n'))
                    .canonicalize()?;
                if !path.starts_with(self.root()) {
                    self.require(Write)?;
                }
                Some(fs::read(path)?)
            }
            Some(1) => None,
            _ => return Err(Failure::exit("config", template)),
        };
        let read = |name: &str| -> Result<Option<Vec<u8>>> {
            let path = self.git_dir().join(name);
            if !path.try_exists()? {
                return Ok(None);
            }
            Ok(Some(fs::read(path)?))
        };
        Ok(MessageContext {
            template,
            merge: read("MERGE_MSG")?,
            prepared: read("SQUASH_MSG")?,
            staged_patch: self.run(Read, &["diff", "--cached", "--"], None)?,
        })
    }
    pub fn commit(&self, expected: &BranchState, options: &Commit<'_>) -> Result<Effect> {
        let _g = self.lock()?;
        self.require_state(expected)?;
        if self.operation_state()?.kind == GitWorktreeOperation::ApplyPatch {
            return Err(invalid("git am in progress"));
        }
        let command =
            crate::plumbing::commit_index(options, None, |args, input| match options.selection {
                Selection::Index => self
                    .require_state(expected)
                    .and_then(|_| self.run(Write, &args, Some(input)).map(drop)),
                selection => self.commit_private(expected, selection, args, input),
            });
        let mut result = self.effects(expected.clone(), command)?;
        if result.command.is_ok() {
            result.command = (|| {
                let new = result
                    .after
                    .head
                    .as_ref()
                    .ok_or_else(|| invalid("no commit after write"))?;
                if result.after.branch != expected.branch {
                    return Err(invalid("branch changed during commit"));
                }
                if !options.amend {
                    let bytes = crate::plumbing::raw_commit(
                        &crate::plumbing::Bound(self),
                        self.root(),
                        new,
                    )?;
                    let object = crate::plumbing::CommitObject::parse(&bytes)
                        .ok_or_else(|| invalid("invalid native commit"))?;
                    // An ordinary native merge commit can have additional parents.
                    if object.parents.first().copied() != expected.head.as_deref() {
                        return Err(invalid("commit parent changed"));
                    }
                }
                Ok(())
            })();
        }
        Ok(result)
    }
    pub fn hook(&self, event: &str, arguments: &[&str]) -> Result<Effect> {
        let _g = self.lock()?;
        argument(event)?;
        let mut a = vec!["hook", "run", "--ignore-missing", event, "--"];
        a.extend(arguments);
        self.change(&a, None)
    }

    pub fn stashes(&self) -> Result<Vec<StashEntry>> {
        let bytes = self.run(Read, &["stash", "list", "--format=%H%x00%ct%x00%gs"], None)?;
        std::str::from_utf8(&bytes)?
            .lines()
            .enumerate()
            .map(|(index, line)| {
                let mut parts = line.splitn(3, '\0');
                let oid = parts.next().unwrap_or_default();
                exact(oid)?;
                let timestamp = parts
                    .next()
                    .and_then(|d| d.parse().ok())
                    .ok_or_else(|| invalid("invalid stash date"))?;
                Ok(StashEntry {
                    index,
                    oid: oid.into(),
                    timestamp,
                    message: parts.next().ok_or_else(|| invalid("invalid stash"))?.into(),
                })
            })
            .collect()
    }
    pub fn save_stash(&self, what: Save<'_>, message: Option<&str>) -> Result<Effect> {
        let _g = self.lock()?;
        let mut args = vec!["stash", "push"];
        if let Some(m) = message {
            args.extend(["-m", m]);
        }
        match what {
            Save::All => args.push("--include-untracked"),
            Save::Staged => args.push("--staged"),
            Save::Tracked => (),
            Save::Paths(paths) => {
                path_input(paths)?;
                args.extend(["--include-untracked", "--"]);
                args.extend(paths);
            }
        }
        self.change(&args, None)
    }
    pub fn use_stash(&self, entry: &StashEntry, action: UseStash) -> Result<Effect> {
        let _g = self.lock()?;
        if self.stashes()?.get(entry.index) != Some(entry) {
            return Err(invalid("stash changed"));
        }
        let verb = match action {
            UseStash::Apply => "apply",
            UseStash::Pop => "pop",
            UseStash::Drop => "drop",
        };
        self.change(
            &["stash", verb, &format!("stash@{{{}}}", entry.index)],
            None,
        )
    }

    pub fn resolve_path(&self, state: &OperationState, path: &str, delete: bool) -> Result<Effect> {
        let _g = self.lock()?;
        relative(path)?;
        if &self.operation_state()? != state
            || !self
                .index_entries(&[path])?
                .iter()
                .any(|e| e.stage != 0 && e.path == path)
        {
            return Err(invalid("conflict changed"));
        }
        if delete {
            return self.change(&["rm", "-f", "--", path], None);
        }
        self.check_markers(path)?;
        if &self.operation_state()? != state {
            return Err(invalid("conflict changed"));
        }
        self.change(&["add", "--", path], None)
    }
    pub fn start(&self, expected: &BranchState, action: Action<'_>) -> Result<Effect> {
        let _g = self.lock()?;
        self.start_locked(expected, action)
    }
    pub(crate) fn start_locked(
        &self,
        expected: &BranchState,
        action: Action<'_>,
    ) -> Result<Effect> {
        if self.operation_state()?.kind != GitWorktreeOperation::None {
            return Err(invalid("unfinished operation"));
        }
        self.require_state(expected)?;
        match action {
            Action::Merge(r) => {
                self.sequence_change(&["merge", "--no-edit", &self.resolve(r)?], None, None)
            }
            Action::FastForward(r) => {
                let target = self.resolve(r)?;
                let plan = crate::transition::FastForward {
                    branch: expected.branch.as_deref(),
                    target: &target,
                };
                self.require_state(expected)?;
                let mut effect = plan.run(
                    false,
                    || invalid("invalid target"),
                    |args| self.change(args, None),
                )?;
                if effect.command.is_ok()
                    && !plan.landed(effect.after.branch.as_deref(), effect.after.head.as_deref())
                {
                    // An already-ahead branch can legitimately remain unchanged.
                    effect.command = match expected.head.as_deref() {
                        Some(old) if effect.after == *expected => {
                            self.exact_ancestor(&target, old).and_then(|ahead| {
                                if ahead {
                                    Ok(())
                                } else {
                                    Err(invalid("unexpected fast-forward result"))
                                }
                            })
                        }
                        _ => Err(invalid("checkout changed during merge")),
                    };
                }
                Ok(effect)
            }
            Action::Pick(r) | Action::Revert(r) => {
                exact(r)?;
                let oid = self.resolve(r)?;
                let parents = self.text(Read, &["show", "--format=%P", "-s", &oid, "--"])?;
                if parents.split_whitespace().count() > 1 {
                    return Err(invalid("merge requires explicit mainline"));
                }
                if let Ok(boundary) = fs::read_to_string(self.common().join("shallow"))
                    && boundary.lines().any(|id| id == oid)
                {
                    return Err(invalid("shallow history boundary"));
                }
                let verb = if matches!(action, Action::Pick(_)) {
                    "cherry-pick"
                } else {
                    "revert"
                };
                self.sequence_change(&[verb, "--no-edit", &oid], None, Some(&oid))
            }
            Action::Rebase {
                onto,
                from,
                autostash,
            } => {
                let target = self.resolve(onto)?;
                let base = from.map(|r| self.resolve(r)).transpose()?;
                let plan = crate::transition::Rebase::Start {
                    onto: &target,
                    from: base.as_deref(),
                    autostash,
                };
                self.require_state(expected)?;
                let mut effect = plan.run(
                    || invalid("invalid rebase basis"),
                    |args| self.sequence_change(args, None, None),
                )?;
                if effect.completed() {
                    effect.command = crate::transition::rebase_landed(
                        &effect.operation.kind,
                        effect.after.head.as_deref(),
                        Some(&target),
                        |old, new| self.exact_ancestor(old, new),
                    )
                    .and_then(|contains| {
                        if contains && effect.after.branch == expected.branch {
                            Ok(())
                        } else {
                            Err(invalid("unexpected rebase result"))
                        }
                    });
                }
                Ok(effect)
            }
        }
    }
    pub fn resume(&self, expected: &OperationState, action: Resume) -> Result<Effect> {
        let _g = self.lock()?;
        if &self.operation_state()? != expected {
            return Err(invalid("operation changed"));
        }
        let op = match expected.kind {
            GitWorktreeOperation::Merge => "merge",
            GitWorktreeOperation::CherryPick => "cherry-pick",
            GitWorktreeOperation::Revert => "revert",
            GitWorktreeOperation::Rebase { .. } => {
                use crate::transition::Rebase;
                let step = match action {
                    Resume::Continue => Rebase::Continue,
                    Resume::Abort => Rebase::Abort,
                    Resume::Skip => Rebase::Skip,
                };
                return step.run(
                    || invalid("invalid rebase step"),
                    |args| self.sequence_change(args, Some(expected), None),
                );
            }
            GitWorktreeOperation::ApplyPatch => "am",
            _ => return Err(invalid("no resumable operation")),
        };
        let opt = match action {
            Resume::Continue => "--continue",
            Resume::Abort => "--abort",
            Resume::Skip => "--skip",
        };
        self.sequence_change(&[op, opt], Some(expected), None)
    }
}

impl Repository {
    pub fn merge_preview(&self, left: &str, right: &str) -> Result<crate::objects::MergePreview> {
        let _g = self.lock()?;
        let a = self.resolve(left)?;
        let b = self.resolve(right)?;
        crate::objects::merge_tree(&a, &b, |args| self.output(Write, args, None)).map_err(|e| {
            match e {
                crate::Error::Command(c) => c,
                _ => Failure::Invalid(e.to_string()),
            }
        })
    }
}
