//! LFS transport mechanics. The caller must authorize the repository,
//! endpoint, credentials and every returned action before sending data.
use super::{Pointer, open_file};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::{self, Read, Seek, SeekFrom},
    path::Path,
    process::{Command, Output},
};

pub const MEDIA: &str = "application/vnd.git-lfs+json";

pub fn progress_bytes(path: &Path) -> Option<u64> {
    let mut file = open_file(path).ok()?;
    let len = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(len.saturating_sub(8192))).ok()?;
    let mut line = String::new();
    file.take(8192).read_to_string(&mut line).ok()?;
    line.lines().rev().find_map(|line| {
        let mut fields = line.split_whitespace();
        if !matches!(fields.next()?, "upload" | "download") {
            return None;
        }
        fields.next()?;
        fields.next()?.split_once('/')?.0.parse().ok()
    })
}

pub enum Failure {
    Denied,
    Missing,
    Capacity,
    Unknown,
}

fn classify(stderr: &[u8]) -> Failure {
    let text = String::from_utf8_lossy(stderr).to_lowercase();
    if text.contains("401")
        || text.contains("403")
        || text.contains("permission denied")
        || text.contains("authentication")
    {
        Failure::Denied
    } else if text.contains("404") || text.contains("not found") {
        Failure::Missing
    } else if text.contains("no space") {
        Failure::Capacity
    } else {
        Failure::Unknown
    }
}

/// Both the file adapter and the caller's network adapter transport a single
/// verified identity. Only an admitted caller may publish the staged result.
pub fn staged<E>(
    store: &Path,
    stage: &Path,
    ptr: &Pointer,
    upload: bool,
    io: impl Fn(io::Error) -> E,
    transfer: impl FnOnce() -> Result<(), E>,
) -> Result<(), E> {
    if upload {
        ptr.save(stage, ptr.verified(store).map_err(&io)?)
            .map_err(&io)?;
    }
    transfer()?;
    if !upload {
        ptr.verified(stage).map_err(io)?;
    }
    Ok(())
}

pub fn isolated_environment(cmd: &mut Command, base: &Path, progress: &Path) {
    cmd.env_clear()
        .current_dir(base)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_LFS_SKIP_SMUDGE", "0")
        .env("HOME", base)
        .env("LANG", "C")
        .env("GIT_LFS_PROGRESS", progress);
}

/// The executor is bound to a fresh private directory and an isolated tool
/// environment. The boolean selects the LFS binary instead of Git.
pub fn local<E>(
    base: &Path,
    store: &Path,
    ptr: &Pointer,
    url: &str,
    upload: bool,
    mut execute: impl FnMut(bool, &[&str], Option<Vec<u8>>) -> Result<Output, E>,
    failed: impl Fn(Failure) -> E,
    io: impl Fn(io::Error) -> E,
) -> Result<(), E> {
    if !url.starts_with("file://") {
        return Err(failed(Failure::Denied));
    }
    let mut run = |lfs, args: &[&str], input| {
        let out = execute(lfs, args, input)?;
        if !out.status.success() {
            return Err(failed(classify(&out.stderr)));
        }
        Ok(())
    };
    run(false, &["init", "-q", "-b", "main"], None)?;
    for (key, value) in [
        ("remote.origin.url", url),
        ("lfs.concurrenttransfers", "1"),
        ("lfs.transfer.maxretries", "1"),
        ("http.followRedirects", "false"),
        ("lfs.fetchrecentalways", "false"),
    ] {
        run(false, &["config", "--local", key, value], None)?;
    }
    staged(store, &base.join(".git/lfs"), ptr, upload, io, || {
        if upload {
            run(true, &["push", "--object-id", "origin", &ptr.oid], None)
        } else {
            run(
                true,
                &["smudge", "--", "content"],
                Some(ptr.encode().into_bytes()),
            )
        }
    })
}

