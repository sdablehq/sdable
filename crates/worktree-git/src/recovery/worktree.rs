use super::*;
mod effects;
pub use effects::{SiteObservation, WorktreeObservation};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    pub path: PathBuf,
    pub common: PathBuf,
    pub main: bool,
    pub bare: bool,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub locked: Option<String>,
    pub prunable: Option<String>,
    pub created: Option<SystemTime>,
    pub present: bool,
    directory: Option<crate::DirectoryIdentity>,
    admin: Option<PathBuf>,
    registration: Option<crate::DirectoryIdentity>,
}

impl Site {
    pub(super) fn require_bound(&self) -> Result<()> {
        ensure(
            self.registration.is_some() && (!self.present || self.directory.is_some()),
            "missing checkout or registration identity",
        )
    }

    pub(super) fn same_resource(&self, other: &Site) -> bool {
        self.common == other.common
            && self.present == other.present
            && self.directory == other.directory
            && self.registration == other.registration
    }
}

#[derive(Clone, Debug)]
pub enum CheckoutAt {
    Detached,
    Existing(String),
    New(String),
}

#[derive(Clone, Debug)]
pub struct CreateSite {
    pub path: PathBuf,
    pub commit: String,
    pub target: CheckoutAt,
    pub checkout: bool,
    pub lock: Option<String>,
}

#[derive(Debug)]
pub struct CreationFailure {
    pub failed_member: usize,
    pub cause: Failure,
    pub rollback: Vec<(Site, Result<()>)>,
    pub remaining: Result<Option<Site>>,
}

// Read-only listings can describe an unbound checkout even on platforms
// that cannot issue a directory identity.
fn identity(meta: &fs::Metadata) -> Option<crate::DirectoryIdentity> {
    crate::DirectoryIdentity::read(meta).ok()
}

fn reason(field: &str) -> String {
    field.split_once(' ').map_or("", |(_, r)| r).to_owned()
}

impl Repository {
    pub(super) fn require_site_identity(&self) -> Result<()> {
        self.require(Write)?;
        crate::DirectoryIdentity::require().map_err(|_| Failure::IdentityUnavailable)
    }

    pub(super) fn site_lock(&self) -> Result<impl Drop + use<>> {
        self.require_site_identity()?;
        self.lock()
    }

    /// Compare successive values to observe registrations, branch or lock changes.
    pub fn worktree_sites(&self) -> Result<Vec<Site>> {
        let listing = self.run(Read, &["worktree", "list", "--porcelain", "-z"], None)?;
        let mut admins = BTreeMap::new();
        let parent = self.common().join("worktrees");
        if let Some(meta) = crate::entry(&parent)? {
            ensure(meta.is_dir(), "unsafe administration root")?;
            for item in fs::read_dir(parent)? {
                let dir = item?.path();
                ensure(
                    fs::symlink_metadata(&dir)?.is_dir(),
                    "unsafe worktree registration",
                )?;
                let marker = dir.join("gitdir");
                if absent(&marker)? {
                    continue;
                }
                let raw = crate::registration::read_state::<Failure>(&marker)
                    .map_err(|e| invalid(e.to_string()))?;
                let link = dir.join(raw.trim_end_matches(['\n', '\r']));
                let candidate = link.parent().ok_or_else(|| invalid("invalid backlink"))?;
                let path = crate::resolve_cleanup_path::<Failure>(candidate)
                    .map_err(|e| invalid(e.to_string()))?;
                ensure(
                    admins.insert(path, dir).is_none(),
                    "duplicate worktree claims",
                )?;
            }
        }
        let fields = records(&listing)?;
        let mut result = Vec::new();
        for group in fields.split(|s| s.is_empty()).filter(|g| !g.is_empty()) {
            let raw = group[0]
                .strip_prefix("worktree ")
                .ok_or_else(|| invalid("invalid worktree"))?;
            let main = result.is_empty();
            let bare = group.contains(&"bare");
            let mut path = PathBuf::from(raw);
            if main && !bare && self.git_dir() == self.common() {
                path = self.root().to_owned();
            }
            let admin = if main {
                Some(self.common().to_owned())
            } else {
                admins.remove(&path)
            };
            let reg = admin.as_ref().map(fs::symlink_metadata).transpose()?;
            let dir = crate::entry(&path)?;
            let mut site = Site {
                path,
                main,
                bare,
                common: self.common().to_owned(),
                branch: None,
                head: None,
                locked: None,
                prunable: None,
                present: dir.is_some(),
                directory: dir.filter(|d| d.is_dir()).as_ref().and_then(identity),
                admin,
                registration: reg.as_ref().and_then(identity),
                created: reg.and_then(|m| m.created().ok()),
            };
            for f in group {
                if let Some(oid) = f.strip_prefix("HEAD ") {
                    if !oid.bytes().all(|b| b == b'0') {
                        exact(oid)?;
                        site.head = Some(oid.to_owned());
                    }
                } else if let Some(b) = f.strip_prefix("branch ") {
                    site.branch = Some(b.to_owned());
                } else if *f == "locked" || f.starts_with("locked ") {
                    site.locked = Some(reason(f));
                } else if *f == "prunable" || f.starts_with("prunable ") {
                    site.prunable = Some(reason(f));
                }
            }
            result.push(site);
        }
        ensure(!result.is_empty(), "empty worktree listing")?;
        Ok(result)
    }

