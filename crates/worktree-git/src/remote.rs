//! Native transports. Explicit endpoints and fallbacks are caller-owned grants.
//! No uncertain push is replayed. Raw diagnostics and URLs can contain secrets.
use crate::{
    edit::{Commit, Effect},
    native::*,
    refs::{BranchState, exact},
};
use Access::{Network, Read, Write};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    time::{Duration, Instant},
};
mod transfer;
pub use transfer::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remote {
    pub name: String,
    pub fetch: Vec<String>,
    pub push: Vec<String>,
}
#[derive(Debug)]
pub struct Advertisement {
    pub head: Option<String>,
    pub refs: BTreeMap<String, String>,
}
#[derive(Default)]
pub struct Fetch<'a> {
    pub remote: Option<&'a str>,
    pub prune: bool,
    pub unshallow: bool,
    pub depth: Option<u32>,
    pub no_tags: bool,
    pub filter: Option<BlobFilter>,
    pub source: Option<&'a str>,
    pub destination: Option<&'a str>,
}
pub enum BlobFilter {
    None,
    Limit(u64),
}
pub enum Pull {
    Configured,
    FastForward,
    Rebase,
    Merge,
}
pub struct Push<'a> {
    pub remote: &'a str,
    pub source: &'a str,
    pub destination: &'a str,
    pub lease: Option<&'a str>,
    pub track: bool,
}
#[derive(Debug)]
pub struct Publication {
    pub expected: String,
    pub command: Result<()>,
    pub observed: Result<Option<String>>,
}
impl Publication {
    pub fn verified(&self) -> bool {
        self.command.is_ok() && matches!(&self.observed,Ok(Some(id)) if id==&self.expected)
    }
}
#[derive(Debug)]
pub struct Delivery {
    pub branch: Option<Result<BranchState>>,
    pub commit: Option<Result<Effect>>,
    pub publication: Option<Result<Publication>>,
}
#[derive(Debug)]
pub enum Tracking {
    Detached,
    Unborn,
    Gone(String),
    NoUpstream {
        base: Option<String>,
        counts: Option<(u64, u64)>,
    },
    Linked {
        target: String,
        ahead: u64,
        behind: u64,
    },
}
#[derive(Debug)]
pub struct TrackingTarget {
    remote: Remote,
    branch: String,
    tracking: String,
    pub created: bool,
    previous: Option<String>,
    mappings: Vec<String>,
    added: Option<String>,
}
#[derive(Debug)]
pub struct StackLayer<'a> {
    pub branch: &'a str,
    pub head: &'a str,
    pub parent: &'a str,
}
#[derive(Debug)]
pub struct StackProgress {
    pub published: Vec<String>,
    pub result: Result<()>,
}

pub(crate) fn names<E>(
    run: impl FnOnce(&[&str]) -> std::result::Result<Vec<u8>, E>,
) -> std::result::Result<Vec<String>, crate::Error<E>> {
    let bytes = run(&["remote"]).map_err(crate::Error::Command)?;
    Ok(std::str::from_utf8(&bytes)?
        .lines()
        .map(str::to_owned)
        .collect())
}

pub(crate) fn urls<E>(
    name: &str,
    push: bool,
    all: bool,
    run: impl FnOnce(&[&str]) -> std::result::Result<Vec<u8>, E>,
) -> std::result::Result<Vec<String>, crate::Error<E>> {
    let mut args = vec!["remote", "get-url"];
    if push {
        args.push("--push");
    }
    if all {
        args.push("--all");
    }
    args.extend(["--", name]);
    let bytes = run(&args).map_err(crate::Error::Command)?;
    let text = std::str::from_utf8(&bytes)?;
    if all {
        Ok(text.lines().map(str::to_owned).collect())
    } else {
        Ok((!text.is_empty())
            .then(|| text.trim().to_owned())
            .into_iter()
            .collect())
    }
}

