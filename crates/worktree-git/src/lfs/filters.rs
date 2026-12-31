//! LFS filter discovery and local-only execution with caller-owned resources.
use crate::plumbing::Executor;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Command,
};

pub fn filter_names<E>(
    paths: &[&Path],
    source: Option<&str>,
    cached: bool,
    run: impl FnOnce(&[&str], &[u8]) -> Result<Vec<u8>, E>,
    invalid: impl Fn() -> E,
) -> Result<Vec<Vec<u8>>, E> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let mut input = Vec::new();
    for path in paths {
        input.extend_from_slice(path.as_os_str().as_encoded_bytes());
        input.push(0);
    }
    let mut args = vec!["check-attr", "--stdin", "-z", "filter"];
    if cached {
        args.insert(1, "--cached");
    }
    let target;
    if let Some(commit) = source {
        target = format!("--source={commit}");
        args.insert(1, &target)
    }
    let output = run(&args, &input)?;
    let mut fields = output
        .strip_suffix(b"\0")
        .ok_or_else(&invalid)?
        .split(|b| *b == 0);
    let mut result = Vec::with_capacity(paths.len());
    for path in paths {
        if fields.next() != Some(path.as_os_str().as_encoded_bytes())
            || fields.next() != Some(b"filter")
        {
            return Err(invalid());
        }
        result.push(fields.next().ok_or_else(&invalid)?.to_vec());
    }
    if fields.next().is_some() {
        return Err(invalid());
    }
    Ok(result)
}

pub fn checkout_config_may_change<E: Executor>(git: &E, path: &Path) -> Result<bool, E::Error> {
    let out = git.execute(
        path,
        &[
            "config",
            "--includes",
            "--name-only",
            "--get-regexp",
            r"^(includeif\.(onbranch|gitdir|gitdir/i):.*\.path|extensions\.worktreeconfig)$",
        ],
        None,
        None,
    )?;
    match out.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(E::failed("config", out)),
    }
}

pub(crate) const FILTERS: &str = r"^filter\..*\.(clean|smudge|process|required)$";
fn settings<E: Executor>(git: &E, path: &Path) -> Result<BTreeMap<String, String>, E::Error> {
    let out = git.execute(
        path,
        &["config", "--null", "--get-regexp", FILTERS],
        None,
        None,
    )?;
    if out.status.code() == Some(1) && out.stdout.is_empty() {
        return Ok(BTreeMap::new());
    }
    if !out.status.success() {
        return Err(E::failed("config", out));
    }
    Ok(crate::refs::parse_settings(&out.stdout)
        .map_err(E::invalid)?
        .into_iter()
        .map(|(key, value)| (key, value.unwrap_or_default()))
        .collect())
}

fn native_lfs(value: &str) -> Option<&str> {
    let tail = value
        .strip_prefix("git-lfs ")
        .or_else(|| value.strip_prefix("git lfs "))?;
    matches!(
        tail,
        "filter-process"
            | "filter-process --skip"
            | "clean -- %f"
            | "smudge -- %f"
            | "smudge --skip -- %f"
    )
    .then_some(tail)
}

pub(crate) fn driver_alias<'a>(key: &'a str, value: &str) -> Option<&'a str> {
    let (name, kind) = key.strip_prefix("filter.")?.rsplit_once('.')?;
    if kind == "required" {
        return None;
    }
    native_lfs(value).map(|_| name)
}

pub(super) fn aliases<E: Executor>(git: &E, path: &Path) -> Result<Vec<String>, E::Error> {
    Ok(settings(git, path)?
        .into_iter()
        .filter_map(|(key, value)| driver_alias(&key, &value).map(str::to_owned))
        .collect())
}

pub fn media_store(bytes: &[u8]) -> Result<PathBuf, &'static str> {
    let media = std::str::from_utf8(bytes)
        .ok()
        .and_then(|s| {
            s.lines()
                .find_map(|line| line.strip_prefix("LocalMediaDir="))
        })
        .ok_or("Git LFS did not report its object store")?;
    let objects = Path::new(media);
    if objects.is_absolute()
        && objects.file_name().is_some_and(|n| n == "objects")
        && let Some(parent) = objects.parent()
    {
        return Ok(parent.canonicalize().unwrap_or_else(|_| parent.to_owned()));
    }
    Err("Invalid Git LFS object directory")
}

