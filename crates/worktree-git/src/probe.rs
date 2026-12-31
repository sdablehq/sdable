//! Discovery and capability probes. File and hook discovery never runs a hook.
use crate::native::*;
use Access::Read;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    Ownership,
    Permission,
    Authentication,
    HostKey,
    NotRepository,
}
impl Failure {
    pub fn rejection(&self) -> Option<Rejection> {
        match self {
            Self::Git { detail, .. } if detail.contains("dubious ownership") => {
                Some(Rejection::Ownership)
            }
            Self::Git { detail, .. }
                if detail.contains("Permission denied (publickey)")
                    || detail.contains("Authentication failed") =>
            {
                Some(Rejection::Authentication)
            }
            Self::Git { detail, .. }
                if detail
                    .lines()
                    .any(|line| line.trim() == "Host key verification failed.") =>
            {
                Some(Rejection::HostKey)
            }
            Self::Git { detail, .. } if detail.contains("not a git repository") => {
                Some(Rejection::NotRepository)
            }
            Self::Git { detail, .. } if detail.contains("Permission denied") => {
                Some(Rejection::Permission)
            }
            Self::Io(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                Some(Rejection::Permission)
            }
            _ => None,
        }
    }
}

pub(crate) fn may_switch(url: &str, alternate: &str, error: &Failure) -> bool {
    fn ssh(s: &str) -> bool {
        if let Some(address) = s.strip_prefix("ssh://") {
            return !address
                .split('/')
                .next()
                .unwrap_or_default()
                .split_once('@')
                .is_some_and(|(user, _)| user.contains(':'));
        }
        !s.contains("://")
            && s.split_once(':')
                .is_some_and(|(host, _)| host.contains('@') && !host.contains('/'))
    }
    fn https(s: &str) -> bool {
        s.strip_prefix("https://")
            .and_then(|r| r.split('/').next())
            .is_some_and(|host| !host.is_empty() && !host.contains('@'))
    }
    (ssh(url)
        && https(alternate)
        && matches!(
            error.rejection(),
            Some(Rejection::HostKey | Rejection::Authentication)
        ))
        || (https(url) && ssh(alternate) && error.rejection() == Some(Rejection::Authentication))
}
#[derive(Debug)]
pub struct ObjectInfo {
    pub id: String,
    pub kind: String,
    pub size: u64,
}
#[derive(Debug)]
pub struct Hook {
    pub path: PathBuf,
    pub executable: bool,
}

impl Runtime {
    pub fn builtins(&self) -> Result<Vec<String>> {
        let mut cmd = Command::new(&self.program);
        self.bind(&mut cmd, Read)?;
        cmd.arg("--list-cmds=builtins");
        let out = self.execute(cmd, None)?;
        if !out.status.success() {
            return Err(Failure::exit("list-cmds", out));
        }
        Ok(String::from_utf8(out.stdout)?
            .lines()
            .map(str::to_owned)
            .collect())
    }
    /// Resolve the enclosing worktree of the directory entry, not a link target.
    pub fn locate_file(&self, path: &Path, access: Access) -> Result<(Repository, PathBuf)> {
        let parent = path
            .parent()
            .ok_or_else(|| invalid("expected file"))?
            .canonicalize()?;
        let r = self.open(&parent, access)?;
        if r.is_bare() {
            return Err(invalid("no checkout"));
        }
        let name = path
            .file_name()
            .ok_or_else(|| invalid("expected filename"))?;
        let rel = parent
            .strip_prefix(r.root())
            .map_err(|_| invalid("file outside worktree"))?
            .join(name);
        relative(rel.to_str().ok_or_else(|| invalid("non UTF-8 path"))?)?;
        Ok((r, rel))
    }
}

impl Repository {
    pub fn hook_file(&self, event: &str) -> Result<Option<Hook>> {
        if event.is_empty()
            || !event
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(invalid("invalid hook"));
        }
        let path = PathBuf::from(self.text(
            Read,
            &[
                "rev-parse",
                "--path-format=absolute",
                "--git-path",
                &format!("hooks/{event}"),
            ],
        )?);
        if !path.is_absolute() {
            return Err(invalid("unknown hook location"));
        }
        let meta = match fs::metadata(&path) {
            Ok(meta) => meta,
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                return Ok(None);
            }
            Err(e) => return Err(e.into()),
        };
        #[cfg(unix)]
        let executable = {
            use std::os::unix::fs::PermissionsExt;
            meta.is_file() && meta.permissions().mode() & 0o111 != 0
        };
        #[cfg(not(unix))]
        let executable = meta.is_file();
        Ok(Some(Hook { path, executable }))
    }
    pub fn objects(&self, names: &[&str]) -> Result<Vec<Option<ObjectInfo>>> {
        let mut input = Vec::new();
        for name in names {
            argument(name)?;
            if name.contains(['\r', '\n']) {
                return Err(invalid("invalid revision"));
            }
            input.extend_from_slice(name.as_bytes());
            input.push(b'\n');
        }
        let bytes = self.run(Read, &["cat-file", "--batch-check"], Some(&input))?;
        let mut result = Vec::new();
        for row in std::str::from_utf8(&bytes)?.lines() {
            if row.ends_with(" missing") {
                result.push(None);
                continue;
            }
            let mut parts = row.split_whitespace();
            let id = parts.next().ok_or_else(|| invalid("missing object id"))?;
            crate::refs::exact(id)?;
            let kind = parts.next().ok_or_else(|| invalid("missing object type"))?;
            let size = parts
                .next()
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| invalid("invalid object size"))?;
            result.push(Some(ObjectInfo {
                id: id.into(),
                kind: kind.into(),
                size,
            }));
        }
        if result.len() != names.len() {
            return Err(invalid("truncated batch response"));
        }
        Ok(result)
    }
}