impl Repository {
    pub fn remotes(&self) -> Result<Vec<Remote>> {
        names(|args| self.run(Read, args, None))
            .map_err(crate::query::native_error)?
            .iter()
            .map(|s| self.remote(s))
            .collect()
    }
    pub fn remote(&self, name: &str) -> Result<Remote> {
        argument(name)?;
        let read = |push| {
            urls(name, push, true, |args| self.run(Read, args, None))
                .map_err(crate::query::native_error)
        };
        Ok(Remote {
            name: name.into(),
            fetch: read(false)?,
            push: read(true)?,
        })
    }
    pub fn effective_url(&self, url: &str) -> Result<String> {
        argument(url)?;
        self.text(Read, &["ls-remote", "--get-url", "--", url])
    }
    pub fn add_remote(&self, name: &str, url: &str) -> Result<Remote> {
        let _g = self.lock()?;
        argument(name)?;
        argument(url)?;
        self.run(Write, &["remote", "add", "--", name, url], None)?;
        self.remote(name)
    }
    pub fn set_remote_url(&self, expected: &Remote, url: &str, push: bool) -> Result<Remote> {
        let _g = self.lock()?;
        self.replace_url(expected, url, push)
    }
    fn replace_url(&self, expected: &Remote, url: &str, push: bool) -> Result<Remote> {
        argument(url)?;
        if self.remote(&expected.name)? != *expected {
            return Err(invalid("remote changed"));
        }
        let mut a = vec!["remote", "set-url"];
        if push {
            a.push("--push")
        }
        a.extend(["--", &expected.name, url]);
        self.run(Write, &a, None)?;
        self.remote(&expected.name)
    }
    pub fn remove_remote(&self, expected: &Remote) -> Result<()> {
        let _g = self.lock()?;
        if self.remote(&expected.name)? != *expected {
            return Err(invalid("remote changed"));
        }
        self.run(Write, &["remote", "remove", "--", &expected.name], None)?;
        if self
            .text(Read, &["remote"])?
            .lines()
            .any(|n| n == expected.name)
        {
            return Err(invalid("remote still present"));
        }
        Ok(())
    }
    pub fn advertised(&self, remote: &str, patterns: &[&str]) -> Result<Advertisement> {
        argument(remote)?;
        let mut args = vec!["ls-remote", "--symref", "--", remote];
        args.extend(patterns);
        let lines = self.text(Network, &args)?;
        let mut head = None;
        let mut refs = BTreeMap::new();
        for line in lines.lines() {
            let (value, name) = line
                .split_once('\t')
                .ok_or_else(|| invalid("invalid remote response"))?;
            if let Some(target) = value.strip_prefix("ref: ") {
                if name == "HEAD" {
                    head = Some(target.into());
                }
            } else {
                exact(value)?;
                refs.insert(name.into(), value.into());
            }
        }
        Ok(Advertisement { head, refs })
    }
    pub fn default_branch(&self, remote: Option<&str>) -> Result<Option<String>> {
        let refs = self.refs("", 0, usize::MAX, None)?.entries;
        if let Some(name) = remote {
            argument(name)?;
            let prefix = format!("refs/remotes/{name}/");
            if let Some(target) = refs
                .iter()
                .find(|r| r.name == format!("{prefix}HEAD"))
                .and_then(|r| r.symbolic.as_deref())
                && let Some(branch) = target.strip_prefix(&prefix)
            {
                return Ok(Some(branch.into()));
            }
        }
        for b in [
            self.config("init.defaultBranch")?,
            Some("main".into()),
            Some("master".into()),
        ]
        .into_iter()
        .flatten()
        {
            if refs.iter().any(|r| r.name == format!("refs/heads/{b}")) {
                return Ok(Some(b));
            }
        }
        Ok(None)
    }
    pub fn preferred_remote(&self, branch: &str, push: bool) -> Result<Option<String>> {
        self.check_ref(&format!("refs/heads/{branch}"))?;
        if push {
            for key in [
                format!("branch.{branch}.pushRemote"),
                "remote.pushDefault".into(),
            ] {
                if let Some(name) = self.config(&key)? {
                    return Ok(Some(name));
                }
            }
        }
        if let Some(name) = self.config(&format!("branch.{branch}.remote"))? {
            return Ok(Some(name));
        }
        let list = self.remotes()?;
        Ok(if list.iter().any(|r| r.name == "origin") {
            Some("origin".into())
        } else if list.len() == 1 {
            Some(list[0].name.clone())
        } else {
            None
        })
    }
    pub fn track(&self, branch: &str, upstream: Option<&str>) -> Result<Tracking> {
        let _g = self.lock()?;
        self.track_inner(branch, upstream)?;
        self.tracking(branch)
    }
    fn track_inner(&self, branch: &str, upstream: Option<&str>) -> Result<()> {
        argument(branch)?;
        let option = if let Some(v) = upstream {
            argument(v)?;
            format!("--set-upstream-to={v}")
        } else {
            "--unset-upstream".into()
        };
        self.run(Write, &["branch", &option, "--", branch], None)?;
        Ok(())
    }
    pub fn tracking(&self, branch: &str) -> Result<Tracking> {
        let full = format!("refs/heads/{branch}");
        self.check_ref(&full)?;
        let entries = self.refs("", 0, usize::MAX, None)?.entries;
        let Some(current) = entries.iter().find(|r| r.name == full) else {
            if self.head()?.is_none() {
                return Ok(Tracking::Unborn);
            }
            return Err(invalid("unknown branch"));
        };
        if let Some(target) = &current.upstream {
            let Some(r) = entries.iter().find(|r| r.name == *target) else {
                return Ok(Tracking::Gone(target.clone()));
            };
            let (ahead, behind) = self.counts(&current.oid, &r.oid)?;
            return Ok(Tracking::Linked {
                target: target.clone(),
                ahead,
                behind,
            });
        }
        let remote = self.preferred_remote(branch, false)?;
        let base = self.default_branch(remote.as_deref())?.and_then(|b| {
            let local = format!("refs/heads/{b}");
            if let Some(n) = remote {
                let other = format!("refs/remotes/{n}/{b}");
                if entries.iter().any(|r| r.name == other) {
                    return Some(other);
                }
            }
            (local != full).then_some(local)
        });
        let counts = base
            .as_ref()
            .map(|b| self.counts(&current.oid, b))
            .transpose()?;
        Ok(Tracking::NoUpstream { base, counts })
    }

