use super::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Debug)]
pub struct DiscardStaged {
    pub effect: Effect,
    /// These paths were selected for unstaging only. The effect reports
    /// whether the native commands actually completed.
    pub kept_worktree_paths: Vec<String>,
}

impl Repository {
    /// Unstage every selected change, discarding working copies only where
    /// there is no other working edit. Operate on literal leaf paths.
    pub fn discard_staged(&self, paths: &[&str]) -> Result<DiscardStaged> {
        let _guard = self.lock()?;
        path_input(paths)?;
        let before = self.branch_state()?;
        let args = |a: Vec<&'static str>| -> Result<Vec<u8>> {
            let mut command: Vec<&str> = a;
            command.push("--");
            command.extend(paths);
            self.run(Write, &command, None)
        };
        let staged = args(vec![
            "diff",
            "--cached",
            "--no-relative",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            "--ignore-submodules=none",
            "--name-only",
            "-z",
        ])?;
        let selected: BTreeSet<_> = std::str::from_utf8(&staged)?
            .split_terminator('\0')
            .collect();
        let flags = args(vec!["ls-files", "-v", "-z"])?;
        let mut guarded = BTreeSet::new();
        for row in std::str::from_utf8(&flags)?.split_terminator('\0') {
            let (tag, path) = row
                .split_once(' ')
                .ok_or_else(|| invalid("invalid index flag"))?;
            if tag == "S" || tag.starts_with(|c: char| c.is_ascii_lowercase()) {
                guarded.insert(path);
            }
        }
        let unmerged = args(vec!["ls-files", "-u", "-z"])?;
        for row in std::str::from_utf8(&unmerged)?.split_terminator('\0') {
            guarded.insert(
                row.split_once('\t')
                    .ok_or_else(|| invalid("invalid unmerged entry"))?
                    .1,
            );
        }
        let dirty = args(vec![
            "-c",
            "core.checkStat=default",
            "-c",
            "core.trustctime=true",
            "-c",
            "core.fsmonitor=false",
            "diff-files",
            "--no-relative",
            "--no-ext-diff",
            "--no-textconv",
            "--ignore-submodules=dirty",
            "--name-only",
            "-z",
        ])?;
        guarded.extend(std::str::from_utf8(&dirty)?.split_terminator('\0'));
        let index: BTreeMap<_, _> = self
            .index_entries(paths)?
            .into_iter()
            .map(|i| (i.path.clone(), i))
            .collect();
        let links = self.gitlinks(paths)?;
        let mut discard = Vec::new();
        let mut keep = Vec::new();
        for path in selected {
            relative(path)?;
            let candidate = Path::new(path);
            let unsafe_path = guarded.contains(path)
                || links.iter().any(|link| {
                    candidate.starts_with(&link.path)
                        || Path::new(&link.path).starts_with(candidate)
                })
                || !self.matches_staged_file(path, index.get(path))?;
            if unsafe_path {
                keep.push(path);
            } else {
                discard.push(path);
            }
        }
        let action = || -> Result<()> {
            self.require_state(&before)?;
            if !discard.is_empty() {
                let empty;
                let base = match before.head.as_deref() {
                    Some(id) => id,
                    None => {
                        empty = String::from_utf8(self.run(
                            Read,
                            &["hash-object", "-t", "tree", "--stdin"],
                            Some(&[]),
                        )?)?;
                        exact(empty.trim())?;
                        empty.trim()
                    }
                };
                self.run(
                    Write,
                    &[
                        "restore",
                        "--no-recurse-submodules",
                        "--source",
                        base,
                        "--staged",
                        "--worktree",
                        "--pathspec-from-file=-",
                        "--pathspec-file-nul",
                    ],
                    Some(&path_input(&discard)?),
                )?;
            }
            if !keep.is_empty() {
                self.require_state(&before)?;
                self.run(
                    Write,
                    &[
                        "reset",
                        "-q",
                        "--pathspec-from-file=-",
                        "--pathspec-file-nul",
                    ],
                    Some(&path_input(&keep)?),
                )?;
            }
            Ok(())
        };
        let command = action();
        Ok(DiscardStaged {
            effect: self.effects(before, command)?,
            kept_worktree_paths: keep.into_iter().map(str::to_owned).collect(),
        })
    }

    fn matches_staged_file(
        &self,
        path: &str,
        entry: Option<&crate::inspect::IndexItem>,
    ) -> Result<bool> {
        let mut dir = self.root().to_owned();
        for part in Path::new(path)
            .parent()
            .ok_or_else(|| invalid("missing parent"))?
            .components()
        {
            dir.push(part);
            match crate::entry(&dir)? {
                Some(m) if m.is_dir() => (),
                None => return Ok(entry.is_none()),
                _ => return Ok(false),
            }
        }
        let file = self.root().join(path);
        let meta = crate::entry(&file)?;
        // Covers ignored, untracked, case aliases, recreated files and
        // checkouts occupying a path that was removed from the index.
        let Some(item) = entry else {
            return Ok(meta.is_none());
        };
        if item.stage != 0 || item.skip_worktree || item.mode == "160000" {
            return Ok(false);
        }
        let Some(meta) = meta else { return Ok(false) };
        let id = if item.mode == "120000" && meta.is_symlink() {
            let target = fs::read_link(file)?;
            String::from_utf8(self.run(
                Read,
                &["hash-object", "--stdin"],
                Some(target.as_os_str().as_encoded_bytes()),
            )?)?
        } else if matches!(item.mode.as_str(), "100644" | "100755") && meta.is_file() {
            self.text(Write, &["hash-object", "--", path])?
        } else {
            return Ok(false);
        };
        Ok(id.trim() == item.object)
    }
}
