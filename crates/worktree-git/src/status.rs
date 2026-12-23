use super::*;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub head: Option<String>,
    pub branch: Option<String>,
    pub tracked_changes: Vec<PathBuf>,
    pub untracked: Vec<PathBuf>,
    pub conflicts: Vec<PathBuf>,
}
pub fn status<G: Git>(git: &G, cwd: &Path) -> Result<Status, Error<G::Error>> {
    let output = git
        .run(
            cwd,
            &[
                "--no-optional-locks",
                "status",
                "--porcelain=v2",
                "--branch",
                "-z",
                "--untracked-files=all",
            ],
        )
        .map_err(Error::Command)?;
    parse_status(&output)
}
fn invalid_status<E>() -> Error<E> {
    Error::ReadFailed("Git returned incomplete or invalid porcelain v2 facts".into())
}

pub fn parse_status<E>(bytes: &[u8]) -> Result<Status, Error<E>> {
    let bytes = bytes.strip_suffix(b"\0").ok_or_else(invalid_status)?;
    let mut records = bytes.split(|byte| *byte == 0);
    let mut head = None;
    let mut branch = None;
    let mut tracked_changes = Vec::new();
    let mut untracked = Vec::new();
    let mut conflicts = Vec::new();
    while let Some(record) = records.next() {
        if let Some(value) = record.strip_prefix(b"# branch.oid ") {
            let value = std::str::from_utf8(value)?;
            if head.is_some() || (value != "(initial)" && !valid_oid(value)) {
                return Err(invalid_status());
            }
            head = Some((value != "(initial)").then(|| value.to_owned()));
            continue;
        }
        if let Some(value) = record.strip_prefix(b"# branch.head ") {
            let value = std::str::from_utf8(value)?;
            if branch.is_some()
                || value.is_empty()
                || value
                    .bytes()
                    .any(|byte| byte.is_ascii_whitespace() || byte == 0)
            {
                return Err(invalid_status());
            }
            branch = Some((value != "(detached)").then(|| value.to_owned()));
            continue;
        }
        if record.starts_with(b"# ") {
            continue;
        }
        let kind = record.first().copied().ok_or_else(invalid_status)?;
        let fields = match kind {
            b'1' => 9,
            b'2' => 10,
            b'u' => 11,
            b'?' | b'!' => 2,
            _ => return Err(invalid_status()),
        };
        let values: Vec<_> = record.splitn(fields, |byte| *byte == b' ').collect();
        if values.len() != fields
            || values[0] != &record[..1]
            || values.iter().any(|value| value.is_empty())
        {
            return Err(invalid_status());
        }
        if matches!(kind, b'1' | b'2' | b'u')
            && (values[1].len() != 2 || !values[1].iter().all(|byte| b".MTADRCU".contains(byte)))
        {
            return Err(invalid_status());
        }
        if kind == b'2' && records.next().is_none_or(|path| path.is_empty()) {
            return Err(invalid_status());
        }
        let path = PathBuf::from(std::str::from_utf8(values[fields - 1])?);
        if kind == b'!' {
            continue;
        }
        if kind == b'?' {
            untracked.push(path);
        } else {
            if kind == b'u' {
                conflicts.push(path.clone());
            }
            tracked_changes.push(path);
        }
    }
    let head = head.ok_or_else(invalid_status)?;
    let branch = branch.ok_or_else(invalid_status)?;
    if head.is_none() && branch.is_none() {
        return Err(invalid_status());
    }
    tracked_changes.sort();
    untracked.sort();
    conflicts.sort();
    Ok(Status {
        head,
        branch,
        tracked_changes,
        untracked,
        conflicts,
    })
}
