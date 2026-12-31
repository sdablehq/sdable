use super::*;
use crate::inspect::LfsPointer;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Handoff {
    pub tip: String,
    pub staged: String,
    pub snapshot: String,
    pub branch: Option<String>,
    pub extras: BTreeMap<String, String>,
    pub skipped: BTreeMap<String, String>,
    pub anchor: String,
    pub lfs_paths: BTreeSet<String>,
    pub digest: String,
    pub incremental: bool,
}

#[derive(Debug, Default)]
pub struct HandoffExport<'a> {
    pub tracking_remote: Option<&'a str>,
    pub incremental: bool,
    pub require_published: bool,
    pub extra_branches: Vec<&'a str>,
    pub byte_limit: Option<u64>,
}

#[derive(Debug, Default)]
pub struct HandoffImport<'a> {
    /// Only these already configured remotes can supply missing prerequisites.
    pub fetch_from: Vec<&'a str>,
    /// Authorizes the received .gitmodules configuration and recursive downloads.
    pub initialize_submodules: bool,
}

#[derive(Debug)]
pub struct ImportedSite {
    pub site: Site,
    pub pointers: BTreeSet<String>,
    advanced: Vec<(String, Option<String>, String)>,
    staged: String,
    working: String,
}

fn digest_file(path: &Path) -> Result<String> {
    let mut digest = Sha256::new();
    std::io::copy(&mut fs::File::open(path)?, &mut digest)?;
    Ok(format!("{:x}", digest.finalize()))
}

impl Repository {
    fn pointer_blobs(&self, tree: &str) -> Result<BTreeMap<String, String>> {
        exact(tree)?;
        let mut found = BTreeMap::new();
        let raw = self.run(Read, &["ls-tree", "-r", "-l", "-z", tree], None)?;
        for record in records(&raw)? {
            let (meta, path) = record
                .split_once('\t')
                .ok_or_else(|| invalid("bad handoff tree"))?;
            let mut fields = meta.split_whitespace();
            if fields.nth(1) != Some("blob") {
                continue;
            }
            let blob = fields.next().ok_or_else(|| invalid("blob missing"))?;
            let size = fields
                .next()
                .and_then(|n| n.parse::<u64>().ok())
                .ok_or_else(|| invalid("size missing"))?;
            if size > 1024 || size < 80 {
                continue;
            }
            if LfsPointer::parse_preview(&self.run(Read, &["cat-file", "blob", blob], None)?)
                .is_some()
            {
                found.insert(path.to_owned(), blob.to_owned());
            }
        }
        Ok(found)
    }

