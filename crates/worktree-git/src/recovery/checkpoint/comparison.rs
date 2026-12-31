use super::*;

#[derive(Debug, Default)]
pub struct CheckpointRange {
    pub patch: Vec<u8>,
    pub statistics: Vec<PathChange>,
}

#[derive(Debug)]
pub struct PathChange {
    pub path: String,
    pub counts: Option<(u64, u64)>,
}

impl Repository {
    pub fn compare_checkpoints(
        &self,
        from: &Checkpoint,
        to: &Checkpoint,
        scope: &CaptureScope,
        ignore_space: bool,
    ) -> Result<CheckpointRange> {
        self.verify_checkpoint(from)?;
        self.verify_checkpoint(to)?;
        scope.validate()?;
        let mut args = vec!["diff", "--no-renames", "--no-relative", "--no-color"];
        if ignore_space {
            args.push("--ignore-all-space");
        }
        args.extend([from.working.as_str(), to.working.as_str()]);
        let mut stats = args.clone();
        stats.extend(["--numstat", "-z", "--"]);
        let mut result = CheckpointRange::default();
        for row in records(&self.run(Read, &stats, None)?)? {
            let mut fields = row.splitn(3, '\t');
            let plus = fields
                .next()
                .ok_or_else(|| invalid("missing addition count"))?;
            let minus = fields
                .next()
                .ok_or_else(|| invalid("missing deletion count"))?;
            let name = fields.next().ok_or_else(|| invalid("missing path"))?;
            relative(name)?;
            if !scope.selects(name) {
                continue;
            }
            let counts = if plus == "-" && minus == "-" {
                None
            } else {
                Some((
                    plus.parse().map_err(|_| invalid("invalid delta"))?,
                    minus.parse().map_err(|_| invalid("invalid delta"))?,
                ))
            };
            result.statistics.push(PathChange {
                path: name.to_owned(),
                counts,
            });
        }
        if !result.statistics.is_empty() {
            args.extend(["--patch", "--binary", "--"]);
            args.extend(result.statistics.iter().map(|s| s.path.as_str()));
            result.patch = self.run(Read, &args, None)?;
        }
        Ok(result)
    }

    /// Attribution is an estimate. Without reflogs keep recent commits as candidates.
    pub fn attributed_paths(&self, from: &Checkpoint, to: &Checkpoint) -> Result<BTreeSet<String>> {
        self.verify_checkpoint(from)?;
        self.verify_checkpoint(to)?;
        let mut paths = BTreeSet::new();
        let changed = |left: &str, right: &str| -> Result<BTreeSet<String>> {
            let bytes = self.run(
                Read,
                &[
                    "diff",
                    "--name-only",
                    "--no-renames",
                    "-z",
                    left,
                    right,
                    "--",
                ],
                None,
            )?;
            Ok(records(&bytes)?.into_iter().map(str::to_owned).collect())
        };
        let (Some(start), Some(end)) = (&from.base, &to.base) else {
            return changed(&from.working, &to.working);
        };
        paths.extend(changed(start, &from.working)?);
        paths.extend(changed(end, &to.working)?);
        let since = format!("--max-age={}", from.captured);
        let moves = self
            .text(Read, &["log", "-g", "--all", &since, "--format=%H %gD %gs"])
            .unwrap_or_default();
        let mut imported = BTreeSet::new();
        let mut local = BTreeSet::new();
        for row in moves.lines() {
            let mut fields = row.splitn(3, ' ');
            if let (Some(oid), Some(name), Some(msg)) =
                (fields.next(), fields.next(), fields.next())
            {
                if !valid_oid(oid) {
                    continue;
                }
                if name.starts_with("refs/remotes/") && !msg.contains("update by push") {
                    imported.insert(oid);
                } else if msg.starts_with("commit")
                    || msg.starts_with("merge")
                    || msg.starts_with("cherry-pick")
                    || msg.starts_with("rebase")
                {
                    local.insert(oid);
                }
            }
        }
        let recent = self.text(Read, &["rev-list", &since, &format!("{start}..{end}")])?;
        let dropped = self.text(Read, &["rev-list", &format!("{end}..{start}")])?;
        for commit in recent.lines().chain(dropped.lines()) {
            exact(commit)?;
            if !local.contains(commit)
                && !dropped.lines().any(|line| line == commit)
                && imported
                    .iter()
                    .any(|tip| self.recovery_ancestor(commit, tip).unwrap_or(false))
            {
                continue;
            }
            // A remerge may invoke an arbitrary configured merge driver.
            // Keep read-only attribution on the combined-diff path in that case.
            let detail = if self.settings(r"^merge\..+\.driver$")?.is_empty() {
                Some(self.output(
                    Read,
                    &[
                        "show",
                        "--format=",
                        "--diff-merges=remerge",
                        "--name-only",
                        "--no-renames",
                        "-z",
                        commit,
                        "--",
                    ],
                    None,
                )?)
            } else {
                None
            };
            if let Some(detail) = detail
                && detail.status.success()
            {
                paths.extend(records(&detail.stdout)?.into_iter().map(str::to_owned));
            } else {
                let combined = self.run(
                    Read,
                    &[
                        "show",
                        "--format=",
                        "--cc",
                        "--name-only",
                        "-z",
                        commit,
                        "--",
                    ],
                    None,
                )?;
                paths.extend(records(&combined)?.into_iter().map(str::to_owned));
                let lineage = self.text(Read, &["rev-list", "--parents", "-1", commit])?;
                let parents: Vec<_> = lineage.split_whitespace().skip(1).collect();
                if parents.len() > 1 {
                    let mut args = vec!["merge-base", "--octopus"];
                    args.extend(&parents);
                    if let Ok(base) = self.text(Read, &args) {
                        let mut seen = BTreeSet::new();
                        for parent in parents {
                            for name in changed(&base, parent)? {
                                if !seen.insert(name.clone()) {
                                    paths.insert(name);
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(paths)
    }
}
