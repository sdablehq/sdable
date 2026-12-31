use super::*;
use std::{fs::File, io::Write as _};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreMode {
    Working,
    Index,
    Layered,
}

#[derive(Debug, Clone)]
pub struct RestoreSelection {
    pub mode: RestoreMode,
    pub paths: Vec<String>,
    pub remove_untracked: bool,
}

impl Default for RestoreSelection {
    fn default() -> Self {
        Self {
            mode: RestoreMode::Layered,
            paths: Vec::new(),
            remove_untracked: true,
        }
    }
}

#[derive(Debug, Default)]
pub struct RestoreReport {
    pub restored: Vec<PathBuf>,
    pub protected: Vec<PathBuf>,
    pub indexes: Vec<PathBuf>,
}

struct IndexLock {
    file: File,
    path: PathBuf,
    active: bool,
}

impl IndexLock {
    fn take(repo: &Repository) -> Result<Self> {
        let path = repo.git_dir().join("index.lock");
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        Ok(Self {
            file,
            path,
            active: true,
        })
    }
}

impl Drop for IndexLock {
    fn drop(&mut self) {
        if self.active {
            let _ = fs::remove_file(&self.path);
        }
    }
}

#[derive(PartialEq, Eq, Clone)]
struct Item {
    mode: String,
    oid: String,
}

struct Replacement {
    destination: PathBuf,
    material: Option<PathBuf>,
    backup: PathBuf,
    prior: Option<[u8; 32]>,
    desired: Option<[u8; 32]>,
    moved: bool,
    installed: bool,
}

fn raw_identity(path: &Path) -> Result<Option<[u8; 32]>> {
    use sha2::{Digest, Sha256};
    let Some(meta) = crate::entry(path)? else {
        return Ok(None);
    };
    let mut hash = Sha256::new();
    if meta.is_symlink() {
        hash.update(b"link");
        hash.update(fs::read_link(path)?.as_os_str().as_encoded_bytes());
    } else {
        ensure(meta.is_file(), "restore path is not a regular file")?;
        hash.update(b"file");
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            hash.update((meta.mode() & 0o100).to_le_bytes());
        }
        std::io::copy(&mut File::open(path)?, &mut hash)?;
    }
    Ok(Some(hash.finalize().into()))
}

struct RestorePlan {
    repo: Repository,
    lock: IndexLock,
    old_index: Option<Vec<u8>>,
    new_index: Option<Vec<u8>>,
    scratch: Option<tempfile::TempDir>,
    changes: Vec<Replacement>,
    head: Option<String>,
    // Hold the common-dir write permit through recursive execution.
    _permit: Option<Box<dyn std::any::Any>>,
}

impl RestorePlan {
    fn apply(&mut self) -> Result<()> {
        ensure(
            self.repo.head()? == self.head && read_index(&self.repo)? == self.old_index,
            "restore basis changed",
        )?;
        for entry in &mut self.changes {
            let relative_name = entry
                .destination
                .strip_prefix(self.repo.root())
                .map_err(|_| invalid("restore path escaped"))?;
            bounded(self.repo.root(), path_str(relative_name)?)?;
            ensure(
                raw_identity(&entry.destination)? == entry.prior,
                "worktree changed during restore",
            )?;
            if entry.prior.is_some() {
                fs::rename(&entry.destination, &entry.backup)?;
                entry.moved = true;
                ensure(
                    raw_identity(&entry.backup)? == entry.prior,
                    "worktree changed during backup",
                )?;
            }
            if let Some(source) = &entry.material {
                if let Some(dir) = entry.destination.parent() {
                    fs::create_dir_all(dir)?;
                }
                fs::hard_link(source, &entry.destination)?;
                entry.installed = true;
                ensure(
                    raw_identity(&entry.destination)? == entry.desired,
                    "restored file mismatch",
                )?;
            } else {
                ensure(
                    absent(&entry.destination)?,
                    "file was recreated during restore",
                )?;
            }
        }
        if let Some(bytes) = &self.new_index {
            self.lock.file.write_all(bytes)?;
            self.lock.file.sync_all()?;
            fs::rename(&self.lock.path, self.repo.git_dir().join("index"))?;
            self.lock.active = false;
            ensure(
                read_index(&self.repo)? == self.new_index,
                "index replacement uncertain",
            )?;
        }
        Ok(())
    }

    fn rollback(&mut self) -> Result<()> {
        if !self.lock.active {
            let mut guard = IndexLock::take(&self.repo)?;
            ensure(
                read_index(&self.repo)? == self.new_index,
                "index changed before rollback",
            )?;
            let path = self.repo.git_dir().join("index");
            if let Some(bytes) = &self.old_index {
                guard.file.write_all(bytes)?;
                fs::rename(&guard.path, path)?;
                guard.active = false;
            } else {
                fs::remove_file(path)?;
            }
        }
        for entry in self.changes.iter_mut().rev() {
            if entry.installed {
                ensure(
                    raw_identity(&entry.destination)? == entry.desired,
                    "file edited during rollback",
                )?;
                let src = entry
                    .material
                    .as_ref()
                    .ok_or_else(|| invalid("missing restore material"))?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    let a = fs::symlink_metadata(src)?;
                    let b = fs::symlink_metadata(&entry.destination)?;
                    ensure(
                        a.dev() == b.dev() && a.ino() == b.ino(),
                        "file replaced during rollback",
                    )?;
                }
                fs::remove_file(&entry.destination)?;
            }
            if entry.moved {
                ensure(absent(&entry.destination)?, "rollback destination occupied")?;
                fs::rename(&entry.backup, &entry.destination)?;
            }
        }
        Ok(())
    }
}

