//! Enumerate LFS material under a caller's existing Git lease. Only the
//! caller can authorize the native client, historical aliases and storage.
use super::{LIMIT, Pointer, copy_digest, filters, invalid, open_file};
use crate::{objects::TreeEntry, plumbing::Executor, valid_oid};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

pub trait Source: Executor + Sized {
    fn use_client(&self) -> Result<bool, Self::Error>;
    fn store(&self, path: &Path) -> Result<PathBuf, Self::Error>;
    fn blob(&self, path: &Path, id: &str) -> Result<Vec<u8>, Self::Error>;
    fn captured(&self, _path: &Path, _revision: &str) -> Result<BTreeSet<PathBuf>, Self::Error> {
        Ok(BTreeSet::new())
    }
    fn tracked(&self) {}
    fn malformed(path: &Path) -> Self::Error;
    fn io(error: io::Error) -> Self::Error;

    fn detect_pointer(&self, source: &Path, bytes: &[u8]) -> Result<Option<Pointer>, Self::Error> {
        if bytes.len() > LIMIT || !bytes.starts_with(b"version ") {
            return Ok(None);
        }
        if !self.use_client()? {
            return Ok(Pointer::parse(bytes));
        }
        let out = self.execute(
            source,
            &["lfs", "pointer", "--check", "--stdin"],
            None,
            Some(bytes),
        )?;
        match out.status.code() {
            Some(0) => Ok(Pointer::metadata(bytes)),
            Some(1) => Ok(None),
            _ => Err(Self::failed("lfs", out)),
        }
    }
    fn lfs_attributes(
        &self,
        source: &Path,
        commit: Option<&str>,
        paths: &[&Path],
    ) -> Result<Vec<bool>, Self::Error> {
        self.read_lfs_attributes(source, commit, paths, false)
    }
    fn read_lfs_attributes(
        &self,
        source: &Path,
        commit: Option<&str>,
        paths: &[&Path],
        cached: bool,
    ) -> Result<Vec<bool>, Self::Error> {
        let names = filters::filter_names(
            paths,
            commit,
            cached,
            |args, input| self.checked(source, args, Some(input)),
            || Self::invalid("Incomplete Git filter attributes"),
        )?;
        let mut aliases = None;
        let mut captured = None;
        let mut result = Vec::with_capacity(paths.len());
        for (path, name) in paths.iter().zip(names) {
            let tracked = match name.as_slice() {
                b"lfs" => true,
                b"unspecified" | b"unset" | b"set" => false,
                _ => {
                    if aliases.is_none() {
                        aliases = Some(filters::aliases(self, source)?);
                    }
                    let active = aliases
                        .as_ref()
                        .is_some_and(|names| names.iter().any(|s| s.as_bytes() == name));
                    if !active && let Some(revision) = commit {
                        if captured.is_none() {
                            captured = Some(self.captured(source, revision)?);
                        }
                        captured.as_ref().is_some_and(|paths| paths.contains(*path))
                    } else {
                        active
                    }
                }
            };
            if tracked {
                self.tracked();
            }
            result.push(tracked);
        }
        Ok(result)
    }
}

/// The scan shares immutable blob reads and verified content only within a
/// single call. Never cache missing objects across retries.
pub struct Object {
    pub path: PathBuf,
    pub pointer: Pointer,
    pub available: bool,
}

fn blob_size<X: Executor>(git: &X, path: &Path, id: &str) -> Result<usize, X::Error> {
    if !valid_oid(id) {
        return Err(X::invalid("Invalid blob identity"));
    }
    let out = git.checked(path, &["cat-file", "-s", id], None)?;
    std::str::from_utf8(&out)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .ok_or_else(|| X::invalid("Invalid blob length"))
}

fn regular(e: &&TreeEntry) -> bool {
    matches!(e.mode.as_str(), "100644" | "100755")
}

