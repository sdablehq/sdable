//! Repository creation, configuration and reference operations.
use crate::{native::*, valid_oid};
use Access::{Network, Read, Write};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// Parse --null --get-regexp without silently dropping a driver or hook.
/// Unrepresentable keys cannot be overridden safely with a command-line -c.
pub(crate) fn parse_settings(
    bytes: &[u8],
) -> std::result::Result<Vec<(String, Option<String>)>, &'static str> {
    let raw = std::str::from_utf8(bytes).map_err(|_| "undecodable Git settings")?;
    if !raw.ends_with('\0') {
        return Err("incomplete Git settings");
    }
    raw.split_terminator('\0')
        .map(|kv| {
            let (name, value) = kv
                .split_once('\n')
                .map_or((kv, None), |(n, v)| (n, Some(v.to_owned())));
            if name.is_empty() || name.contains(['=', '\r']) {
                return Err("unrepresentable Git setting");
            }
            Ok((name.to_owned(), value))
        })
        .collect()
}

#[derive(Default)]
pub struct CloneOptions<'a> {
    pub branch: Option<&'a str>,
    pub depth: Option<u32>,
    pub blobless: bool,
    pub no_checkout: bool,
    pub expected: Option<&'a str>,
    pub reuse: bool,
    /// Only used for a confirmed authentication rejection in a private clone.
    pub alternate_url: Option<&'a str>,
}
impl Runtime {
    fn provision(&self, cwd: &Path, access: Access, args: &[&str]) -> Result<()> {
        let mut c = Command::new(&self.program);
        crate::command::prepare(&mut c, cwd, args, true);
        self.bind(&mut c, access)?;
        c.args(args);
        let out = self.execute(c, None)?;
        if !out.status.success() {
            return Err(Failure::exit(args[0], out));
        }
        Ok(())
    }

    /// Initialize a new or existing project directory. Never reinitialize a repository.
    pub fn init(
        &self,
        path: &Path,
        branch: Option<&str>,
        bare: bool,
        initial: Option<&str>,
    ) -> Result<Repository> {
        if bare && initial.is_some() {
            return Err(invalid("bare repository has no checkout"));
        }
        if let Some(name) = branch {
            argument(name)?;
        }
        crate::query::initialize(path, branch, bare, true, false, |args| {
            self.provision(path, Write, args)
        })
        .map_err(crate::query::native_error)?;
        let repo = self.open(path, Write)?;
        if repo.root() != path.canonicalize()? || repo.is_bare() != bare {
            return Err(invalid("initialization mismatch"));
        }
        if let Some(msg) = initial {
            repo.run(
                Write,
                &["commit", "--allow-empty", "-F", "-"],
                Some(msg.as_bytes()),
            )?;
            repo.resolve("HEAD")?;
        }
        Ok(repo)
    }

