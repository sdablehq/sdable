use super::*;

#[derive(Debug, Default)]
pub struct SiteRisks {
    pub changes: Vec<String>,
    pub hidden: Vec<String>,
    pub operation: Option<crate::GitWorktreeOperation>,
    pub autostash: bool,
    pub unpushed: bool,
    pub unique_detached: bool,
    pub populated_submodules: Vec<String>,
    pub unsafe_submodules: Vec<String>,
    pub ignored_only_submodules: Vec<String>,
}

impl SiteRisks {
    pub fn files_safe(&self) -> bool {
        self.changes.is_empty() && self.ignored_only_submodules.is_empty() && self.sync_safe()
    }

    /// Only for operations that independently reject overwriting ignored files.
    pub fn sync_safe(&self) -> bool {
        self.changes.iter().all(|row| row.starts_with("!! "))
            && self.hidden.is_empty()
            && self.operation.is_none()
            && !self.autostash
            && self.unsafe_submodules.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct RemovedBranch {
    common: PathBuf,
    name: String,
    head: String,
}

#[derive(Debug)]
pub struct RemovalFailure {
    pub cause: Failure,
    pub observed: Result<Option<Site>>,
    pub repaired: Option<Result<()>>,
}

impl Repository {
    /// Write authorization allows clean filters to run for hidden edits.
    pub fn site_risks(&self) -> Result<SiteRisks> {
        self.inspect_removal(0)
    }

    fn inspect_removal(&self, depth: u8) -> Result<SiteRisks> {
        ensure(depth <= 16, "submodule depth exceeded")?;
        let mut risk = SiteRisks::default();
        let status = self.run(
            Write,
            &[
                "status",
                "--porcelain=v1",
                "-z",
                "--no-renames",
                "--untracked-files=all",
                "--ignored",
                "--ignore-submodules=none",
            ],
            None,
        )?;
        risk.changes = records(&status)?.into_iter().map(str::to_owned).collect();
        let operation = crate::observe_operation_at::<Failure>(self.git_dir())
            .map_err(|e| invalid(e.to_string()))?;
        if operation != crate::GitWorktreeOperation::None {
            risk.operation = Some(operation);
        }
        for name in [
            "MERGE_AUTOSTASH",
            "rebase-apply/autostash",
            "rebase-merge/autostash",
        ] {
            risk.autostash |= !absent(&self.git_dir().join(name))?;
        }
        if let Some(head) = self.head()? {
            risk.unpushed = !self
                .text(Read, &["rev-list", "-1", "HEAD", "--not", "--remotes"])?
                .is_empty();
            risk.unique_detached = !self.durable_holder(&head)?;
        }
        let listing = self.run(Read, &["ls-files", "-v", "-s", "-z"], None)?;
        for row in records(&listing)? {
            let (meta, name) = row
                .split_once('\t')
                .ok_or_else(|| invalid("bad index record"))?;
            let mut fields = meta.split_whitespace();
            let flag = fields.next().ok_or_else(|| invalid("missing flag"))?;
            let mode = fields.next().ok_or_else(|| invalid("missing mode"))?;
            let oid = fields.next().ok_or_else(|| invalid("missing oid"))?;
            if mode == "160000" {
                let path = bounded(self.root(), name)?;
                if absent(&path)? {
                    continue;
                }
                ensure(
                    fs::symlink_metadata(&path)?.is_dir(),
                    "unsafe submodule path",
                )?;
                if absent(&path.join(".git"))? {
                    if fs::read_dir(&path)?.next().is_some() {
                        risk.unsafe_submodules.push(name.to_owned());
                    }
                    continue;
                }
                let child = self.at(&path)?;
                ensure(child.root() == path, "wrong submodule root")?;
                risk.populated_submodules.push(name.to_owned());
                let nested = child.inspect_removal(depth + 1)?;
                if !nested.sync_safe() || nested.unpushed || child.head()?.as_deref() != Some(oid) {
                    risk.unsafe_submodules.push(name.to_owned());
                } else if !nested.files_safe() {
                    risk.ignored_only_submodules.push(name.to_owned());
                }
            } else if flag == "S" || flag.chars().any(char::is_lowercase) {
                let path = bounded(self.root(), name)?;
                let Some(info) = crate::entry(&path)? else {
                    if flag != "S" {
                        risk.hidden.push(name.to_owned());
                    }
                    continue;
                };
                let clean = if mode == "120000" && info.is_symlink() {
                    self.run(Read, &["cat-file", "blob", oid], None)?
                        == fs::read_link(path)?.as_os_str().as_encoded_bytes()
                } else if info.is_file() && mode.starts_with("100") {
                    #[cfg(unix)]
                    let mode_ok = {
                        use std::os::unix::fs::MetadataExt;
                        (info.mode() & 0o100 != 0) == (mode == "100755")
                    };
                    #[cfg(not(unix))]
                    let mode_ok = true;
                    mode_ok
                        && (self.text(Read, &["hash-object", "--no-filters", "--", name])? == oid
                            || self.text(Write, &["hash-object", "--", name])? == oid)
                } else {
                    false
                };
                if !clean {
                    risk.hidden.push(name.to_owned());
                }
            }
        }
        Ok(risk)
    }

    pub(in crate::recovery) fn remove_verified_site(&self, site: &Site, force: bool) -> Result<()> {
        ensure(
            !site.main && site.locked.is_none() && site.path != self.root(),
            "cannot remove selected site",
        )?;
        self.open_site(site)?;
        let mut args = vec!["worktree", "remove"];
        if force {
            args.push("--force");
        }
        args.extend(["--", path_str(&site.path)?]);
        self.observe_site_change(
            "remove worktree",
            &site.path,
            None,
            site.head.as_deref(),
            site.branch.as_deref().as_slice(),
            || {
                self.run(Write, &args, None)?;
                ensure(
                    self.site_at(&site.path)?.is_none() && absent(&site.path)?,
                    "worktree removal incomplete",
                )
            },
        )
    }

    pub fn remove_site(
        &self,
        site: &Site,
        force: bool,
        preserve: Option<&str>,
    ) -> std::result::Result<(), Box<RemovalFailure>> {
        let mut repair = None;
        let result = (|| {
            let _guard = self.site_lock()?;
            let repo = self.open_site(site)?;
            let risk = repo.site_risks()?;
            ensure(force || risk.files_safe(), "worktree contains local work")?;
            let refs: Vec<_> = site.branch.as_deref().into_iter().chain(preserve).collect();
            self.observe_site_change(
                "preserve and remove worktree",
                &site.path,
                None,
                site.head.as_deref(),
                &refs,
                || {
                    if risk.unique_detached {
                        let name = preserve.ok_or_else(|| {
                            invalid("detached commit requires a preservation ref")
                        })?;
                        ensure(
                            name.starts_with("refs/heads/") || name.starts_with("refs/tags/"),
                            "use a durable branch or tag for detached commits",
                        )?;
                        let oid = site
                            .head
                            .as_deref()
                            .ok_or_else(|| invalid("detached HEAD missing"))?;
                        if self.recovery_ref(name)?.as_deref() != Some(oid) {
                            self.recovery_cas(name, None, Some(oid))?;
                        }
                    }
                    self.require_detached_holder(site)?;
                    let result = self
                        .remove_verified_site(site, force || !risk.populated_submodules.is_empty());
                    if result.is_err() && !force && self.open_site(site).is_ok() {
                        repair = Some(repo.repair_deleted_files());
                    }
                    result?;
                    self.require_detached_holder(site)
                },
            )
        })();
        result.map_err(|cause| {
            Box::new(RemovalFailure {
                cause,
                observed: self.site_at(&site.path),
                repaired: repair,
            })
        })
    }

    fn repair_deleted_files(&self) -> Result<()> {
        let deleted = self.run(Read, &["ls-files", "-v", "--deleted", "-z"], None)?;
        let mut names = Vec::new();
        for row in records(&deleted)? {
            if let Some(name) = row.strip_prefix("H ") {
                ensure(absent(&bounded(self.root(), name)?)?, "file reappeared")?;
                names.extend_from_slice(name.as_bytes());
                names.push(0);
            }
        }
        if !names.is_empty() {
            self.run(Write, &["checkout-index", "--stdin", "-z"], Some(&names))?;
        }
        ensure(
            self.site_risks()?.files_safe(),
            "partial removal requires manual recovery",
        )
    }

    pub(crate) fn undo_created_site(&self, site: &Site, plan: &CreateSite) -> Result<()> {
        let _guard = self.site_lock()?;
        let repo = self.open_site(site)?;
        if plan.checkout {
            ensure(
                repo.site_risks()?.files_safe(),
                "retaining changed checkout",
            )?;
        } else {
            for item in fs::read_dir(repo.root())? {
                ensure(item?.file_name() == ".git", "deferred checkout changed")?;
            }
            ensure(
                absent(&repo.git_dir().join("index"))?,
                "deferred checkout acquired an index",
            )?;
        }
        self.observe_site_change(
            "undo worktree creation",
            &site.path,
            None,
            site.head.as_deref(),
            site.branch.as_deref().as_slice(),
            || {
                let current = if site.locked.is_some() {
                    self.change_site_lock(site, None)?
                } else {
                    site.clone()
                };
                self.remove_verified_site(&current, !plan.checkout)?;
                if let CheckoutAt::New(_) = &plan.target {
                    self.forget_branch(&current)?;
                }
                Ok(())
            },
        )
    }

    fn forget_branch(&self, site: &Site) -> Result<RemovedBranch> {
        site.require_bound()?;
        let name = site
            .branch
            .clone()
            .ok_or_else(|| invalid("no owned branch"))?;
        let head = site
            .head
            .clone()
            .ok_or_else(|| invalid("missing branch tip"))?;
        ensure(
            site.common == self.common()
                && name.starts_with("refs/heads/")
                && self.site_at(&site.path)?.is_none()
                && absent(&site.path)?
                && !self
                    .worktree_sites()?
                    .iter()
                    .any(|s| s.branch.as_ref() == Some(&name)),
            "branch occupied",
        )?;
        self.observe_site_change(
            "remove worktree branch",
            &site.path,
            None,
            Some(&head),
            &[&name],
            || self.recovery_cas(&name, Some(&head), None),
        )?;
        Ok(RemovedBranch {
            common: site.common.clone(),
            name,
            head,
        })
    }

    /// None explicitly authorizes deleting this exact unmerged branch.
    pub fn remove_site_branch(
        &self,
        site: &Site,
        merged_into: Option<&str>,
    ) -> Result<RemovedBranch> {
        let _guard = self.site_lock()?;
        if let Some(target) = merged_into {
            ensure(
                self.recovery_ancestor(site.head.as_deref().unwrap_or(""), target)?,
                "branch not merged",
            )?;
        }
        self.forget_branch(site)
    }

    pub fn undo_site_branch_removal(&self, removed: &RemovedBranch) -> Result<()> {
        let _guard = self.lock()?;
        ensure(
            removed.common == self.common()
                && !self
                    .worktree_sites()?
                    .iter()
                    .any(|s| s.branch.as_ref() == Some(&removed.name)),
            "branch no longer available",
        )?;
        self.recovery_cas(&removed.name, None, Some(&removed.head))
    }

    pub fn initialize_submodules(&self, recursive: bool) -> Result<Vec<PathBuf>> {
        let _guard = self.lock()?;
        self.require(Network)?;
        self.materialize_links(recursive, 0, &BTreeSet::new())
    }

    pub(in crate::recovery) fn materialize_links(
        &self,
        recursive: bool,
        depth: u8,
        skipped: &BTreeSet<String>,
    ) -> Result<Vec<PathBuf>> {
        ensure(depth <= 16, "submodule depth exceeded")?;
        let links = self.run(Read, &["ls-files", "-s", "-z"], None)?;
        let mut checked = Vec::new();
        for row in records(&links)?
            .into_iter()
            .filter(|s| s.starts_with("160000 "))
        {
            let (meta, name) = row
                .split_once('\t')
                .ok_or_else(|| invalid("gitlink record missing"))?;
            if skipped.contains(name) {
                continue;
            }
            let oid = meta
                .split_whitespace()
                .nth(1)
                .ok_or_else(|| invalid("gitlink oid missing"))?;
            exact(oid)?;
            ensure(meta.ends_with(" 0"), "unmerged gitlink")?;
            let path = bounded(self.root(), name)?;
            ensure(
                crate::entry(&path)?.is_none_or(|m| m.is_dir()),
                "unsafe submodule target",
            )?;
            let mut opts = vec!["submodule", "update", "--init"];
            if !absent(&path.join(".git"))? {
                let child = self.at(&path)?;
                ensure(child.root() == path, "different submodule")?;
                if absent(&child.git_dir().join("index"))? {
                    for item in fs::read_dir(&path)? {
                        ensure(item?.file_name() == ".git", "unindexed submodule has files")?;
                    }
                    opts.extend(["--checkout", "--force"]);
                }
            }
            opts.extend(["--", name]);
            self.run(Network, &opts, None)?;
            let child = self.at(&path)?;
            ensure(
                child.root() == path
                    && child.head()?.as_deref() == Some(oid)
                    && !absent(&child.git_dir().join("index"))?,
                "submodule checkout incomplete",
            )?;
            checked.push(path);
            if recursive {
                checked.extend(child.materialize_links(true, depth + 1, &BTreeSet::new())?);
            }
        }
        Ok(checked)
    }
}