    pub fn fetch(&self, plan: &Fetch<'_>) -> Result<Vec<crate::refs::Reference>> {
        let _g = self.lock()?;
        self.fetch_inner(plan)?;
        Ok(self.refs("", 0, usize::MAX, None)?.entries)
    }
    fn fetch_inner(&self, p: &Fetch<'_>) -> Result<()> {
        let mut args = vec!["fetch", "--progress"];
        if p.prune {
            args.push("--prune")
        }
        if p.no_tags {
            args.push("--no-tags")
        }
        if p.unshallow {
            args.push("--unshallow")
        }
        let depth = p.depth.map(|n| format!("--depth={n}"));
        if let Some(v) = &depth {
            args.push(v);
        }
        let filter = p.filter.as_ref().map(|v| match v {
            BlobFilter::None => "--filter=blob:none".to_owned(),
            BlobFilter::Limit(n) => format!("--filter=blob:limit={}", n.saturating_add(1)),
        });
        if let Some(v) = &filter {
            args.push(v);
        }
        let spec;
        if let Some(remote) = p.remote {
            argument(remote)?;
            args.extend(["--", remote]);
            if let Some(src) = p.source {
                argument(src)?;
                if src.contains([':', '*']) || src.starts_with(['+', '^']) {
                    return Err(invalid("expected single source"));
                }
                if let Some(dest) = p.destination {
                    self.check_ref(dest)?;
                    spec = format!("{src}:{dest}");
                    args.push(&spec);
                } else {
                    args.push(src)
                }
            } else if p.destination.is_some() {
                return Err(invalid("missing source"));
            }
        } else if p.destination.is_some() || p.source.is_some() {
            return Err(invalid("missing remote"));
        } else {
            args.push("--all")
        }
        self.run(Network, &args, None)?;
        Ok(())
    }
    pub fn fetch_objects(&self, remote: &str, objects: &[&str]) -> Result<()> {
        argument(remote)?;
        if objects.is_empty() {
            return Ok(());
        }
        for id in objects {
            exact(id)?;
        }
        let _g = self.lock()?;
        self.run(
            Network,
            &[
                "-c",
                "fetch.negotiationAlgorithm=noop",
                "fetch",
                "--no-tags",
                "--no-write-fetch-head",
                "--stdin",
                "--",
                remote,
            ],
            Some(format!("{}\n", objects.join("\n")).as_bytes()),
        )?;
        for id in objects {
            self.run(Read, &["cat-file", "-e", id], None)?;
        }
        Ok(())
    }

