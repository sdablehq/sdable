use super::*;
use std::path::{Path, PathBuf};

fn index_bytes(path: &Path) -> Result<Option<Vec<u8>>> {
    match crate::entry(path)? {
        None => Ok(None),
        Some(m) if m.is_file() => Ok(Some(fs::read(path)?)),
        _ => Err(invalid("expected a regular Git index")),
    }
}

struct IndexGuard(PathBuf);
impl Drop for IndexGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn marker_size(value: Option<&String>) -> usize {
    let value = value.map_or("", String::as_str).trim_start();
    let end = value
        .char_indices()
        .find(|(i, c)| !c.is_ascii_digit() && !(*i == 0 && matches!(c, '+' | '-')))
        .map_or(value.len(), |(i, _)| i);
    let width = value[..end].parse::<i64>().unwrap_or(0) as i32;
    if width > 0 { width as usize } else { 7 }
}

impl Repository {
    /// Check additions relative to stage 2 after native clean and encoding
    /// conversion. Ordinary text containing an existing marker is unchanged.
    pub(super) fn check_markers(&self, path: &str) -> Result<()> {
        relative(path)?;
        let width = marker_size(self.attributes(path, false)?.get("conflict-marker-size"));
        let additions = self.run(
            Write,
            &[
                "diff",
                "--ours",
                "--text",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                "--submodule=short",
                "--unified=0",
                "--output-indicator-new=~",
                "--",
                path,
            ],
            None,
        )?;
        let mut open = false;
        let mut close = false;
        for line in additions
            .split(|c| *c == b'\n')
            .filter_map(|l| l.strip_prefix(b"~"))
        {
            if line.len() < width || line.get(width).is_some_and(|b| !b.is_ascii_whitespace()) {
                continue;
            }
            open |= line[..width].iter().all(|b| *b == b'<');
            close |= line[..width].iter().all(|b| *b == b'>');
        }
        if open && close {
            return Err(Failure::Invalid(format!(
                "Conflict markers remain in {path}"
            )));
        }
        Ok(())
    }

