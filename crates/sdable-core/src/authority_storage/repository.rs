use super::*;

pub struct AuthorityRepository {
    pub(crate) db: Connection,
    pub(crate) project_owner: Option<crate::ProjectId>,
    pub(crate) owner_revision: Option<std::sync::Arc<std::sync::atomic::AtomicU64>>,
    pub(crate) range_counts: std::cell::RefCell<std::collections::BTreeMap<String, (u64, u64)>>,
    pub(crate) database_identity: Option<crate::project_storage::DatabaseIdentity>,
}

impl AuthorityRepository {
    pub fn database_path(&self) -> Result<std::path::PathBuf, AuthorityError> {
        self.db
            .path()
            .filter(|path| !path.is_empty())
            .map(std::path::PathBuf::from)
            .ok_or_else(|| error("Authority repository has no persistent database path"))
    }

    pub fn ensure_empty_new_project(&self) -> Result<(), AuthorityError> {
        let mut tables = self.db.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT GLOB 'sqlite_*' AND name NOT IN ('authority_storage_meta','project_storage_owner','storage_format_history')")
            .map_err(error)?;
        let names = tables
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        for name in names {
            let quoted = name.replace('"', "\"\"");
            let occupied: bool = self
                .db
                .query_row(
                    &format!("SELECT EXISTS(SELECT 1 FROM \"{quoted}\" LIMIT 1)"),
                    [],
                    |row| row.get(0),
                )
                .map_err(error)?;
            if occupied {
                return Err(error(crate::error::ErrorInput::message(format!(
                    "New Project staging Authority has unexpected {name} records"
                ))));
            }
        }
        Ok(())
    }
    pub fn open(path: &Path) -> Result<Self, AuthorityError> {
        let probe =
            Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(error)?;
        let owner: String = probe
            .query_row(
                "SELECT owner_project_id FROM project_storage_owner WHERE singleton=1",
                [],
                |row| row.get(0),
            )
            .map_err(error)?;
        drop(probe);
        Self::open_project(path, &crate::ProjectId::from(owner))
    }

    pub(crate) fn from_read_connection(
        db: Connection,
        project: &crate::ProjectId,
        database_identity: crate::project_storage::DatabaseIdentity,
    ) -> Self {
        Self {
            db,
            project_owner: Some(project.clone()),
            owner_revision: None,
            range_counts: Default::default(),
            database_identity: Some(database_identity),
        }
    }

    pub fn open_project(path: &Path, project: &crate::ProjectId) -> Result<Self, AuthorityError> {
        let initial_identity = crate::project_storage::database_identity(path).map_err(error)?;
        let db =
            crate::project_storage::ProjectDatabase::open_read(path, project).map_err(error)?;
        let opened_identity = crate::project_storage::database_identity(path).map_err(error)?;
        if opened_identity != initial_identity {
            return Err(error(crate::error::ErrorInput::source(
                crate::project_storage::ProjectStorageError::Conflict(
                    "Project database identity changed while opening Authority".into(),
                ),
            )));
        }
        let published: bool = db
            .query_row(
                "SELECT published FROM authority_storage_meta WHERE singleton=1",
                [],
                |row| row.get(0),
            )
            .map_err(error)?;
        if !published {
            return Err(error("Authority staging data has not been published"));
        }
        let repository = Self {
            db,
            project_owner: Some(project.clone()),
            owner_revision: None,
            range_counts: Default::default(),
            database_identity: Some(initial_identity),
        };
        repository.validate_project_contents(project)?;
        Ok(repository)
    }

    pub(crate) fn begin_change_write(
        &mut self,
        project: &crate::ProjectId,
        change: &crate::authority::ChangeId,
    ) -> Result<crate::project_storage::WriteTransaction<'_>, crate::error::ErrorInput> {
        let tx =
            self.begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)?;
        super::require_writable_change(&tx, project, change.as_str())?;
        Ok(tx)
    }

    pub(crate) fn begin_project_write(
        &mut self,
        project: &crate::ProjectId,
        policy: crate::project_storage::BeginWritePolicy,
    ) -> Result<crate::project_storage::WriteTransaction<'_>, crate::error::ErrorInput> {
        {
            let path = self
                .db
                .path()
                .filter(|path| !path.is_empty())
                .map(std::path::PathBuf::from)
                .ok_or_else(|| {
                    crate::error::ErrorInput::message(
                        "Identity-bound Authority repository has no database path",
                    )
                })?;
            let database_identity = self.database_identity.ok_or_else(|| {
                crate::error::ErrorInput::message(
                    "Authority repository is missing its database incarnation",
                )
            })?;
            crate::project_storage::begin_write_as_project_expected(
                &path,
                project,
                database_identity,
                policy,
            )
        }
    }

    pub fn create_project(path: &Path, project: &crate::ProjectId) -> Result<Self, AuthorityError> {
        crate::project_storage::ProjectDatabase::create(path, project).map_err(error)?;
        Self::open_project(path, project)
    }

    pub fn validate_project_contents(
        &self,
        project: &crate::ProjectId,
    ) -> Result<(), AuthorityError> {
        crate::project_storage::validate_owner(&self.db, project).map_err(error)?;
        for table in [
            "project_effect_state",
            "effect_receipts",
            "change_cleanup_progress",
        ] {
            let foreign: bool = self
                .db
                .query_row(
                    &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE project_id<>?1)"),
                    [project.as_str()],
                    |row| row.get(0),
                )
                .map_err(error)?;
            if foreign {
                return Err(error(
                    "Project database contains another Project's Authority",
                ));
            }
        }
        Ok(())
    }
}