    /// Provision one remote-tracking branch. The receipt can only remove a remote created here.
    pub fn materialize_target(
        &self,
        name: &str,
        url: &str,
        branch: &str,
        remote_branch: &str,
    ) -> Result<TrackingTarget> {
        let _g = self.lock()?;
        self.require(Network)?;
        for s in [name, url, branch, remote_branch] {
            argument(s)?;
        }
        let tracking = format!("refs/remotes/{name}/{remote_branch}");
        self.check_ref(&tracking)?;
        let dest = format!("refs/heads/{remote_branch}");
        self.check_ref(&dest)?;
        let full = format!("refs/heads/{branch}");
        let previous = self
            .refs("", 0, usize::MAX, None)?
            .entries
            .into_iter()
            .find(|r| r.name == full)
            .ok_or_else(|| invalid("unknown branch"))?
            .upstream;
        let created = !self.text(Read, &["remote"])?.lines().any(|n| n == name);
        if created {
            self.run(
                Write,
                &[
                    "remote",
                    "add",
                    "--no-tags",
                    "-t",
                    remote_branch,
                    "--",
                    name,
                    url,
                ],
                None,
            )?;
        }
        let remote = self.remote(name)?;
        if remote.fetch != [self.effective_url(url)?] || remote.push != remote.fetch {
            return Err(invalid("remote URL mismatch"));
        }
        let key = format!("remote.{name}.fetch");
        let mapping = format!("{dest}:{tracking}");
        let wildcard = format!("refs/heads/*:refs/remotes/{name}/*");
        let mut mappings = self.config_values(&key)?;
        let mut added = None;
        if !mappings.iter().any(|m| {
            let s = m.trim_start_matches('+');
            s == mapping || s == wildcard
        }) {
            let spec = format!("+{mapping}");
            mappings = self.set_config_inner(&key, crate::refs::Setting::Add(&spec), false)?;
            added = Some(spec);
        }
        self.fetch_inner(&Fetch {
            remote: Some(name),
            source: Some(&dest),
            destination: Some(&tracking),
            no_tags: true,
            ..Default::default()
        })?;
        self.track_inner(branch, Some(&tracking))?;
        if !matches!(self.tracking(branch)?,Tracking::Linked{ref target,..} if target==&tracking) {
            return Err(invalid("tracking not established"));
        }
        Ok(TrackingTarget {
            added,
            mappings,
            remote,
            branch: branch.into(),
            tracking,
            created,
            previous,
        })
    }
    pub fn release_target(&self, t: &TrackingTarget) -> Result<()> {
        let _g = self.lock()?;
        let key = format!("remote.{}.fetch", t.remote.name);
        if self.remote(&t.remote.name)? != t.remote || self.config_values(&key)? != t.mappings {
            return Err(invalid("remote was replaced"));
        }
        let refs = self.refs("", 0, usize::MAX, None)?.entries;
        if !refs.iter().any(|r| {
            r.name == format!("refs/heads/{}", t.branch) && r.upstream.as_ref() == Some(&t.tracking)
        }) {
            return Err(invalid("upstream changed"));
        }
        self.track_inner(&t.branch, t.previous.as_deref())?;
        let prefix = format!("refs/remotes/{}/", t.remote.name);
        let current = self.refs("", 0, usize::MAX, None)?.entries;
        let users = self.settings(r"^(branch\..+\.(pushremote|remote)|remote\.pushdefault)$")?;
        if users
            .iter()
            .any(|(_, v)| v.as_ref() == Some(&t.remote.name))
        {
            return Ok(());
        }
        if t.created
            && !current.iter().any(|r| {
                r.upstream.as_ref().is_some_and(|s| s.starts_with(&prefix))
                    || (r.name.starts_with(&prefix) && r.name != t.tracking)
            })
        {
            self.run(Write, &["remote", "remove", "--", &t.remote.name], None)?;
        } else if let Some(spec) = &t.added
            && !current
                .iter()
                .any(|r| r.upstream.as_ref() == Some(&t.tracking))
        {
            self.run(
                Write,
                &[
                    "config",
                    "--local",
                    "--fixed-value",
                    "--unset-all",
                    &key,
                    spec,
                ],
                None,
            )?;
        }
        Ok(())
    }

