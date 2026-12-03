use crate::{
    Project,
    authority::{EffectReceipt, WorkspaceRecoveryBasis},
    project_storage::{ProjectDataPaths, ProjectStorageError},
};

pub fn observe_project_recovery(
    project: &Project,
) -> Result<Vec<(EffectReceipt, WorkspaceRecoveryBasis)>, ProjectStorageError> {
    let paths = ProjectDataPaths::for_project(project)?;
    paths.validate_active_for_observation()?;
    let db = crate::project_storage::ProjectDatabase::open_read(&paths.database, &project.id)?;
    crate::authority_storage::read_pending_project_workspace_recoveries(&db, &paths.project_id)
        .map_err(ProjectStorageError::invalid_input)
}
