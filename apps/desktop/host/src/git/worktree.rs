use super::*;
pub(super) use worktree_git::Registration as WorktreeRegistrationIdentity;
use worktree_git::{Error, Target};

pub(super) struct Runner<'a>(pub(super) &'a Operation);

impl worktree_git::Git for Runner<'_> {
    type Error = GitMaterialError;

    fn check_checkout(&self, source: &Path, commit: &str) -> Result<(), Self::Error> {
        self.0.check_checkout_filters(source, commit)
    }

    fn run(&self, cwd: &Path, args: &[&str]) -> Result<Vec<u8>, Self::Error> {
        Ok(self.0.run_git(cwd, args)?.stdout)
    }
}

impl From<Error<GitMaterialError>> for GitMaterialError {
    fn from(error: Error<Self>) -> Self {
        match error {
            Error::Command(original) => original,
            Error::Io(io) => cleanup_read_failure(io),
            Error::Text(text) => Self::ReadFailed("Git returned unreadable text".into())
                .with_cause(ErrorInput::source(text)),
            Error::ReadFailed(message) => Self::ReadFailed(message),
            Error::WorkspaceIdentityMismatch(message) => Self::WorkspaceIdentityMismatch(message),
            Error::WorktreeCollision(path) => Self::WorktreeCollision(path),
            Error::ManagedPathOutsideRoot(path) => Self::ManagedPathOutsideRoot(path),
            Error::InexactCommitIdentity { supplied, resolved } => {
                Self::InexactCommitIdentity { supplied, resolved }
            }
            Error::WorkspaceOperationInProgress(op) => Self::WorkspaceOperationInProgress(op),
        }
    }
}

pub(super) fn target(
    operation: &Operation,
    source: &Path,
    workspace_id: &str,
) -> Result<Target, GitMaterialError> {
    let path = workspace_path(Path::new(""), workspace_id)?;
    let root = path
        .parent()
        .ok_or_else(|| GitMaterialError::ManagedPathOutsideRoot(path.clone()))?;
    let id = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| GitMaterialError::InvalidAttemptId(workspace_id.into()))?;
    Ok(Target::bind(
        &Runner(operation),
        source,
        root,
        id,
        &workspace_branch(workspace_id)?,
    )?)
}

pub(super) fn validated_paths(
    operation: &Operation,
    source: &Path,
    workspace_id: &str,
) -> Result<(PathBuf, PathBuf, PathBuf), GitMaterialError> {
    let target = target(operation, source, workspace_id)?;
    Ok((
        target.source().to_owned(),
        target.path().to_owned(),
        target.common_dir().to_owned(),
    ))
}

pub(super) fn inspect_workspace_registration(
    operation: &Operation,
    source: &Path,
    common: &Path,
    path: &Path,
    branch: &str,
) -> Result<Option<WorktreeRegistrationIdentity>, GitMaterialError> {
    Ok(
        worktree_git::inspect_registration(&Runner(operation), source, common, path, branch, true)?
            .registration,
    )
}
