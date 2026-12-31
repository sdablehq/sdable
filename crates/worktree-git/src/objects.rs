//! Object reads shared with callers which supply their own process supervisor.
use super::*;

#[derive(Debug)]
pub struct MergePreview {
    pub tree: String,
    pub conflicted: bool,
    pub paths: Vec<PathBuf>,
    pub diagnostic: String,
}

pub fn merge_tree<E>(
    left: &str,
    right: &str,
    execute: impl FnOnce(&[&str]) -> Result<std::process::Output, E>,
) -> Result<MergePreview, Error<E>> {
    if !valid_oid(left) || !valid_oid(right) {
        return Err(Error::ReadFailed("expected exact merge parents".into()));
    }
    let out = execute(&[
        "merge-tree",
        "--write-tree",
        "--name-only",
        "-z",
        left,
        right,
    ])
    .map_err(Error::Command)?;
    let mut fields = out.stdout.split(|b| *b == 0);
    let tree = std::str::from_utf8(fields.next().unwrap_or_default())?
        .trim()
        .to_owned();
    if !matches!(out.status.code(), Some(0 | 1)) || !valid_oid(&tree) {
        return Err(Error::ReadFailed(format!(
            "merge-tree failed: {}",
            String::from_utf8_lossy(&out.stderr)
        )));
    }
    let mut paths = Vec::new();
    for field in fields.take_while(|f| !f.is_empty()) {
        let path = native_path(field)?;
        if path
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err(Error::ManagedPathOutsideRoot(path));
        }
        paths.push(path);
    }
    Ok(MergePreview {
        tree,
        conflicted: !out.status.success(),
        paths,
        diagnostic: format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeEntry {
    pub mode: String,
    pub kind: String,
    pub object: String,
    pub path: PathBuf,
}

pub fn read_blob<G: Git>(git: &G, source: &Path, object: &str) -> Result<Vec<u8>, Error<G::Error>> {
    if !valid_oid(object) {
        return Err(Error::ReadFailed(
            "blob read requires an exact object identity".into(),
        ));
    }
    Ok(git
        .run(source, &["cat-file", "blob", object])
        .map_err(Error::Command)?)
}

pub fn entries_at_paths<'a, G: Git>(
    git: &G,
    source: &Path,
    commit: &'a str,
    paths: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<TreeEntry>, Error<G::Error>> {
    let mut args = vec![
        "--literal-pathspecs",
        "ls-tree",
        "--full-tree",
        "-z",
        commit,
        "--",
    ];
    let fixed = args.len();
    let mut entries = Vec::new();
    let mut bytes = 0;
    for path in paths {
        if args.len() > fixed && (bytes + path.len() > 64 * 1024 || args.len() >= 2048) {
            entries.extend(parse_tree(
                &git.run(source, &args).map_err(Error::Command)?,
            )?);
            args.truncate(fixed);
            bytes = 0;
        }
        bytes += path.len() + 1;
        args.push(path);
    }
    if args.len() > fixed {
        entries.extend(parse_tree(
            &git.run(source, &args).map_err(Error::Command)?,
        )?);
    }
    Ok(entries)
}

pub fn list_tree<G: Git>(
    git: &G,
    source: &Path,
    tree: &str,
    recursive: bool,
) -> Result<Vec<TreeEntry>, Error<G::Error>> {
    if !valid_oid(tree) {
        return Err(Error::ReadFailed(
            "tree read requires an exact object identity".into(),
        ));
    }
    let mut args = vec!["ls-tree", "--full-tree", "-z"];
    if recursive {
        args.extend(["-r", "-t"]);
    }
    args.push(tree);
    let output = git.run(source, &args).map_err(Error::Command)?;
    parse_tree(&output)
}
pub fn parse_tree<E>(bytes: &[u8]) -> Result<Vec<TreeEntry>, Error<E>> {
    let invalid = || Error::ReadFailed("invalid Git tree entry".into());
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let bytes = bytes.strip_suffix(b"\0").ok_or_else(invalid)?;
    bytes
        .split(|byte| *byte == 0)
        .map(|entry| {
            let tab = entry
                .iter()
                .position(|byte| *byte == b'\t')
                .ok_or_else(invalid)?;
            let mut fields = std::str::from_utf8(&entry[..tab])?.split_whitespace();
            let (Some(mode), Some(kind), Some(object), None) =
                (fields.next(), fields.next(), fields.next(), fields.next())
            else {
                return Err(invalid());
            };
            if !valid_oid(object) {
                return Err(invalid());
            }
            let path = native_path(&entry[tab + 1..])?;
            if path.as_os_str().is_empty()
                || path
                    .components()
                    .any(|c| !matches!(c, Component::Normal(_)))
            {
                return Err(invalid());
            }
            Ok(TreeEntry {
                mode: mode.into(),
                kind: kind.into(),
                object: object.into(),
                path,
            })
        })
        .collect()
}

pub(crate) fn native_path<E>(bytes: &[u8]) -> Result<PathBuf, Error<E>> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        Ok(PathBuf::from(std::ffi::OsString::from_vec(bytes.to_vec())))
    }
    #[cfg(not(unix))]
    {
        Ok(PathBuf::from(std::str::from_utf8(bytes)?))
    }
}