    pub fn push(&self, p: &Push<'_>) -> Result<Publication> {
        let _g = self.lock()?;
        self.push_inner(p)
    }
    fn push_inner(&self, p: &Push<'_>) -> Result<Publication> {
        self.require(Network)?;
        argument(p.remote)?;
        argument(p.destination)?;
        let destination = format!("refs/heads/{}", p.destination);
        self.check_ref(&destination)?;
        let expected = self.resolve(p.source)?;
        let endpoint = self.remote(p.remote)?;
        if endpoint.push.len() != 1 {
            return Err(invalid("a single push endpoint is required"));
        }
        let mut args = vec!["push", "--porcelain", "--progress"];
        let lease;
        if let Some(old) = p.lease {
            exact(old)?;
            lease = format!("--force-with-lease={destination}:{old}");
            args.push(&lease);
        }
        let spec = format!("{expected}:{destination}");
        args.extend(["--", p.remote, &spec]);
        let mut command = self.output(Network, &args, None).and_then(|out| {
            if out.status.success() {
                Ok(())
            } else {
                Err(Failure::exit(
                    if out.stdout.is_empty() {
                        "push"
                    } else {
                        "push with reported effects"
                    },
                    out,
                ))
            }
        });
        let observed = self
            .advertised(&endpoint.push[0], &[&destination])
            .map(|a| a.refs.get(&destination).cloned());
        if p.track
            && command.is_ok()
            && observed
                .as_ref()
                .is_ok_and(|oid| oid.as_ref() == Some(&expected))
        {
            let local = p.source.strip_prefix("refs/heads/").unwrap_or(p.source);
            command = (|| {
                if self.direct_ref(&format!("refs/heads/{local}"))?.as_ref() != Some(&expected) {
                    return Err(invalid("published branch moved"));
                }
                self.track_inner(
                    local,
                    Some(&format!("refs/remotes/{}/{}", p.remote, p.destination)),
                )
            })()
        }
        Ok(Publication {
            expected,
            command,
            observed,
        })
    }

