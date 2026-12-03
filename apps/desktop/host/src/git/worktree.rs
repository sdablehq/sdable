use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct WorktreeRegistrationIdentity {
    pub(super) git_dir: PathBuf,
    gitdir: String,
    commondir: String,
    head: String,
}

pub(super) fn validated_paths(
    operation: &Operation,
    source: &Path,
    workspace_id: &str,
) -> Result<(PathBuf, PathBuf, PathBuf), GitMaterialError> {
    validate_attempt_id(workspace_id)?;
    let source = source.canonicalize().map_err(cleanup_read_failure)?;
    let top = operation
        .required_git_path(&source, &["rev-parse", "--show-toplevel"])?
        .canonicalize()
        .map_err(cleanup_read_failure)?;
    if source != top {
        return Err(GitMaterialError::WorkspaceIdentityMismatch(
            "workspace source is not the bound repository root".into(),
        ));
    }
    let common = operation.git_common_directory(&source)?;
    for boundary in workspace_boundaries(&source, workspace_id)? {
        match fs::symlink_metadata(&boundary) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(GitMaterialError::ManagedPathOutsideRoot(boundary));
            }
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => {
                fs::read_dir(&boundary).map_err(cleanup_read_failure)?;
                return Err(GitMaterialError::ManagedPathOutsideRoot(boundary));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(cleanup_read_failure(error)),
        }
    }
    let path = workspace_path(&source, workspace_id)?;
    Ok((source, path, common))
}

pub(super) fn read_state(path: &Path) -> Result<String, GitMaterialError> {
    let metadata = fs::symlink_metadata(path).map_err(cleanup_read_failure)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(GitMaterialError::WorkspaceIdentityMismatch(format!(
            "Git registration state is not a regular file: {}",
            path.display()
        )));
    }
    fs::read_to_string(path).map_err(cleanup_read_failure)
}

fn reject_lock(path: &Path) -> Result<(), GitMaterialError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Err(GitMaterialError::WorkspaceIdentityMismatch(format!(
            "workspace access is blocked by Git lock: {}",
            path.display()
        ))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(cleanup_read_failure(error)),
    }
}

pub(super) fn inspect_workspace_registration(
    operation: &Operation,
    source: &Path,
    common: &Path,
    path: &Path,
    branch: &str,
) -> Result<Option<WorktreeRegistrationIdentity>, GitMaterialError> {
    inspect_registration(operation, source, common, path, branch, true)
}

pub(super) fn inspect_owned_registration(
    operation: &Operation,
    source: &Path,
    common: &Path,
    path: &Path,
    branch: &str,
) -> Result<Option<WorktreeRegistrationIdentity>, GitMaterialError> {
    inspect_registration(operation, source, common, path, branch, false)
}

fn inspect_registration(
    operation: &Operation,
    source: &Path,
    common: &Path,
    path: &Path,
    branch: &str,
    require_material: bool,
) -> Result<Option<WorktreeRegistrationIdentity>, GitMaterialError> {
    let reference = format!("refs/heads/{branch}");
    for lock in ["packed-refs.lock", "config.lock", "shallow.lock"] {
        reject_lock(&common.join(lock))?;
    }
    reject_lock(&common.join(format!("{reference}.lock")))?;
    let mut target_count = 0;
    for entry in operation.worktree_registrations(source)? {
        let entry_path = resolve_cleanup_path(&entry.path)?;
        if entry_path == path {
            target_count += 1;
            if entry.branch.as_deref() != Some(reference.as_str())
                && (require_material || entry.branch.is_some())
            {
                return Err(GitMaterialError::WorkspaceIdentityMismatch(format!(
                    "target registration does not own expected branch {reference}"
                )));
            }
        } else if entry.branch.as_deref() == Some(reference.as_str()) {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(format!(
                "managed branch is occupied by another worktree: {}",
                entry.path.display()
            )));
        }
    }
    if target_count > 1 {
        return Err(GitMaterialError::WorkspaceIdentityMismatch(
            "multiple Git registrations claim the recovery path".into(),
        ));
    }
    let root = common.join("worktrees");
    let entries = match fs::symlink_metadata(&root) {
        Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {
            Some(fs::read_dir(&root).map_err(cleanup_read_failure)?)
        }
        Ok(_) => {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "Git worktrees administration root is not an ordinary directory".into(),
            ));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(cleanup_read_failure(error)),
    };
    let mut target = None;
    for entry in entries.into_iter().flatten() {
        let entry = entry.map_err(cleanup_read_failure)?;
        let dir = entry.path();
        let metadata = fs::symlink_metadata(&dir).map_err(cleanup_read_failure)?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(format!(
                "invalid Git administration directory: {}",
                dir.display()
            )));
        }
        let gitdir = read_state(&dir.join("gitdir"))?;
        let backlink = PathBuf::from(gitdir.trim_end_matches(['\r', '\n']));
        if !backlink.is_absolute() {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "Git worktree backlink is not absolute".into(),
            ));
        }
        if resolve_cleanup_path(&backlink)? != path.join(".git") {
            continue;
        }
        if target.is_some() {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "multiple Git administration directories claim the recovery path".into(),
            ));
        }
        for lock in ["locked", "index.lock", "HEAD.lock", "config.worktree.lock"] {
            reject_lock(&dir.join(lock))?;
        }
        let head = if require_material {
            let operation = operation::observe_operation_at(&dir)?;
            if operation != GitWorktreeOperation::None {
                return Err(GitMaterialError::WorkspaceOperationInProgress(operation));
            }
            let head = read_state(&dir.join("HEAD"))?;
            if head.trim() != format!("ref: {reference}") {
                return Err(GitMaterialError::WorkspaceIdentityMismatch(
                    "Git administration HEAD does not match the managed branch".into(),
                ));
            }
            head
        } else {
            String::new()
        };
        let commondir = read_state(&dir.join("commondir"))?;
        if dir
            .join(commondir.trim())
            .canonicalize()
            .map_err(cleanup_read_failure)?
            != common
        {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "Git administration directory belongs to another repository".into(),
            ));
        }
        target = Some(WorktreeRegistrationIdentity {
            git_dir: dir,
            gitdir,
            commondir,
            head,
        });
    }
    if target_count != usize::from(target.is_some()) {
        return Err(GitMaterialError::WorkspaceIdentityMismatch(
            "Git listing and target administration backlink disagree".into(),
        ));
    }
    Ok(target)
}