    /// The destination and both transports must be explicitly authorized.
    pub fn clone_into(
        &self,
        url: &str,
        path: &Path,
        plan: &CloneOptions<'_>,
    ) -> Result<Repository> {
        argument(url)?;
        let name = path
            .file_name()
            .ok_or_else(|| invalid("missing destination"))?;
        let parent = path
            .parent()
            .ok_or_else(|| invalid("missing parent"))?
            .canonicalize()?;
        let dest = parent.join(name);
        if let Some(meta) = crate::entry(&dest)? {
            if !plan.reuse || !meta.is_dir() {
                return Err(invalid("destination already exists"));
            }
            let r = self.open(&dest, Network)?;
            if r.root() != dest || r.config("remote.origin.url")?.as_deref() != Some(url) {
                return Err(invalid("clone identity mismatch"));
            }
            if let Some(oid) = plan.expected {
                r.require_head(Some(oid))?;
            }
            if let Some(branch) = plan.branch
                && r.resolve(branch)? != r.resolve("HEAD")?
            {
                return Err(invalid("clone branch changed"));
            }
            return Ok(r);
        }
        let temp = tempfile::tempdir_in(&parent)?;
        let mut args = vec!["clone", "--progress"];
        if let Some(b) = plan.branch {
            argument(b)?;
            args.extend(["--branch", b]);
        }
        let depth = plan.depth.map(|v| v.to_string());
        if let Some(d) = &depth {
            args.extend(["--depth", d]);
        }
        if plan.blobless {
            args.push("--filter=blob:none");
        }
        if plan.no_checkout {
            args.push("--no-checkout");
        }
        args.extend(["--", url, "primary"]);
        let dir = match self.provision(temp.path(), Network, &args) {
            Ok(()) => "primary",
            Err(Failure::Git { ref detail, .. })
                if plan.blobless
                    && (detail.contains("unknown option") && detail.contains("filter")
                        || detail.contains("filtering not supported")) =>
            {
                args.retain(|arg| *arg != "--filter=blob:none");
                args.pop();
                args.push("complete");
                self.provision(temp.path(), Network, &args)?;
                "complete"
            }
            Err(ref e)
                if plan
                    .alternate_url
                    .is_some_and(|other| crate::probe::may_switch(url, other, e)) =>
            {
                args.truncate(args.len() - 2);
                let next = plan
                    .alternate_url
                    .ok_or_else(|| invalid("missing alternate"))?;
                argument(next)?;
                args.extend([next, "alternate"]);
                self.provision(temp.path(), Network, &args)?;
                "alternate"
            }
            Err(e) => return Err(e),
        };
        let staging = temp.path().join(dir);
        let r = self.open(&staging, Network)?;
        if r.root() != staging {
            return Err(invalid("clone root mismatch"));
        }
        if let Some(oid) = plan.expected {
            r.require_head(Some(oid))?;
        }
        if crate::entry(&dest)?.is_some() {
            return Err(invalid("clone destination became occupied"));
        }
        fs::rename(staging, &dest)?;
        self.open(&dest, Network)
    }

