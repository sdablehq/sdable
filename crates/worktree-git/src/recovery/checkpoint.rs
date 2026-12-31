use super::*;
use serde::{Deserialize, Serialize};

mod comparison;
pub use comparison::*;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CaptureScope {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub recursive: bool,
    pub skip_lfs: bool,
    pub byte_limit: Option<u64>,
}

impl CaptureScope {
    pub(super) fn selects(&self, path: &str) -> bool {
        let contains = |p: &String| Path::new(path).starts_with(p);
        (self.include.is_empty() || self.include.iter().any(contains))
            && !self.exclude.iter().any(contains)
    }

    pub(super) fn validate(&self) -> Result<()> {
        for name in self.include.iter().chain(&self.exclude) {
            relative(name)?;
        }
        Ok(())
    }
}

/// Persist this descriptor alongside the retained reference, including protection metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checkpoint {
    pub reference: String,
    pub base: Option<String>,
    pub staged: String,
    pub working: String,
    pub scope: CaptureScope,
    pub filters: BTreeSet<String>,
    pub skipped: BTreeSet<String>,
    /// Untracked ignored paths are omitted from the snapshot, even if later force-added.
    #[serde(default)]
    pub ignored: BTreeSet<String>,
    pub children: BTreeMap<String, Checkpoint>,
    pub captured: u64,
    pub common: PathBuf,
}

pub struct PreparedIndex {
    common: PathBuf,
    git_dir: PathBuf,
    index: Option<Vec<u8>>,
    scratch: tempfile::TempDir,
}

pub(crate) fn private_ref(name: &str) -> Result<()> {
    ensure(
        name.starts_with("refs/")
            && ![
                "refs/heads/",
                "refs/tags/",
                "refs/remotes/",
                "refs/stash",
                "refs/replace/",
                "refs/notes/",
            ]
            .iter()
            .any(|prefix| name.starts_with(prefix)),
        "checkpoint requires a private reference",
    )
}

fn collect_objects(dir: &Path, names: &mut Vec<PathBuf>) -> Result<u64> {
    let mut total = 0u64;
    for item in fs::read_dir(dir)? {
        let item = item?;
        let ty = item.file_type()?;
        let path = item.path();
        if ty.is_dir() {
            total = total.saturating_add(collect_objects(&path, names)?);
        } else {
            ensure(ty.is_file(), "unexpected scratch object")?;
            total = total.saturating_add(item.metadata()?.len());
            names.push(path);
        }
    }
    Ok(total)
}

pub(super) fn read_index(repo: &Repository) -> Result<Option<Vec<u8>>> {
    let path = repo.git_dir().join("index");
    let Some(meta) = crate::entry(&path)? else {
        return Ok(None);
    };
    ensure(meta.is_file(), "unsafe Git index")?;
    Ok(Some(fs::read(path)?))
}

impl Repository {
    // Git can exit successfully after skipping an unreadable directory. Never
    // publish an ambiguous warning as proof that a subtree was empty.
    fn capture_others(
        &self,
        scope: &CaptureScope,
        skipped: &mut BTreeSet<String>,
        ignored: bool,
    ) -> Result<BTreeSet<String>> {
        let mut args = vec![
            "-c",
            "core.untrackedCache=false",
            "ls-files",
            "--others",
            "--exclude-standard",
            "-z",
        ];
        if ignored {
            args.push("--ignored");
        }
        let out = self
            .with_env("LC_ALL", "C".as_ref())
            .output(Read, &args, None)?;
        if !out.status.success() {
            return Err(Failure::exit("ls-files", out));
        }
        for line in std::str::from_utf8(&out.stderr)?.lines() {
            if !line.contains("could not open directory") {
                continue;
            }
            let folder = line
                .strip_prefix("warning: could not open directory '")
                .and_then(|s| s.rsplit_once("/': "))
                .map(|(name, _)| name)
                .ok_or_else(|| invalid("unreadable directory could not be identified"))?;
            relative(folder)?;
            ensure(
                !folder.contains(['?', '\u{fffd}']),
                "ambiguous unreadable directory",
            )?;
            if scope.selects(folder)
                || scope
                    .include
                    .iter()
                    .any(|s| Path::new(s).starts_with(folder))
            {
                skipped.insert(folder.to_owned());
            }
        }
        Ok(records(&out.stdout)?
            .into_iter()
            .filter(|p| scope.selects(p))
            .map(str::to_owned)
            .collect())
    }

    pub(super) fn snapshot_commit(&self, tree: &str, parents: &[&str]) -> Result<String> {
        let repo = self
            .with_env("GIT_AUTHOR_NAME", "Git snapshot".as_ref())
            .with_env("GIT_COMMITTER_NAME", "Git snapshot".as_ref())
            .with_env("GIT_AUTHOR_EMAIL", "snapshot@localhost".as_ref())
            .with_env("GIT_COMMITTER_EMAIL", "snapshot@localhost".as_ref());
        crate::plumbing::commit_tree(
            &crate::plumbing::Bound(&repo),
            repo.root(),
            tree,
            parents,
            "Working copy snapshot",
        )
    }