pub fn scan<X: Source>(
    git: &X,
    source: &Path,
    commit: &str,
    tree: &[TreeEntry],
) -> Result<Vec<Object>, X::Error> {
    let mut result = Vec::new();
    let mut pointers = BTreeMap::<&str, Pointer>::new();
    let mut verified = BTreeMap::new();
    let mut store = None;
    let entries = tree.iter().filter(regular).collect::<Vec<_>>();
    for group in entries.chunks(2048) {
        let paths = group.iter().map(|e| e.path.as_path()).collect::<Vec<_>>();
        for (entry, tracked) in
            group
                .iter()
                .zip(git.lfs_attributes(source, Some(commit), &paths)?)
        {
            if !tracked {
                continue;
            }
            let ptr = if let Some(ptr) = pointers.get(entry.object.as_str()) {
                ptr.clone()
            } else {
                let size = blob_size(git, source, &entry.object)?;
                if size == 0 {
                    continue;
                }
                if size > LIMIT {
                    return Err(X::malformed(&entry.path));
                }
                let ptr = git
                    .detect_pointer(source, &git.blob(source, &entry.object)?)?
                    .ok_or_else(|| X::malformed(&entry.path))?;
                pointers.insert(&entry.object, ptr.clone());
                ptr
            };
            if store.is_none() {
                store = Some(git.store(source)?);
            }
            let root = store
                .as_deref()
                .ok_or_else(|| X::invalid("Missing object store"))?;
            let available = *verified
                .entry((ptr.oid.clone(), ptr.size))
                .or_insert_with(|| ptr.verified(root).is_ok());
            result.push(Object {
                path: entry.path.clone(),
                pointer: ptr,
                available,
            });
        }
    }
    Ok(result)
}

/// Git can reuse the clean blob after a rule change. Report a newly exposed
/// pointer but leave ordinary pointer-like text with no managed origin alone.
pub fn exposed_pointer<X: Source>(
    git: &X,
    source: &Path,
    parent: &str,
    next: &str,
    previous: &[TreeEntry],
    target: &[TreeEntry],
) -> Result<Option<PathBuf>, X::Error> {
    let mut managed = BTreeSet::new();
    let prior = previous.iter().filter(regular).collect::<Vec<_>>();
    for group in prior.chunks(2048) {
        let paths = group.iter().map(|e| e.path.as_path()).collect::<Vec<_>>();
        for (e, tracked) in group
            .iter()
            .zip(git.lfs_attributes(source, Some(parent), &paths)?)
        {
            if tracked {
                managed.insert(&e.object);
            }
        }
    }
    let candidates = target
        .iter()
        .filter(regular)
        .filter(|e| managed.contains(&e.object))
        .collect::<Vec<_>>();
    for group in candidates.chunks(2048) {
        let paths = group.iter().map(|e| e.path.as_path()).collect::<Vec<_>>();
        for (e, tracked) in group
            .iter()
            .zip(git.lfs_attributes(source, Some(next), &paths)?)
        {
            if tracked {
                continue;
            }
            if previous
                .iter()
                .any(|p| p.path == e.path && p.object == e.object)
                && !git.lfs_attributes(source, Some(parent), &[&e.path])?[0]
            {
                continue;
            }
            if blob_size(git, source, &e.object)? <= LIMIT
                && git
                    .detect_pointer(source, &git.blob(source, &e.object)?)?
                    .is_some()
            {
                return Ok(Some(e.path.clone()));
            }
        }
    }
    Ok(None)
}

pub fn safe_file(root: &Path, relative: &Path) -> io::Result<fs::File> {
    if relative
        .components()
        .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err(invalid("Invalid file path"));
    }
    let full = root.canonicalize()?.join(relative);
    if full.canonicalize()? != full {
        return Err(invalid("Unexpected link in file path"));
    }
    open_file(&full)
}

pub fn conflict_affects(conflicts: &[PathBuf], path: &Path) -> bool {
    conflicts.iter().any(|p| {
        p == path
            || (p.file_name().is_some_and(|n| n == ".gitattributes")
                && p.parent().is_some_and(|dir| path.starts_with(dir)))
    })
}

pub enum FileState {
    Pointer,
    Ready,
    Edited,
    Deleted,
    Conflict,
}