    pub fn site_at(&self, path: &Path) -> Result<Option<Site>> {
        let mut matches = self
            .worktree_sites()?
            .into_iter()
            .filter(|s| s.path == path);
        let first = matches.next();
        ensure(matches.next().is_none(), "ambiguous registration")?;
        Ok(first)
    }

    pub(super) fn require_site(&self, path: &Path) -> Result<Site> {
        self.site_at(path)?
            .ok_or_else(|| invalid("registration missing"))
    }

    pub(super) fn open_site(&self, site: &Site) -> Result<Repository> {
        ensure(
            !site.bare
                && site.present
                && site.directory.is_some()
                && site.registration.is_some()
                && self.require_site(&site.path)? == *site,
            "worktree identity changed or unavailable",
        )?;
        let repo = self.at(&site.path)?;
        ensure(
            repo.root() == site.path
                && repo.common() == self.common()
                && Some(repo.git_dir()) == site.admin.as_deref()
                && repo.head()? == site.head,
            "worktree backlink or HEAD changed",
        )?;
        Ok(repo)
    }

    pub(super) fn vacant_destination(&self, path: &Path) -> Result<()> {
        ensure(
            path.is_absolute()
                && !path.starts_with(self.common())
                && crate::resolve_cleanup_path::<Failure>(path)
                    .map_err(|e| invalid(e.to_string()))?
                    == path
                && absent(path)?
                && self.site_at(path)?.is_none(),
            "unsafe or occupied destination",
        )
    }

    pub fn create_site(&self, plan: &CreateSite) -> Result<Site> {
        let _guard = self.site_lock()?;
        self.add_site(plan)
    }

    pub(super) fn add_site(&self, plan: &CreateSite) -> Result<Site> {
        self.require_site_identity()?;
        self.vacant_destination(&plan.path)?;
        exact(&plan.commit)?;
        ensure(
            self.resolve(&plan.commit)? == plan.commit,
            "inexact start commit",
        )?;
        let mut args = vec!["worktree", "add"];
        if let Some(reason) = plan.lock.as_deref() {
            ensure(
                !reason.is_empty() && !reason.contains(['\n', '\r']),
                "invalid lock reason",
            )?;
            args.extend(["--lock", "--reason", reason]);
        }
        if !plan.checkout {
            args.push("--no-checkout");
        }
        let mut base = plan.commit.as_str();
        let branch = match &plan.target {
            CheckoutAt::Detached => {
                args.push("--detach");
                None
            }
            CheckoutAt::New(name) => {
                args.extend(["-b", name.as_str()]);
                Some(self.recovery_branch(name)?)
            }
            CheckoutAt::Existing(name) => {
                let reference = self.recovery_branch(name)?;
                ensure(
                    self.recovery_ref(&reference)?.as_ref() == Some(&plan.commit),
                    "branch start changed",
                )?;
                base = name;
                Some(reference)
            }
        };
        args.extend(["--", path_str(&plan.path)?, base]);
        let command = match self.run(Write, &args, None) {
            Err(
                error @ Failure::Interrupted {
                    dispatched: false, ..
                },
            ) => return Err(error),
            result => result,
        };
        self.observe_site_change(
            "worktree add",
            &plan.path,
            None,
            Some(&plan.commit),
            branch.as_deref().as_slice(),
            || {
                command?;
                let site = self.require_site(&plan.path)?;
                ensure(
                    site.head.as_ref() == Some(&plan.commit)
                        && site.branch == branch
                        && site.locked == plan.lock,
                    "checkout result differs from requested identity",
                )?;
                let repo = self.open_site(&site)?;
                if plan.checkout {
                    repo.run(
                        Write,
                        &["diff-index", "--quiet", "--cached", &plan.commit, "--"],
                        None,
                    )?;
                    repo.run(Write, &["diff-files", "--quiet", "--"], None)?;
                }
                Ok(site)
            },
        )
    }