    pub(super) fn lfs_names(&self) -> Result<BTreeSet<String>> {
        use crate::lfs::filters;
        let mut names = BTreeSet::from(["lfs".to_owned()]);
        for (key, value) in self.settings(filters::FILTERS)? {
            let Some(value) = value else { continue };
            if let Some(alias) = filters::driver_alias(&key, &value) {
                names.insert(alias.to_owned());
            } else if !key.ends_with(".required") && value.contains("git-lfs") {
                // Conservatively preserve wrappers previously covered by skip_lfs.
                // A custom wrapper is never permission to execute a native driver.
                if let Some((name, _)) = key
                    .strip_prefix("filter.")
                    .and_then(|key| key.rsplit_once('.'))
                {
                    names.insert(name.to_owned());
                }
            }
        }
        Ok(names)
    }

    pub(super) fn filtered_paths(
        &self,
        names: &BTreeSet<String>,
        paths: &BTreeSet<String>,
        source: Option<&str>,
        cached: bool,
    ) -> Result<BTreeSet<String>> {
        if let Some(tree) = source {
            exact(tree)?;
        }
        let files = paths.iter().map(Path::new).collect::<Vec<_>>();
        let filters = crate::lfs::filters::filter_names(
            &files,
            source,
            cached,
            |args, input| self.run(Read, args, Some(input)),
            || invalid("incomplete attribute query"),
        )?;
        let mut selected = BTreeSet::new();
        for (path, filter) in paths.iter().zip(filters) {
            if names.contains(std::str::from_utf8(&filter)?) {
                selected.insert(path.clone());
            }
        }
        Ok(selected)
    }

    pub fn prepare_checkpoint(&self) -> Result<PreparedIndex> {
        let _guard = self.lock()?;
        self.prepare_capture()
    }

    fn prepare_capture(&self) -> Result<PreparedIndex> {
        let index = read_index(self)?;
        let scratch = tempfile::tempdir_in(self.git_dir())?;
        let path = scratch.path().join("index");
        if let Some(bytes) = &index {
            fs::write(path, bytes)?;
        } else {
            self.with_index(&path)
                .run(Write, &["read-tree", "--empty"], None)?;
        }
        Ok(PreparedIndex {
            common: self.common().to_owned(),
            git_dir: self.git_dir().to_owned(),
            index,
            scratch,
        })
    }

    pub fn capture_checkpoint(
        &self,
        name: &str,
        scope: &CaptureScope,
        prepared: Option<PreparedIndex>,
    ) -> Result<Checkpoint> {
        let _guard = self.lock()?;
        self.capture_layers(name, scope, prepared, 0)
    }

    pub fn capture_clean_head(&self, name: &str) -> Result<Checkpoint> {
        let _guard = self.lock()?;
        let base = self.head()?.ok_or_else(|| invalid("missing HEAD"))?;
        let risk = self.site_risks()?;
        ensure(
            risk.sync_safe() && self.head()?.as_ref() == Some(&base),
            "checkout is not clean",
        )?;
        private_ref(name)?;
        let tree = crate::query::tree_id(&self.runner(), self.root(), &base)
            .map_err(crate::query::native_error)?;
        let staged = self.snapshot_commit(&tree, &[&base])?;
        let working = self.snapshot_commit(&tree, &[&staged])?;
        let scope = CaptureScope::default();
        let mut skipped = BTreeSet::new();
        ensure(
            self.capture_others(&scope, &mut skipped, false)?.is_empty(),
            "new worktree files",
        )?;
        let ignored = self.capture_others(&scope, &mut skipped, true)?;
        let result = Checkpoint {
            reference: name.into(),
            base: Some(base),
            staged,
            working,
            scope,
            filters: self.lfs_names()?,
            skipped,
            ignored,
            children: BTreeMap::new(),
            captured: now(),
            common: self.common().to_owned(),
        };
        self.recovery_cas(name, None, Some(&result.working))?;
        Ok(result)
    }