pub fn working_state<X: Source>(
    git: &X,
    source: &Path,
    path: &Path,
    pointer: &Pointer,
    conflicts: &[PathBuf],
) -> Result<FileState, X::Error> {
    if conflict_affects(conflicts, path) {
        return Ok(FileState::Conflict);
    }
    let mut input = match safe_file(source, path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(FileState::Deleted),
        Err(_) => return Ok(FileState::Conflict),
    };
    let mut bytes = Vec::new();
    input
        .by_ref()
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(X::io)?;
    if git.detect_pointer(source, &bytes)?.as_ref() == Some(pointer) {
        Ok(FileState::Pointer)
    } else if copy_digest(bytes.as_slice().chain(input), io::sink()).map_err(X::io)? == *pointer {
        Ok(FileState::Ready)
    } else {
        Ok(FileState::Edited)
    }
}

pub fn matches_content(root: &Path, path: &Path, pointer: &Pointer) -> io::Result<bool> {
    Ok(copy_digest(safe_file(root, path)?, io::sink())? == *pointer)
}

pub fn head<X: Executor>(
    git: &X,
    path: &Path,
    allow_unborn: impl FnOnce() -> Result<bool, X::Error>,
) -> Result<Option<String>, X::Error> {
    let out = git.execute(
        path,
        &["rev-parse", "--verify", "--quiet", "HEAD"],
        None,
        None,
    )?;
    match out.status.code() {
        Some(0) => Ok(Some(
            std::str::from_utf8(&out.stdout)
                .map_err(|_| X::invalid("Git returned unreadable text"))?
                .trim()
                .to_owned(),
        )),
        Some(1) if allow_unborn()? => Ok(None),
        _ => Err(X::failed("rev-parse", out)),
    }
}

pub fn branch_contains<X: Executor>(git: &X, path: &Path, commit: &str) -> Result<bool, X::Error> {
    if !valid_oid(commit) {
        return Err(X::invalid("Invalid commit identity"));
    }
    Ok(!git
        .checked(
            path,
            &[
                "for-each-ref",
                "--count=1",
                "--format=%(refname)",
                &format!("--contains={commit}"),
                "refs/heads",
                "refs/remotes",
            ],
            None,
        )?
        .is_empty())
}

pub fn history<X: Executor>(
    git: &X,
    path: &Path,
    head: &str,
    limit: usize,
) -> Result<Vec<String>, X::Error> {
    if !valid_oid(head) {
        return Err(X::invalid("Invalid commit identity"));
    }
    let bytes = git.checked(
        path,
        &["rev-list", &format!("--max-count={limit}"), head, "--"],
        None,
    )?;
    std::str::from_utf8(&bytes)
        .map_err(|_| X::invalid("Git returned unreadable text"))?
        .lines()
        .map(|id| {
            if !valid_oid(id) {
                return Err(X::invalid("Invalid commit identity"));
            }
            Ok(id.to_owned())
        })
        .collect()
}

fn paths<X: Executor>(git: &X, path: &Path, args: &[&str]) -> Result<BTreeSet<PathBuf>, X::Error> {
    let bytes = git.checked(path, args, None)?;
    std::str::from_utf8(&bytes)
        .map_err(|_| X::invalid("Git returned unreadable text"))?
        .split('\0')
        .filter(|s| !s.is_empty())
        .map(|s| Ok(PathBuf::from(s)))
        .collect()
}

pub fn workspace_paths<X: Executor>(
    git: &X,
    path: &Path,
    include_ignored: bool,
    exclude: Option<&str>,
) -> Result<BTreeSet<PathBuf>, X::Error> {
    let mut args = vec!["ls-files", "-z", "--cached", "--others"];
    if !include_ignored {
        args.push("--exclude-standard");
    }
    args.extend(["--", "."]);
    let rule = exclude.map(|s| format!(":(exclude){s}"));
    if let Some(rule) = &rule {
        args.push(rule);
    }
    paths(git, path, &args)
}

pub fn changed_paths<X: Executor>(
    git: &X,
    path: &Path,
    base: &str,
    exclude: Option<&str>,
) -> Result<BTreeSet<PathBuf>, X::Error> {
    if !valid_oid(base) {
        return Err(X::invalid("Invalid commit identity"));
    }
    let mut args = vec![
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--name-only",
        "--no-renames",
        "-z",
        base,
        "--",
    ];
    args.push(".");
    let rule = exclude.map(|s| format!(":(exclude){s}"));
    if let Some(rule) = &rule {
        args.push(rule);
    }
    paths(git, path, &args)
}

