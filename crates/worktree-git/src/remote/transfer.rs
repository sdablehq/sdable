use super::*;
use crate::{
    edit::Action,
    inspect::{Against, Comparison, DiffQuery},
    probe::{Rejection, may_switch},
};

#[derive(Debug)]
pub struct RemoteSetup {
    pub remote: Remote,
    pub publication: Option<Publication>,
}

impl Repository {
    /// Supplying an alternate URL grants exactly one protocol switch on a
    /// confirmed pre-transfer rejection. A reported or uncertain push is final.
    pub fn publish_new(
        &self,
        state: &BranchState,
        name: &str,
        url: &str,
        alternate: Option<&str>,
    ) -> Result<RemoteSetup> {
        self.require(Network)?;
        self.require_state(state)?;
        let mut remote = self.add_remote(name, url)?;
        let Some(head) = state.head.as_deref() else {
            return Ok(RemoteSetup {
                remote,
                publication: None,
            });
        };
        let full = state
            .branch
            .as_deref()
            .ok_or_else(|| invalid("detached HEAD"))?;
        let branch = full
            .strip_prefix("refs/heads/")
            .ok_or_else(|| invalid("expected local branch"))?;
        let destination = format!("refs/heads/{branch}");
        let mut fallback = None;
        if let Some(next) = alternate {
            match self.advertised(name, &[&destination]) {
                Err(e) if may_switch(url, next, &e) => {
                    if remote.push != remote.fetch {
                        return Err(invalid("explicit push URL"));
                    }
                    remote = self.set_remote_url(&remote, next, false)?;
                }
                Err(e) => return Err(e),
                Ok(ad) => fallback = Some((next, ad.refs.get(&destination).cloned())),
            }
        }
        let _g = self.lock()?;
        self.require_state(state)?;
        if self.remote(name)? != remote || self.direct_ref(full)?.as_deref() != Some(head) {
            return Err(invalid("publication inputs changed"));
        }
        let plan = Push {
            remote: name,
            source: full,
            destination: branch,
            lease: None,
            track: true,
        };
        let mut publication = self.push_inner(&plan)?;
        if let Some((next, old)) = fallback
            && let Err(
                e @ Failure::Git {
                    verb,
                    status: Some(128),
                    detail,
                },
            ) = &publication.command
            && verb == "push"
            && may_switch(url, next, e)
            && next.starts_with("https://")
            && matches!(
                e.rejection(),
                Some(Rejection::HostKey | Rejection::Authentication)
            )
            && detail
                .lines()
                .any(|s| s.trim() == "fatal: Could not read from remote repository.")
            && !detail.contains("remote:")
            && !detail.contains("Writing objects")
            && remote.fetch == remote.push
            && remote.push == [url]
            && !publication
                .observed
                .as_ref()
                .is_ok_and(|v| v.as_deref() == Some(head))
            && self
                .advertised(next, &[&destination])?
                .refs
                .get(&destination)
                == old.as_ref()
        {
            self.require_state(state)?;
            remote = self.replace_url(&remote, next, false)?;
            if remote.fetch != [next] || remote.push != remote.fetch {
                return Err(invalid("unexpected fallback endpoint"));
            }
            self.require_state(state)?;
            publication = self.push_inner(&plan)?;
        }
        Ok(RemoteSetup {
            remote,
            publication: Some(publication),
        })
    }