    pub fn switch_site(&self, site: &Site, branch: &str, create: bool) -> Result<Site> {
        let _guard = self.site_lock()?;
        let repo = self.open_site(site)?;
        let full = self.recovery_branch(branch)?;
        let expected = if create {
            site.head.clone()
        } else {
            self.recovery_ref(&full)?
        };
        ensure(expected.is_some(), "unknown switch target")?;
        let mut args = vec!["switch", "--no-guess"];
        if create {
            args.push("-c");
        }
        args.push(branch);
        self.observe_site_change(
            "switch branch",
            &site.path,
            None,
            expected.as_deref(),
            &[&full],
            || {
                repo.run(Write, &args, None)?;
                let now = self.require_site(&site.path)?;
                ensure(
                    now.same_resource(site)
                        && now.branch.as_ref() == Some(&full)
                        && now.head == expected,
                    "branch switch incomplete",
                )?;
                Ok(now)
            },
        )
    }

    pub fn set_site_lock(&self, site: &Site, reason: Option<&str>) -> Result<Site> {
        let _guard = self.site_lock()?;
        self.change_site_lock(site, reason)
    }

    pub(super) fn change_site_lock(&self, site: &Site, reason: Option<&str>) -> Result<Site> {
        site.require_bound()?;
        ensure(
            !site.main && self.require_site(&site.path)? == *site,
            "stale registration",
        )?;
        let path = path_str(&site.path)?;
        if let Some(value) = reason {
            ensure(
                !value.is_empty() && !value.contains(['\n', '\r']),
                "invalid lock reason",
            )?;
        }
        self.observe_site_change(
            "change worktree lock",
            &site.path,
            None,
            site.head.as_deref(),
            site.branch.as_deref().as_slice(),
            || {
                if let Some(value) = reason {
                    self.run(
                        Write,
                        &["worktree", "lock", "--reason", value, "--", path],
                        None,
                    )?;
                } else {
                    self.run(Write, &["worktree", "unlock", "--", path], None)?;
                }
                let after = self.require_site(&site.path)?;
                let mut expected = site.clone();
                expected.locked = reason.map(str::to_owned);
                // Prunability can change with the lock on an absent checkout.
                expected.prunable = after.prunable.clone();
                ensure(after == expected, "lock change incomplete")?;
                Ok(after)
            },
        )
    }

    pub fn move_site(&self, site: &Site, destination: &Path) -> Result<Site> {
        let _guard = self.site_lock()?;
        self.relocate_site(site, destination)
    }

    pub(super) fn relocate_site(&self, site: &Site, destination: &Path) -> Result<Site> {
        self.open_site(site)?;
        self.vacant_destination(destination)?;
        let from = path_str(&site.path)?;
        let to = path_str(destination)?;
        self.observe_site_change(
            "move worktree",
            destination,
            Some(&site.path),
            site.head.as_deref(),
            site.branch.as_deref().as_slice(),
            || {
                self.run(Write, &["worktree", "move", "--", from, to], None)?;
                let after = self.require_site(destination)?;
                ensure(
                    after.same_resource(site)
                        && after.branch == site.branch
                        && after.head == site.head
                        && self.site_at(&site.path)?.is_none(),
                    "worktree move incomplete",
                )?;
                self.open_site(&after)?;
                Ok(after)
            },
        )
    }

    pub fn repair_site(&self, original: &Site, path: &Path) -> Result<Site> {
        let _guard = self.site_lock()?;
        original.require_bound()?;
        let admin = original
            .admin
            .as_deref()
            .ok_or_else(|| invalid("unknown registration"))?;
        let registered = fs::symlink_metadata(admin)?;
        ensure(
            original.common == self.common()
                && !original.main
                && registered.is_dir()
                && identity(&registered) == original.registration
                && original.directory.is_some()
                && original.directory == identity(&fs::symlink_metadata(path)?)
                && path.canonicalize()? == path,
            "moved directory not recognized",
        )?;
        let target = path_str(path)?;
        self.observe_site_change(
            "repair worktree",
            path,
            Some(&original.path),
            original.head.as_deref(),
            original.branch.as_deref().as_slice(),
            || {
                self.run(Write, &["worktree", "repair", "--", target], None)?;
                let repaired = self.require_site(path)?;
                ensure(
                    repaired.same_resource(original)
                        && repaired.branch == original.branch
                        && repaired.head == original.head,
                    "registration repair uncertain",
                )?;
                self.open_site(&repaired)?;
                Ok(repaired)
            },
        )
    }

    pub fn prune_site(&self, expected: &Site) -> Result<()> {
        let _guard = self.site_lock()?;
        self.prune_absent(expected)
    }