pub fn branch_names<G: Git>(git: &G, source_path: &Path) -> Result<Vec<String>, Error<G::Error>> {
    let refs = git
        .run(
            source_path,
            &[
                "for-each-ref",
                "--format=%(refname:short)",
                "refs/heads",
                "refs/remotes",
            ],
        )
        .map_err(Error::Command)?;
    let mut refs: Vec<String> = std::str::from_utf8(&refs)?
        .lines()
        .map(str::trim)
        .filter(|value| !value.is_empty() && !value.ends_with("/HEAD"))
        .map(ToOwned::to_owned)
        .collect();
    refs.sort();
    refs.dedup();
    Ok(refs)
}

pub fn commit_count<G: Git>(
    git: &G,
    source: &Path,
    from: &str,
    to: &str,
) -> Result<u32, Error<G::Error>> {
    if !valid_oid(from) || !valid_oid(to) {
        return Err(Error::ReadFailed("expected exact history range".into()));
    }
    let bytes = git
        .run(
            source,
            &["rev-list", "--count", &format!("{from}..{to}"), "--"],
        )
        .map_err(Error::Command)?;
    std::str::from_utf8(&bytes)?
        .trim()
        .parse()
        .map_err(|_| Error::ReadFailed("invalid Git history count".into()))
}

pub fn summaries<G: Git>(
    git: &G,
    source: &Path,
    oid: &str,
    limit: u32,
) -> Result<Vec<(String, String)>, Error<G::Error>> {
    if !valid_oid(oid) {
        return Err(Error::ReadFailed("expected exact history start".into()));
    }
    let bytes = git
        .run(
            source,
            &[
                "log",
                "--no-ext-diff",
                "--no-textconv",
                "--format=%H%x00%s",
                &format!("--max-count={limit}"),
                oid,
                "--",
            ],
        )
        .map_err(Error::Command)?;
    std::str::from_utf8(&bytes)?
        .lines()
        .map(|line| {
            let (id, s) = line
                .split_once('\0')
                .filter(|(id, _)| valid_oid(id))
                .ok_or_else(|| Error::ReadFailed("invalid Git history record".into()))?;
            Ok((id.into(), s.into()))
        })
        .collect()
}

pub fn summary<G: Git>(git: &G, source: &Path, oid: &str) -> Result<String, Error<G::Error>> {
    if !valid_oid(oid) {
        return Err(Error::ReadFailed("expected exact commit".into()));
    }
    let bytes = git
        .run(
            source,
            &[
                "show",
                "--no-ext-diff",
                "--no-textconv",
                "-s",
                "--format=%s",
                oid,
                "--",
            ],
        )
        .map_err(Error::Command)?;
    Ok(std::str::from_utf8(&bytes)?.trim().to_owned())
}