impl Repository {
    pub fn preview_restore(
        &self,
        cp: &Checkpoint,
        selection: &RestoreSelection,
    ) -> Result<RestoreReport> {
        let _guard = self.lock()?;
        let mut report = RestoreReport::default();
        self.plan_restore(cp, selection, &mut report, &mut Vec::new(), None)?;
        Ok(report)
    }

    pub fn restore_checkpoint(
        &self,
        cp: &Checkpoint,
        selection: &RestoreSelection,
    ) -> Result<RestoreReport> {
        // Rollback compares both device and inode before unlinking a restored file.
        let _guard = self.site_lock()?;
        self.restore_unlocked(cp, selection)
    }

    pub(super) fn restore_unlocked(
        &self,
        cp: &Checkpoint,
        selection: &RestoreSelection,
    ) -> Result<RestoreReport> {
        let mut report = RestoreReport::default();
        let mut plans = Vec::new();
        self.plan_restore(cp, selection, &mut report, &mut plans, None)?;
        for i in 0..plans.len() {
            if let Err(error) = plans[i].apply() {
                let mut retained = Vec::new();
                for plan in plans[..=i].iter_mut().rev() {
                    if let Err(failure) = plan.rollback()
                        && let Some(scratch) = plan.scratch.take()
                    {
                        retained.push((scratch.keep(), failure));
                    }
                }
                if !retained.is_empty() {
                    return Err(invalid(format!(
                        "restore failed ({error}), raw backups retained at {retained:?}"
                    )));
                }
                return Err(error);
            }
        }
        Ok(report)
    }

    fn tree_members(&self, tree: &str) -> Result<BTreeMap<String, Item>> {
        exact(tree)?;
        let mut result = BTreeMap::new();
        for row in records(&self.run(Read, &["ls-tree", "-r", "-z", tree], None)?)? {
            let (meta, path) = row
                .split_once('\t')
                .ok_or_else(|| invalid("invalid tree"))?;
            let mut parts = meta.split_whitespace();
            let mode = parts.next().ok_or_else(|| invalid("missing mode"))?;
            let oid = parts.nth(1).ok_or_else(|| invalid("missing object"))?;
            exact(oid)?;
            relative(path)?;
            result.insert(
                path.to_owned(),
                Item {
                    mode: mode.into(),
                    oid: oid.into(),
                },
            );
        }
        Ok(result)
    }

