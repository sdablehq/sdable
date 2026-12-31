use super::*;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Registration {
    pub git_dir: PathBuf,
    // Historical approvals without an identity deserialize, but cannot
    // authorize replacing a registration on a subsequent recovery.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) identity: Option<DirectoryIdentity>,
    gitdir: String,
    commondir: String,
    head: String,
}

pub fn resolve_cleanup_path<E>(path: &Path) -> Result<PathBuf, Error<E>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => path.canonicalize().map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                Error::ManagedPathOutsideRoot(path.to_path_buf())
            } else {
                Error::Io(error)
            }
        }),
        Ok(_) => path.canonicalize().map_err(Error::Io),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let parent = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .ok_or_else(|| Error::ManagedPathOutsideRoot(path.to_path_buf()))?;
            let name = path
                .file_name()
                .ok_or_else(|| Error::ManagedPathOutsideRoot(path.to_path_buf()))?;
            Ok(resolve_cleanup_path(parent)?.join(name))
        }
        Err(error) => Err(Error::Io(error)),
    }
}

pub(crate) fn read_state<E>(path: &Path) -> Result<String, Error<E>> {
    let metadata = fs::symlink_metadata(path).map_err(Error::Io)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(Error::WorkspaceIdentityMismatch(format!(
            "Git registration state is not a regular file: {}",
            path.display()
        )));
    }
    fs::read_to_string(path).map_err(Error::Io)
}

fn reject_lock<E>(path: &Path) -> Result<(), Error<E>> {
    match fs::symlink_metadata(path) {
        Ok(_) => Err(Error::WorkspaceIdentityMismatch(format!(
            "workspace access is blocked by Git lock: {}",
            path.display()
        ))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(Error::Io(error)),
    }
}

pub struct Inspection {
    pub registration: Option<Registration>,
    pub listed_head: Option<String>,
}

pub fn inspect_registration<G: Git>(
    git: &G,
    source: &Path,
    common: &Path,
    path: &Path,
    branch: &str,
    require_material: bool,
) -> Result<Inspection, Error<G::Error>> {
    let reference = format!("refs/heads/{branch}");
    for lock in ["packed-refs.lock", "config.lock", "shallow.lock"] {
        reject_lock(&common.join(lock))?;
    }
    reject_lock(&common.join(format!("{reference}.lock")))?;
    let mut target_count = 0;
    let mut listed_head = None;
    for entry in registrations(git, source)? {
        let entry_path = resolve_cleanup_path(&entry.path)?;
        if entry_path == path {
            target_count += 1;
            listed_head = entry.head;
            if entry.branch.as_deref() != Some(reference.as_str())
                && (require_material || entry.branch.is_some())
            {
                return Err(Error::WorkspaceIdentityMismatch(format!(
                    "target registration does not own expected branch {reference}"
                )));
            }
        } else if entry.branch.as_deref() == Some(reference.as_str()) {
            return Err(Error::WorkspaceIdentityMismatch(format!(
                "managed branch is occupied by another worktree: {}",
                entry.path.display()
            )));
        }
    }
    if target_count > 1 {
        return Err(Error::WorkspaceIdentityMismatch(
            "multiple Git registrations claim the recovery path".into(),
        ));
    }
    let root = common.join("worktrees");
    let entries = match fs::symlink_metadata(&root) {
        Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {
            Some(fs::read_dir(&root).map_err(Error::Io)?)
        }
        Ok(_) => {
            return Err(Error::WorkspaceIdentityMismatch(
                "Git worktrees administration root is not an ordinary directory".into(),
            ));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(Error::Io(error)),
    };
    let mut target = None;
    for entry in entries.into_iter().flatten() {
        let entry = entry.map_err(Error::Io)?;
        let dir = entry.path();
        let metadata = fs::symlink_metadata(&dir).map_err(Error::Io)?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(Error::WorkspaceIdentityMismatch(format!(
                "invalid Git administration directory: {}",
                dir.display()
            )));
        }
        let gitdir = read_state(&dir.join("gitdir"))?;
        let backlink = PathBuf::from(gitdir.trim_end_matches(['\r', '\n']));
        if !backlink.is_absolute() {
            return Err(Error::WorkspaceIdentityMismatch(
                "Git worktree backlink is not absolute".into(),
            ));
        }
        if resolve_cleanup_path(&backlink)? != path.join(".git") {
            continue;
        }
        if target.is_some() {
            return Err(Error::WorkspaceIdentityMismatch(
                "multiple Git administration directories claim the recovery path".into(),
            ));
        }
        for lock in ["locked", "index.lock", "HEAD.lock", "config.worktree.lock"] {
            reject_lock(&dir.join(lock))?;
        }
        let head = if require_material {
            let operation = operation::observe_operation_at(&dir)?;
            if operation != GitWorktreeOperation::None {
                return Err(Error::WorkspaceOperationInProgress(operation));
            }
            let head = read_state(&dir.join("HEAD"))?;
            if head.trim() != format!("ref: {reference}") {
                return Err(Error::WorkspaceIdentityMismatch(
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
            .map_err(Error::Io)?
            != common
        {
            return Err(Error::WorkspaceIdentityMismatch(
                "Git administration directory belongs to another repository".into(),
            ));
        }
        target = Some(Registration {
            identity: if DirectoryIdentity::require().is_ok() {
                Some(DirectoryIdentity::read(&metadata)?)
            } else {
                None
            },
            git_dir: dir,
            gitdir,
            commondir,
            head,
        });
    }
    if target_count != usize::from(target.is_some()) {
        return Err(Error::WorkspaceIdentityMismatch(
            "Git listing and target administration backlink disagree".into(),
        ));
    }
    Ok(Inspection {
        registration: target,
        listed_head,
    })
}

impl Target {
    pub(crate) fn inspect<G: Git>(
        &self,
        git: &G,
        require_material: bool,
    ) -> Result<Inspection, Error<G::Error>> {
        inspect_registration(
            git,
            &self.source,
            &self.common,
            &self.path,
            &self.branch,
            require_material,
        )
    }

    pub(crate) fn verify_backlink<E>(&self, registration: &Registration) -> Result<(), Error<E>> {
        let path = &self.path;
        if !fs::symlink_metadata(path)?.is_dir() || path.canonicalize()? != *path {
            return Err(Error::ManagedPathOutsideRoot(path.clone()));
        }
        let pointer = read_state(&path.join(".git"))?;
        let destination = pointer
            .trim_end_matches(['\r', '\n'])
            .strip_prefix("gitdir: ")
            .map(|pointer| path.join(pointer))
            .ok_or_else(|| Error::WorktreeCollision(path.to_owned()))?;
        if destination.canonicalize()? != registration.git_dir {
            return Err(Error::WorktreeCollision(path.to_owned()));
        }
        Ok(())
    }
}
