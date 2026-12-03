use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const UNBORN_HEAD: &str = "<unborn>";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceCleanupBasis {
    pub workspace_id: String,
    pub common_directory: PathBuf,
    pub commit: String,
}

impl WorkspaceCleanupBasis {
    pub fn validate(&self) -> Result<(), String> {
        if self.workspace_id.is_empty()
            || !self.common_directory.is_absolute()
            || self.commit.is_empty()
        {
            return Err("Workspace cleanup requires its original identity and commit".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitObservation {
    pub head: Option<String>,
    pub branch: Option<String>,
    #[serde(default)]
    pub refs: Vec<String>,
    pub tracked_changes: Vec<PathBuf>,
    pub untracked: Vec<PathBuf>,
    pub conflicts: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedWorktreeObservation {
    pub path: PathBuf,
    pub git: GitObservation,
}

impl GitObservation {
    pub fn dirty(&self) -> bool {
        !self.tracked_changes.is_empty() || !self.untracked.is_empty() || !self.conflicts.is_empty()
    }

    pub fn is_unborn(&self) -> bool {
        self.head.is_none() && self.branch.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnedWorkspaceCleanup {
    pub workspace_id: String,
    pub common_directory: PathBuf,
    pub workspace: Option<DirectoryIdentity>,
    pub registration: Option<DirectoryIdentity>,
    pub branch_head: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remaining_failure: Option<crate::error::diagnostic_contract::DiagnosticEnvelope>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DirectoryIdentity {
    pub device: u64,
    pub inode: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ChangeWorkspaceCleanup {
    Owned(OwnedWorkspaceCleanup),
    Exact(WorkspaceCleanupBasis),
}

impl From<WorkspaceCleanupBasis> for ChangeWorkspaceCleanup {
    fn from(basis: WorkspaceCleanupBasis) -> Self {
        Self::Exact(basis)
    }
}

impl ChangeWorkspaceCleanup {
    pub fn workspace_id(&self) -> &str {
        match self {
            Self::Owned(basis) => &basis.workspace_id,
            Self::Exact(basis) => &basis.workspace_id,
        }
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        match self {
            Self::Exact(basis) => basis.validate(),
            Self::Owned(basis) => {
                if basis.workspace_id.is_empty()
                    || !basis.common_directory.is_absolute()
                    || (basis.workspace.is_some() && basis.registration.is_none())
                    || (basis.branch_head.is_some() && basis.registration.is_none())
                {
                    return Err("Invalid original workspace resource identity".into());
                }
                Ok(())
            }
        }
    }
}
