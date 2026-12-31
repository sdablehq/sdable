use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hosting {
    GitHub,
    GitLab,
    Gitea,
    Gitee,
    Bitbucket,
    BitbucketServer,
    Azure,
    Gitiles,
    SourceHut,
    Tangled,
}
/// An embedding application can supply a known public web root for SSH aliases
/// and self-hosted installations. No credentials are needed to build links.
#[derive(Clone, Debug)]
pub struct WebRemote {
    pub name: String,
    pub web_root: String,
    pub hosting: Hosting,
}
#[derive(Clone, Debug)]
pub struct LinkTarget {
    pub remote: WebRemote,
    pub revision: String,
    /// Local tracking history contains the commit. This is not a network probe.
    pub observed: bool,
    pub branch: bool,
}
fn escape(text: &str, slashes: bool) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) || (slashes && b == b'/') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
fn safe_root(root: &str) -> Result<&str> {
    let root = root.trim_end_matches('/');
    let rest = root
        .strip_prefix("https://")
        .or_else(|| root.strip_prefix("http://"))
        .ok_or_else(invalid)?;
    let (host, path) = rest.split_once('/').ok_or_else(invalid)?;
    if host.is_empty()
        || host.contains('@')
        || rest.contains(['?', '#', '\\'])
        || rest.chars().any(|c| c.is_control() || c.is_whitespace())
        || path.split('/').any(|p| matches!(p, "" | "." | ".."))
    {
        return Err(invalid());
    }
    Ok(root)
}
impl WebRemote {
    /// Only infer link syntax on known hosts. Remove userinfo and query data.
    pub fn from_url(name: &str, url: &str) -> Option<Self> {
        let clean = url.split(['?', '#']).next()?;
        let (host, path) = if let Some((_, rest)) = clean.split_once("://") {
            let (auth, path) = rest.split_once('/')?;
            (auth.rsplit('@').next()?.split(':').next()?, path)
        } else {
            clean.rsplit('@').next()?.split_once(':')?
        };
        let host = host.to_ascii_lowercase();
        let mut path = path.trim_end_matches('/').to_owned();
        if host != "git.sr.ht"
            && let Some(v) = path.strip_suffix(".git")
        {
            path = v.to_owned();
        }
        let mut domain = host.as_str();
        let hosting = match domain {
            "github.com" => Hosting::GitHub,
            "gitlab.com" => Hosting::GitLab,
            "gitee.com" => Hosting::Gitee,
            "gitea.com" | "codeberg.org" => Hosting::Gitea,
            "bitbucket.org" => Hosting::Bitbucket,
            "git.sr.ht" => Hosting::SourceHut,
            "tangled.org" => Hosting::Tangled,
            "dev.azure.com" => Hosting::Azure,
            "ssh.dev.azure.com" => {
                let (owner, repo) = path.strip_prefix("v3/")?.rsplit_once('/')?;
                path = format!("{owner}/_git/{repo}");
                domain = "dev.azure.com";
                Hosting::Azure
            }
            _ if host.ends_with(".googlesource.com") => Hosting::Gitiles,
            _ => return None,
        };
        let web_root = format!("https://{domain}/{path}");
        safe_root(&web_root).ok()?;
        Some(Self {
            name: name.into(),
            web_root,
            hosting,
        })
    }

    pub fn commit_link(&self, id: &str) -> Result<String> {
        let root = safe_root(&self.web_root)?;
        let part = match self.hosting {
            Hosting::GitLab => "-/commit",
            Hosting::Bitbucket | Hosting::BitbucketServer => "commits",
            Hosting::Gitiles => "+",
            _ => "commit",
        };
        Ok(format!("{root}/{part}/{}", oid(id)?))
    }
}
impl LinkTarget {
    /// One-based inclusive lines. Gitiles links to the first line only.
    pub fn file_link(&self, path: &str, lines: Option<(usize, usize)>) -> Result<String> {
        relative(path)?;
        let root = safe_root(&self.remote.web_root)?;
        let host = self.remote.hosting;
        if !self.branch {
            oid(&self.revision)?;
        }
        if self.revision.is_empty() || self.revision.contains("..") {
            return Err(invalid());
        }
        let rev = escape(&self.revision, false);
        let file = escape(path, true);
        let mut url = match host {
            Hosting::GitLab => format!("{root}/-/blob/{rev}/{file}"),
            Hosting::Gitea => format!(
                "{root}/src/{}/{rev}/{file}",
                if self.branch { "branch" } else { "commit" }
            ),
            Hosting::SourceHut => format!("{root}/tree/{rev}/item/{file}"),
            Hosting::Gitiles => format!("{root}/+/{rev}/{file}"),
            Hosting::Bitbucket => format!("{root}/src/{rev}/{file}"),
            Hosting::BitbucketServer => format!("{root}/browse/{file}?at={rev}"),
            Hosting::Azure => format!(
                "{root}?path=/{file}&version={}{rev}",
                if self.branch { "GB" } else { "GC" }
            ),
            _ => format!("{root}/blob/{rev}/{file}"),
        };
        if let Some((a, b)) = lines {
            if a == 0 || b < a {
                return Err(invalid());
            }
            let anchor = match host {
                Hosting::Gitiles => format!("#{a}"),
                Hosting::Azure => {
                    format!("&line={a}&lineEnd={b}&lineStartColumn=1&lineEndColumn=1")
                }
                Hosting::Bitbucket if a == b => format!("#lines-{a}"),
                Hosting::Bitbucket => format!("#lines-{a}:{b}"),
                Hosting::BitbucketServer if a == b => format!("#{a}"),
                Hosting::BitbucketServer => format!("#{a}-{b}"),
                _ if a == b => format!("#L{a}"),
                Hosting::GitLab | Hosting::Gitee | Hosting::SourceHut | Hosting::Tangled => {
                    format!("#L{a}-{b}")
                }
                _ => format!("#L{a}-L{b}"),
            };
            url.push_str(&anchor);
        }
        Ok(url)
    }
}