    fn capture_layers(
        &self,
        name: &str,
        scope: &CaptureScope,
        prepared: Option<PreparedIndex>,
        depth: u8,
    ) -> Result<Checkpoint> {
        private_ref(name)?;
        scope.validate()?;
        ensure(
            depth <= 16 && self.recovery_ref(name)?.is_none(),
            "checkpoint unavailable",
        )?;
        let prepared = match prepared {
            Some(p)
                if self.common() == p.common
                    && self.git_dir() == p.git_dir
                    && read_index(self)? == p.index =>
            {
                p
            }
            _ => self.prepare_capture()?,
        };
        let captured = now();
        let base = self.head()?;
        let root = prepared.scratch.path();
        let objects = root.join("objects");
        fs::create_dir(&objects)?;
        let real = self.common().join("objects");
        let alternate = std::env::join_paths([&real]).map_err(|e| invalid(e.to_string()))?;
        let temp = self
            .with_index(&root.join("index"))
            .with_env("GIT_OBJECT_DIRECTORY", objects.as_os_str())
            .with_env("GIT_ALTERNATE_OBJECT_DIRECTORIES", &alternate);
        let index_tree = crate::plumbing::write_tree(&crate::plumbing::Bound(&temp), temp.root())?;
        let staged = temp.snapshot_commit(
            &index_tree,
            &base.as_deref().into_iter().collect::<Vec<_>>(),
        )?;
        // Rebuild entries without skip or assume-unchanged stat flags before adding explicit paths.
        let mut skipped = BTreeSet::new();
        let mut paths = self.capture_others(scope, &mut skipped, false)?;
        let ignored = self.capture_others(scope, &mut skipped, true)?;
        let mut modules = Vec::new();
        let filters = self.lfs_names()?;
        let listing = self.run(Read, &["ls-files", "-z", "-v", "--stage"], None)?;
        for row in records(&listing)? {
            let (meta, path) = row
                .split_once('\t')
                .ok_or_else(|| invalid("incomplete index"))?;
            if !scope.selects(path) || protected_path(&skipped, path) {
                continue;
            }
            let full = bounded(self.root(), path)?;
            if meta.starts_with(['s', 'S']) && absent(&full)? {
                skipped.insert(path.to_owned());
                continue;
            }
            if meta.split_whitespace().nth(1) == Some("160000") {
                if crate::entry(&full)?.is_some_and(|m| m.is_dir()) && !absent(&full.join(".git"))?
                {
                    if scope.recursive {
                        modules.push((path.to_owned(), full));
                    }
                    paths.insert(path.to_owned());
                }
                continue;
            }
            paths.insert(path.to_owned());
        }
        paths.retain(|path| !protected_path(&skipped, path));
        if scope.skip_lfs {
            skipped.extend(self.filtered_paths(&filters, &paths, None, false)?);
            skipped.extend(self.filtered_paths(&filters, &paths, None, true)?);
            if let Some(head) = &base {
                skipped.extend(self.filtered_paths(&filters, &paths, Some(head), false)?);
            }
        }
        for path in &paths {
            let file = bounded(self.root(), path)?;
            if let Some(m) = crate::entry(&file)?
                && m.is_file()
                && fs::File::open(file).is_err()
            {
                skipped.insert(path.clone());
            }
        }
        paths.retain(|path| !skipped.contains(path));
        let temp = temp.with_index(&root.join("working-index"));
        temp.run(Write, &["read-tree", &index_tree], None)?;
        if !paths.is_empty() {
            temp.run(
                Write,
                &[
                    "add",
                    "--all",
                    "--sparse",
                    "--pathspec-from-file=-",
                    "--pathspec-file-nul",
                ],
                Some(&path_input(&paths)),
            )?;
        }
        let tree = crate::plumbing::write_tree(&crate::plumbing::Bound(&temp), temp.root())?;
        let working = temp.snapshot_commit(&tree, &[&staged])?;
        self.adopt_objects(&objects, scope.byte_limit)?;
        let mut checkpoint = Checkpoint {
            reference: name.into(),
            base,
            staged,
            working,
            scope: scope.clone(),
            filters,
            skipped,
            ignored,
            children: BTreeMap::new(),
            captured,
            common: self.common().to_owned(),
        };
        let result = (|| {
            for (path, dir) in modules {
                let child = self.at(&dir)?;
                ensure(
                    child.root() == dir && child.common() != self.common(),
                    "invalid nested repository",
                )?;
                let _child_guard = child.lock()?;
                let mut nested = scope.clone();
                nested.include.clear();
                nested.exclude = scope
                    .exclude
                    .iter()
                    .filter_map(|s| s.strip_prefix(&format!("{path}/")).map(str::to_owned))
                    .collect();
                let child_cp = child.capture_layers(name, &nested, None, depth + 1)?;
                checkpoint.children.insert(path, child_cp);
            }
            ensure(
                self.head()? == checkpoint.base && read_index(self)? == prepared.index,
                "source moved during capture",
            )?;
            self.recovery_cas(name, None, Some(&checkpoint.working))
        })();
        if let Err(cause) = result {
            if matches!(self.recovery_ref(name), Ok(None)) {
                for (path, cp) in &checkpoint.children {
                    if let Ok(child) = self.at(&self.root().join(path)) {
                        let _ = child.drop_checkpoint(cp);
                    }
                }
            }
            return Err(cause);
        }
        Ok(checkpoint)
    }

