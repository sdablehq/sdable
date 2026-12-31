//! A tree comparison alone loses edits followed by an undo. Keep the proof
//! bounded and return Unproven whenever history cannot support it.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

struct Change<'a> {
    id: &'a str,
    parents: Vec<&'a str>,
}
fn changes(log: &str) -> Result<Vec<Change<'_>>> {
    log.lines()
        .map(|line| {
            let mut ids = line.split_whitespace();
            let id = ids.next().ok_or_else(|| invalid("missing commit"))?;
            exact(id)?;
            let parents = ids.collect::<Vec<_>>();
            for parent in &parents {
                exact(parent)?;
            }
            Ok(Change { id, parents })
        })
        .collect()
}
impl Repository {
    pub(super) fn prove_edits(&self, source: &str, target: &str) -> Result<Integration> {
        let bases = self.merge_bases(source, target)?;
        if bases.len() != 1
            || self.text(Read, &["rev-parse", "--is-shallow-repository"])? != "false"
        {
            return Ok(Integration::Unproven);
        }
        let base = &bases[0];
        let tree = |id: &str| self.text(Read, &["rev-parse", &format!("{id}^{{tree}}")]);
        let tip = tree(source)?;
        if tree(base)? == tip {
            return Ok(Integration::Unproven);
        }
        let target_tree = tree(target)?;
        let range = format!("{target}..{source}");
        let history = self.text(
            Read,
            &[
                "rev-list",
                "--max-count=201",
                "--topo-order",
                "--parents",
                &range,
                "--",
            ],
        )?;
        let commits = changes(&history)?;
        if commits.is_empty() || commits.len() > 200 {
            return Ok(Integration::Unproven);
        }
        let merges = commits.iter().filter(|c| c.parents.len() > 1).count();
        if merges > 12 {
            return Ok(Integration::Unproven);
        }

        // A repo-specific merge driver could silently select the target. For
        // evidence only, replace named drivers (including union) with a text
        // merge, in an isolated object store. Ordinary merges stay native.
        let dir = tempfile::tempdir_in(self.common())?;
        let alternate = std::env::join_paths([self.common().join("objects")])
            .map_err(|e| Failure::Invalid(e.to_string()))?;
        let proof = self
            .restricted_checkout()
            .with_env("GIT_OBJECT_DIRECTORY", dir.path().as_os_str())
            .with_env("GIT_ALTERNATE_OBJECT_DIRECTORIES", &alternate);
        let mut keys = BTreeSet::from([String::from("merge.union.driver")]);
        for (key, _) in self.settings(r"^merge\..+\.driver$")? {
            keys.insert(key);
        }
        let drivers: Vec<String> = keys
            .into_iter()
            .map(|k| format!("{k}=git merge-file -q %A %O %B"))
            .collect();
        let mut config = vec!["-c", "merge.default=text", "-c", "merge.renormalize=false"];
        for value in &drivers {
            config.extend(["-c", value.as_str()]);
        }
        let unchanged = |candidate: &str, end: &str, parent: Option<&str>| -> Result<bool> {
            let mut args = config.clone();
            args.extend(["merge-tree", "--write-tree", "--name-only", "-z"]);
            let explicit;
            if let Some(base) = parent {
                explicit = format!("--merge-base={base}");
                args.push(&explicit);
            }
            args.extend([candidate, end]);
            let out = proof.output(Write, &args, None)?;
            Ok(out.status.success()
                && out.stdout.split(|b| *b == 0).next() == Some(tree(candidate)?.as_bytes()))
        };
        let net = tip == target_tree || unchanged(target, source, None)?;
        let mut landed = net;
        if !net && merges != 0 {
            let patch = self.patch_id(base, source)?;
            let log = self.text(
                Read,
                &[
                    "rev-list",
                    "--parents",
                    "--ancestry-path",
                    "--max-count=201",
                    &format!("{base}..{target}"),
                    "--",
                ],
            )?;
            for change in changes(&log)?.into_iter().take(200) {
                if let Some(parent) = change.parents.first()
                    && self.patch_id(parent, change.id)? == patch
                    && patch.is_some()
                    // A stable patch ID ignores even whitespace in string literals.
                    // Inspect the tree of this candidate, not the current target tip.
                    && unchanged(change.id,source,None)?
                {
                    landed = true;
                    break;
                }
            }
        }
        if landed {
            let mut remaining = 12 - merges;
            let mut touched = BTreeSet::new();
            let mut ends = BTreeMap::new();
            let ids: BTreeSet<_> = commits.iter().map(|c| c.id).collect();
            for c in &commits {
                let end = *ends.entry(c.id).or_insert(c.id);
                let imported = c.parents.len() > 1 && c.parents.iter().any(|p| !ids.contains(p));
                for p in &c.parents {
                    ends.entry(*p).or_insert(if imported { *p } else { end });
                }
            }
            let mut after_merge = BTreeSet::new();
            for c in commits.iter().rev() {
                if c.parents.is_empty() {
                    return Ok(Integration::Unproven);
                }
                let mut args = config.clone();
                args.extend([
                    "show",
                    "--format=",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--no-renames",
                    "--name-only",
                    "-z",
                    "--diff-merges=remerge",
                    c.id,
                    "--",
                ]);
                let data = proof.run(Write, &args, None)?;
                let names = std::str::from_utf8(&data)?.split_terminator('\0');
                if c.parents.len() > 1 || after_merge.contains(c.parents[0]) {
                    after_merge.insert(c.id);
                }
                let mut repeated = Vec::new();
                for path in names {
                    relative(path)?;
                    if !touched.insert(path.to_owned()) || after_merge.contains(c.id) {
                        repeated.push(path)
                    }
                }
                if repeated.is_empty() {
                    continue;
                }
                let mut diff = vec![
                    "diff",
                    "--name-only",
                    "--no-renames",
                    "-z",
                    target,
                    source,
                    "--",
                ];
                diff.extend(repeated);
                if self.run(Read, &diff, None)?.is_empty() {
                    continue;
                }
                for parent in &c.parents {
                    if remaining == 0 {
                        return Ok(Integration::Unproven);
                    }
                    remaining -= 1;
                    if !unchanged(target, source, Some(parent))? {
                        let end = ends[c.id];
                        if end == source || remaining == 0 || !unchanged(target, end, Some(parent))?
                        {
                            landed = false;
                            break;
                        }
                        remaining -= 1;
                    }
                }
                if !landed {
                    break;
                }
            }
            if landed {
                return Ok(if tip == target_tree {
                    Integration::SameTree
                } else if net {
                    Integration::CleanReplay
                } else {
                    Integration::EquivalentPatches
                });
            }
        }
        if merges == 0 && self.exact_twins(source, target)? {
            return Ok(Integration::EquivalentPatches);
        }
        Ok(Integration::Unproven)
    }

