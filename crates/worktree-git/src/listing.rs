use super::*;
pub struct WorktreeRegistration {
    pub path: PathBuf,
    pub branch: Option<String>,
    pub head: Option<String>,
}

pub fn branch_head<G: Git>(
    git: &G,
    source: &Path,
    reference: &str,
) -> Result<Option<String>, Error<G::Error>> {
    let output = git
        .run(
            source,
            &[
                "for-each-ref",
                "--format=%(refname) %(objectname) %(symref)",
                reference,
            ],
        )
        .map_err(Error::Command)?;
    for line in std::str::from_utf8(&output)?.lines() {
        let mut fields = line.splitn(3, ' ');
        let name = fields.next().unwrap_or_default();
        let head = fields.next().unwrap_or_default();
        let target = fields
            .next()
            .ok_or_else(|| Error::ReadFailed("Git returned an unreadable ref".into()))?;
        if !name.starts_with("refs/") || !valid_oid(head) {
            return Err(Error::ReadFailed(
                "Git returned an invalid ref object".into(),
            ));
        }
        if name == reference {
            if !target.is_empty() {
                return Err(Error::WorkspaceIdentityMismatch(
                    "managed branch became a symbolic ref; retaining material".into(),
                ));
            }
            return Ok(Some(head.to_owned()));
        }
    }
    Ok(None)
}

pub fn registrations<G: Git>(
    git: &G,
    source: &Path,
) -> Result<Vec<WorktreeRegistration>, Error<G::Error>> {
    let output = git
        .run(source, &["worktree", "list", "--porcelain", "-z"])
        .map_err(Error::Command)?;
    let invalid = || Error::ReadFailed("Git returned an incomplete worktree listing".into());
    let bytes = output.strip_suffix(b"\0\0").ok_or_else(invalid)?;
    let mut registrations = Vec::new();
    let mut fields = bytes.split(|byte| *byte == 0);
    while let Some(first) = fields.next() {
        let path = first
            .strip_prefix(b"worktree ")
            .filter(|path| !path.is_empty())
            .ok_or_else(invalid)?;
        let mut entry = WorktreeRegistration {
            path: PathBuf::from(std::str::from_utf8(path)?),
            branch: None,
            head: None,
        };
        let mut head_seen = false;
        let mut bare = false;
        let mut detached = false;
        for field in fields.by_ref() {
            if field.is_empty() {
                break;
            }
            if field.starts_with(b"worktree ") {
                return Err(invalid());
            }
            if field == b"bare" {
                bare = true;
            }
            if field == b"detached" {
                detached = true;
            }
            if let Some(value) = field.strip_prefix(b"HEAD ") {
                let value = std::str::from_utf8(value)?;
                let unborn =
                    matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte == b'0');
                if head_seen || (!unborn && !valid_oid(value)) {
                    return Err(invalid());
                }
                head_seen = true;
                entry.head = (!unborn).then(|| value.to_owned());
            }
            if let Some(value) = field.strip_prefix(b"branch ") {
                let value = std::str::from_utf8(value)?;
                if entry.branch.is_some() || !value.starts_with("refs/") {
                    return Err(invalid());
                }
                entry.branch = Some(value.to_owned());
            }
        }
        if !bare && (!head_seen || entry.branch.is_some() == detached) {
            return Err(invalid());
        }
        registrations.push(entry);
    }
    if registrations.is_empty() {
        return Err(invalid());
    }
    Ok(registrations)
}
