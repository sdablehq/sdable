use super::*;
pub struct DefinitionPlanRepository {
    pub(super) path: PathBuf,
    pub(super) project: ProjectId,
    pub(super) database_identity: crate::project_storage::DatabaseIdentity,
}

impl DefinitionPlanRepository {
    pub fn open(path: &Path, project: &ProjectId) -> Result<Self, ProjectStorageError> {
        let identity = crate::project_storage::database_identity(path).map_err(fail)?;
        crate::authority_storage::read_owned_expected(
            path,
            project,
            identity,
            crate::authority_storage::READ_DEADLINE,
            |_| Ok(()),
        )
        .map_err(fail)?;
        if crate::project_storage::database_identity(path).map_err(fail)? != identity {
            return Err(fail(
                "Project database identity changed while opening definitions",
            ));
        }
        Ok(Self {
            path: path.to_owned(),
            project: project.clone(),
            database_identity: identity,
        })
    }

    pub(super) fn with_read<T>(
        &self,
        read: impl FnOnce(&Connection) -> Result<T, ProjectStorageError>,
    ) -> Result<T, ProjectStorageError> {
        crate::authority_storage::read_owned_expected(
            &self.path,
            &self.project,
            self.database_identity,
            crate::authority_storage::READ_DEADLINE,
            |repository| read(&repository.db).map_err(crate::error::ErrorInput::source),
        )
        .map_err(fail)
    }

    pub(super) fn with_write<T>(
        &self,
        write: impl FnOnce(&Connection) -> Result<T, ProjectStorageError>,
    ) -> Result<T, ProjectStorageError> {
        self.with_write_then(write, |_| {})
    }

    pub fn order_project_workflow_selection<T>(
        &self,
        select: impl FnOnce() -> Result<T, crate::error::ErrorInput>,
    ) -> Result<T, ProjectStorageError> {
        // Selection writes Project config. Share the Plan admission writer until
        // that atomic file replacement has finished.
        let _writer = crate::project_storage::begin_write_as_project_expected(
            &self.path,
            &self.project,
            self.database_identity,
            crate::project_storage::BeginWritePolicy::ORDINARY.for_domain("session"),
        )
        .map_err(fail)?;
        select().map_err(fail)
    }

    pub(super) fn with_write_then<T>(
        &self,
        write: impl FnOnce(&Connection) -> Result<T, ProjectStorageError>,
        publish: impl FnOnce(&T),
    ) -> Result<T, ProjectStorageError> {
        let transaction = crate::project_storage::begin_write_as_project_expected(
            &self.path,
            &self.project,
            self.database_identity,
            crate::project_storage::BeginWritePolicy::ORDINARY.for_domain("session"),
        )
        .map_err(fail)?;
        let result = write(&transaction)?;
        transaction.commit_then(|| publish(&result)).map_err(fail)?;
        Ok(result)
    }
}