    fn verify_handoff_modules(&self, tree: &str, depth: u8) -> Result<()> {
        ensure(depth <= 16, "submodule depth exceeded")?;
        let links = self
            .tree_entries(tree, true, &[])?
            .into_iter()
            .filter(|e| e.mode == "160000")
            .collect::<Vec<_>>();
        if links.is_empty() {
            return Ok(());
        }
        let mut declared = BTreeMap::new();
        let source = format!("--blob={tree}:.gitmodules");
        let config = self.run(
            Read,
            &[
                "config",
                "-z",
                "--no-includes",
                &source,
                "--get-regexp",
                r"^submodule\..*\.path$",
            ],
            None,
        )?;
        for record in records(&config)? {
            let (key, path) = record
                .split_once('\n')
                .ok_or_else(|| invalid("invalid .gitmodules"))?;
            let prefix = key
                .strip_suffix(".path")
                .ok_or_else(|| invalid("bad submodule key"))?;
            let name = prefix
                .strip_prefix("submodule.")
                .ok_or_else(|| invalid("bad submodule name"))?;
            relative(name)?;
            relative(path)?;
            ensure(
                !name.contains('\\') && !path.contains('\\') && !path.chars().any(char::is_control),
                "unsafe submodule declaration",
            )?;
            let url = self.text(
                Read,
                &[
                    "config",
                    "--no-includes",
                    &source,
                    "--get",
                    &format!("{prefix}.url"),
                ],
            )?;
            argument(&url)?;
            ensure(
                !url.contains("::") && !url.chars().any(char::is_control),
                "unsafe submodule URL",
            )?;
            ensure(
                declared.insert(path, name).is_none(),
                "duplicate submodule declaration",
            )?;
        }
        for entry in links {
            let path = path_str(&entry.path)?;
            ensure(declared.contains_key(path), "undeclared nested repository")?;
            let directory = bounded(self.root(), path)?;
            if absent(&directory)? {
                continue;
            }
            ensure(
                fs::symlink_metadata(&directory)?.is_dir(),
                "unsafe submodule",
            )?;
            if absent(&directory.join(".git"))? {
                ensure(
                    fs::read_dir(directory)?.next().is_none(),
                    "uninitialized submodule contains files",
                )?;
                continue;
            }
            let child = self.at(&directory)?;
            ensure(
                child.root() == directory && child.head()?.as_ref() == Some(&entry.object),
                "gitlink mismatch",
            )?;
            let risk = child.site_risks()?;
            ensure(
                risk.files_safe()
                    && !risk.unpushed
                    && child.pointer_blobs(&entry.object)?.is_empty(),
                "submodule is dirty, unpublished or contains LFS pointers",
            )?;
            child.verify_handoff_modules(&entry.object, depth + 1)?;
        }
        Ok(())
    }

    fn tracking_argument(&self, remote: &str) -> Result<String> {
        argument(remote)?;
        ensure(
            self.text(Read, &["remote"])?.lines().any(|s| s == remote),
            "unknown tracking remote",
        )?;
        self.run(
            Read,
            &["check-ref-format", &format!("refs/remotes/{remote}/HEAD")],
            None,
        )?;
        Ok(format!("--remotes={remote}"))
    }