    /// Explicit opt-in for an ownership exception. Does not run discovery in the untrusted tree.
    pub fn trust_directory(&self, path: &Path) -> Result<()> {
        let path = path.canonicalize()?;
        let dir = tempfile::tempdir()?;
        self.provision(
            dir.path(),
            Write,
            &[
                "config",
                "--global",
                "--add",
                "safe.directory",
                path.to_str()
                    .ok_or_else(|| invalid("non UTF-8 directory"))?,
            ],
        )?;
        self.open(&path, Read).map(|_| ())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    pub name: String,
    pub oid: String,
    pub symbolic: Option<String>,
    pub upstream: Option<String>,
    pub checkout: Option<PathBuf>,
}
#[derive(Debug)]
pub struct RefPage {
    pub token: String,
    pub total: usize,
    pub entries: Vec<Reference>,
}
#[derive(Debug)]
pub enum RefEdit<'a> {
    Create(&'a str, &'a str),
    Update(&'a str, &'a str, &'a str),
    Delete(&'a str, &'a str),
    Verify(&'a str, &'a str),
}
#[derive(Clone, Copy)]
pub enum Setting<'a> {
    Replace(&'a str),
    Add(&'a str),
    Unset,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchState {
    pub branch: Option<String>,
    pub head: Option<String>,
}
pub enum Switch<'a> {
    Local(&'a str),
    Detached(&'a str),
    Track {
        remote_branch: &'a str,
        local: &'a str,
    },
    Create {
        branch: &'a str,
        start: &'a str,
    },
}
pub(crate) fn exact(s: &str) -> Result<()> {
    if !valid_oid(s) {
        return Err(invalid("expected full nonzero object id"));
    }
    Ok(())
}

/// Query one effective value, retaining the difference between unset and empty.
pub fn config_value<E>(
    key: &str,
    execute: impl FnOnce(&[&str]) -> std::result::Result<std::process::Output, E>,
    failed: impl FnOnce(std::process::Output) -> E,
) -> std::result::Result<Option<String>, crate::Error<E>> {
    if key.is_empty() || key.starts_with('-') || key.contains('\0') {
        return Err(crate::Error::ReadFailed("invalid configuration key".into()));
    }
    let out = execute(&["config", "--null", "--get", key]).map_err(crate::Error::Command)?;
    match out.status.code() {
        Some(0) => Ok(Some(
            std::str::from_utf8(&out.stdout)?
                .trim_end_matches('\0')
                .to_owned(),
        )),
        Some(1) => Ok(None),
        _ => Err(crate::Error::Command(failed(out))),
    }
}

impl Repository {
    pub fn config_values(&self, key: &str) -> Result<Vec<String>> {
        argument(key)?;
        let out = self.output(Read, &["config", "-z", "--get-all", "--", key], None)?;
        match out.status.code() {
            Some(0) => Ok(std::str::from_utf8(&out.stdout)?
                .split_terminator('\0')
                .map(str::to_owned)
                .collect()),
            Some(1) => Ok(Vec::new()),
            _ => Err(Failure::exit("config", out)),
        }
    }
    pub fn config(&self, key: &str) -> Result<Option<String>> {
        config_value(
            key,
            |args| self.output(Read, args, None),
            |out| Failure::exit("config", out),
        )
        .map_err(crate::query::native_error)
    }
    pub fn set_config(&self, key: &str, value: Setting<'_>, worktree: bool) -> Result<Vec<String>> {
        let _g = self.lock()?;
        self.set_config_inner(key, value, worktree)
    }
    pub(crate) fn set_config_inner(
        &self,
        key: &str,
        value: Setting<'_>,
        worktree: bool,
    ) -> Result<Vec<String>> {
        argument(key)?;
        let mut args = vec!["config", if worktree { "--worktree" } else { "--local" }];
        match value {
            Setting::Add(v) => args.extend(["--add", "--", key, v]),
            Setting::Replace(v) => args.extend(["--replace-all", "--", key, v]),
            Setting::Unset => args.extend(["--unset-all", "--", key]),
        }
        self.run(Write, &args, None)?;
        self.config_values(key)
    }
    pub fn identity(&self) -> Result<(String, String)> {
        crate::plumbing::identities(|args| self.text(Read, args))
    }
    pub fn branch_state(&self) -> Result<BranchState> {
        let branch = crate::query::symbolic_head(
            false,
            |args| self.output(Read, args, None),
            |out| Failure::exit("symbolic-ref", out),
        )
        .map_err(crate::query::native_error)?;
        Ok(BranchState {
            branch,
            head: self.head()?,
        })
    }
    pub(crate) fn require_head(&self, expected: Option<&str>) -> Result<()> {
        if self.head()?.as_deref() != expected {
            return Err(invalid("HEAD changed"));
        }
        Ok(())
    }
    pub(crate) fn require_state(&self, expected: &BranchState) -> Result<()> {
        if &self.branch_state()? != expected {
            return Err(invalid("checkout changed"));
        }
        Ok(())
    }
    pub fn refs(
        &self,
        query: &str,
        offset: usize,
        limit: usize,
        token: Option<&str>,
    ) -> Result<RefPage> {
        let raw=self.run(Read,&["for-each-ref","--format=%(refname)%00%(objectname)%00%(symref)%00%(upstream)%00%(worktreepath)%00","refs/heads","refs/remotes","refs/tags"],None)?;
        let digest = format!("{:x}", Sha256::digest(&raw));
        if token.is_some_and(|t| t != digest) {
            return Err(invalid("reference snapshot expired"));
        }
        let mut entries = Vec::new();
        let mut total = 0;
        let mut fields = std::str::from_utf8(&raw)?.split('\0');
        let optional = |s: &str| (!s.is_empty()).then(|| s.to_owned());
        while let Some(name) = fields.next() {
            let name = name.trim_start_matches('\n');
            if name.is_empty() {
                break;
            }
            let mut next = || fields.next().ok_or_else(|| invalid("truncated reference"));
            let oid = next()?;
            exact(oid)?;
            let symbolic = optional(next()?);
            let upstream = optional(next()?);
            let checkout = optional(next()?).map(PathBuf::from);
            if name.contains(query) || oid.starts_with(query) {
                if total >= offset && entries.len() < limit {
                    entries.push(Reference {
                        name: name.into(),
                        oid: oid.into(),
                        symbolic,
                        upstream,
                        checkout,
                    });
                }
                total += 1;
            }
        }
        Ok(RefPage {
            token: digest,
            total,
            entries,
        })
    }
    pub fn direct_ref(&self, name: &str) -> Result<Option<String>> {
        self.check_ref(name)?;
        crate::branch_head(&self.runner(), self.root(), name)
            .map_err(|e| Failure::Invalid(e.to_string()))
    }
    pub(crate) fn check_ref(&self, name: &str) -> Result<()> {
        if !name.starts_with("refs/") {
            return Err(invalid("full ref required"));
        }
        self.run(Read, &["check-ref-format", name], None)?;
        Ok(())
    }
    pub fn available_branch(&self, preferred: &str) -> Result<String> {
        argument(preferred)?;
        self.check_ref(&format!("refs/heads/{preferred}"))?;
        let refs = self.refs("", 0, usize::MAX, None)?.entries;
        if refs
            .iter()
            .any(|r| format!("refs/heads/{preferred}").starts_with(&format!("{}/", r.name)))
        {
            return Err(invalid("parent namespace occupied"));
        }
        for i in 0..=refs.len() {
            let b = if i == 0 {
                preferred.into()
            } else {
                format!("{preferred}-{i}")
            };
            let full = format!("refs/heads/{b}");
            if !refs
                .iter()
                .any(|r| r.name == full || r.name.starts_with(&format!("{full}/")))
            {
                return Ok(b);
            }
        }
        Err(invalid("no available branch name"))
    }
    pub fn tag(&self, name: &str, commit: &str) -> Result<()> {
        argument(name)?;
        exact(commit)?;
        if self.resolve(commit)? != commit {
            return Err(invalid("tag target must be a commit"));
        }
        self.transaction(&[RefEdit::Create(&format!("refs/tags/{name}"), commit)])
    }
    pub fn transaction(&self, edits: &[RefEdit<'_>]) -> Result<()> {
        let _g = self.lock()?;
        self.transaction_inner(edits)
    }
    pub(crate) fn transaction_inner(&self, edits: &[RefEdit<'_>]) -> Result<()> {
        let mut body = String::from("start\n");
        let mut checks = Vec::new();
        for edit in edits {
            let (name, old, new, action) = match *edit {
                RefEdit::Create(r, n) => (r, None, Some(n), "create"),
                RefEdit::Update(r, o, n) => (r, Some(o), Some(n), "update"),
                RefEdit::Delete(r, o) => (r, Some(o), None, "delete"),
                RefEdit::Verify(r, o) => (r, Some(o), None, "verify"),
            };
            self.check_ref(name)?;
            if action != "verify" && name.starts_with("refs/heads/") && self.occupied(name)? {
                return Err(invalid("branch is checked out"));
            }
            body.push_str(&format!("{action} {name}"));
            for oid in [new, old].into_iter().flatten() {
                exact(oid)?;
                body.push(' ');
                body.push_str(oid);
            }
            body.push('\n');
            if action != "verify" {
                checks.push((name, new))
            }
        }
        body.push_str("prepare\ncommit\n");
        self.run(
            Write,
            &["update-ref", "--no-deref", "--stdin"],
            Some(body.as_bytes()),
        )?;
        for (name, new) in checks {
            if self.direct_ref(name)?.as_deref() != new {
                return Err(invalid("transaction postcondition changed"));
            }
        }
        Ok(())
    }
    pub(crate) fn occupied(&self, name: &str) -> Result<bool> {
        let entries = crate::registrations(&self.runner(), self.root())
            .map_err(|e| Failure::Invalid(e.to_string()))?;
        for entry in entries {
            if entry.branch.as_deref() == Some(name) {
                return Ok(true);
            }
            if entry.branch.is_none() && entry.path.is_dir() {
                let r = self.at(&entry.path)?;
                for file in [
                    "rebase-merge/head-name",
                    "rebase-apply/head-name",
                    "BISECT_START",
                ] {
                    let p = r.git_dir().join(file);
                    if p.try_exists()? {
                        let s = fs::read_to_string(p)?;
                        if s.trim() == name || name.strip_prefix("refs/heads/") == Some(s.trim()) {
                            return Ok(true);
                        }
                    }
                }
            }
        }
        Ok(false)
    }
    pub fn create_branch(&self, name: &str, start: &str) -> Result<String> {
        let oid = self.resolve(start)?;
        argument(name)?;
        self.transaction(&[RefEdit::Create(&format!("refs/heads/{name}"), &oid)])?;
        Ok(oid)
    }
    pub fn rename_branch(&self, from: &str, to: &str) -> Result<String> {
        let _g = self.lock()?;
        argument(from)?;
        argument(to)?;
        let old = format!("refs/heads/{from}");
        let new = format!("refs/heads/{to}");
        let oid = self
            .direct_ref(&old)?
            .ok_or_else(|| invalid("missing branch"))?;
        self.check_ref(&new)?;
        self.run(Write, &["branch", "-m", "--", from, to], None)?;
        if self.direct_ref(&old)?.is_some() || self.direct_ref(&new)?.as_ref() != Some(&oid) {
            return Err(invalid("rename postcondition changed"));
        }
        Ok(oid)
    }
    pub fn delete_branch(
        &self,
        branch: &str,
        remote_tracking: bool,
        force: bool,
    ) -> Result<String> {
        let _g = self.lock()?;
        argument(branch)?;
        let full = format!(
            "refs/{}/{branch}",
            if remote_tracking { "remotes" } else { "heads" }
        );
        let oid = self
            .direct_ref(&full)?
            .ok_or_else(|| invalid("branch missing"))?;
        let flag = match (remote_tracking, force) {
            (true, true) => "-Dr",
            (true, false) => "-dr",
            (false, true) => "-D",
            _ => "-d",
        };
        self.run(Write, &["branch", flag, "--", branch], None)?;
        if self.direct_ref(&full)?.is_some() {
            return Err(invalid("branch not removed"));
        }
        Ok(oid)
    }
    pub fn switch(&self, target: Switch<'_>) -> Result<BranchState> {
        let _g = self.lock()?;
        let (want, oid) = match target {
            Switch::Detached(rev) => {
                let oid = self.resolve(rev)?;
                self.run(Write, &["switch", "--detach", &oid], None)?;
                (None, oid)
            }
            Switch::Local(b) => {
                argument(b)?;
                let name = format!("refs/heads/{b}");
                let oid = self
                    .direct_ref(&name)?
                    .ok_or_else(|| invalid("missing branch"))?;
                self.run(Write, &["switch", "--no-guess", "--", b], None)?;
                (Some(name), oid)
            }
            Switch::Create { branch, start } => {
                argument(branch)?;
                let oid = self.resolve(start)?;
                self.run(Write, &["switch", "-c", branch, &oid], None)?;
                (Some(format!("refs/heads/{branch}")), oid)
            }
            Switch::Track {
                remote_branch,
                local,
            } => {
                argument(local)?;
                argument(remote_branch)?;
                let full = format!("refs/remotes/{remote_branch}");
                self.check_ref(&full)?;
                let target = self.text(Read, &["rev-parse", "--symbolic-full-name", &full])?;
                let branch = format!("refs/heads/{local}");
                let oid = if let Some(old) = self.direct_ref(&branch)? {
                    self.run(
                        Write,
                        &["branch", "--set-upstream-to", &target, "--", local],
                        None,
                    )?;
                    old
                } else {
                    let id = self.resolve(&target)?;
                    self.run(Write, &["branch", "--track", local, &target], None)?;
                    id
                };
                self.run(Write, &["switch", "--no-guess", "--", local], None)?;
                (Some(branch), oid)
            }
        };
        let now = self.branch_state()?;
        if now.branch != want || now.head != Some(oid) {
            return Err(invalid("branch switch incomplete"));
        }
        Ok(now)
    }
}
