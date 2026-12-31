use super::*;
use crate::inspect::FileClass;
use std::collections::BTreeSet;

#[derive(Clone, Debug)]
pub struct IndexRecord {
    pub path: String,
    pub mode: String,
    pub object: String,
    pub stage: u8,
    pub skip_worktree: bool,
    pub assume_unchanged: bool,
}

fn rows<E>(bytes: &[u8]) -> Result<impl Iterator<Item = &str>, Error<E>> {
    if !bytes.is_empty() && !bytes.ends_with(b"\0") {
        return Err(Error::ReadFailed("incomplete Git file list".into()));
    }
    Ok(std::str::from_utf8(bytes)?.split_terminator('\0'))
}

fn check<E>(path: &str) -> Result<(), Error<E>> {
    crate::native::relative(path).map_err(|_| Error::ReadFailed("unsafe Git path".into()))
}
fn parse<E>(bytes: &[u8], flags: bool) -> Result<Vec<IndexRecord>, Error<E>> {
    let malformed = || Error::ReadFailed("invalid Git index entry".into());
    rows(bytes)?
        .map(|line| {
            let (header, path) = line.split_once('\t').ok_or_else(malformed)?;
            let mut fields = header.split_ascii_whitespace();
            let tag = if flags {
                fields.next().ok_or_else(malformed)?
            } else {
                "H"
            };
            let mode = fields.next().ok_or_else(malformed)?;
            let object = fields.next().ok_or_else(malformed)?;
            let stage = fields
                .next()
                .and_then(|v| v.parse::<u8>().ok())
                .filter(|n| *n <= 3)
                .ok_or_else(malformed)?;
            if fields.next().is_some()
                || tag.len() != 1
                || !crate::valid_oid(object)
                || !matches!(mode, "100644" | "100755" | "120000" | "160000")
            {
                return Err(malformed());
            }
            check(path)?;
            Ok(IndexRecord {
                path: path.into(),
                mode: mode.into(),
                object: object.into(),
                stage,
                assume_unchanged: tag.as_bytes()[0].is_ascii_lowercase(),
                skip_worktree: tag.eq_ignore_ascii_case("S"),
            })
        })
        .collect()
}

/// Return the original NUL records unchanged for update-index --index-info.
pub fn staged_records<G: Git>(git: &G, cwd: &Path) -> Result<Vec<u8>, Error<G::Error>> {
    git.run(cwd, &["--no-optional-locks", "ls-files", "--stage", "-z"])
        .map_err(Error::Command)
}
pub fn logical_index<G: Git>(git: &G, cwd: &Path) -> Result<Vec<IndexRecord>, Error<G::Error>> {
    parse(&staged_records(git, cwd)?, false)
}
pub fn index_flags<G: Git>(
    git: &G,
    cwd: &Path,
    paths: &[&str],
) -> Result<Vec<IndexRecord>, Error<G::Error>> {
    let mut args = vec!["ls-files", "--stage", "-v", "-z"];
    if !paths.is_empty() {
        args.insert(0, "--literal-pathspecs");
        args.push("--");
        for path in paths {
            check(path)?;
            args.push(path);
        }
    }
    parse(&git.run(cwd, &args).map_err(Error::Command)?, true)
}
pub fn unmerged_records<G: Git>(
    git: &G,
    cwd: &Path,
    paths: &[&str],
) -> Result<Vec<u8>, Error<G::Error>> {
    let mut args = vec![
        "--literal-pathspecs",
        "ls-files",
        "--unmerged",
        "--full-name",
        "-z",
        "--",
    ];
    for path in paths {
        check(path)?;
        args.push(path);
    }
    git.run(cwd, &args).map_err(Error::Command)
}
pub fn unmerged_paths<G: Git>(
    git: &G,
    cwd: &Path,
    paths: &[&str],
) -> Result<Vec<PathBuf>, Error<G::Error>> {
    let entries = parse(&unmerged_records(git, cwd, paths)?, false)?;
    Ok(entries
        .into_iter()
        .map(|e| PathBuf::from(e.path))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect())
}
pub fn files<G: Git>(
    git: &G,
    cwd: &Path,
    which: FileClass,
    paths: &[&str],
) -> Result<Vec<String>, Error<G::Error>> {
    let mut args = vec!["ls-files"];
    match which {
        FileClass::Tracked => args.extend(["--cached", "--deduplicate"]),
        FileClass::Untracked => args.extend(["--others", "--exclude-standard"]),
        FileClass::Ignored => args.extend(["--others", "--ignored", "--exclude-standard"]),
        FileClass::TrackedAndUntracked => args.extend([
            "--others",
            "--cached",
            "--exclude-standard",
            "--deduplicate",
        ]),
    }
    args.push("-z");
    if !paths.is_empty() {
        args.insert(0, "--literal-pathspecs");
        args.push("--");
        for p in paths {
            check(p)?;
            args.push(p);
        }
    }
    let raw = git.run(cwd, &args).map_err(Error::Command)?;
    Ok(rows(&raw)?.map(str::to_owned).collect())
}