fn reverse(spec: &str, local: &str) -> Option<String> {
    let spec = spec.strip_prefix('+').unwrap_or(spec);
    let (source, target) = spec.split_once(':')?;
    if let Some((prefix, suffix)) = target.split_once('*') {
        Some(source.replacen('*', local.strip_prefix(prefix)?.strip_suffix(suffix)?, 1))
    } else {
        (target == local).then(|| source.to_owned())
    }
}
fn mapped(fetch: &[(String, Vec<String>)], local: &str) -> Option<(String, String)> {
    let mut candidates = BTreeSet::new();
    for (remote, specs) in fetch {
        for spec in specs {
            let Some(source) = reverse(spec, local) else {
                continue;
            };
            if specs
                .iter()
                .filter_map(|s| s.strip_prefix('^'))
                .any(|pattern| {
                    pattern.split_once('*').map_or(pattern == source, |(a, b)| {
                        source.starts_with(a) && source.ends_with(b)
                    })
                })
            {
                continue;
            }
            candidates.insert((remote.clone(), source));
        }
    }
    if candidates.len() != 1 {
        return None;
    }
    candidates.pop_first()
}
impl Repository {
    /// Select by local publication evidence first. Explicit commit links never
    /// silently degrade to the default branch. Overrides must be public URLs.
    pub fn link_target(
        &self,
        commit: Option<&str>,
        overrides: &[WebRemote],
    ) -> Result<Option<LinkTarget>> {
        let id = self.resolve(commit.unwrap_or("HEAD"))?;
        let mut providers = Vec::new();
        let mut fetch = Vec::new();
        for configured in self.remotes()? {
            let name = configured.name.as_str();
            let remote = if let Some(r) = overrides.iter().find(|r| r.name == name) {
                safe_root(&r.web_root)?;
                Some(r.clone())
            } else {
                configured
                    .fetch
                    .first()
                    .and_then(|url| WebRemote::from_url(name, url))
            };
            if let Some(r) = remote {
                providers.push(r);
            }
            fetch.push((
                name.to_owned(),
                self.config_values(&format!("remote.{name}.fetch"))?,
            ));
        }
        let state = self.branch_state()?;
        let branch = state
            .branch
            .as_deref()
            .and_then(|s| s.strip_prefix("refs/heads/"));
        let (upstream, merge) = if let Some(name) = branch {
            (
                self.config(&format!("branch.{name}.remote"))?,
                self.config(&format!("branch.{name}.merge"))?,
            )
        } else {
            (None, None)
        };
        providers.sort_by_key(|r| {
            let origin = r.name == "origin";
            let tracked = Some(&r.name) == upstream.as_ref();
            if commit.is_some() {
                (!origin, !tracked)
            } else {
                (!tracked, !origin)
            }
        });
        let refs = self.text(
            Access::Read,
            &[
                "for-each-ref",
                "--format=%(refname)",
                &format!("--contains={id}"),
            ],
        )?;
        let published: BTreeSet<_> = refs
            .lines()
            .filter_map(|s| mapped(&fetch, s))
            .map(|v| v.0)
            .collect();
        let target = |r: &WebRemote, revision: String, observed: bool, branch: bool| {
            Some(LinkTarget {
                remote: r.clone(),
                revision,
                observed,
                branch,
            })
        };
        if let Some(r) = providers.iter().find(|r| published.contains(&r.name)) {
            return Ok(target(r, id, true, false));
        }
        if commit.is_some() {
            return Ok(providers
                .first()
                .filter(|_| fetch.len() == 1)
                .and_then(|r| target(r, id, false, false)));
        }
        let refs = self.refs("", 0, usize::MAX, None)?.entries;
        let mut advertised = None;
        if let (Some(name), Some(source)) = (upstream.as_ref(), merge.as_ref())
            && let Some(r) = providers.iter().find(|r| &r.name == name)
            && let Some(branch) = source.strip_prefix("refs/heads/")
        {
            if let Some(found) = refs
                .iter()
                .find(|v| mapped(&fetch, &v.name).is_some_and(|(n, s)| n == *name && s == *source))
            {
                if r.hosting == Hosting::Bitbucket && branch.contains('/') {
                    return Ok(target(r, found.oid.clone(), true, false));
                }
                return Ok(target(r, branch.into(), false, true));
            }
            advertised = target(r, branch.into(), false, true);
        }
        for r in &providers {
            let default = format!("refs/remotes/{}/HEAD", r.name);
            if let Some(head) = refs.iter().find(|f| f.name == default)
                && let Some((name, source)) =
                    head.symbolic.as_deref().and_then(|s| mapped(&fetch, s))
                && name == r.name
                && let Some(branch) = source.strip_prefix("refs/heads/")
            {
                if r.hosting == Hosting::Bitbucket && branch.contains('/') {
                    return Ok(target(r, head.oid.clone(), true, false));
                }
                return Ok(target(r, branch.into(), false, true));
            }
        }
        Ok(advertised.or_else(|| {
            providers
                .iter()
                .find(|r| {
                    r.name == "origin" || Some(&r.name) == upstream.as_ref() || fetch.len() == 1
                })
                .and_then(|r| target(r, "HEAD".into(), false, true))
        }))
    }
}