    /// Export the verified two-layer checkpoint. Metadata travels beside the native bundle.
    /// Unstaged LFS path changes cannot be reconstructed by a later LFS pull.
    pub fn export_handoff(
        &self,
        cp: &Checkpoint,
        path: &Path,
        options: &HandoffExport<'_>,
    ) -> Result<Handoff> {
        let _guard = self.lock()?;
        self.verify_checkpoint(cp)?;
        ensure(
            cp.scope.include.is_empty()
                && cp.scope.exclude.is_empty()
                && cp.skipped.is_empty()
                && cp.children.is_empty(),
            "handoff requires an unabridged checkpoint",
        )?;
        let tip = cp
            .base
            .clone()
            .ok_or_else(|| invalid("handoff requires a base commit"))?;
        ensure(self.head()?.as_ref() == Some(&tip), "handoff HEAD changed")?;
        ensure(
            path.is_absolute() && absent(path)?,
            "bundle destination occupied",
        )?;
        let branch = self
            .branch_state()?
            .branch
            .map(|name| {
                name.strip_prefix("refs/heads/")
                    .map(str::to_owned)
                    .ok_or_else(|| invalid("not a local branch"))
            })
            .transpose()?;
        let remote = options
            .tracking_remote
            .map(|r| self.tracking_argument(r))
            .transpose()?;
        ensure(
            !options.incremental || remote.is_some(),
            "incremental handoff requires a tracking remote",
        )?;
        let tracking = remote.as_deref().unwrap_or("--remotes");
        if options.require_published {
            let state = self.site_risks()?;
            ensure(
                state.files_safe()
                    && self
                        .text(Read, &["rev-list", "-1", &tip, "--not", tracking])?
                        .is_empty(),
                "checkout is dirty or unpublished",
            )?;
        }
        self.verify_handoff_modules(&cp.working, 0)?;
        let pointers = self.pointer_blobs(&cp.working)?;
        ensure(
            pointers == self.pointer_blobs(&cp.staged)?,
            "stage LFS path changes first",
        )?;
        let mut extras = BTreeMap::new();
        let mut skipped = BTreeMap::new();
        let mut required: BTreeSet<_> = pointers.values().cloned().collect();
        required.extend(self.pointer_blobs(&tip)?.into_values());
        for name in &options.extra_branches {
            let reference = self.recovery_branch(name)?;
            if let Some(oid) = self.recovery_ref(&reference)?
                && branch.as_deref() != Some(*name)
            {
                required.extend(self.pointer_blobs(&oid)?.into_values());
                extras.insert((*name).to_owned(), oid);
            } else {
                skipped.insert((*name).to_owned(), "missing or primary branch".to_owned());
            }
        }
        if !required.is_empty() {
            let history = self.text(
                Read,
                &["rev-list", "--objects", "--no-object-names", tracking],
            )?;
            for oid in history.lines() {
                required.remove(oid);
            }
            ensure(
                required.is_empty(),
                "LFS pointers lack remote-tracking evidence",
            )?;
        }
        let tree = self.text(Read, &["rev-parse", &format!("{}^{{tree}}", cp.working)])?;
        let directory = path
            .parent()
            .ok_or_else(|| invalid("missing bundle parent"))?;
        let staging = tempfile::tempdir_in(directory)?;
        let mut index = 0;
        loop {
            let mut parents = vec![cp.working.as_str()];
            for extra in extras.values() {
                if !parents.contains(&extra.as_str()) {
                    parents.push(extra);
                }
            }
            let anchor = self.snapshot_commit(&tree, &parents)?;
            let reference = format!("refs/handoff/{anchor}");
            self.recovery_cas(&reference, None, Some(&anchor))?;
            let temp = staging.path().join(format!("bundle-{index}"));
            let result = (|| {
                let mut args = vec!["bundle", "create", path_str(&temp)?, &reference];
                if options.incremental {
                    args.extend(["--not", tracking]);
                }
                self.run(Write, &args, None)?;
                self.run(Read, &["bundle", "verify", path_str(&temp)?], None)?;
                Ok::<_, Failure>(fs::metadata(&temp)?.len())
            })();
            self.recovery_cas(&reference, Some(&anchor), None)?;
            let size = result?;
            if options.byte_limit.is_some_and(|n| size > n) {
                ensure(!extras.is_empty(), "handoff exceeds bundle budget")?;
                for name in extras.keys() {
                    skipped.insert(name.clone(), "bundle budget".into());
                }
                extras.clear();
                index += 1;
                continue;
            }
            let digest = digest_file(&temp)?;
            fs::hard_link(temp, path)?;
            return Ok(Handoff {
                tip,
                staged: cp.staged.clone(),
                snapshot: cp.working.clone(),
                branch,
                extras,
                skipped,
                anchor,
                lfs_paths: pointers.into_keys().collect(),
                digest,
                incremental: options.incremental,
            });
        }
    }

    fn advance_handoff(
        &self,
        name: &str,
        oid: &str,
        primary: bool,
        advanced: &mut Vec<(String, Option<String>, String)>,
    ) -> Result<bool> {
        let full = self.recovery_branch(name)?;
        if self
            .worktree_sites()?
            .iter()
            .any(|s| s.branch.as_ref() == Some(&full))
        {
            ensure(primary, "additional branch already occupied")?;
            return Ok(false);
        }
        let old = self.recovery_ref(&full)?;
        if let Some(previous) = &old {
            if previous == oid {
                return Ok(true);
            }
            if !self.recovery_ancestor(previous, oid)? {
                ensure(primary, "additional branch diverged")?;
                return Ok(false);
            }
        }
        self.recovery_cas(&full, old.as_deref(), Some(oid))?;
        advanced.push((full, old, oid.into()));
        Ok(true)
    }