/// A caller with a checkout-specific filter environment supplies the path
/// admission check before Git is allowed to read the working file.
pub fn hidden_change<G: Git, T>(
    git: &G,
    cwd: &Path,
    mut admit: impl FnMut(&Path) -> Result<T, G::Error>,
) -> Result<Option<PathBuf>, Error<G::Error>> {
    for item in index_flags(git, cwd, &[])? {
        if !(item.assume_unchanged || item.skip_worktree)
            || !matches!(item.mode.as_str(), "100644" | "100755")
        {
            continue;
        }
        let path = Path::new(&item.path);
        match fs::symlink_metadata(cwd.join(path)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && item.skip_worktree => continue,
            Ok(m) if m.is_file() => (),
            _ => return Ok(Some(path.into())),
        }
        let _guard = admit(path).map_err(Error::Command)?;
        let raw = git
            .run(cwd, &["hash-object", "--", &item.path])
            .map_err(Error::Command)?;
        if object_id(&raw)? != item.object {
            return Ok(Some(path.into()));
        }
    }
    Ok(None)
}

/// Use Git's rule engine, including per-directory excludes and negations.
pub fn ignored<E>(
    paths: &[&str],
    rules_only: bool,
    run: impl FnOnce(&[&str], Vec<u8>) -> Result<Output, E>,
    failed: impl FnOnce(Output) -> E,
) -> Result<Vec<String>, Error<E>> {
    if paths.is_empty() {
        return Ok(vec![]);
    }
    let mut data = Vec::new();
    for path in paths {
        check(path)?;
        data.extend_from_slice(b"./");
        data.extend_from_slice(path.as_bytes());
        data.push(0);
    }
    let mut args = vec!["check-ignore", "-z", "--stdin"];
    if rules_only {
        args.push("--no-index");
    }
    let out = run(&args, data).map_err(Error::Command)?;
    if !matches!(out.status.code(), Some(0 | 1)) {
        return Err(Error::Command(failed(out)));
    }
    Ok(rows(&out.stdout)?
        .map(|s| s.strip_prefix("./").unwrap_or(s).to_owned())
        .collect())
}

/// Literal output names are encoded separately from the optional exclusion
/// rule. The callback must use standard Git pathspec semantics for exclusions.
pub fn stage_all_except<E, T>(
    rule: Option<&str>,
    outputs: &[PathBuf],
    run: impl FnOnce(&[&str], Option<Vec<u8>>) -> Result<T, E>,
) -> Result<T, Error<E>> {
    let pattern = rule.map(|s| format!(":(exclude){s}"));
    if outputs.is_empty() {
        let result = match pattern {
            None => run(&["add", "-A"], None),
            Some(rule) => run(&["add", "--all", "--", ".", &rule], None),
        };
        return result.map_err(Error::Command);
    }
    let mut input = b".\0".to_vec();
    if let Some(rule) = pattern {
        input.extend_from_slice(rule.as_bytes());
        input.push(0);
    }
    for path in outputs {
        check(
            path.to_str()
                .ok_or_else(|| Error::ReadFailed("non-UTF-8 checkout path".into()))?,
        )?;
        input.extend_from_slice(b":(top,exclude,literal)");
        input.extend_from_slice(path.as_os_str().as_encoded_bytes());
        input.push(0);
    }
    run(
        &[
            "add",
            "--all",
            "--pathspec-from-file=-",
            "--pathspec-file-nul",
        ],
        Some(input),
    )
    .map_err(Error::Command)
}