/// Only the exact recognized LFS command tails are interpolated. Unrelated
/// drivers stay native for admitted writes. A denied clean must fail loudly.
pub fn bind<E: Executor>(
    git: &E,
    cmd: &mut Command,
    path: &Path,
    verb: &str,
    policy: FilterPolicy,
    available: impl FnOnce() -> bool,
    scratch: impl FnOnce() -> Result<tempfile::TempDir, E::Error>,
    store: impl FnOnce() -> Result<PathBuf, E::Error>,
    common: impl FnOnce() -> Result<PathBuf, E::Error>,
) -> Result<Option<tempfile::TempDir>, E::Error> {
    let observing = matches!(
        verb,
        "status" | "diff" | "diff-index" | "write-tree" | "hash-object"
    );
    if !observing
        && !matches!(
            verb,
            "add"
                | "worktree"
                | "checkout"
                | "reset"
                | "switch"
                | "restore"
                | "merge"
                | "rebase"
                | "commit"
                | "merge-tree"
                | "read-tree"
                | "update-index"
                | "checkout-index"
                | "revert"
                | "cherry-pick"
                | "am"
        )
    {
        return Ok(None);
    }
    let settings = settings(git, path)?;
    let mut drivers = Vec::new();
    for (key, value) in &settings {
        if key.ends_with(".required") {
            continue;
        }
        if let Some(tail) = native_lfs(value) {
            if policy.manage_lfs {
                drivers.push((key.as_str(), tail));
            }
        } else if observing
            && !policy.allow_custom
            && !value.is_empty()
            && let Some((driver, _)) = key.rsplit_once('.')
        {
            cmd.arg("-c")
                .arg(format!("{key}=false"))
                .arg("-c")
                .arg(format!("{driver}.required=true"));
        }
    }
    if policy.manage_lfs
        && policy.has_lfs
        && !settings
            .keys()
            .any(|k| k.starts_with("filter.lfs.") && !k.ends_with(".required"))
    {
        drivers.push(("filter.lfs.process", "filter-process"));
    }
    if drivers.is_empty() {
        return Ok(None);
    }
    if !available() {
        for (key, _) in drivers {
            cmd.arg("-c").arg(format!(
                "{key}=echo 'Bundled Git LFS unavailable' >&2; exit 1"
            ));
        }
        return Ok(None);
    }
    let local = git.execute(
        path,
        &["config", "--local", "--get", "lfs.repositoryformatversion"],
        None,
        None,
    )?;
    let first = match local.status.code() {
        Some(0) => local.stdout == b"\n",
        Some(1) => true,
        _ => return Err(E::failed("config", local)),
    };
    let private = if observing || first {
        Some(scratch()?)
    } else {
        None
    };
    let mut invocation = "git".to_owned();
    if let Some(dir) = &private {
        if observing {
            cmd.arg("-c")
                .arg(format!("lfs.storage={}", dir.path().join("data").display()));
        }
        // git-lfs writes repositoryformatversion via config --local even with
        // -c. Use disposable metadata until this repository has a format.
        if first {
            git.checked(
                dir.path(),
                &["init", "--quiet", "--bare", "--template=", "metadata"],
                None,
            )?;
            // worktree add runs the filter inside the new checkout.
            let locate = if verb == "worktree" {
                r#"WORKTREE_LFS_MEDIA=$(git lfs env | /usr/bin/sed -n 's|^LocalMediaDir=\(/.*\)/objects$|\1|p') && test -n "$WORKTREE_LFS_MEDIA" && "#
            } else {
                let media = if observing {
                    dir.path().join("data")
                } else {
                    store()?
                };
                cmd.env("WORKTREE_LFS_MEDIA", media);
                ""
            };
            cmd.env("WORKTREE_LFS_METADATA", dir.path().join("metadata"))
                .env("WORKTREE_LFS_CONFIG", common()?.join("config"));
            invocation = format!(
                r#"{locate}unset GIT_COMMON_DIR GIT_INDEX_FILE && GIT_DIR="$WORKTREE_LFS_METADATA" GIT_WORK_TREE="$PWD" git -c "include.path=$WORKTREE_LFS_CONFIG" -c "lfs.storage=$WORKTREE_LFS_MEDIA""#
            );
        }
    }
    for (key, tail) in drivers {
        cmd.arg("-c").arg(format!("{key}={invocation} -c core.hooksPath=/dev/null -c lfs.url=file:///dev/null -c lfs.remote.autodetect=false -c lfs.remote.searchall=false lfs {tail}"));
    }
    Ok(private)
}

pub struct FilterPolicy {
    pub manage_lfs: bool,
    pub allow_custom: bool,
    pub has_lfs: bool,
}