    /// Rebase the local range above the previous tracking tip if that tip
    /// was rewritten. Do not alter the branch on fetch failure.
    pub fn pull_base(
        &self,
        state: &BranchState,
        remote: &str,
        branch: &str,
        rebase: bool,
    ) -> Result<Effect> {
        let _g = self.lock()?;
        self.require_state(state)?;
        if self.operation_state()?.kind != crate::GitWorktreeOperation::None {
            return Err(invalid("operation already in progress"));
        }
        let tracking = format!("refs/remotes/{remote}/{branch}");
        self.check_ref(&tracking)?;
        let head = state
            .head
            .as_deref()
            .ok_or_else(|| invalid("missing local tip"))?;
        let old = self.direct_ref(&tracking)?;
        let fork = if rebase && old.is_some() {
            let out = self.output(Read, &["merge-base", "--fork-point", &tracking, head], None)?;
            match out.status.code() {
                Some(0) => Some(String::from_utf8(out.stdout)?.trim().to_owned()),
                Some(1) => None,
                _ => return Err(Failure::exit("merge-base", out)),
            }
        } else {
            None
        };
        let source = format!("refs/heads/{branch}");
        self.fetch_inner(&Fetch {
            remote: Some(remote),
            source: Some(&source),
            no_tags: true,
            ..Default::default()
        })?;
        let target = self.resolve("FETCH_HEAD")?;
        self.require_state(state)?;
        let action = if rebase {
            let from = if let Some(ref base) = fork
                && !self.ancestor(base, &target)?
            {
                Some(base.as_str())
            } else {
                None
            };
            Action::Rebase {
                onto: &target,
                from,
                autostash: false,
            }
        } else {
            Action::FastForward(&target)
        };
        self.start_locked(state, action)
    }

    /// Fetch by object identity into a quarantine. A failed or over-budget
    /// transfer never updates normal tracking refs or FETCH_HEAD.
    pub fn fetch_isolated(
        &self,
        remote: &str,
        objects: &[&str],
        budget: Option<u64>,
    ) -> Result<()> {
        argument(remote)?;
        if objects.is_empty() {
            return Ok(());
        }
        for id in objects {
            exact(id)?;
        }
        let _g = self.lock()?;
        let dir = tempfile::tempdir_in(self.common())?;
        let alternate = std::env::join_paths([self.common().join("objects")])
            .map_err(|e| Failure::Invalid(e.to_string()))?;
        let private = self
            .with_env("GIT_OBJECT_DIRECTORY", dir.path().as_os_str())
            .with_env("GIT_ALTERNATE_OBJECT_DIRECTORIES", &alternate);
        private.run(
            Network,
            &[
                "-c",
                "fetch.negotiationAlgorithm=noop",
                "-c",
                "fetch.fsckObjects=true",
                "fetch",
                "--no-write-fetch-head",
                "--no-auto-maintenance",
                "--no-write-commit-graph",
                "--no-tags",
                "--no-recurse-submodules",
                "--no-prune",
                "--refmap=",
                "--stdin",
                "--",
                remote,
            ],
            Some(format!("{}\n", objects.join("\n")).as_bytes()),
        )?;
        if private.objects(objects)?.iter().any(Option::is_none) {
            return Err(invalid("incomplete isolated fetch"));
        }
        self.adopt_objects(dir.path(), budget)?;
        if self.objects(objects)?.iter().any(Option::is_none) {
            return Err(invalid("adoption incomplete"));
        }
        Ok(())
    }

    /// Caller supplies the exact names of disposable checkpoint refs. Never
    /// infer permission to delete a different broken ref from stderr.
    pub fn reap_dangling(&self, refs: &[(&str, &str)]) -> Result<Vec<String>> {
        let _g = self.lock()?;
        let mut remove = Vec::new();
        let mut edits = Vec::new();
        for &(name, id) in refs {
            crate::recovery::check_private_ref(name)?;
            exact(id)?;
            if self.direct_ref(name)?.as_deref() != Some(id) {
                return Err(invalid("checkpoint changed"));
            }
            if self.objects(&[id])?[0].is_none() {
                edits.push(crate::refs::RefEdit::Delete(name, id));
                remove.push(name.to_owned());
            }
        }
        if !edits.is_empty() {
            self.transaction_inner(&edits)?;
        }
        Ok(remove)
    }
}

pub fn compare_members<'a>(
    members: impl IntoIterator<Item = (&'a Repository, Against<'a>, DiffQuery<'a>)>,
) -> Vec<(PathBuf, Result<Comparison>)> {
    members
        .into_iter()
        .map(|(r, base, query)| (r.root().to_owned(), r.compare(base, query)))
        .collect()
}
