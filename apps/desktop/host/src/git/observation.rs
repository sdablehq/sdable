use super::*;

pub(super) struct WorktreeRegistration {
    pub path: PathBuf,
    pub branch: Option<String>,
    pub head: Option<String>,
}

fn invalid_status() -> GitMaterialError {
    GitMaterialError::ReadFailed("Git returned incomplete or invalid porcelain v2 facts".into())
}

pub(super) fn parse_status(bytes: &[u8]) -> Result<GitObservation, GitMaterialError> {
    let bytes = bytes.strip_suffix(b"\0").ok_or_else(invalid_status)?;
    let mut records = bytes.split(|byte| *byte == 0);
    let mut head = None;
    let mut branch = None;
    let mut tracked_changes = Vec::new();
    let mut untracked = Vec::new();
    let mut conflicts = Vec::new();
    while let Some(record) = records.next() {
        if let Some(value) = record.strip_prefix(b"# branch.oid ") {
            let value = git_text(value)?;
            if head.is_some() || (value != "(initial)" && !valid_oid(value)) {
                return Err(invalid_status());
            }
            head = Some((value != "(initial)").then(|| value.to_owned()));
            continue;
        }
        if let Some(value) = record.strip_prefix(b"# branch.head ") {
            let value = git_text(value)?;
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
        let path = PathBuf::from(git_text(values[fields - 1])?);
        if is_sdable_owned(&path) || kind == b'!' {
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
    Ok(GitObservation {
        head,
        branch,
        refs: Vec::new(),
        tracked_changes,
        untracked,
        conflicts,
    })
}

impl Operation {
    pub(super) fn observe(&self, source_path: &Path) -> Result<GitObservation, GitMaterialError> {
        if !source_path.is_dir() {
            return Err(GitMaterialError::SourceMissing(source_path.to_path_buf()));
        }
        let status = self.run_git(
            source_path,
            &[
                "--no-optional-locks",
                "status",
                "--porcelain=v2",
                "--branch",
                "-z",
                "--untracked-files=all",
            ],
        )?;
        let mut observation = parse_status(&status.stdout)?;
        observation.refs = self.branch_refs(source_path)?;
        Ok(observation)
    }

    pub(super) fn branch_refs(&self, source_path: &Path) -> Result<Vec<String>, GitMaterialError> {
        let refs = self.run_git(
            source_path,
            &[
                "for-each-ref",
                "--format=%(refname:short)",
                "refs/heads",
                "refs/remotes",
            ],
        )?;
        let mut refs: Vec<String> = git_text(&refs.stdout)?
            .lines()
            .map(str::trim)
            .filter(|value| !value.is_empty() && !value.ends_with("/HEAD"))
            .map(ToOwned::to_owned)
            .collect();
        refs.sort();
        refs.dedup();
        Ok(refs)
    }

    pub(super) fn branch_head(
        &self,
        source: &Path,
        reference: &str,
    ) -> Result<Option<String>, GitMaterialError> {
        let output = self.run_git(
            source,
            &[
                "for-each-ref",
                "--format=%(refname) %(objectname) %(symref)",
                reference,
            ],
        )?;
        for line in git_text(&output.stdout)?.lines() {
            let mut fields = line.splitn(3, ' ');
            let name = fields.next().unwrap_or_default();
            let head = fields.next().unwrap_or_default();
            let target = fields.next().ok_or_else(|| {
                GitMaterialError::ReadFailed("Git returned an unreadable ref".into())
            })?;
            if !name.starts_with("refs/") || !valid_oid(head) {
                return Err(GitMaterialError::ReadFailed(
                    "Git returned an invalid ref object".into(),
                ));
            }
            if name == reference {
                if !target.is_empty() {
                    return Err(GitMaterialError::WorkspaceIdentityMismatch(
                        "managed branch became a symbolic ref; retaining material".into(),
                    ));
                }
                return Ok(Some(head.to_owned()));
            }
        }
        Ok(None)
    }

    pub(super) fn worktree_registrations(
        &self,
        source: &Path,
    ) -> Result<Vec<WorktreeRegistration>, GitMaterialError> {
        let output = self.run_git(source, &["worktree", "list", "--porcelain", "-z"])?;
        let invalid =
            || GitMaterialError::ReadFailed("Git returned an incomplete worktree listing".into());
        let bytes = output.stdout.strip_suffix(b"\0\0").ok_or_else(invalid)?;
        let mut registrations = Vec::new();
        let mut fields = bytes.split(|byte| *byte == 0);
        while let Some(first) = fields.next() {
            let path = first
                .strip_prefix(b"worktree ")
                .filter(|path| !path.is_empty())
                .ok_or_else(invalid)?;
            let mut entry = WorktreeRegistration {
                path: PathBuf::from(String::from_utf8_lossy(path).into_owned()),
                branch: None,
                head: None,
            };
            let mut head_seen = false;
            let mut bare = false;
            let mut detached = false;
            while let Some(field) = fields.next() {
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
                    let value = git_text(value)?;
                    let unborn =
                        matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte == b'0');
                    if head_seen || (!unborn && !valid_oid(value)) {
                        return Err(invalid());
                    }
                    head_seen = true;
                    entry.head = (!unborn).then(|| value.to_owned());
                }
                if let Some(value) = field.strip_prefix(b"branch ") {
                    let value = git_text(value)?;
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
}