    fn undo_advances(&self, advanced: &[(String, Option<String>, String)]) -> Result<()> {
        for (name, old, oid) in advanced.iter().rev() {
            ensure(
                !self
                    .worktree_sites()?
                    .iter()
                    .any(|s| s.branch.as_ref() == Some(name)),
                "branch claimed after handoff",
            )?;
            self.recovery_cas(name, Some(oid), old.as_deref())?;
        }
        Ok(())
    }

    pub fn import_handoff(
        &self,
        bundle: &Path,
        package: &Handoff,
        dest: &Path,
        options: &HandoffImport<'_>,
    ) -> Result<ImportedSite> {
        self.restricted_checkout()
            .import_restricted(bundle, package, dest, options)
    }
    fn import_restricted(
        &self,
        bundle: &Path,
        package: &Handoff,
        dest: &Path,
        options: &HandoffImport<'_>,
    ) -> Result<ImportedSite> {
        let _guard = self.site_lock()?;
        self.vacant_destination(dest)?;
        for oid in [
            &package.tip,
            &package.snapshot,
            &package.staged,
            &package.anchor,
        ] {
            exact(oid)?;
        }
        let scratch = tempfile::tempdir_in(self.git_dir())?;
        let local = scratch.path().join("handoff.bundle");
        fs::copy(bundle, &local)?;
        ensure(
            digest_file(&local)? == package.digest,
            "bundle digest mismatch",
        )?;
        let file = path_str(&local)?;
        let verify = || self.output(Read, &["bundle", "verify", file], None);
        let mut checked = verify()?;
        let mut refs = vec![format!("refs/handoff/{}", package.snapshot)];
        for name in package.branch.iter().chain(package.extras.keys()) {
            refs.push(self.recovery_branch(name)?);
        }
        let names = refs.iter().map(String::as_str).collect::<Vec<_>>();
        self.observe_site_change(
            "import handoff",
            dest,
            None,
            Some(&package.tip),
            &names,
            || {
                for remote in &options.fetch_from {
                    if checked.status.success() {
                        break;
                    }
                    self.tracking_argument(remote)?;
                    self.run(
                        Network,
                        &[
                            "fetch",
                            "--no-tags",
                            "--no-recurse-submodules",
                            "--",
                            remote,
                        ],
                        None,
                    )?;
                    checked = verify()?;
                }
                if !checked.status.success() {
                    return Err(Failure::exit("bundle verify", checked));
                }
                let listed = self.text(Read, &["bundle", "list-heads", file])?;
                ensure(
                    listed == format!("{} refs/handoff/{}", package.anchor, package.anchor),
                    "unknown bundle heads",
                )?;
                self.run(Write, &["bundle", "unbundle", file], None)?;
                ensure(
                    self.resolve(&package.anchor)? == package.anchor,
                    "imported bundle tip missing",
                )?;
                let mut parents = vec![package.anchor.as_str(), package.snapshot.as_str()];
                for (name, oid) in &package.extras {
                    self.recovery_branch(name)?;
                    exact(oid)?;
                    ensure(
                        Some(name) != package.branch.as_ref(),
                        "duplicate primary branch",
                    )?;
                    if !parents.contains(&oid.as_str()) {
                        parents.push(oid);
                    }
                }
                ensure(
                    self.text(Read, &["rev-list", "-1", "--parents", &package.anchor])?
                        == parents.join(" "),
                    "additional branch lineage mismatch",
                )?;
                let cp = Checkpoint {
                    reference: format!("refs/handoff/{}", package.snapshot),
                    base: Some(package.tip.clone()),
                    staged: package.staged.clone(),
                    working: package.snapshot.clone(),
                    scope: CaptureScope::default(),
                    filters: BTreeSet::new(),
                    skipped: BTreeSet::new(),
                    ignored: BTreeSet::new(),
                    children: BTreeMap::new(),
                    captured: 0,
                    common: self.common().to_owned(),
                };
                self.verify_layers(&cp)?;
                let skipped =
                    self.verify_handoff_declarations(package, options.initialize_submodules)?;
                self.recovery_cas(&cp.reference, None, Some(&cp.working))?;
                let mut advanced = Vec::new();
                let mut created = None;
                let result = (|| {
                    let mut target = CheckoutAt::Detached;
                    if let Some(name) = &package.branch
                        && self.advance_handoff(name, &package.tip, true, &mut advanced)?
                    {
                        target = CheckoutAt::Existing(name.clone());
                    }
                    for (name, oid) in &package.extras {
                        self.advance_handoff(name, oid, false, &mut advanced)?;
                    }
                    let site = self.add_site(&CreateSite {
                        path: dest.to_owned(),
                        commit: package.tip.clone(),
                        target,
                        checkout: false,
                        lock: None,
                    })?;
                    created = Some(site.clone());
                    let dest_repo = self.open_site(&site)?;
                    dest_repo.restore_unlocked(&cp, &RestoreSelection::default())?;
                    if options.initialize_submodules {
                        let index = scratch.path().join("submodule-index");
                        let children = dest_repo.with_index(&index);
                        children.run(Write, &["read-tree", &cp.working], None)?;
                        children.materialize_links(true, 0, &skipped)?;
                        dest_repo.verify_handoff_modules(&cp.working, 0)?;
                    }
                    self.open_site(&site)?;
                    Ok::<_, Failure>(site)
                })();
                let clean = self.recovery_cas(&cp.reference, Some(&cp.working), None);
                match result {
                    Ok(site) => {
                        clean?;
                        Ok(ImportedSite {
                            site,
                            pointers: package.lfs_paths.clone(),
                            advanced,
                            staged: cp.staged,
                            working: cp.working,
                        })
                    }
                    Err(cause) => {
                        let rollback = (|| {
                            if let Some(site) = created {
                                let repo = self.open_site(&site)?;
                                if absent(&repo.git_dir().join("index"))?
                                    && fs::read_dir(repo.root())?
                                        .all(|e| e.is_ok_and(|e| e.file_name() == ".git"))
                                {
                                    self.remove_verified_site(&site, true)?;
                                } else {
                                    return Err(invalid("handoff checkout retained"));
                                }
                            } else {
                                // A failed add can leave a checkout without returning its
                                // identity. It is never owned by this rollback.
                                ensure(
                                    absent(dest)? && self.site_at(dest)?.is_none(),
                                    "handoff destination requires inspection before undoing refs",
                                )?;
                            }
                            self.undo_advances(&advanced)
                        })();
                        if let Err(error) = rollback.and(clean) {
                            return Err(Failure::Partial {
                                stage: format!("handoff cleanup ({error})"),
                                cause: Box::new(cause),
                                head: Some(package.tip.clone()),
                            });
                        }
                        Err(cause)
                    }
                }
            },
        )
    }

