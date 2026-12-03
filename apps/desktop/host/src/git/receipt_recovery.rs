use super::*;
use sdable_core::project_storage::{RemovalPhase, RemovalReceipt};
use sdable_core::{Project, ProjectId};

mod workspace;
pub(crate) use workspace::workspace_recovery_owner;

impl Git {
    #[cfg(test)]
    pub(crate) fn reserve(
        &self,
        common: &Path,
        owner: ReceiptOwner,
    ) -> Result<(), GitMaterialError> {
        self.reserve_effect(common, owner, None)
    }

    #[cfg(test)]
    pub(crate) fn reserve_workspace(
        &self,
        common: &Path,
        workspace: &Path,
        owner: ReceiptOwner,
    ) -> Result<(), GitMaterialError> {
        let workspace = workspace.canonicalize().map_err(cleanup_read_failure)?;
        self.reserve_effect(common, owner, Some(workspace))
    }

    fn reserve_effect(
        &self,
        common: &Path,
        owner: ReceiptOwner,
        workspace: Option<PathBuf>,
    ) -> Result<(), GitMaterialError> {
        if owner.project_id.as_str().is_empty() || owner.command_id.is_empty() {
            return Err(GitMaterialError::ReadFailed(
                "Git receipt owner is incomplete".into(),
            ));
        }
        let canonical = common.canonicalize().map_err(cleanup_read_failure)?;
        if !common.is_absolute() || canonical != common {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "The original receipt's Git common directory is no longer its canonical identity"
                    .into(),
            ));
        }
        self.repositories
            .reserve(common.to_owned(), owner, workspace)
    }

    pub(crate) fn release(
        &self,
        common: &Path,
        owner: &ReceiptOwner,
    ) -> Result<(), GitMaterialError> {
        self.repositories.release(common, owner)
    }

    pub(crate) fn discover_project(self: &Arc<Self>, project: &Project) -> Result<(), ErrorInput> {
        self.discover_project_data(project, false, None)
    }

    pub(crate) fn discover_registered_project(
        self: &Arc<Self>,
        project: &Project,
        removal: Option<&RemovalReceipt>,
    ) -> Result<(), ErrorInput> {
        self.discover_project_data(project, false, removal)
    }

    pub(crate) fn require_project_receipts_settled(
        self: &Arc<Self>,
        project: &Project,
    ) -> Result<(), ErrorInput> {
        self.discover_project(project)?;
        self.repositories
            .ensure_project_receipts_settled(&project.id)
            .map_err(ErrorInput::source)
    }

    fn discover_project_data(
        self: &Arc<Self>,
        project: &Project,
        new_registration: bool,
        removal: Option<&RemovalReceipt>,
    ) -> Result<(), ErrorInput> {
        self.repositories
            .begin_discovery(&project.id)
            .map_err(ErrorInput::source)?;
        let result = (|| {
            if let Some(receipt) = removal.filter(|receipt| {
                matches!(
                    receipt.phase,
                    RemovalPhase::RemovingData | RemovalPhase::DataRemoved
                )
            }) {
                if receipt.project_id != project.id
                    || receipt.management_root
                        != resolve_cleanup_path(&project.management_path)
                            .map_err(ErrorInput::source)?
                {
                    return Err(ErrorInput::source(
                        GitMaterialError::WorkspaceIdentityMismatch(
                            "Project removal does not name the original data collection".into(),
                        ),
                    ));
                }
                return self
                    .repositories
                    .ensure_project_receipts_settled(&project.id)
                    .map_err(ErrorInput::source);
            }
            if new_registration {
                match fs::symlink_metadata(project.management_path.join("data")) {
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                    Err(error) => return Err(ErrorInput::source(error)),
                    Ok(_) => {}
                }
            }
            self.restore_workspace_recoveries(project)
        })();
        let finished = self
            .repositories
            .finish_discovery(&project.id, result.as_ref().err().cloned())
            .map_err(ErrorInput::source);
        match (result, finished) {
            (Ok(()), result) => result,
            (Err(primary), Ok(())) => Err(primary),
            (Err(primary), Err(secondary)) => Err(ErrorInput::combined(
                "Git receipt discovery and its observation settlement failed",
                vec![primary, secondary],
            )),
        }
    }
}

impl GitSession {
    pub(crate) fn ensure_workspace_writer_admission(
        &self,
        workspace: &Path,
    ) -> Result<(), GitMaterialError> {
        let workspace = workspace.canonicalize().map_err(cleanup_read_failure)?;
        self.git
            .repositories
            .ensure_workspace_writer_admission(&workspace)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn discover_project(&self, project: &Project) -> Result<(), ErrorInput> {
        self.git.discover_project(project)
    }

    pub(crate) fn discover_registration_project(
        &self,
        project: &Project,
    ) -> Result<(), ErrorInput> {
        self.git.discover_project_data(project, true, None)
    }
}

#[cfg(test)]
#[path = "receipt_recovery/tests/workspace_recovery.rs"]
mod tests;
