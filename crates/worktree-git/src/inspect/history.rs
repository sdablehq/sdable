use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default)]
pub enum Source<'a> {
    #[default]
    Head,
    All,
    Tips(&'a [&'a str]),
    Range {
        base: &'a str,
        tip: &'a str,
    },
}
#[derive(Clone, Copy, Debug, Default)]
pub enum Order {
    #[default]
    Topological,
    Date,
    AuthorDate,
    Chronological,
}
#[derive(Clone, Copy, Debug)]
pub enum Search<'a> {
    Message {
        query: &'a str,
        case_sensitive: bool,
    },
    HashPrefix(&'a str),
}
#[derive(Clone, Copy, Debug)]
pub struct HistoryQuery<'a> {
    pub source: Source<'a>,
    pub path: Option<&'a str>,
    pub order: Order,
    pub no_merges: bool,
    pub search: Option<Search<'a>>,
    pub offset: usize,
    pub limit: usize,
    pub expected_token: Option<&'a str>,
    /// Resolve push state relative to this tracking ref. No network request.
    pub upstream: Option<&'a str>,
}
impl Default for HistoryQuery<'_> {
    fn default() -> Self {
        Self {
            source: Source::Head,
            path: None,
            order: Order::Topological,
            no_merges: false,
            search: None,
            offset: 0,
            limit: 50,
            expected_token: None,
            upstream: None,
        }
    }
}
#[derive(Debug, Clone)]
pub struct Person {
    pub name: String,
    pub email: String,
    pub time: i64,
}
#[derive(Debug, Clone)]
pub struct CommitDetail {
    pub id: String,
    pub tree: String,
    pub parents: Vec<String>,
    pub author: Person,
    pub committer: Person,
    pub subject: String,
    pub message: String,
    pub decorations: Vec<String>,
    pub shallow: bool,
    pub pushed: Option<bool>,
}
#[derive(Debug, Clone)]
pub struct HistoryPage {
    pub token: String,
    pub commits: Vec<CommitDetail>,
    pub more: bool,
    pub ahead_behind: Option<(usize, usize)>,
}

const FORMAT: &str =
    "--format=%H%x00%T%x00%P%x00%an%x00%ae%x00%at%x00%cn%x00%ce%x00%ct%x00%s%x00%B%x00%D";
fn log_args<'a>() -> Vec<&'a str> {
    vec![
        "log",
        "--no-patch",
        "--no-color",
        "--no-notes",
        "--no-show-signature",
        "--encoding=UTF-8",
        "--decorate=full",
        "-z",
        FORMAT,
    ]
}
fn parse_log(data: &[u8], shallow: &BTreeSet<String>) -> Result<Vec<CommitDetail>> {
    let mut fields = records(data)?;
    let mut commits = Vec::new();
    while let Some(id) = fields.next() {
        oid(id)?;
        let mut next = || fields.next().ok_or_else(invalid);
        let tree = oid(next()?)?.to_owned();
        let parents = next()?
            .split_whitespace()
            .map(|s| oid(s).map(str::to_owned))
            .collect::<Result<_>>()?;
        let mut person = || -> Result<Person> {
            Ok(Person {
                name: next()?.into(),
                email: next()?.into(),
                time: number(next()?)?,
            })
        };
        let author = person()?;
        let committer = person()?;
        commits.push(CommitDetail {
            id: id.into(),
            tree,
            parents,
            author,
            committer,
            subject: next()?.into(),
            message: next()?.into(),
            decorations: next()?
                .split(", ")
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect(),
            shallow: shallow.contains(id),
            pushed: None,
        });
    }
    Ok(commits)
}

