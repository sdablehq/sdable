use super::*;
use sha2::{Digest, Sha256};
use std::io::Read;

/// Keep a sentinel byte so consumers can distinguish an exact-size result.
pub fn append_bounded(bytes: &mut Vec<u8>, chunk: &[u8], limit: usize) {
    let remaining = limit.saturating_add(1).saturating_sub(bytes.len());
    bytes.extend_from_slice(&chunk[..remaining.min(chunk.len())]);
}

pub(crate) fn open_regular<E>(file: &Path) -> Result<fs::File, Error<E>> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let input = options.open(file)?;
    if !input.metadata()?.is_file() {
        return Err(Error::ReadFailed(
            "working entry changed while reading".into(),
        ));
    }
    Ok(input)
}
pub(crate) fn executable(meta: &fs::Metadata) -> bool {
    #[cfg(unix)]
    let executable = {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    };
    #[cfg(not(unix))]
    let executable = {
        let _ = meta;
        false
    };
    executable
}

pub struct WorkingBytes {
    pub digest: String,
    pub executable: bool,
    pub symlink: bool,
    pub bytes: Option<Vec<u8>>,
}

/// Hash all bytes without buffering beyond the preview allowance. A link's
/// payload is its target name, never the contents of that target.
pub fn working_bytes<E>(
    file: &Path,
    meta: &fs::Metadata,
    limit: usize,
) -> Result<WorkingBytes, Error<E>> {
    if meta.is_symlink() {
        let bytes = fs::read_link(file)?.as_os_str().as_encoded_bytes().to_vec();
        return Ok(WorkingBytes {
            digest: format!("{:x}", Sha256::digest(&bytes)),
            executable: false,
            symlink: true,
            bytes: Some(bytes),
        });
    }
    if !meta.is_file() {
        return Err(Error::ReadFailed(
            "Selected material contains a non-file entry".into(),
        ));
    }
    let mut input = open_regular(file)?;
    let mut hash = Sha256::new();
    let mut preview = Some(Vec::new());
    let mut buf = [0; 65536];
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        if let Some(bytes) = preview.as_mut() {
            if n <= limit.saturating_sub(bytes.len()) {
                bytes.extend_from_slice(&buf[..n]);
            } else {
                preview = None;
            }
        }
    }
    let executable = executable(meta);
    Ok(WorkingBytes {
        digest: format!("{:x}", hash.finalize()),
        executable,
        symlink: false,
        bytes: preview,
    })
}

#[derive(Clone, Copy)]
pub enum Layer<'a> {
    Staged(Option<&'a str>),
    Worktree(Option<&'a str>),
    Commits(&'a str, &'a str),
}
impl<'a> Layer<'a> {
    pub(crate) fn revisions(self, args: &mut Vec<&'a str>) {
        match self {
            Self::Staged(base) => {
                args.push("--cached");
                args.extend(base);
            }
            Self::Worktree(base) => args.extend(base),
            Self::Commits(a, b) => args.extend([a, b]),
        }
    }
}

/// Dispatch a binary patch through the existing streaming or capture owner.
/// Callers supply their repository-specific exclusion rule, if any.
pub fn binary_diff<E, T>(
    layer: Layer<'_>,
    exclude: Option<&str>,
    run: impl FnOnce(&[&str]) -> Result<T, E>,
) -> Result<T, Error<E>> {
    let valid = |value: &str| value == "HEAD" || crate::valid_oid(value);
    let accepted = match layer {
        Layer::Staged(base) | Layer::Worktree(base) => base.is_none_or(valid),
        Layer::Commits(a, b) => valid(a) && valid(b),
    };
    if !accepted {
        return Err(Error::ReadFailed(
            "expected HEAD or an exact diff operand".into(),
        ));
    }
    let mut args = vec!["diff", "--no-ext-diff", "--no-textconv", "--binary"];
    layer.revisions(&mut args);
    args.extend(["--", "."]);
    let rule = exclude.map(|s| format!(":(exclude){s}"));
    if let Some(rule) = &rule {
        args.push(rule);
    }
    run(&args).map_err(Error::Command)
}

/// Content digest of native operation metadata. Unlike the operation run
/// identity, this historical digest deliberately excludes inode/timestamp data.
pub fn operation_digest<E>(git_dir: &Path, mut budget: usize) -> Result<String, Error<E>> {
    let mut hash = Sha256::new();
    for name in [
        "rebase-merge",
        "rebase-apply",
        "REBASE_HEAD",
        "sequencer",
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "BISECT_START",
    ] {
        hash.update(name.as_bytes());
        hash_state(&git_dir.join(name), &mut hash, &mut budget)?;
    }
    Ok(format!("{:x}", hash.finalize()))
}
fn hash_state<E>(path: &Path, hash: &mut Sha256, budget: &mut usize) -> Result<(), Error<E>> {
    let Some(meta) = crate::entry(path)? else {
        hash.update(b"absent\0");
        return Ok(());
    };
    if meta.is_dir() {
        let mut entries = fs::read_dir(path)?.collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            hash.update(entry.file_name().as_encoded_bytes());
            hash_state(&entry.path(), hash, budget)?;
        }
    } else if meta.is_file() {
        let mut bytes = Vec::new();
        fs::File::open(path)?
            .take((*budget as u64).saturating_add(1))
            .read_to_end(&mut bytes)?;
        *budget = budget.checked_sub(bytes.len()).ok_or_else(|| {
            Error::ReadFailed("Git operation metadata exceeds observation limit".into())
        })?;
        hash.update(bytes);
    } else {
        return Err(Error::ReadFailed(
            "unsupported Git operation metadata entry".into(),
        ));
    }
    hash.update([0]);
    Ok(())
}