    fn plan_restore(
        &self,
        cp: &Checkpoint,
        selection: &RestoreSelection,
        report: &mut RestoreReport,
        plans: &mut Vec<RestorePlan>,
        permit: Option<Box<dyn std::any::Any>>,
    ) -> Result<()> {
        self.verify_checkpoint(cp)?;
        ensure(!self.is_bare(), "restore requires a checkout")?;
        for name in &selection.paths {
            relative(name)?;
        }
        let lock = IndexLock::take(self)?;
        let old_index = read_index(self)?;
        let head = self.head()?;
        let temp = tempfile::tempdir_in(self.git_dir())?;
        if let Some(bytes) = &old_index {
            fs::write(temp.path().join("original-index"), bytes)?;
        }
        let staged = self.tree_members(&cp.staged)?;
        let work = self.tree_members(&cp.working)?;
        let mut current = BTreeMap::new();
        for item in self.index_entries(&[])? {
            ensure(item.stage == 0, "unmerged index blocks restore")?;
            current.insert(
                item.path,
                Item {
                    mode: item.mode,
                    oid: item.object,
                },
            );
        }
        let mut selected: BTreeSet<_> = current
            .keys()
            .chain(staged.keys())
            .chain(work.keys())
            .cloned()
            .collect();
        if selection.remove_untracked && selection.mode != RestoreMode::Index {
            let others = self.run(
                Read,
                &["ls-files", "-z", "--others", "--exclude-standard"],
                None,
            )?;
            selected.extend(records(&others)?.into_iter().map(str::to_owned));
        }
        selected.retain(|s| {
            cp.scope.selects(s)
                && (selection.paths.is_empty()
                    || selection.paths.iter().any(|p| Path::new(s).starts_with(p)))
        });
        selected.retain(|name| {
            if protected_path(&cp.skipped, name) {
                report.protected.push(self.root().join(name));
                return false;
            }
            true
        });
        let mut protected = BTreeSet::new();
        let added: Vec<_> = selected
            .iter()
            .filter(|p| !work.contains_key(*p) && !staged.contains_key(*p))
            .map(String::as_str)
            .collect();
        let ignored_now: BTreeSet<_> = self.ignored(&added, true)?.into_iter().collect();
        if cp.scope.skip_lfs {
            let mut filters = self.lfs_names()?;
            filters.extend(cp.filters.iter().cloned());
            for (source, cached) in [
                (None, false),
                (None, true),
                (Some(cp.working.as_str()), false),
                (Some(cp.staged.as_str()), false),
            ] {
                protected.extend(self.filtered_paths(&filters, &selected, source, cached)?);
            }
        }
        let mut changes = Vec::new();
        let mut writes = BTreeSet::new();
        let mut updates = Vec::new();
        let material = temp.path().join("material");
        fs::create_dir(&material)?;
        let zeros = "0".repeat(cp.working.len());
        for path in selected {
            let destination = bounded(self.root(), &path)?;
            if protected.contains(&path) {
                report.protected.push(destination);
                continue;
            }
            let old = current.get(&path);
            let new = staged.get(&path);
            let content = work.get(&path);
            let module = [old, new, content]
                .into_iter()
                .flatten()
                .any(|e| e.mode == "160000");
            if module {
                ensure(
                    [old, new, content]
                        .into_iter()
                        .flatten()
                        .all(|e| e.mode == "160000"),
                    "submodule boundary changed",
                )?;
            }
            if selection.mode != RestoreMode::Working && old != new {
                let row = match new {
                    Some(item) => format!("{} {}\t{path}\0", item.mode, item.oid),
                    None => format!("0 {zeros}\t{path}\0"),
                };
                updates.extend_from_slice(row.as_bytes());
            }
            if module || selection.mode == RestoreMode::Index {
                continue;
            }
            // Reset an index entry added after capture, but leave the original
            // ignored file on disk, including when its ignore rule has since gone.
            if content.is_none()
                && new.is_none()
                && (protected_path(&cp.ignored, &path) || ignored_now.contains(&path))
            {
                report.protected.push(destination);
                continue;
            }
            let existing = crate::entry(&destination)?;
            if existing.is_none() && content.is_none() {
                continue;
            }
            if let Some(meta) = &existing {
                ensure(
                    meta.is_file() || meta.is_symlink(),
                    "directory or special file blocks restore",
                )?;
                if old.is_none() {
                    ensure(
                        self.ignored(&[&path], true)?.is_empty(),
                        "ignored path blocks restore",
                    )?;
                }
            }
            let source = if content.is_some() {
                writes.insert(path.clone());
                Some(material.join(&path))
            } else {
                None
            };
            let prior = raw_identity(&destination)?;
            changes.push(Replacement {
                destination,
                material: source,
                backup: temp.path().join(format!("backup-{}", changes.len())),
                prior,
                desired: None,
                moved: false,
                installed: false,
            });
        }
        let new_index = if updates.is_empty() {
            None
        } else {
            let path = temp.path().join("index");
            let isolated = self.with_index(&path);
            if let Some(bytes) = &old_index {
                fs::write(&path, bytes)?;
            } else {
                isolated.run(Write, &["read-tree", "--empty"], None)?;
            }
            isolated.run(
                Write,
                &["update-index", "-z", "--index-info"],
                Some(&updates),
            )?;
            report.indexes.push(self.git_dir().join("index"));
            Some(fs::read(path)?)
        };
        if !writes.is_empty() {
            let isolated = self.with_index(&temp.path().join("work-index"));
            isolated.run(Write, &["read-tree", &cp.working], None)?;
            let prefix = format!("--prefix={}/", path_str(&material)?);
            isolated.run(
                Write,
                &[
                    "checkout-index",
                    "--ignore-skip-worktree-bits",
                    "-z",
                    "--stdin",
                    &prefix,
                ],
                Some(&path_input(&writes)),
            )?;
            for name in &writes {
                ensure(
                    !absent(&material.join(name))?,
                    "incomplete checkout material",
                )?;
            }
        }
        for change in &mut changes {
            if let Some(path) = &change.material {
                change.desired = raw_identity(path)?;
            }
        }
        changes.retain(|change| change.prior != change.desired);
        report
            .restored
            .extend(changes.iter().map(|change| change.destination.clone()));
        plans.push(RestorePlan {
            repo: self.clone(),
            lock,
            old_index,
            new_index,
            scratch: Some(temp),
            changes,
            head,
            _permit: permit,
        });
        for (name, nested) in &cp.children {
            let mut sub = selection.clone();
            sub.paths.clear();
            if !selection.paths.is_empty()
                && !selection
                    .paths
                    .iter()
                    .any(|p| Path::new(name).starts_with(p))
            {
                sub.paths = selection
                    .paths
                    .iter()
                    .filter_map(|p| p.strip_prefix(&format!("{name}/")).map(str::to_owned))
                    .collect();
                if sub.paths.is_empty() {
                    continue;
                }
            }
            let dir = bounded(self.root(), name)?;
            let child = self.at(&dir)?;
            ensure(
                child.root() == dir && !plans.iter().any(|p| p.repo.common() == child.common()),
                "nested checkout changed",
            )?;
            let guard = child.lock()?;
            child.plan_restore(nested, &sub, report, plans, Some(Box::new(guard)))?;
        }
        Ok(())
    }
}
