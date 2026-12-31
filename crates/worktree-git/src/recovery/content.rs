use super::*;

mod removal;
pub use removal::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SparseRules {
    pub cone: bool,
    pub patterns: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct PreparedSite {
    site: Site,
    pub template_used: bool,
}

impl PreparedSite {
    pub fn site(&self) -> &Site {
        &self.site
    }
}

impl Repository {
    pub fn sparse_rules(&self) -> Result<Option<SparseRules>> {
        let boolean = |key| {
            self.text(
                Read,
                &["config", "--type=bool", "--default=false", "--get", key],
            )
        };
        if boolean("core.sparseCheckout")? != "true" {
            return Ok(None);
        }
        Ok(Some(SparseRules {
            cone: boolean("core.sparseCheckoutCone")? == "true",
            patterns: self
                .text(Read, &["sparse-checkout", "list"])?
                .lines()
                .map(str::to_owned)
                .collect(),
        }))
    }

    pub fn sparse_site(&self, plan: &CreateSite, rules: &SparseRules) -> Result<Site> {
        let _guard = self.site_lock()?;
        let mut deferred = plan.clone();
        deferred.checkout = false;
        let site = self.add_site(&deferred)?;
        let branch = site.branch.clone();
        self.observe_site_change(
            "sparse checkout",
            &plan.path,
            None,
            Some(&plan.commit),
            branch.as_deref().as_slice(),
            || {
                let repo = self.open_site(&site)?;
                repo.apply_sparse(Some(rules))?;
                repo.run(Write, &["checkout"], None)?;
                repo.verify_sparse()?;
                ensure(
                    repo.head()?.as_ref() == Some(&plan.commit),
                    "sparse checkout moved",
                )?;
                self.open_site(&site)?;
                Ok(site)
            },
        )
    }

    pub fn set_sparse_rules(&self, rules: Option<&SparseRules>) -> Result<Option<SparseRules>> {
        let _guard = self.lock()?;
        self.apply_sparse(rules)?;
        self.verify_sparse()?;
        self.sparse_rules()
    }

    fn apply_sparse(&self, rules: Option<&SparseRules>) -> Result<()> {
        if let Some(rules) = rules {
            let mode = if rules.cone { "--cone" } else { "--no-cone" };
            let mut input = String::new();
            for pattern in &rules.patterns {
                ensure(
                    !pattern.contains(['\0', '\n', '\r']),
                    "invalid sparse input",
                )?;
                if rules.cone {
                    relative(pattern)?;
                }
                input.push_str(pattern);
                input.push('\n');
            }
            self.run(
                Write,
                &["sparse-checkout", "set", mode, "--stdin"],
                Some(input.as_bytes()),
            )?;
        } else {
            self.run(Write, &["sparse-checkout", "disable"], None)?;
        }
        Ok(())
    }

    fn verify_sparse(&self) -> Result<()> {
        for row in records(&self.run(Read, &["ls-files", "-t", "-z"], None)?)? {
            if let Some(name) = row.strip_prefix("S ") {
                ensure(
                    absent(&bounded(self.root(), name)?)?,
                    "skipped path was materialized",
                )?;
            }
        }
        Ok(())
    }

    /// Expand the repository's .worktreeinclude only against ignored, untracked files.
    pub fn included_files(&self) -> Result<Vec<String>> {
        let include = self.root().join(".worktreeinclude");
        let Some(meta) = crate::entry(&include)? else {
            return Ok(Vec::new());
        };
        ensure(
            meta.is_file() && meta.len() <= 262144,
            "invalid .worktreeinclude",
        )?;
        let contents = fs::read_to_string(&include)?;
        let mut names = Vec::new();
        let mut opts = vec!["ls-files", "--others", "--ignored", "-z"];
        for line in contents
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.starts_with('#'))
        {
            if line.starts_with('!') || line.contains(['*', '?']) {
                opts.extend(["--exclude", line]);
            } else {
                let path = line.trim_start_matches("./").trim_matches('/');
                relative(path)?;
                names.push(Path::new(path));
            }
        }
        let patterns = if opts.len() > 4 {
            self.run(Read, &opts, None)?
        } else {
            Vec::new()
        };
        let matches: BTreeSet<_> = records(&patterns)?.into_iter().collect();
        let ignored = self.run(
            Read,
            &[
                "ls-files",
                "-z",
                "--others",
                "--ignored",
                "--exclude-standard",
            ],
            None,
        )?;
        let sites = self.worktree_sites()?;
        let mut selected = Vec::new();
        for name in records(&ignored)? {
            if !matches.contains(name) && !names.iter().any(|p| Path::new(name).starts_with(p)) {
                continue;
            }
            let src = bounded(self.root(), name)?;
            if sites
                .iter()
                .any(|s| s.path != self.root() && src.starts_with(&s.path))
            {
                continue;
            }
            if fs::symlink_metadata(src)?.is_file() {
                selected.push(name.to_owned());
            }
        }
        Ok(selected)
    }

    /// Copies use create-new semantics. A link is allowed only to an explicitly selected directory.
    pub fn seed_site(&self, site: &Site, shared: &[String]) -> Result<Vec<String>> {
        let _guard = self.site_lock()?;
        let dest = self.open_site(site)?;
        let sites = self.worktree_sites()?;
        self.observe_site_change(
            "seed worktree",
            &site.path,
            None,
            site.head.as_deref(),
            site.branch.as_deref().as_slice(),
            || {
                let mut written = Vec::new();
                for name in shared {
                    let src = bounded(self.root(), name)?;
                    let dst = bounded(dest.root(), name)?;
                    ensure(
                        fs::symlink_metadata(&src)?.is_dir()
                            && absent(&dst)?
                            && !sites.iter().any(|s| {
                                s.path != self.root()
                                    && (src.starts_with(&s.path) || s.path.starts_with(&src))
                            }),
                        "unsafe shared directory",
                    )?;
                    ensure(
                        dest.run(Read, &["ls-files", "-z", "--", name], None)?
                            .is_empty(),
                        "tracked link destination",
                    )?;
                    ensure(!name.contains(['\n', '\r']), "invalid exclude")?;
                    let exclude = self.common().join("info/exclude");
                    let info = self.common().join("info");
                    fs::create_dir_all(&info)?;
                    ensure(
                        info.canonicalize()? == info
                            && crate::entry(&exclude)?.is_none_or(|m| m.is_file()),
                        "invalid exclude file",
                    )?;
                    use std::io::Write as _;
                    let mut file = fs::OpenOptions::new()
                        .append(true)
                        .create(true)
                        .open(&exclude)?;
                    let mut rule = String::from("\n/");
                    for c in name.chars() {
                        if "\\*?[] ".contains(c) {
                            rule.push('\\');
                        }
                        rule.push(c);
                    }
                    writeln!(file, "{rule}")?;
                    if let Some(parent) = dst.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    #[cfg(unix)]
                    std::os::unix::fs::symlink(&src, &dst)?;
                    #[cfg(windows)]
                    std::os::windows::fs::symlink_dir(&src, &dst)?;
                    ensure(fs::read_link(&dst)? == src, "shared link not created")?;
                    written.push(name.clone());
                }
                for name in self.included_files()? {
                    if shared.iter().any(|s| Path::new(&name).starts_with(s)) {
                        continue;
                    }
                    let source = bounded(self.root(), &name)?;
                    let destination = bounded(dest.root(), &name)?;
                    if !absent(&destination)? {
                        continue;
                    }
                    if let Some(parent) = destination.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    let mut dst = fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&destination)?;
                    let mut src = fs::File::open(&source)?;
                    dst.set_permissions(src.metadata()?.permissions())?;
                    std::io::copy(&mut src, &mut dst)?;
                    written.push(name);
                }
                self.open_site(site)?;
                Ok(written)
            },
        )
    }

    /// Reuse regular tracked files only after proving the template and its index clean.
    fn template_seed(&self, template: &Site, commit: &str, staging: &Path) -> Result<()> {
        let src = self.open_site(template)?;
        ensure(
            template.head.as_deref() == Some(commit)
                && src.sparse_rules()?.is_none()
                && src.site_risks()?.files_safe(),
            "template is not reusable",
        )?;
        for row in records(&src.run(Read, &["ls-files", "--stage", "-z"], None)?)? {
            let (mode, name) = row
                .split_once('\t')
                .ok_or_else(|| invalid("invalid index"))?;
            ensure(mode.starts_with("100"), "non-file template member")?;
            let from = bounded(src.root(), name)?;
            ensure(
                fs::symlink_metadata(&from)?.is_file(),
                "unexpected template entry",
            )?;
            let dest = bounded(staging, name)?;
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(from, dest)?;
        }
        Ok(())
    }

    pub fn prepare_site(
        &self,
        path: &Path,
        commit: &str,
        owner: &str,
        template: Option<&Site>,
    ) -> Result<PreparedSite> {
        let _guard = self.site_lock()?;
        let site = self.add_site(&CreateSite {
            path: path.to_owned(),
            commit: commit.to_owned(),
            checkout: false,
            lock: Some(owner.to_owned()),
            target: CheckoutAt::Detached,
        })?;
        self.observe_site_change("prepare worktree", path, None, Some(commit), &[], || {
            let repo = self.open_site(&site)?;
            let mut template_used = false;
            if let Some(template) = template {
                let temp = tempfile::tempdir_in(repo.git_dir())?;
                if self.template_seed(template, commit, temp.path()).is_ok() {
                    for item in fs::read_dir(temp.path())? {
                        let item = item?;
                        let dest = path.join(item.file_name());
                        ensure(absent(&dest)?, "template destination occupied")?;
                        fs::rename(item.path(), dest)?;
                    }
                    repo.run(Write, &["read-tree", commit], None)?;
                    template_used = true;
                }
            }
            if !template_used {
                repo.run(Write, &["read-tree", "--reset", "-u", commit], None)?;
            }
            ensure(
                repo.site_risks()?.files_safe(),
                "unverified prepared checkout",
            )?;
            self.open_site(&site)?;
            Ok(PreparedSite {
                site,
                template_used,
            })
        })
    }

    pub fn refresh_prepared(&self, prepared: &PreparedSite, commit: &str) -> Result<PreparedSite> {
        let _guard = self.site_lock()?;
        let repo = self.open_site(&prepared.site)?;
        exact(commit)?;
        ensure(repo.site_risks()?.files_safe(), "prepared checkout changed")?;
        self.observe_site_change(
            "refresh prepared worktree",
            &prepared.site.path,
            None,
            Some(commit),
            &[],
            || {
                repo.run(Write, &["reset", "--keep", commit], None)?;
                let site = self.require_site(repo.root())?;
                ensure(
                    site.head.as_deref() == Some(commit)
                        && site.same_resource(&prepared.site)
                        && site.locked == prepared.site.locked
                        && site.branch.is_none(),
                    "prepared tip update uncertain",
                )?;
                Ok(PreparedSite {
                    site,
                    template_used: prepared.template_used,
                })
            },
        )
    }

    pub fn promote_prepared(
        &self,
        prepared: &PreparedSite,
        path: &Path,
        branch: &str,
    ) -> Result<Site> {
        let _guard = self.site_lock()?;
        let full = self.recovery_branch(branch)?;
        ensure(self.recovery_ref(&full)?.is_none(), "branch exists")?;
        ensure(
            self.open_site(&prepared.site)?.site_risks()?.files_safe(),
            "prepared checkout changed",
        )?;
        self.vacant_destination(path)?;
        let unlocked = self.change_site_lock(&prepared.site, None)?;
        self.observe_site_change(
            "promote prepared worktree",
            path,
            Some(&prepared.site.path),
            prepared.site.head.as_deref(),
            &[&full],
            || {
                let moved = self.relocate_site(&unlocked, path)?;
                let repo = self.open_site(&moved)?;
                repo.run(Write, &["switch", "-c", branch], None)?;
                let site = self.require_site(path)?;
                ensure(
                    site.same_resource(&prepared.site)
                        && site.branch.as_ref() == Some(&full)
                        && site.head == prepared.site.head,
                    "promotion incomplete",
                )?;
                Ok(site)
            },
        )
    }

    pub fn discard_prepared(&self, prepared: &PreparedSite) -> Result<()> {
        let _guard = self.site_lock()?;
        let repo = self.open_site(&prepared.site)?;
        let risk = repo.site_risks()?;
        ensure(
            risk.files_safe() && !risk.unique_detached,
            "prepared checkout has local work",
        )?;
        let unlocked = self.change_site_lock(&prepared.site, None)?;
        self.observe_site_change(
            "discard prepared worktree",
            &unlocked.path,
            None,
            unlocked.head.as_deref(),
            &[],
            || self.remove_verified_site(&unlocked, false),
        )
    }

    /// Recheck the selected tracking ref after an optional authorized refresh.
    pub fn fast_forward_site(
        &self,
        site: &Site,
        remote: &str,
        branch: &str,
        refresh: bool,
    ) -> Result<Site> {
        let _guard = self.site_lock()?;
        argument(remote)?;
        self.recovery_branch(branch)?;
        let repo = self.open_site(site)?;
        let tracking = format!("refs/remotes/{remote}/{branch}");
        self.run(Read, &["check-ref-format", &tracking], None)?;
        let mut refs = vec![tracking.as_str()];
        refs.extend(site.branch.as_deref());
        self.observe_site_change(
            "fast-forward worktree",
            &site.path,
            None,
            site.head.as_deref(),
            &refs,
            || {
                if refresh {
                    self.run(
                        Network,
                        &[
                            "fetch",
                            "--no-tags",
                            "--no-recurse-submodules",
                            "--",
                            remote,
                            &format!("+refs/heads/{branch}:{tracking}"),
                        ],
                        None,
                    )?;
                }
                let new = self.resolve(&tracking)?;
                let old = site
                    .head
                    .as_deref()
                    .ok_or_else(|| invalid("missing baseline"))?;
                ensure(
                    self.recovery_ancestor(old, &new)?
                        && repo.site_risks()?.sync_safe()
                        && self.require_site(&site.path)? == *site,
                    "dirty, diverged or replaced baseline",
                )?;
                let plan = crate::transition::FastForward {
                    branch: site.branch.as_deref(),
                    target: &new,
                };
                if old != new {
                    plan.run(
                        true,
                        || invalid("invalid target"),
                        |args| repo.run(Write, args, None),
                    )?;
                }
                let actual = self.require_site(&site.path)?;
                ensure(
                    actual.same_resource(site)
                        && plan.landed(actual.branch.as_deref(), actual.head.as_deref()),
                    "fast-forward uncertain",
                )?;
                Ok(actual)
            },
        )
    }
}