    fn verify_handoff_declarations(
        &self,
        package: &Handoff,
        initialize: bool,
    ) -> Result<BTreeSet<String>> {
        let gitlinks = |tree: &str| -> Result<BTreeMap<PathBuf, String>> {
            Ok(self
                .tree_entries(tree, true, &[])?
                .into_iter()
                .filter(|e| e.mode == "160000")
                .map(|e| (e.path, e.object))
                .collect())
        };
        let mut skipped = BTreeSet::new();
        let tree = &package.snapshot;
        let links = gitlinks(tree)?;
        let staged = gitlinks(&package.staged)?;
        let tip = gitlinks(&package.tip)?;
        if !initialize {
            ensure(
                links == staged && links == tip,
                "submodule changes require initialization before handoff",
            )?;
        }
        if links.is_empty() {
            return Ok(skipped);
        }
        let source = format!("--blob={tree}:.gitmodules");
        let config = self.run(
            Read,
            &[
                "config",
                "-z",
                "--no-includes",
                &source,
                "--get-regexp",
                r"^submodule\..*\.path$",
            ],
            None,
        )?;
        let mut paths = BTreeSet::new();
        for row in records(&config)? {
            let (key, path) = row
                .split_once('\n')
                .ok_or_else(|| invalid("invalid declaration"))?;
            relative(path)?;
            let name = key
                .strip_suffix(".path")
                .and_then(|s| s.strip_prefix("submodule."))
                .ok_or_else(|| invalid("invalid submodule name"))?;
            relative(name)?;
            if initialize {
                let key = format!("submodule.{name}.update");
                let mode = match self.config(&key)? {
                    Some(value) => Some(value),
                    None => {
                        let update = self.output(
                            Read,
                            &["config", "--no-includes", &source, "--get", "--", &key],
                            None,
                        )?;
                        match update.status.code() {
                            Some(0) => Some(String::from_utf8(update.stdout)?.trim().to_owned()),
                            Some(1) => None,
                            _ => return Err(Failure::exit("config", update)),
                        }
                    }
                };
                if mode.as_deref() == Some("none") {
                    let path = Path::new(path);
                    ensure(
                        links.get(path) == staged.get(path) && links.get(path) == tip.get(path),
                        "submodule update=none would lose handoff changes",
                    )?;
                    skipped.insert(path_str(path)?.to_owned());
                }
            }
            let url = self.text(
                Read,
                &[
                    "config",
                    "--no-includes",
                    &source,
                    "--get",
                    &format!("submodule.{name}.url"),
                ],
            )?;
            argument(&url)?;
            ensure(
                !url.contains("::")
                    && !url.chars().any(char::is_control)
                    && !path.contains('\\')
                    && !name.contains('\\')
                    && paths.insert(path.to_lowercase()),
                "unsafe submodule declaration",
            )?;
        }
        for path in links.keys() {
            ensure(
                paths.contains(&path_str(path)?.to_lowercase()),
                "missing submodule declaration",
            )?;
            if initialize && !skipped.contains(path_str(path)?) {
                self.require(Network)?;
            }
        }
        Ok(skipped)
    }