    /// Stage and run the native commit, including hooks, against an isolated
    /// index. Never write a backup over another process's index on failure.
    pub(super) fn commit_private<'a>(
        &self,
        expected: &BranchState,
        selection: Selection<'a>,
        mut args: Vec<&'a str>,
        message: &[u8],
    ) -> Result<()> {
        let state = self.operation_state()?;
        let real = self.git_dir().join("index");
        let lock = self.git_dir().join("index.lock");
        if lock.try_exists()? {
            return Err(invalid("index is locked"));
        }
        let meta = crate::entry(&real)?;
        let original = index_bytes(&real)?;
        let scratch = tempfile::tempdir_in(self.git_dir())?;
        let copy = scratch.path().join("index");
        let temp = self.with_index(&copy);
        if let (Some(bytes), Some(m)) = (&original, &meta) {
            fs::write(&copy, bytes)?;
            // Preserve Git's racy-clean timestamp and avoid expiring a shared
            // index base that is still needed by the live checkout.
            fs::File::options()
                .write(true)
                .open(&copy)?
                .set_modified(m.modified()?)?;
            if !self
                .text(Read, &["rev-parse", "--shared-index-path"])?
                .is_empty()
            {
                temp.run(
                    Write,
                    &[
                        "-c",
                        "core.splitIndex=false",
                        "-c",
                        "splitIndex.sharedIndexExpire=never",
                        "update-index",
                        "--no-split-index",
                    ],
                    None,
                )?;
            }
        } else {
            temp.run(Write, &["read-tree", "--empty"], None)?;
        }
        let mut selected = None;
        match selection {
            Selection::All => {
                let names = temp.run(
                    Read,
                    &[
                        "diff",
                        "--diff-filter=U",
                        "--name-only",
                        "--no-relative",
                        "-z",
                        "--",
                    ],
                    None,
                )?;
                for name in std::str::from_utf8(&names)?.split_terminator('\0') {
                    temp.check_markers(name)?;
                }
                temp.run(Write, &["add", "-A"], None)?;
            }
            Selection::Only(paths) => {
                if !matches!(
                    state.kind,
                    GitWorktreeOperation::None | GitWorktreeOperation::Bisect
                ) {
                    return Err(invalid("partial commit during an unfinished operation"));
                }
                let data = path_input(paths)?;
                // Reintroduce the HEAD entries for staged deletions so add can
                // match missing files. Keep previously staged ignored files.
                if expected.head.is_some() {
                    let mut deleted = vec![
                        "diff",
                        "--cached",
                        "--no-renames",
                        "--diff-filter=D",
                        "--name-only",
                        "--no-relative",
                        "-z",
                        "HEAD",
                        "--",
                    ];
                    deleted.extend(paths);
                    let restore = temp.run(Read, &deleted, None)?;
                    if !restore.is_empty() {
                        temp.run(
                            Write,
                            &[
                                "-c",
                                "splitIndex.sharedIndexExpire=never",
                                "reset",
                                "-q",
                                "--pathspec-from-file=-",
                                "--pathspec-file-nul",
                                "HEAD",
                            ],
                            Some(&restore),
                        )?;
                    }
                }
                temp.run(
                    Write,
                    &[
                        "-c",
                        "splitIndex.sharedIndexExpire=never",
                        "add",
                        "-A",
                        "--pathspec-from-file=-",
                        "--pathspec-file-nul",
                    ],
                    Some(&data),
                )?;
                args.extend(["--only", "--"]);
                args.extend(paths);
                selected = Some(data);
            }
            Selection::Index => return Err(invalid("private staging expected")),
        }
        self.require_state(expected)?;
        if self.operation_state()? != state
            || index_bytes(&real)? != original
            || lock.try_exists()?
        {
            return Err(invalid("operation or index changed before commit"));
        }
        args.splice(
            0..0,
            [
                "-c",
                "core.abbrev=no",
                "-c",
                "splitIndex.sharedIndexExpire=never",
            ],
        );
        let output = temp.output(Write, &args, Some(message))?;
        if !output.status.success() {
            return Err(Failure::exit("commit", output));
        }
        // Git may have advanced HEAD even if publication fails. A caller must
        // see that partial effect and must not repeat the native commit.
        let install = || -> Result<()> {
            let after = self.branch_state()?;
            let id = after
                .head
                .as_deref()
                .ok_or_else(|| invalid("missing committed HEAD"))?;
            if after.branch != expected.branch {
                return Err(invalid("checkout changed during commit"));
            }
            let mut summaries = std::str::from_utf8(&output.stdout)?
                .lines()
                .filter_map(|line| {
                    let summary = line.strip_prefix('[')?.split_once(']')?.0;
                    summary
                        .split_whitespace()
                        .last()
                        .filter(|s| crate::valid_oid(s))
                });
            if summaries.next() != Some(id) || summaries.next().is_some() {
                return Err(invalid("cannot attribute committed HEAD"));
            }
            if let Some(paths) = selected {
                // --only commits a second index which the hooks can edit.
                // Synchronize selected entries from the actual committed tree.
                temp.run(
                    Write,
                    &[
                        "-c",
                        "splitIndex.sharedIndexExpire=never",
                        "reset",
                        "-q",
                        "--pathspec-from-file=-",
                        "--pathspec-file-nul",
                        id,
                    ],
                    Some(&paths),
                )?;
            }
            let _file = fs::File::create_new(&lock)?;
            let _lock = IndexGuard(lock);
            self.require_state(&after)?;
            if index_bytes(&real)? != original {
                return Err(invalid("concurrent index update preserved"));
            }
            if !crate::entry(&copy)?.is_some_and(|m| m.is_file()) {
                return Err(invalid("private index unavailable"));
            }
            if let Some(m) = meta {
                fs::set_permissions(&copy, m.permissions())?;
            }
            fs::rename(&copy, &real)?;
            Ok(())
        };
        install().map_err(|e| Failure::Partial {
            stage: "publish committed index".into(),
            cause: Box::new(e),
            head: self.head().ok().flatten(),
        })
    }
}
