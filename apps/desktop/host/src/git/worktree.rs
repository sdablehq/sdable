use super::*;
pub(super) use worktree_git::Registration as WorktreeRegistrationIdentity;
use worktree_git::{Error, Target};

pub(super) struct Runner<'a>(pub(super) &'a Operation);

impl worktree_git::Git for Runner<'_> {
    type Error = GitMaterialError;

    fn check_checkout(&self, source: &Path, commit: &str) -> Result<(), Self::Error> {
        self.0.check_checkout_filters(source, commit)
    }

    fn before_checkout(&self, source: &Path, commit: &str) -> Result<(), Self::Error> {
        self.0.check_checkout_source(source, commit)
    }

    fn record_outputs(&self, checkout: &worktree_git::Checkout) -> Result<bool, Self::Error> {
        if checkout.untracked.iter().any(|file| {
            file.components().any(|part| {
                let name = part.as_os_str();
                [
                    ".sdable",
                    ".gitattributes",
                    ".gitignore",
                    ".gitmodules",
                    ".lfsconfig",
                ]
                .iter()
                .any(|n| name.eq_ignore_ascii_case(n))
            }) || file
                .components()
                .next()
                .is_some_and(|p| p.as_os_str().eq_ignore_ascii_case("openspec"))
        }) || self.0.checkout_hook(&checkout.path) != Some(true)
        {
            return Ok(false);
        }
        checkout_outputs::record(checkout)?;
        Ok(true)
    }

    fn can_reconcile_add(&self, path: &Path, error: &Self::Error) -> bool {
        // A Git exit status (in particular a failing post-checkout) is
        // definitive. Only executor failures have an underlying cause here.
        if !matches!(error, GitMaterialError::Caused { failure, .. }
            if matches!(failure.as_ref(), GitMaterialError::CommandFailed(_)))
        {
            return false;
        }
        self.0.checkout_hook(path) == Some(false)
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

impl Operation {
    fn checkout_hook(&self, path: &Path) -> Option<bool> {
        let hooks = self
            .git_output(path, &["hook", "list", "-z", "post-checkout"])
            .ok()?;
        match hooks.status.code() {
            Some(0) if !hooks.stdout.is_empty() => Some(true),
            Some(1) if hooks.stdout.is_empty() => Some(false),
            // Older test toolchains do not implement hook list.
            Some(129) if !self.runtime().ok()?.managed() => {
                let hook = self
                    .git_value(path, &["rev-parse", "--git-path", "hooks/post-checkout"])
                    .ok()??;
                path.join(hook).try_exists().ok()
            }
            _ => None,
        }
    }
}