    pub fn pull(&self, expected: &BranchState, mode: Pull) -> Result<Effect> {
        let _g = self.lock()?;
        self.require_state(expected)?;
        self.pull_inner(expected, mode)
    }
    fn pull_inner(&self, expected: &BranchState, mode: Pull) -> Result<Effect> {
        let mut args = vec!["pull", "--no-edit"];
        match mode {
            Pull::Configured => (),
            Pull::FastForward => args.push("--ff-only"),
            Pull::Rebase => args.push("--rebase"),
            Pull::Merge => args.push("--no-rebase"),
        }
        self.effects(expected.clone(), self.run(Network, &args, None).map(drop))
    }
    pub fn pull_default_if_behind(&self, expected: &BranchState) -> Result<Option<Effect>> {
        let _g = self.lock()?;
        let Some(branch) = expected
            .branch
            .as_deref()
            .and_then(|s| s.strip_prefix("refs/heads/"))
        else {
            return Ok(None);
        };
        let remote = self.preferred_remote(branch, false)?;
        self.require(Network)?;
        let Tracking::Linked {
            target,
            ahead: 0,
            behind: 1..,
        } = self.tracking(branch)?
        else {
            return Ok(None);
        };
        if self.default_branch(remote.as_deref())?.as_deref() != Some(branch)
            || !self.site_risks()?.sync_safe()
        {
            return Ok(None);
        }
        let tip = self.resolve(&target)?;
        self.require_state(expected)?;
        let plan = crate::transition::FastForward {
            branch: expected.branch.as_deref(),
            target: &tip,
        };
        let result = plan
            .run(
                true,
                || invalid("invalid target"),
                |args| self.run(Write, args, None),
            )
            .map(drop);
        Ok(Some(self.effects(expected.clone(), result)?))
    }
    pub fn sync_fork(&self, fork: &Remote, parent: &Remote) -> Result<Option<Publication>> {
        let _g = self.lock()?;
        if self.remote(&fork.name)? != *fork
            || self.remote(&parent.name)? != *parent
            || fork.push != fork.fetch
        {
            return Err(invalid("fork endpoint changed"));
        }
        let read = |name: &str| -> Result<(String, String)> {
            let info = self.advertised(name, &["HEAD"])?;
            let branch = info
                .head
                .and_then(|s| s.strip_prefix("refs/heads/").map(str::to_owned))
                .ok_or_else(|| invalid("no remote HEAD"))?;
            let oid = info
                .refs
                .get("HEAD")
                .ok_or_else(|| invalid("missing default commit"))?
                .clone();
            self.fetch_inner(&Fetch {
                remote: Some(name),
                source: Some(&format!("refs/heads/{branch}")),
                no_tags: true,
                ..Default::default()
            })?;
            if self.resolve("FETCH_HEAD")? != oid {
                return Err(invalid("remote moved"));
            }
            Ok((branch, oid))
        };
        let (dest, old) = read(&fork.name)?;
        let (_, new) = read(&parent.name)?;
        if new == old {
            return Ok(None);
        }
        if !self.ancestor(&old, &new)? {
            return Err(invalid("fork has diverged"));
        }
        let receipt = self.push_inner(&Push {
            remote: &fork.name,
            source: &new,
            destination: &dest,
            lease: Some(&old),
            track: false,
        })?;
        if receipt.verified() {
            self.fetch_inner(&Fetch {
                remote: Some(&fork.name),
                ..Default::default()
            })?;
        }
        Ok(Some(receipt))
    }