pub fn credential_request(cmd: &mut Command, source: &Path, remote: &str) -> Option<Vec<u8>> {
    if remote.contains(['\r', '\n', '\0']) {
        return None;
    }
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_PARAMETERS",
        "GIT_COMMON_DIR",
    ] {
        cmd.env_remove(key);
    }
    cmd.current_dir(source)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["credential", "fill"]);
    Some(format!("url={remote}\n\n").into_bytes())
}

pub fn credential_fields(bytes: &[u8]) -> Option<(&str, &str)> {
    let fields = std::str::from_utf8(bytes).ok()?;
    let value = |prefix: &str| {
        fields
            .lines()
            .find_map(|l| l.strip_prefix(prefix))
            .filter(|s| !s.is_empty())
    };
    Some((value("username=")?, value("password=")?))
}

pub fn ssh_authentication(cmd: &mut Command, path: &str, upload: bool) -> Option<()> {
    let path = path.trim_start_matches('/');
    if path.is_empty()
        || path.starts_with('-')
        || !path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b))
    {
        return None;
    }
    cmd.args(["git-lfs-authenticate", path, direction(upload)]);
    Some(())
}

fn direction(upload: bool) -> &'static str {
    if upload { "upload" } else { "download" }
}

pub fn batch(base_path: &str, ptr: &Pointer, upload: bool) -> (String, String) {
    let path = format!("{}/objects/batch", base_path.trim_end_matches('/'));
    let body = json!({"operation":direction(upload),"transfers":["basic"],"objects":[ptr],"hash_algo":"sha256"});
    (path, body.to_string())
}

pub enum BatchError {
    Invalid,
    Remote(u16),
}

pub struct Actions<'a> {
    pub transfer: &'a Value,
    pub verify: Option<&'a Value>,
}

/// A missing upload action set for this exact object means it is present.
/// Never trust the destination based on the batch response alone.
pub fn actions<'a>(
    data: &'a Value,
    ptr: &Pointer,
    upload: bool,
) -> Result<Option<Actions<'a>>, BatchError> {
    if data.get("transfer").is_some_and(|v| v != "basic")
        || data.get("hash_algo").is_some_and(|v| v != "sha256")
    {
        return Err(BatchError::Invalid);
    }
    let [item] = data["objects"]
        .as_array()
        .ok_or(BatchError::Invalid)?
        .as_slice()
    else {
        return Err(BatchError::Invalid);
    };
    if item["oid"] != ptr.oid || item["size"] != ptr.size {
        return Err(BatchError::Invalid);
    }
    if let Some(error) = item.get("error") {
        let code = error["code"]
            .as_u64()
            .and_then(|c| u16::try_from(c).ok())
            .unwrap_or(500);
        return Err(BatchError::Remote(code));
    }
    let actions = &item["actions"];
    if upload && (actions.is_null() || actions.as_object().is_some_and(|a| a.is_empty())) {
        return Ok(None);
    }
    Ok(Some(Actions {
        transfer: &actions[direction(upload)],
        verify: actions.get("verify"),
    }))
}

/// Verify a bounded stream while the caller controls network I/O and progress.
pub struct Download<'a> {
    expected: &'a Pointer,
    remaining: u64,
    hash: Sha256,
}
impl<'a> Download<'a> {
    pub fn new(expected: &'a Pointer, length: Option<u64>) -> Option<Self> {
        if length.is_some_and(|size| size != expected.size) {
            return None;
        }
        Some(Self {
            expected,
            remaining: expected.size,
            hash: Sha256::new(),
        })
    }
    pub fn update(&mut self, chunk: &[u8]) -> Option<u64> {
        self.remaining = self.remaining.checked_sub(chunk.len() as u64)?;
        self.hash.update(chunk);
        Some(self.expected.size - self.remaining)
    }
    pub fn verified(self) -> bool {
        self.remaining == 0 && format!("{:x}", self.hash.finalize()) == self.expected.oid
    }
}
