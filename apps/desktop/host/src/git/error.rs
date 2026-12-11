use super::*;

#[derive(Debug, Clone)]
pub enum GitMaterialError {
    TargetWriteNotIssued(Box<Self>),
    TimedOut(&'static str),
    IndexLocked(String),
    BasisChanged(String),
    UnsupportedExtension {
        operation: String,
        extension: String,
    },
    SourceMissing(PathBuf),
    InvalidAttemptId(String),
    DirtySource(GitObservation),
    WorktreeCollision(PathBuf),
    WorkspaceIdentityMismatch(String),
    InexactCommitIdentity {
        supplied: String,
        resolved: String,
    },
    WorkspaceOperationInProgress(GitWorktreeOperation),
    ConflictSource(Vec<PathBuf>),
    UnsafeMaterialPath(PathBuf),
    ManagedPathOutsideRoot(PathBuf),
    RuntimeUnavailable(sdable_core::error::ErrorInput),
    CommandFailed(String),
    ReadFailed(String),
    Caused {
        failure: Box<Self>,
        cause: sdable_core::error::ErrorInput,
    },
}

impl GitMaterialError {
    pub(crate) fn is_request_violation(&self) -> bool {
        matches!(
            self.root_failure(),
            Self::InvalidAttemptId(_)
                | Self::UnsafeMaterialPath(_)
                | Self::ManagedPathOutsideRoot(_)
                | Self::WorkspaceIdentityMismatch(_)
        )
    }

    pub(crate) fn material_change(error: &ErrorInput) -> Option<&str> {
        if error.has_handling_failure() {
            return None;
        }
        match error.find_source::<Self>()?.root_failure() {
            Self::BasisChanged(detail) => Some(detail),
            _ => None,
        }
    }

    /// Reports the resolved identity when a supplied commit was proven abbreviated.
    pub(crate) fn inexact_commit_identity(&self) -> Option<(String, String)> {
        match self.root_failure() {
            Self::InexactCommitIdentity { supplied, resolved } => {
                Some((supplied.clone(), resolved.clone()))
            }
            _ => None,
        }
    }

    pub(crate) fn check_material_basis(
        expected: &str,
        observed: &str,
        detail: &'static str,
    ) -> Result<(), Self> {
        if expected != observed {
            return Err(Self::BasisChanged(detail.into()));
        }
        Ok(())
    }

    pub(super) fn classified(self) -> Self {
        let scope = match self.root_failure() {
            Self::BasisChanged(_) if !matches!(self, Self::Caused { .. }) => return self,
            Self::BasisChanged(_) => "gitBasisChanged",
            Self::TimedOut(_) => "gitOperationTimedOut",
            Self::UnsupportedExtension { .. } => "gitExtensionUnsupported",
            Self::WorkspaceOperationInProgress(_) | Self::ConflictSource(_) => {
                "gitOperationPending"
            }
            Self::IndexLocked(_) => "gitOperationPending",
            _ => "gitOperationFailed",
        };
        if ErrorInput::source(self.clone())
            .find_source::<sdable_core::error::ScopedError>()
            .is_some()
        {
            return self;
        }
        let classified = sdable_core::error::ErrorScope::named(scope).source(self.clone());
        self.with_cause(classified)
    }
    pub(crate) fn with_cause(self, cause: impl Into<sdable_core::error::ErrorInput>) -> Self {
        Self::Caused {
            failure: Box::new(self),
            cause: cause.into(),
        }
    }

    pub(super) fn with_handling_failure(
        self,
        secondary: impl Into<sdable_core::error::ErrorInput>,
    ) -> Self {
        let cause = sdable_core::error::ErrorInput::combined(
            "Git material failure with a secondary handling failure",
            vec![
                sdable_core::error::ErrorInput::source(self.clone()),
                secondary.into(),
            ],
        );
        Self::Caused {
            failure: Box::new(self),
            cause,
        }
    }

    pub(crate) fn root_failure(&self) -> &Self {
        match self {
            Self::Caused { failure, .. } | Self::TargetWriteNotIssued(failure) => {
                failure.root_failure()
            }
            failure => failure,
        }
    }
}

impl std::fmt::Display for GitMaterialError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TargetWriteNotIssued(failure) => std::fmt::Display::fmt(failure, f),
            Self::TimedOut(phase) => write!(f, "Git {phase} exceeded its deadline"),
            Self::IndexLocked(message) => write!(f, "Git index is locked: {message}"),
            Self::BasisChanged(message) => {
                write!(f, "Git observation is no longer applicable: {message}")
            }
            Self::UnsupportedExtension {
                operation,
                extension,
            } => write!(
                f,
                "Git {operation} cannot safely execute configured extension: {extension}"
            ),
            Self::SourceMissing(path) => {
                write!(f, "Git source folder is unavailable: {}", path.display())
            }
            Self::InvalidAttemptId(id) => write!(f, "invalid worktree attempt id: {id}"),
            Self::DirtySource(observation) => write!(
                f,
                "source checkout is dirty ({} tracked, {} untracked, {} conflicts)",
                observation.tracked_changes.len(),
                observation.untracked.len(),
                observation.conflicts.len()
            ),
            Self::WorktreeCollision(path) => {
                write!(f, "managed worktree already exists: {}", path.display())
            }
            Self::WorkspaceIdentityMismatch(message) => {
                write!(f, "managed Workspace identity mismatch: {message}")
            }
            Self::InexactCommitIdentity { supplied, resolved } => write!(
                f,
                "Git commit identity {supplied} resolves to {resolved} and is not the complete commit identity"
            ),
            Self::WorkspaceOperationInProgress(operation) => {
                write!(
                    f,
                    "managed Workspace has an unfinished Git {} operation",
                    operation.name()
                )
            }
            Self::ConflictSource(paths) => {
                write!(
                    f,
                    "source checkout has unresolved conflicts: {}",
                    paths.len()
                )
            }
            Self::UnsafeMaterialPath(path) => {
                write!(f, "unsafe material path: {}", path.display())
            }
            Self::ManagedPathOutsideRoot(path) => write!(
                f,
                "managed worktree path is outside its expected root or redirected: {}",
                path.display()
            ),
            Self::RuntimeUnavailable(cause) => {
                write!(f, "Managed Git is unavailable: {}", cause.as_error())
            }
            Self::CommandFailed(message) => write!(f, "Git command failed: {message}"),
            Self::ReadFailed(message) => write!(f, "Git material read failed: {message}"),
            Self::Caused { failure, cause } => write!(f, "{failure}: {}", cause.as_error()),
        }
    }
}

impl std::error::Error for GitMaterialError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Caused { cause, .. } => Some(cause.as_error()),
            Self::RuntimeUnavailable(cause) => Some(cause.as_error()),
            Self::TargetWriteNotIssued(failure) => Some(failure.as_ref()),
            _ => None,
        }
    }
}