    /// A caller-owned temporary clone confines the stack rewrite and its abort.
    pub fn publish_stack(
        &self,
        remote: &str,
        base: &str,
        layers: &[StackLayer<'_>],
    ) -> StackProgress {
        let mut published = Vec::new();
        let result = (|| {
            self.require(Network)?;
            let endpoint = self.remote(remote)?;
            if endpoint.push.len() != 1 || endpoint.fetch != endpoint.push {
                return Err(invalid("ambiguous stack remote"));
            }
            let temp = tempfile::tempdir()?;
            let r = self.runtime_clone(&endpoint.fetch[0], &temp.path().join("stack"))?;
            let mut onto = r.resolve(base)?;
            for layer in layers {
                exact(layer.head)?;
                exact(layer.parent)?;
                let switch = r.switch(crate::refs::Switch::Detached(layer.head))?;
                let outcome = r.start(
                    &switch,
                    crate::edit::Action::Rebase {
                        onto: &onto,
                        from: Some(layer.parent),
                        autostash: false,
                    },
                )?;
                if !outcome.completed() {
                    if matches!(
                        outcome.operation.kind,
                        crate::GitWorktreeOperation::Rebase { .. }
                    ) {
                        r.resume(&outcome.operation, crate::edit::Resume::Abort)?
                            .command?;
                    }
                    return Err(outcome
                        .command
                        .err()
                        .unwrap_or_else(|| invalid("stack rebase paused")));
                }
                onto = r.resolve("HEAD")?;
                if onto != layer.head {
                    let receipt = r.push(&Push {
                        remote: "origin",
                        source: &onto,
                        destination: layer.branch,
                        lease: Some(layer.head),
                        track: false,
                    })?;
                    if !receipt.verified() {
                        return Err(receipt
                            .command
                            .err()
                            .unwrap_or_else(|| invalid("stack publication unknown")));
                    }
                }
                published.push(onto.clone());
            }
            Ok(())
        })();
        StackProgress { published, result }
    }
    pub fn deliver(
        &self,
        start: &BranchState,
        new_branch: Option<&str>,
        commit: Option<&Commit<'_>>,
        remote: &str,
    ) -> Delivery {
        let mut d = Delivery {
            branch: None,
            commit: None,
            publication: None,
        };
        let mut state = start.clone();
        if let Some(name) = new_branch {
            d.branch = Some(self.require_state(start).and_then(|_| {
                self.switch(crate::refs::Switch::Create {
                    branch: name,
                    start: start.head.as_deref().unwrap_or("HEAD"),
                })
            }));
            if let Some(Ok(created)) = &d.branch {
                state = created.clone()
            } else {
                return d;
            }
        }
        if let Some(plan) = commit {
            d.commit = Some(self.commit(&state, plan));
            if let Some(Ok(result)) = &d.commit
                && result.completed()
            {
                state = result.after.clone()
            } else {
                return d;
            }
        }
        d.publication = Some((|| {
            let _g = self.lock()?;
            self.require_state(&state)?;
            let source = state
                .branch
                .as_deref()
                .ok_or_else(|| invalid("detached HEAD"))?;
            let name = source
                .strip_prefix("refs/heads/")
                .ok_or_else(|| invalid("not a branch"))?;
            self.push_inner(&Push {
                remote,
                source,
                destination: name,
                lease: None,
                track: true,
            })
        })());
        d
    }
}

/// A refresh clock belongs to the caller's subscription. No timer implies a network grant.
#[derive(Default)]
pub struct Refresh {
    next: Option<Instant>,
}
impl Refresh {
    pub fn poll(
        &mut self,
        r: &Repository,
        remote: &str,
        interval: Duration,
        cooldown: Duration,
    ) -> Result<bool> {
        if self.next.is_some_and(|t| t > Instant::now()) {
            return Ok(false);
        }
        let result = r
            .restricted_checkout()
            .prioritized(crate::native::Priority::Background)
            .fetch(&Fetch {
                remote: Some(remote),
                ..Default::default()
            });
        self.next = Instant::now().checked_add(if result.is_ok() { interval } else { cooldown });
        result.map(|_| true)
    }
}
pub fn deliver_members<'a>(
    members: impl IntoIterator<
        Item = (
            &'a Repository,
            &'a BranchState,
            Option<&'a Commit<'a>>,
            &'a str,
        ),
    >,
) -> Vec<(PathBuf, Delivery)> {
    members
        .into_iter()
        .map(|(r, state, plan, remote)| (r.root().to_owned(), r.deliver(state, None, plan, remote)))
        .collect()
}
