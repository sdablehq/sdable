use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GitPreconditionKind {
    WorkspaceDirty,
    WorkspaceConflict,
    WorkspaceOperationInProgress,
    BasisChanged,
    CapabilityUnsupported,
    ResourceCollision,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitPreconditionFacts {
    pub kind: GitPreconditionKind,
    pub workspace: PathBuf,
    pub tracked_changes: Vec<PathBuf>,
    pub untracked: Vec<PathBuf>,
    pub conflicts: Vec<PathBuf>,
    pub tracked_count: usize,
    pub untracked_count: usize,
    pub conflict_count: usize,
    pub operation: Option<GitWorktreeOperation>,
    pub detail: Option<String>,
    pub observed_at_ms: u64,
    pub observation_basis: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitPreconditionResult {
    pub code: u32,
    pub data: GitPreconditionFacts,
    pub message: String,
}

const STATUS_OBSERVATION: &str = "git status --porcelain=v2 --branch --untracked-files=all";
const OPERATION_OBSERVATION: &str = "git operation metadata";
const MATERIAL_OBSERVATION: &str = "exact material observation";
const EXTENSION_OBSERVATION: &str = "configured Git extensions";
const LOCK_OBSERVATION: &str = "Git index lock";
const WORKTREE_OBSERVATION: &str = "managed worktree registration";

impl GitPreconditionResult {
    fn facts(
        kind: GitPreconditionKind,
        workspace: &Path,
        observation_basis: &'static str,
    ) -> GitPreconditionFacts {
        GitPreconditionFacts {
            kind,
            workspace: workspace.to_path_buf(),
            tracked_changes: Vec::new(),
            untracked: Vec::new(),
            conflicts: Vec::new(),
            tracked_count: 0,
            untracked_count: 0,
            conflict_count: 0,
            operation: None,
            detail: None,
            observed_at_ms: observed_at_ms(),
            observation_basis,
        }
    }

    fn complete(data: GitPreconditionFacts, message: String) -> Self {
        Self {
            code: crate::i18n::CODE_OK,
            data,
            message,
        }
    }

    pub(crate) fn dirty(workspace: &Path, observation: &GitObservation) -> Self {
        let mut data = Self::facts(
            GitPreconditionKind::WorkspaceDirty,
            workspace,
            STATUS_OBSERVATION,
        );
        data.tracked_changes = observation.tracked_changes.clone();
        data.untracked = observation.untracked.clone();
        data.conflicts = observation.conflicts.clone();
        data.tracked_count = data.tracked_changes.len();
        data.untracked_count = data.untracked.len();
        data.conflict_count = data.conflicts.len();
        let message = format!(
            "Git workspace has {} tracked, {} untracked and {} conflicted paths; review the material and commit or stage it before retrying",
            data.tracked_count, data.untracked_count, data.conflict_count
        );
        Self::complete(data, message)
    }

    pub(crate) fn conflict(workspace: &Path, paths: Vec<PathBuf>) -> Self {
        let mut data = Self::facts(
            GitPreconditionKind::WorkspaceConflict,
            workspace,
            STATUS_OBSERVATION,
        );
        data.conflict_count = paths.len();
        data.conflicts = paths;
        let message = format!(
            "Git workspace has {} unresolved conflict paths",
            data.conflict_count
        );
        Self::complete(data, message)
    }

    pub(crate) fn in_progress(
        workspace: &Path,
        operation: GitWorktreeOperation,
        conflicts: Vec<PathBuf>,
    ) -> Self {
        let mut data = Self::facts(
            GitPreconditionKind::WorkspaceOperationInProgress,
            workspace,
            OPERATION_OBSERVATION,
        );
        data.operation = Some(operation);
        data.conflict_count = conflicts.len();
        data.conflicts = conflicts;
        let message = match data.operation.as_ref() {
            Some(operation) => format!(
                "Managed workspace has an unfinished Git {} operation",
                operation.name()
            ),
            None => "Managed workspace has an unfinished Git operation".into(),
        };
        Self::complete(data, message)
    }

    fn basis_changed(workspace: &Path, detail: &str) -> Self {
        let mut data = Self::facts(
            GitPreconditionKind::BasisChanged,
            workspace,
            MATERIAL_OBSERVATION,
        );
        data.detail = Some(detail.to_owned());
        Self::complete(
            data,
            format!("Git observation is no longer applicable: {detail}"),
        )
    }

    fn capability_unsupported(workspace: &Path, operation: &str, extension: &str) -> Self {
        let mut data = Self::facts(
            GitPreconditionKind::CapabilityUnsupported,
            workspace,
            EXTENSION_OBSERVATION,
        );
        data.detail = Some(format!("{operation}: {extension}"));
        Self::complete(
            data,
            format!("Git {operation} cannot safely execute configured extension: {extension}"),
        )
    }

    fn resource_collision(workspace: &Path, detail: &str, basis: &'static str) -> Self {
        let mut data = Self::facts(GitPreconditionKind::ResourceCollision, workspace, basis);
        data.detail = Some(detail.to_owned());
        Self::complete(data, detail.to_owned())
    }

    pub(crate) fn from_failure(error: &GitMaterialError, workspace: &Path) -> Option<Self> {
        if ErrorInput::source(error.clone()).has_handling_failure() {
            return None;
        }
        Self::classify(error.root_failure(), workspace)
    }

    pub(crate) fn from_direct_failure(
        failure: &GitMaterialError,
        workspace: &Path,
    ) -> Option<Self> {
        Self::classify(failure, workspace)
    }

    fn classify(failure: &GitMaterialError, workspace: &Path) -> Option<Self> {
        match failure {
            GitMaterialError::DirtySource(observation) => Some(Self::dirty(workspace, observation)),
            GitMaterialError::ConflictSource(paths) => {
                Some(Self::conflict(workspace, paths.clone()))
            }
            GitMaterialError::WorkspaceOperationInProgress(operation) => {
                Some(Self::in_progress(workspace, operation.clone(), Vec::new()))
            }
            GitMaterialError::BasisChanged(detail) => Some(Self::basis_changed(workspace, detail)),
            GitMaterialError::UnsupportedExtension {
                operation,
                extension,
            } => Some(Self::capability_unsupported(
                workspace, operation, extension,
            )),
            GitMaterialError::IndexLocked(detail) => Some(Self::resource_collision(
                workspace,
                detail,
                LOCK_OBSERVATION,
            )),
            GitMaterialError::WorktreeCollision(path) => Some(Self::resource_collision(
                workspace,
                &path.display().to_string(),
                WORKTREE_OBSERVATION,
            )),
            _ => None,
        }
    }
}

fn observed_at_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