    // --all includes the very HEAD being removed, plus disposable checkpoint refs.
    pub(super) fn durable_holder(&self, head: &str) -> Result<bool> {
        exact(head)?;
        Ok(self
            .text(
                Read,
                &[
                    "rev-list",
                    "-1",
                    head,
                    "--not",
                    "--branches",
                    "--tags",
                    "--remotes",
                ],
            )?
            .is_empty())
    }

    pub(super) fn require_detached_holder(&self, site: &Site) -> Result<()> {
        if site.branch.is_none() {
            let head = site
                .head
                .as_deref()
                .ok_or_else(|| invalid("unknown detached HEAD"))?;
            if !self.durable_holder(head)? {
                return Err(invalid(format!(
                    "detached commit {head} requires a durable ref"
                )));
            }
        }
        Ok(())
    }

    pub(super) fn prune_absent(&self, expected: &Site) -> Result<()> {
        ensure(
            !expected.main
                && expected.locked.is_none()
                && !expected.present
                && expected.registration.is_some()
                && expected.prunable.is_some()
                && self.require_site(&expected.path)? == *expected
                && absent(&expected.path)?,
            "registration is not a verified missing worktree",
        )?;
        self.require_detached_holder(expected)?;
        let path = path_str(&expected.path)?;
        self.observe_site_change(
            "prune registration",
            &expected.path,
            None,
            expected.head.as_deref(),
            expected.branch.as_deref().as_slice(),
            || {
                self.run(Write, &["worktree", "remove", "--force", "--", path], None)?;
                ensure(
                    self.site_at(&expected.path)?.is_none(),
                    "registration retained",
                )?;
                self.require_detached_holder(expected)
            },
        )
    }

    /// Resume an interrupted rebuild only if the same checkout still owns the path.
    pub fn rebuild_site(&self, original: &Site) -> Result<Site> {
        let _guard = self.site_lock()?;
        original.require_bound()?;
        ensure(
            !original.main && original.common == self.common(),
            "archive repository mismatch",
        )?;
        let commit = original
            .head
            .clone()
            .ok_or_else(|| invalid("archive has no HEAD"))?;
        let mut pruned = false;
        if let Some(current) = self.site_at(&original.path)? {
            ensure(
                current.head == original.head
                    && current.branch == original.branch
                    && current.registration == original.registration,
                "registration replaced",
            )?;
            if current.present {
                self.open_site(&current)?;
                ensure(current.directory == original.directory, "checkout replaced")?;
                return Ok(current);
            }
            self.prune_absent(&current)?;
            pruned = true;
        }
        let rebuild = || {
            let target = match original.branch.as_deref() {
                None => CheckoutAt::Detached,
                Some(full) => {
                    let name = full
                        .strip_prefix("refs/heads/")
                        .ok_or_else(|| invalid("invalid branch"))?;
                    if self.recovery_ref(full)?.is_some() {
                        CheckoutAt::Existing(name.to_owned())
                    } else {
                        CheckoutAt::New(name.to_owned())
                    }
                }
            };
            self.add_site(&CreateSite {
                path: original.path.clone(),
                commit: commit.clone(),
                target,
                checkout: true,
                lock: None,
            })
        };
        if pruned {
            self.observe_site_change(
                "rebuild after pruning",
                &original.path,
                None,
                Some(&commit),
                original.branch.as_deref().as_slice(),
                rebuild,
            )
        } else {
            rebuild()
        }
    }
}

/// Each member is a separate repository transaction. Failed members remain inspectable.
pub fn create_sites(
    plans: &[(&Repository, CreateSite)],
) -> std::result::Result<Vec<Site>, Box<CreationFailure>> {
    for (i, (repo, plan)) in plans.iter().enumerate() {
        if let Err(cause) = repo.require_site_identity() {
            return Err(Box::new(CreationFailure {
                failed_member: i,
                cause,
                rollback: Vec::new(),
                remaining: repo.site_at(&plan.path),
            }));
        }
    }
    let mut done = Vec::new();
    for (i, (repo, plan)) in plans.iter().enumerate() {
        match repo.create_site(plan) {
            Ok(site) => done.push(site),
            Err(cause) => {
                let mut rollback = Vec::new();
                for (site, (owner, request)) in done.into_iter().zip(plans.iter()).rev() {
                    let result = owner.undo_created_site(&site, request);
                    rollback.push((site, result));
                }
                return Err(Box::new(CreationFailure {
                    failed_member: i,
                    cause,
                    rollback,
                    remaining: repo.site_at(&plan.path),
                }));
            }
        }
    }
    Ok(done)
}