    pub fn undo_handoff(&self, imported: &ImportedSite) -> Result<()> {
        self.restricted_checkout().undo_restricted(imported)
    }
    fn undo_restricted(&self, imported: &ImportedSite) -> Result<()> {
        let _guard = self.site_lock()?;
        let repo = self.open_site(&imported.site)?;
        let risk = repo.site_risks()?;
        ensure(
            !risk.changes.iter().any(|s| s.starts_with("!! "))
                && risk.hidden.is_empty()
                && risk.operation.is_none()
                && risk.ignored_only_submodules.is_empty()
                && risk.unsafe_submodules.is_empty(),
            "retaining changed handoff",
        )?;
        let temp = tempfile::tempdir_in(repo.git_dir())?;
        let path = temp.path().join("undo-index");
        fs::copy(repo.git_dir().join("index"), &path)?;
        let index = repo.with_index(&path);
        ensure(
            index.text(Write, &["write-tree"])?
                == repo.text(
                    Read,
                    &["rev-parse", &format!("{}^{{tree}}", imported.staged)],
                )?,
            "handoff index changed",
        )?;
        index.run(Write, &["add", "--all", "--sparse"], None)?;
        ensure(
            index.text(Write, &["write-tree"])?
                == repo.text(
                    Read,
                    &["rev-parse", &format!("{}^{{tree}}", imported.working)],
                )?,
            "handoff files changed",
        )?;
        drop(temp);
        let names: Vec<_> = imported
            .advanced
            .iter()
            .map(|(name, _, _)| name.as_str())
            .collect();
        self.observe_site_change(
            "undo handoff",
            &imported.site.path,
            None,
            imported.site.head.as_deref(),
            &names,
            || {
                self.remove_verified_site(&imported.site, true)?;
                self.undo_advances(&imported.advanced)
            },
        )
    }
}