pub fn tracked_anywhere<X: Source>(
    git: &X,
    path: &Path,
    head: Option<&str>,
    paths: &[&Path],
) -> Result<Vec<bool>, X::Error> {
    let mut attrs = git.lfs_attributes(path, None, paths)?;
    let cached = git.read_lfs_attributes(path, None, paths, true)?;
    let prior = if let Some(commit) = head {
        git.lfs_attributes(path, Some(commit), paths)?
    } else {
        vec![false; paths.len()]
    };
    for (i, tracked) in attrs.iter_mut().enumerate() {
        *tracked |= cached[i] || prior[i];
    }
    Ok(attrs)
}

pub fn rule_changes<X: Source>(
    git: &X,
    path: &Path,
    base: Option<&str>,
    paths: &[&Path],
) -> Result<Vec<PathBuf>, X::Error> {
    let mut changed = Vec::new();
    for group in paths.chunks(2048) {
        let before = if let Some(base) = base {
            git.lfs_attributes(path, Some(base), group)?
        } else {
            vec![false; group.len()]
        };
        let after = git.lfs_attributes(path, None, group)?;
        for ((path, was), now) in group.iter().zip(before).zip(after) {
            if was != now {
                changed.push(path.to_path_buf());
            }
        }
    }
    Ok(changed)
}

/// Replace only a live, tracked pointer after rechecking HEAD and index
/// under the caller's write lease. The caller owns admission and capacity.
pub fn fill<X: Source>(
    git: &X,
    root: &Path,
    path: &Path,
    ptr: &Pointer,
    capacity: impl FnOnce() -> Result<(), X::Error>,
    revalidate: impl FnOnce() -> Result<bool, X::Error>,
    changed: impl Fn() -> X::Error,
) -> Result<(), X::Error> {
    let store = git.store(root)?;
    let target = root.join(path);
    let current = safe_file(root, path).map_err(X::io)?;
    let permissions = current.metadata().map_err(X::io)?.permissions();
    capacity()?;
    let mut tmp =
        tempfile::NamedTempFile::new_in(target.parent().ok_or_else(&changed)?).map_err(X::io)?;
    let verified = ptr.verified(&store).map_err(X::io)?;
    if copy_digest(verified, &mut tmp).map_err(X::io)? != *ptr {
        return Err(changed());
    }
    tmp.as_file().set_permissions(permissions).map_err(X::io)?;
    tmp.as_file().sync_all().map_err(X::io)?;
    if !revalidate()?
        || !git.read_lfs_attributes(root, None, &[path], true)?[0]
        || !git.lfs_attributes(root, None, &[path])?[0]
    {
        return Err(changed());
    }
    let mut bytes = Vec::new();
    safe_file(root, path)
        .map_err(X::io)?
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(X::io)?;
    if git.detect_pointer(root, &bytes)?.as_ref() != Some(ptr) {
        return Err(changed());
    }
    tmp.persist(&target).map_err(|e| X::io(e.error))?;
    if !matches_content(root, path, ptr).map_err(X::io)? {
        return Err(changed());
    }
    Ok(())
}

pub enum WorkingFile {
    EmptyOrAbsent,
    Placeholder(Pointer),
    Content { prefix: Vec<u8>, rest: fs::File },
}

pub fn working_file<X: Source>(git: &X, root: &Path, path: &Path) -> Result<WorkingFile, X::Error> {
    match fs::symlink_metadata(root.join(path)) {
        Ok(meta) if !meta.is_file() || meta.len() == 0 => return Ok(WorkingFile::EmptyOrAbsent),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(WorkingFile::EmptyOrAbsent),
        Err(e) => return Err(X::io(e)),
        _ => {}
    }
    let mut file = safe_file(root, path).map_err(X::io)?;
    let mut prefix = Vec::new();
    file.by_ref()
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut prefix)
        .map_err(X::io)?;
    if let Some(ptr) = git.detect_pointer(root, &prefix)? {
        Ok(WorkingFile::Placeholder(ptr))
    } else {
        Ok(WorkingFile::Content { prefix, rest: file })
    }
}

pub fn retained_blob(previous: &[TreeEntry], next: &[TreeEntry], path: &Path) -> bool {
    previous.iter().find(|e| e.path == path).is_some_and(|old| {
        next.iter()
            .any(|new| new.path == path && old.object == new.object)
    })
}
