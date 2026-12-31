use super::*;

#[derive(Debug, Clone, Copy)]
pub enum Against<'a> {
    Staged,
    Unstaged,
    Head,
    Worktree(&'a str),
    Commits(&'a str, &'a str),
    Parent(&'a str, usize),
    MergeBase(&'a str, &'a str),
    MergeBaseWorktree(&'a str),
}
#[derive(Clone, Copy, Debug)]
pub struct DiffQuery<'a> {
    pub paths: &'a [&'a str],
    pub untracked: bool,
    pub renames: bool,
    pub limit: usize,
    pub max_content: u64,
    pub context: usize,
    /// Metadata only when false. Use a subsequent path query to load patches.
    pub patches: bool,
}
impl Default for DiffQuery<'_> {
    fn default() -> Self {
        Self {
            paths: &[],
            untracked: true,
            renames: true,
            limit: usize::MAX,
            max_content: 8 * 1024 * 1024,
            context: 3,
            patches: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lines {
    Text { added: usize, deleted: usize },
    Binary,
    Unknown,
}
#[derive(Clone, Debug)]
pub struct FileChange {
    pub path: String,
    pub original: Option<String>,
    /// Native change letter, including U for unmerged and T for type changes.
    pub kind: char,
    pub similarity: Option<u8>,
    pub from_mode: String,
    pub to_mode: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub lines: Lines,
    pub patch: Option<Vec<u8>>,
    pub incomplete: bool,
}
#[derive(Clone, Debug)]
pub struct Comparison {
    pub base: Option<String>,
    pub tip: Option<String>,
    pub files: Vec<FileChange>,
    pub omitted: usize,
    pub fingerprint: String,
    pub added: usize,
    pub deleted: usize,
    pub binary: usize,
    pub incomplete: bool,
}
#[derive(Clone, Debug)]
pub struct FilePreview {
    pub left: FileVersion,
    pub right: FileVersion,
    pub lines: Lines,
    pub patch: Option<Vec<u8>>,
    pub fingerprint: String,
}
fn optional_oid(s: &str) -> Result<Option<String>> {
    if s.bytes().all(|b| b == b'0') {
        Ok(None)
    } else {
        Ok(Some(oid(s)?.into()))
    }
}
fn metadata(bytes: &[u8]) -> Result<Vec<FileChange>> {
    let mut fields = records(bytes)?;
    let mut files = Vec::new();
    let mut positions = BTreeMap::new();
    while let Some(row) = fields.next() {
        if let Some(raw) = row.strip_prefix(':') {
            // An unmerged worktree diff can have one mode and object per
            // parent. No single parent is a valid left-hand preview.
            if raw.starts_with(':') {
                let data = row.trim_start_matches(':');
                let parents = row.len() - data.len();
                let fields_raw: Vec<_> = data.split_ascii_whitespace().collect();
                if fields_raw.len() != 2 * parents + 3 {
                    return Err(invalid());
                }
                let path = fields.next().ok_or_else(invalid)?;
                positions.insert(path, files.len());
                files.push(FileChange {
                    path: path.into(),
                    original: None,
                    kind: 'U',
                    similarity: None,
                    from_mode: String::new(),
                    to_mode: fields_raw[parents].into(),
                    from: None,
                    to: optional_oid(fields_raw[2 * parents + 1])?,
                    lines: Lines::Unknown,
                    patch: None,
                    incomplete: false,
                });
                continue;
            }
            let meta: Vec<_> = raw.split_ascii_whitespace().collect();
            let [left, right, a, b, change] = meta.as_slice() else {
                return Err(invalid());
            };
            let kind = change.chars().next().ok_or_else(invalid)?;
            let mut path = fields.next().ok_or_else(invalid)?;
            let original = if matches!(kind, 'R' | 'C') {
                let old = path;
                path = fields.next().ok_or_else(invalid)?;
                Some(old.into())
            } else {
                None
            };
            positions.insert(path, files.len());
            files.push(FileChange {
                path: path.into(),
                original,
                kind,
                similarity: if change.len() > 1 {
                    Some(number(change.get(1..).ok_or_else(invalid)?)?)
                } else {
                    None
                },
                from_mode: (*left).into(),
                to_mode: (*right).into(),
                from: optional_oid(a)?,
                to: optional_oid(b)?,
                lines: Lines::Unknown,
                patch: None,
                incomplete: false,
            });
        } else {
            let mut values = row.splitn(3, '\t');
            let added = values.next().ok_or_else(invalid)?;
            let deleted = values.next().ok_or_else(invalid)?;
            let mut path = values.next().ok_or_else(invalid)?;
            if path.is_empty() {
                fields.next().ok_or_else(invalid)?;
                path = fields.next().ok_or_else(invalid)?;
            }
            let i = positions.get(path).ok_or_else(invalid)?;
            files[*i].lines = if added == "-" || deleted == "-" {
                Lines::Binary
            } else {
                Lines::Text {
                    added: number(added)?,
                    deleted: number(deleted)?,
                }
            };
        }
    }
    Ok(files)
}

fn display_bytes(file: &FileVersion) -> Option<Vec<u8>> {
    match file.preview() {
        Preview::Text(text) | Preview::Utf16 { text, .. } => Some(text.into_bytes()),
        Preview::Missing => Some(vec![]),
        _ => None,
    }
}
fn count_lines(data: &[u8]) -> usize {
    data.iter().filter(|b| **b == b'\n').count()
        + usize::from(!data.is_empty() && !data.ends_with(b"\n"))
}
fn fingerprint(file: &FileVersion) -> String {
    match &file.content {
        Content::Bytes(data) => format!("{:?}:{}", file.mode, digest(data)),
        other => format!("{:?}:{other:?}", file.mode),
    }
}
fn label(path: &str, prefix: &str) -> String {
    let name = format!("{prefix}/{path}");
    if name.contains(['\n', '\r', '\t', '\\', '"']) {
        format!("{name:?}")
    } else {
        name
    }
}

impl Repository {
    /// Compare arbitrary buffers and versions, including renamed paths. UTF-16
    /// conversion affects only the displayed patch. The bytes remain available.
    pub fn file_preview(
        &self,
        left: (Version<'_>, &str),
        right: (Version<'_>, &str),
        limit: u64,
        context: usize,
    ) -> Result<FilePreview> {
        let mut sides = self.read_versions(&[left, right], limit)?;
        let after = sides.pop().ok_or_else(invalid)?;
        let before = sides.pop().ok_or_else(invalid)?;
        self.preview_sides(before, after, left.1, right.1, context)
    }
    fn preview_sides(
        &self,
        left: FileVersion,
        right: FileVersion,
        old: &str,
        new: &str,
        context: usize,
    ) -> Result<FilePreview> {
        let token = digest(
            format!(
                "{old:?} {new:?} {} {}",
                fingerprint(&left),
                fingerprint(&right)
            )
            .as_bytes(),
        );
        let (lines, patch) = match (display_bytes(&left), display_bytes(&right)) {
            (Some(a), Some(b)) if a == b => (
                Lines::Text {
                    added: 0,
                    deleted: 0,
                },
                Some(vec![]),
            ),
            (Some(a), Some(b)) => {
                let temp = tempfile::tempdir()?;
                let first = temp.path().join("before");
                let last = temp.path().join("after");
                fs::write(&first, &a)?;
                fs::write(&last, &b)?;
                let out = self.output(
                    Access::Read,
                    &[
                        "diff",
                        "--no-index",
                        "--no-color",
                        "--text",
                        &format!("--unified={context}"),
                        "--",
                        utf(&first)?,
                        utf(&last)?,
                    ],
                    None,
                )?;
                if !matches!(out.status.code(), Some(0 | 1)) {
                    return Err(Failure::exit("diff", out));
                }
                let mut added = 0;
                let mut deleted = 0;
                let mut hunks = Vec::new();
                for line in out
                    .stdout
                    .split_inclusive(|b| *b == b'\n')
                    .skip_while(|s| !s.starts_with(b"@@ "))
                {
                    match line.first() {
                        Some(b'+') => added += 1,
                        Some(b'-') => deleted += 1,
                        _ => (),
                    }
                    hunks.extend_from_slice(line);
                }
                if hunks.is_empty() {
                    return Err(invalid());
                }
                let source = if left.content == Content::Missing {
                    "/dev/null".into()
                } else {
                    label(old, "a")
                };
                let target = if right.content == Content::Missing {
                    "/dev/null".into()
                } else {
                    label(new, "b")
                };
                let mut patch = format!("--- {source}\n+++ {target}\n").into_bytes();
                patch.extend(hunks);
                (Lines::Text { added, deleted }, Some(patch))
            }
            _ if matches!(left.content, Content::TooLarge(_) | Content::Directory)
                || matches!(right.content, Content::TooLarge(_) | Content::Directory) =>
            {
                (Lines::Unknown, None)
            }
            _ => (Lines::Binary, None),
        };
        Ok(FilePreview {
            left,
            right,
            lines,
            patch,
            fingerprint: token,
        })
    }

    fn review_base(&self, base: &str, tip: &str) -> Result<String> {
        let a = self.resolve(base)?;
        let b = self.resolve(tip)?;
        let out = self.output(Access::Read, &["merge-base", &a, &b], None)?;
        if out.status.code() == Some(1) {
            return Err(Failure::Invalid("No common ancestor".into()));
        }
        if !out.status.success() {
            return Err(Failure::exit("merge-base", out));
        }
        Ok(oid(std::str::from_utf8(&out.stdout)?.trim())?.into())
    }

    pub fn compare(&self, against: Against<'_>, q: DiffQuery<'_>) -> Result<Comparison> {
        let generation = self.generation();
        let (base, tip) = match against {
            Against::Unstaged => (None, None),
            Against::Staged | Against::Head => (self.head()?, None),
            Against::Worktree(base) => (Some(self.resolve(base)?), None),
            Against::Commits(base, tip) => (Some(self.resolve(base)?), Some(self.resolve(tip)?)),
            Against::MergeBase(base, tip) => {
                let tip = self.resolve(tip)?;
                (Some(self.review_base(base, &tip)?), Some(tip))
            }
            Against::MergeBaseWorktree(base) => (Some(self.review_base(base, "HEAD")?), None),
            Against::Parent(commit, parent) => {
                let tip = self.resolve(commit)?;
                let parents =
                    self.text(Access::Read, &["rev-list", "--parents", "-1", &tip, "--"])?;
                let ids: Vec<_> = parents.split_whitespace().collect();
                if ids.first() != Some(&tip.as_str()) || parent == 0 {
                    return Err(invalid());
                }
                let base = if ids.len() == 1 && parent == 1 {
                    if self.shallow_ids()?.contains(&tip) {
                        return Err(Failure::Invalid(
                            "Shallow boundary has no available parent".into(),
                        ));
                    }
                    None
                } else {
                    Some(oid(ids.get(parent).ok_or_else(invalid)?)?.into())
                };
                (base, Some(tip))
            }
        };
        let staged = matches!(against, Against::Staged);
        let working = !staged && tip.is_none();
        let mut args = vec![
            "diff",
            "--no-color",
            "--ignore-submodules=dirty",
            "--submodule=short",
            if q.renames {
                "--find-renames"
            } else {
                "--no-renames"
            },
        ];
        let empty;
        let origin = if base.is_none() && !matches!(against, Against::Unstaged | Against::Staged) {
            empty = String::from_utf8(self.run(
                Access::Read,
                &["hash-object", "-t", "tree", "--stdin"],
                Some(&[]),
            )?)?;
            Some(oid(empty.trim())?)
        } else {
            base.as_deref()
        };
        let layer = match (staged, tip.as_deref()) {
            (true, _) => crate::query::Layer::Staged(origin),
            (false, None) => crate::query::Layer::Worktree(origin),
            (false, Some(end)) => crate::query::Layer::Commits(origin.ok_or_else(invalid)?, end),
        };
        layer.revisions(&mut args);
        let mut info = args.clone();
        info.extend(["--raw", "--numstat", "--abbrev=64", "-z"]);
        path_args(&mut info, q.paths)?;
        let raw = self.run(Access::Read, &info, None)?;
        let mut files = metadata(&raw)?;
        let mut stamps = Sha256::new();
        stamps.update(&raw);
        stamps.update(format!("{base:?}{tip:?}"));
        let mut skipped = 0;
        if working {
            // A staged deletion can have an untracked replacement at the same
            // path. In a whole-worktree comparison the native deletion alone
            // is misleading, so compare the base directly to that file.
            let mut untracked = self.files(FileClass::Untracked, q.paths)?;
            let deleted: BTreeMap<String, usize> = files
                .iter()
                .enumerate()
                .filter(|(_, f)| f.kind == 'D')
                .map(|(i, f)| (f.path.clone(), i))
                .collect();
            untracked.sort_by_key(|path| !deleted.contains_key(path));
            let mut unchanged = Vec::new();
            for name in untracked {
                let path = name.trim_end_matches('/');
                let replaced = deleted.get(path).copied().filter(|_| base.is_some());
                if replaced.is_none() && !q.untracked {
                    continue;
                }
                stamps.update(path.as_bytes());
                stamps.update([0]);
                if replaced.is_none() && files.len().saturating_sub(unchanged.len()) >= q.limit {
                    skipped += 1;
                    continue;
                }
                let right = self
                    .read_versions(&[(Version::Worktree, path)], q.max_content)?
                    .pop()
                    .ok_or_else(invalid)?;
                stamps.update(fingerprint(&right));
                let left = if let (Some(_), Some(id)) = (replaced, &base) {
                    self.read_versions(&[(Version::Revision(id), path)], q.max_content)?
                        .pop()
                        .ok_or_else(invalid)?
                } else {
                    FileVersion::missing()
                };
                if replaced.is_some()
                    && left.mode == right.mode
                    && matches!(&left.content, Content::Bytes(_) | Content::Gitlink(_))
                    && left.content == right.content
                {
                    if let Some(i) = replaced {
                        unchanged.push(i);
                    }
                    continue;
                }
                let mut entry = FileChange {
                    path: path.into(),
                    original: None,
                    kind: if replaced.is_some() { 'M' } else { '?' },
                    from_mode: left.mode.clone().unwrap_or_else(|| "000000".into()),
                    to_mode: right.mode.clone().unwrap_or_else(|| "000000".into()),
                    from: left.object.clone(),
                    to: right.object.clone(),
                    lines: Lines::Unknown,
                    patch: None,
                    incomplete: false,
                    similarity: None,
                };
                if !q.patches && replaced.is_none() {
                    entry.lines = if let Some(bytes) = display_bytes(&right) {
                        Lines::Text {
                            added: count_lines(&bytes),
                            deleted: 0,
                        }
                    } else if matches!(right.preview(), Preview::Binary) {
                        Lines::Binary
                    } else {
                        Lines::Unknown
                    };
                } else {
                    let preview = self.preview_sides(left, right, path, path, q.context)?;
                    entry.lines = preview.lines;
                    if q.patches {
                        entry.patch = preview.patch;
                    }
                }
                entry.incomplete = entry.lines == Lines::Unknown;
                if let Some(i) = replaced {
                    files[i] = entry;
                } else {
                    files.push(entry);
                }
            }
            unchanged.sort_unstable();
            for i in unchanged.into_iter().rev() {
                files.remove(i);
            }
        }
        let omitted = files.len().saturating_sub(q.limit) + skipped;
        files.truncate(q.limit);
        let mut added = 0;
        let mut deleted = 0;
        let mut binary = 0;
        for file in &mut files {
            if q.patches && file.patch.is_none() && file.kind != '?' && !file.incomplete {
                let context = format!("--unified={}", q.context);
                let mut cmd = args.clone();
                cmd.extend(["--patch", "--full-index", "--no-relative", &context, "--"]);
                if let Some(old) = &file.original {
                    relative(old)?;
                    cmd.push(old);
                }
                relative(&file.path)?;
                cmd.push(&file.path);
                let bytes = self.run(Access::Read, &cmd, None)?;
                stamps.update(&bytes);
                if bytes.len() as u64 > q.max_content {
                    file.incomplete = true;
                } else {
                    file.patch = Some(bytes);
                }
            }
            if working && file.kind != '?' {
                let disk = location(self.root(), &file.path)?;
                match fs::symlink_metadata(disk) {
                    Ok(m) => stamps.update(format!("{:?} {}", m.modified().ok(), m.len())),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                    Err(e) => return Err(e.into()),
                }
            }
            match file.lines {
                Lines::Text {
                    added: a,
                    deleted: d,
                } => {
                    added += a;
                    deleted += d;
                }
                Lines::Binary => binary += 1,
                Lines::Unknown => file.incomplete = true,
            }
        }
        let incomplete =
            omitted != 0 || files.iter().any(|f| f.incomplete) || self.generation() != generation;
        Ok(Comparison {
            base,
            tip,
            files,
            omitted,
            fingerprint: format!("{:x}", stamps.finalize()),
            added,
            deleted,
            binary,
            incomplete,
        })
    }
}

impl Repository {
    pub fn binary_patch(&self, layer: crate::query::Layer<'_>) -> Result<Vec<u8>> {
        crate::query::binary_diff(layer, None, |args| self.run(Access::Read, args, None))
            .map_err(crate::query::native_error)
    }
}