    fn patch_id(&self, parent: &str, child: &str) -> Result<Option<String>> {
        let diff = self.run(
            Read,
            &["diff", "--binary", "--no-renames", parent, child, "--"],
            None,
        )?;
        let patch = self.run(Read, &["patch-id", "--stable"], Some(&diff))?;
        let Some(id) = std::str::from_utf8(&patch)?.split_whitespace().next() else {
            return Ok(None);
        };
        exact(id)?;
        Ok(Some(id.into()))
    }

    fn exact_twins(&self, source: &str, target: &str) -> Result<bool> {
        let range = format!("{target}...{source}");
        let marked = |side: &str| {
            self.text(
                Read,
                &[
                    "rev-list",
                    "--cherry-mark",
                    side,
                    "--no-merges",
                    &range,
                    "--",
                ],
            )
        };
        let branch = marked("--right-only")?;
        if branch.is_empty() || !branch.lines().all(|line| line.starts_with('=')) {
            return Ok(false);
        }
        let mut pending = BTreeMap::<Vec<u8>, usize>::new();
        let profile = |id: &str| -> Result<Vec<u8>> {
            exact(id)?;
            let bytes = self.run(
                Read,
                &[
                    "show",
                    "--format=",
                    "--no-color",
                    "--binary",
                    "--full-index",
                    "--no-renames",
                    id,
                    "--",
                ],
                None,
            )?;
            Ok(bytes
                .split_inclusive(|b| *b == b'\n')
                .filter(|line| !line.starts_with(b"index "))
                .flatten()
                .copied()
                .collect())
        };
        for line in branch.lines() {
            let patch = profile(&line[1..])?;
            if patch.is_empty() {
                return Ok(false);
            }
            *pending.entry(patch).or_default() += 1;
        }
        let candidates = marked("--left-only")?;
        for twin in candidates
            .lines()
            .filter_map(|l| l.strip_prefix('='))
            .take(400)
        {
            let patch = profile(twin)?;
            if let Some(count) = pending.get_mut(&patch) {
                *count -= 1;
                if *count == 0 {
                    pending.remove(&patch);
                }
                if pending.is_empty() {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