impl Repository {
    pub(super) fn shallow_ids(&self) -> Result<BTreeSet<String>> {
        let path = self.common().join("shallow");
        if regular(&path)?.is_none() {
            return Ok(BTreeSet::new());
        }
        fs::read_to_string(path)?
            .lines()
            .map(|s| oid(s).map(str::to_owned))
            .collect()
    }
    fn graph_stamp(&self, q: HistoryQuery<'_>) -> Result<String> {
        let refs = self.run(
            Access::Read,
            &[
                "for-each-ref",
                "--format=%(refname)%00%(objectname)%00%(upstream)",
            ],
            None,
        )?;
        let head = self.head()?;
        Ok(digest(
            format!(
                "{} {:?} {head:?} {:?} {:?} {:?} {:?} {} {:?} {:?}",
                digest(&refs),
                self.root(),
                q.source,
                q.path,
                q.order,
                q.search,
                q.no_merges,
                q.upstream,
                self.shallow_ids()?
            )
            .as_bytes(),
        ))
    }
    pub fn history_page(&self, q: HistoryQuery<'_>) -> Result<HistoryPage> {
        let token = self.graph_stamp(q)?;
        let changed = || Failure::Invalid("History changed since the previous page".into());
        if q.expected_token.is_some_and(|v| v != token) {
            return Err(changed());
        }
        let mut args = log_args();
        let mut tips = Vec::new();
        let mut count = None;
        match q.source {
            Source::Head => tips.extend(self.head()?),
            Source::All => {
                args.extend(["--branches", "--remotes", "--tags"]);
                tips.extend(self.head()?);
            }
            Source::Tips(names) => {
                for name in names {
                    tips.push(self.resolve(name)?);
                }
            }
            Source::Range { base, tip } => {
                let a = self.resolve(base)?;
                let b = self.resolve(tip)?;
                let distances = self.text(
                    Access::Read,
                    &[
                        "rev-list",
                        "--left-right",
                        "--count",
                        &format!("{b}...{a}"),
                        "--",
                    ],
                )?;
                let (ahead, behind) = distances.split_once('\t').ok_or_else(invalid)?;
                count = Some((number(ahead)?, number(behind)?));
                tips.extend([b, format!("^{a}")]);
            }
        }
        if q.limit == 0 || (tips.is_empty() && !matches!(q.source, Source::All)) {
            return Ok(HistoryPage {
                token,
                commits: vec![],
                more: false,
                ahead_behind: count,
            });
        }
        match q.order {
            Order::Topological => args.push("--topo-order"),
            Order::Date => args.push("--date-order"),
            Order::AuthorDate => args.push("--author-date-order"),
            Order::Chronological => (),
        }
        if q.no_merges {
            args.push("--no-merges");
        }
        let grep;
        let mut hash = None;
        match q.search {
            Some(Search::Message {
                query,
                case_sensitive,
            }) => {
                grep = format!("--grep={query}");
                args.extend(["--fixed-strings", &grep]);
                if !case_sensitive {
                    args.push("--regexp-ignore-case");
                }
            }
            Some(Search::HashPrefix(s)) => {
                if s.is_empty() || s.len() > 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(invalid());
                }
                hash = Some(s.to_ascii_lowercase());
            }
            None => (),
        }
        if q.path.is_some() {
            args.push("--follow");
        }
        if hash.is_none() {
            let skip = format!("--skip={}", q.offset);
            let limit = format!("--max-count={}", q.limit.saturating_add(1));
            tips.insert(0, limit);
            tips.insert(0, skip);
        }
        args.extend(tips.iter().map(String::as_str));
        args.push("--");
        if let Some(path) = q.path {
            relative(path)?;
            args.push(path);
        }
        let mut commits = if let Some(prefix) = hash {
            let format = args
                .iter_mut()
                .find(|s| **s == FORMAT)
                .ok_or_else(invalid)?;
            *format = "--format=%H";
            let bytes = self.run(Access::Read, &args, None)?;
            let matches: Vec<_> = records(&bytes)?
                .filter(|s| s.starts_with(&prefix))
                .skip(q.offset)
                .take(q.limit.saturating_add(1))
                .collect();
            self.commit_details(&matches)?
        } else {
            parse_log(&self.run(Access::Read, &args, None)?, &self.shallow_ids()?)?
        };
        let more = commits.len() > q.limit;
        commits.truncate(q.limit);
        if let Some(upstream) = q.upstream {
            let target = self.resolve(upstream)?;
            for commit in &mut commits {
                let out = self.output(
                    Access::Read,
                    &["merge-base", "--is-ancestor", &commit.id, &target],
                    None,
                )?;
                commit.pushed = Some(match out.status.code() {
                    Some(0) => true,
                    Some(1) => false,
                    _ => return Err(Failure::exit("merge-base", out)),
                });
            }
        }
        if self.graph_stamp(q)? != token {
            return Err(changed());
        }
        Ok(HistoryPage {
            token,
            commits,
            more,
            ahead_behind: count,
        })
    }

    /// Batch details in the caller's order, retaining repeated IDs.
    pub fn commit_details(&self, revisions: &[&str]) -> Result<Vec<CommitDetail>> {
        if revisions.is_empty() {
            return Ok(vec![]);
        }
        let shallow = self.shallow_ids()?;
        let ids = revisions
            .iter()
            .map(|r| {
                if crate::valid_oid(r) {
                    Ok(r.to_ascii_lowercase())
                } else {
                    self.resolve(r)
                }
            })
            .collect::<Result<Vec<_>>>()?;
        let mut found = BTreeMap::new();
        for chunk in ids.chunks(512) {
            let mut args = log_args();
            args.push("--no-walk=unsorted");
            args.extend(chunk.iter().map(String::as_str));
            args.push("--");
            for detail in parse_log(&self.run(Access::Read, &args, None)?, &shallow)? {
                found.insert(detail.id.clone(), detail);
            }
        }
        ids.iter()
            .map(|id| found.get(id).cloned().ok_or_else(invalid))
            .collect()
    }

    /// Include sibling paths even when the history page was limited to one file.
    /// A shallow boundary has unknown parents and is never treated as a root.
    pub fn history_paths(
        &self,
        commits: &[CommitDetail],
    ) -> Result<BTreeMap<String, Option<Vec<String>>>> {
        let mut result = BTreeMap::new();
        for commit in commits {
            let id = oid(&commit.id)?;
            let paths = if commit.shallow {
                None
            } else {
                let data = self.run(
                    Access::Read,
                    &[
                        "diff-tree",
                        "--root",
                        "--no-commit-id",
                        "--name-only",
                        "--no-renames",
                        "-r",
                        "-m",
                        "-z",
                        id,
                        "--",
                    ],
                    None,
                )?;
                Some(
                    records(&data)?
                        .map(str::to_owned)
                        .collect::<BTreeSet<_>>()
                        .into_iter()
                        .collect(),
                )
            };
            result.insert(id.to_owned(), paths);
        }
        Ok(result)
    }
}
