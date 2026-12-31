use super::*;
use std::{
    collections::BTreeSet,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Untracked,
    Ignored,
    Conflict,
    Tracked,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub state: State,
    pub index: char,
    pub worktree: char,
    pub original: Option<String>,
    pub similarity: Option<u8>,
    pub submodule: Option<SubmoduleState>,
    /// Head and index, or stages 1, 2, 3 for unmerged paths.
    pub objects: Vec<Option<String>>,
    pub modes: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmoduleState {
    pub moved: bool,
    pub modified: bool,
    pub untracked: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct WorkStatus {
    pub head: Option<String>,
    pub branch: Option<String>,
    pub upstream: Option<String>,
    pub ahead_behind: Option<(usize, usize)>,
    pub stash_count: usize,
    pub changes: BTreeMap<String, Change>,
    pub staged: usize,
    pub unstaged: usize,
    pub conflicts: usize,
    pub untracked: usize,
    pub omitted: usize,
}
impl WorkStatus {
    /// Nested repositories have their own status and authorization.
    pub fn clean(&self, include_untracked: bool) -> bool {
        self.staged == 0
            && self.unstaged == 0
            && self.conflicts == 0
            && (!include_untracked || self.untracked == 0)
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct StatusQuery<'a> {
    pub paths: &'a [&'a str],
    pub tracked_only: bool,
    pub ignored: bool,
    pub limit: Option<usize>,
}
impl Repository {
    /// Limits the presentation, retaining totals and prioritizing tracked records.
    pub fn inspect_status(&self, q: StatusQuery<'_>) -> Result<WorkStatus> {
        let mut args = vec![
            "status",
            "--porcelain=v2",
            "--branch",
            "--ahead-behind",
            "--show-stash",
            "-z",
            "--renames",
            "--ignore-submodules=dirty",
        ];
        args.push(if q.tracked_only && !q.ignored {
            "--untracked-files=no"
        } else {
            "--untracked-files=all"
        });
        if q.ignored {
            args.push("--ignored=matching");
        }
        path_args(&mut args, q.paths)?;
        let bytes = self.run(Access::Read, &args, None)?;
        let mut rows = records(&bytes)?;
        let mut view = WorkStatus::default();
        let mut saw_head = false;
        while let Some(row) = rows.next() {
            let (kind, rest) = row.split_once(' ').ok_or_else(invalid)?;
            if kind == "#" {
                let (key, v) = rest.split_once(' ').ok_or_else(invalid)?;
                match key {
                    "branch.oid" => {
                        saw_head = true;
                        if v != "(initial)" {
                            view.head = Some(oid(v)?.into());
                        }
                    }
                    "branch.head" if v != "(detached)" => view.branch = Some(v.into()),
                    "branch.upstream" => view.upstream = Some(v.into()),
                    "branch.ab" => {
                        if let Some((a, b)) = v.strip_prefix('+').and_then(|s| s.split_once(" -")) {
                            view.ahead_behind = Some((number(a)?, number(b)?));
                        }
                    }
                    "stash" => view.stash_count = number(v)?,
                    _ => (),
                }
                continue;
            }
            let mut change = Change {
                state: State::Tracked,
                index: '.',
                worktree: '.',
                original: None,
                similarity: None,
                submodule: None,
                objects: vec![],
                modes: vec![],
            };
            let path = match kind {
                "?" if q.tracked_only => continue,
                "?" => {
                    view.untracked += 1;
                    change.state = State::Untracked;
                    rest
                }
                "!" => {
                    change.state = State::Ignored;
                    rest
                }
                "1" | "2" | "u" => {
                    let stages = if kind == "u" { 3 } else { 2 };
                    let count = 4 + 2 * stages + usize::from(kind == "2");
                    let f: Vec<_> = rest.splitn(count, ' ').collect();
                    if f.len() != count || f[0].len() != 2 || !f[0].is_ascii() {
                        return Err(invalid());
                    }
                    change.index = f[0].as_bytes()[0] as char;
                    change.worktree = f[0].as_bytes()[1] as char;
                    if kind == "u" {
                        view.conflicts += 1;
                        change.state = State::Conflict;
                    } else {
                        view.staged += usize::from(change.index != '.');
                        view.unstaged += usize::from(change.worktree != '.');
                    }
                    if let [b'S', c, m, u] = f[1].as_bytes() {
                        change.submodule = Some(SubmoduleState {
                            moved: *c == b'C',
                            modified: *m == b'M',
                            untracked: *u == b'U',
                        });
                    }
                    change.modes = f[2..3 + stages].iter().map(|v| v.to_string()).collect();
                    for &v in &f[3 + stages..3 + 2 * stages] {
                        change.objects.push(if v.bytes().all(|b| b == b'0') {
                            None
                        } else {
                            Some(oid(v)?.into())
                        });
                    }
                    if kind == "2" {
                        change.original = Some(rows.next().ok_or_else(invalid)?.into());
                        change.similarity =
                            Some(number(f[count - 2].get(1..).ok_or_else(invalid)?)?);
                    }
                    f[count - 1]
                }
                _ => return Err(invalid()),
            };
            if path.is_empty() {
                return Err(invalid());
            }
            if matches!(change.state, State::Untracked | State::Ignored)
                && view.changes.contains_key(path)
            {
                // A staged deletion may have been recreated on disk.
                if let Some(c) = view.changes.get_mut(path) {
                    c.worktree = if kind == "?" { '?' } else { '!' };
                }
            } else if view.changes.len() >= q.limit.unwrap_or(usize::MAX) {
                view.omitted += 1;
            } else {
                view.changes.insert(path.into(), change);
            }
        }
        if !saw_head {
            return Err(invalid());
        }
        Ok(view)
    }
}

#[derive(Debug)]
pub struct StatusUpdate {
    pub snapshot: WorkStatus,
    pub changed: Vec<String>,
    pub removed: Vec<String>,
    pub token: String,
}
#[derive(Default)]
pub struct StatusFeed {
    paused: bool,
    roots: BTreeSet<PathBuf>,
    parked: BTreeSet<PathBuf>,
    active: Option<PathBuf>,
    snapshots: BTreeMap<PathBuf, (WorkStatus, BTreeMap<String, String>, String)>,
}
impl StatusFeed {
    pub fn pause(&mut self) {
        self.paused = true;
    }
    pub fn resume(&mut self) {
        self.paused = false;
    }
    /// Registration does not read the repository. Parked roots still own their
    /// paths, including when an initial status read has failed.
    pub fn register(&mut self, repo: &Repository, parked: bool) {
        self.roots.insert(repo.root().to_owned());
        if parked {
            self.parked.insert(repo.root().to_owned());
            if self.active.as_deref() == Some(repo.root()) {
                self.active = None;
            }
        } else {
            self.parked.remove(repo.root());
        }
    }
    pub fn activate(&mut self, path: &Path) -> Option<&Path> {
        let root = self.owner(path)?.0.to_owned();
        self.parked.remove(&root);
        self.active = Some(root);
        self.active.as_deref()
    }
    pub fn active(&self) -> Option<&Path> {
        self.active.as_deref()
    }
    pub fn remove(&mut self, root: &Path) -> Option<WorkStatus> {
        if self.active.as_deref() == Some(root) {
            self.active = None;
        }
        self.roots.remove(root);
        self.parked.remove(root);
        self.snapshots.remove(root).map(|v| v.0)
    }
    pub fn snapshot(&self, root: &Path) -> Option<&WorkStatus> {
        self.snapshots.get(root).map(|v| &v.0)
    }
    /// Use the deepest registered repository. Callers supply physical paths.
    pub fn owner<'a>(&self, path: &'a Path) -> Option<(&Path, &'a Path)> {
        if path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return None;
        }
        self.roots
            .iter()
            .filter_map(|root| {
                path.strip_prefix(root)
                    .ok()
                    .map(|tail| (root.as_path(), tail))
            })
            .max_by_key(|(root, _)| root.components().count())
    }
    pub fn poll(
        &mut self,
        repos: &[&Repository],
    ) -> BTreeMap<PathBuf, Result<Option<StatusUpdate>>> {
        repos
            .iter()
            .map(|r| (r.root().to_owned(), self.refresh(r)))
            .collect()
    }
    /// One repository's failure leaves its previous snapshot available for retry.
    pub fn refresh(&mut self, repo: &Repository) -> Result<Option<StatusUpdate>> {
        self.roots.insert(repo.root().to_owned());
        if self.paused || self.parked.contains(repo.root()) {
            return Ok(None);
        }
        let generation = repo.generation();
        let snapshot = repo.inspect_status(StatusQuery::default())?;
        let mut stamps = BTreeMap::new();
        for path in snapshot.changes.keys() {
            let p = location(repo.root(), path.trim_end_matches('/'))?;
            let stamp = match fs::symlink_metadata(p) {
                Ok(m) => format!("{} {:?}", m.len(), m.modified().ok()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(e) => return Err(e.into()),
            };
            stamps.insert(path.clone(), stamp);
        }
        let refs = repo.run(
            Access::Read,
            &[
                "for-each-ref",
                "--format=%(refname)%00%(objectname)%00%(upstream)",
            ],
            None,
        )?;
        let registrations = repo.run(
            Access::Read,
            &["worktree", "list", "--porcelain", "-z"],
            None,
        )?;
        if generation != repo.generation() {
            return Err(invalid());
        }
        let token = digest(
            format!(
                "{generation} {snapshot:?} {stamps:?} {} {}",
                digest(&refs),
                digest(&registrations)
            )
            .as_bytes(),
        );
        let old = self.snapshots.get(repo.root());
        if old.is_some_and(|v| v.2 == token) {
            return Ok(None);
        }
        let changed = snapshot
            .changes
            .iter()
            .filter_map(|(p, c)| {
                if old.is_some_and(|v| v.0.changes.get(p) == Some(c) && v.1.get(p) == stamps.get(p))
                {
                    None
                } else {
                    Some(p.clone())
                }
            })
            .collect();
        let removed = old
            .into_iter()
            .flat_map(|v| v.0.changes.keys())
            .filter(|p| !snapshot.changes.contains_key(*p))
            .cloned()
            .collect();
        self.snapshots.insert(
            repo.root().to_owned(),
            (snapshot.clone(), stamps, token.clone()),
        );
        Ok(Some(StatusUpdate {
            snapshot,
            changed,
            removed,
            token,
        }))
    }
    /// Synchronous polling for embedding in the caller's scheduler. Dropped roots
    /// are returned before polling. Native cancellation controls in-flight reads.
    pub fn watch(
        &mut self,
        repos: &[&Repository],
        interval: Duration,
        cancel: &AtomicBool,
        mut publish: impl FnMut(&Path, Result<Option<StatusUpdate>>),
    ) {
        let roots: BTreeSet<_> = repos.iter().map(|r| r.root().to_owned()).collect();
        for p in self.roots.difference(&roots).cloned().collect::<Vec<_>>() {
            self.remove(&p);
            publish(&p, Ok(None));
        }
        self.roots = roots;
        while !self.paused && !cancel.load(Ordering::Acquire) {
            for r in repos {
                if cancel.load(Ordering::Acquire) {
                    return;
                }
                let result = self.refresh(r);
                if !matches!(result, Ok(None)) && !cancel.load(Ordering::Acquire) {
                    publish(r.root(), result);
                }
            }
            let start = std::time::Instant::now();
            while let Some(left) = interval.checked_sub(start.elapsed()) {
                if cancel.load(Ordering::Acquire) {
                    return;
                }
                std::thread::sleep(left.min(Duration::from_millis(50)));
            }
        }
    }
}