    pub(crate) fn adopt_objects(&self, objects: &Path, limit: Option<u64>) -> Result<()> {
        let real = self.common().join("objects");
        let mut files = Vec::new();
        let size = collect_objects(objects, &mut files)?;
        ensure(
            limit.is_none_or(|max| size <= max),
            "object budget exceeded",
        )?;
        // Publish pack indexes only after the corresponding pack data.
        files.sort_by_key(|f| f.extension().is_some_and(|x| x == "idx"));
        for file in files {
            let suffix = file
                .strip_prefix(objects)
                .map_err(|_| invalid("scratch object escaped"))?;
            if suffix.starts_with("info") || suffix.ends_with("multi-pack-index") {
                continue;
            }
            let destination = bounded(&real, path_str(suffix)?)?;
            if let Some(parent) = destination.parent() {
                fs::create_dir_all(parent)?;
            }
            if let Err(e) = fs::hard_link(&file, &destination) {
                if e.kind() != std::io::ErrorKind::AlreadyExists {
                    return Err(e.into());
                }
                ensure(
                    fs::symlink_metadata(&destination)?.is_file(),
                    "invalid destination object",
                )?;
            }
        }
        Ok(())
    }

    pub fn retained_checkpoint(&self, name: &str) -> Result<Option<String>> {
        private_ref(name)?;
        self.recovery_ref(name)
    }

    pub fn verify_checkpoint(&self, cp: &Checkpoint) -> Result<()> {
        cp.scope.validate()?;
        ensure(
            self.common() == cp.common
                && self.retained_checkpoint(&cp.reference)?.as_ref() == Some(&cp.working),
            "checkpoint missing or replaced",
        )?;
        self.verify_layers(cp)
    }

    pub(super) fn verify_layers(&self, cp: &Checkpoint) -> Result<()> {
        exact(&cp.staged)?;
        exact(&cp.working)?;
        if let Some(base) = &cp.base {
            exact(base)?;
        }
        for (oid, parent) in [
            (&cp.working, Some(&cp.staged)),
            (&cp.staged, cp.base.as_ref()),
        ] {
            let expected = parent.map_or_else(|| oid.clone(), |p| format!("{oid} {p}"));
            ensure(
                self.text(Read, &["rev-list", "--parents", "-n", "1", oid])? == expected,
                "checkpoint lineage mismatch",
            )?;
        }
        Ok(())
    }

    pub fn copy_checkpoint(
        &self,
        cp: &Checkpoint,
        name: &str,
        expected: Option<&str>,
    ) -> Result<Checkpoint> {
        let _guard = self.lock()?;
        self.verify_checkpoint(cp)?;
        private_ref(name)?;
        ensure(
            cp.children.is_empty() && self.recovery_ref(name)?.as_deref() == expected,
            "cannot reuse checkpoint",
        )?;
        let mut commands = format!("start\nverify {} {}\n", cp.reference, cp.working);
        if let Some(old) = expected {
            exact(old)?;
            commands.push_str(&format!("update {name} {} {old}\n", cp.working));
        } else {
            commands.push_str(&format!("create {name} {}\n", cp.working));
        }
        commands.push_str("prepare\ncommit\n");
        self.run(
            Write,
            &["update-ref", "--no-deref", "--stdin"],
            Some(commands.as_bytes()),
        )?;
        let mut copy = cp.clone();
        copy.reference = name.into();
        self.verify_checkpoint(&copy)?;
        Ok(copy)
    }

    pub fn drop_checkpoint(&self, cp: &Checkpoint) -> Result<()> {
        let _guard = self.lock()?;
        self.verify_checkpoint(cp)?;
        for (path, sub) in &cp.children {
            let full = bounded(self.root(), path)?;
            let child = self.at(&full)?;
            ensure(
                child.root() == full && child.common() != self.common(),
                "wrong nested repository",
            )?;
            child.drop_checkpoint(sub)?;
        }
        self.recovery_cas(&cp.reference, Some(&cp.working), None)
    }

    pub fn reap_checkpoint_ref(&self, name: &str, expected: &str) -> Result<()> {
        let _guard = self.lock()?;
        private_ref(name)?;
        exact(expected)?;
        self.recovery_cas(name, Some(expected), None)
    }
}

pub(super) fn protected_path(protected: &BTreeSet<String>, path: &str) -> bool {
    Path::new(path)
        .ancestors()
        .filter_map(Path::to_str)
        .any(|name| protected.contains(name))
}

pub(super) fn path_input(paths: &BTreeSet<String>) -> Vec<u8> {
    paths.iter().flat_map(|s| s.bytes().chain([0])).collect()
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
