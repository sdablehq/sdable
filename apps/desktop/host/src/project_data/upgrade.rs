use super::*;
use crate::storage_upgrade::{
    StorageUpgradeObjectSnapshot, StorageUpgradePackage, StorageUpgradeStep, run_numeric_package,
};
use rusqlite::{Connection, OpenFlags};
use sdable_core::project_storage::upgrade;
use sdable_core::storage_compatibility::{PreparationPhase, project_requires_upgrade};

struct Package<'a> {
    paths: &'a ProjectDataPaths,
}

impl Package<'_> {
    fn reader(&self) -> Result<Connection, AppError> {
        Connection::open_with_flags(&self.paths.database, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e| PREPARATION_SCOPE.source(e))
    }
}

impl StorageUpgradePackage for Package<'_> {
    fn object_id(&self) -> &str {
        "project.layout"
    }
    fn target_version(&self) -> u32 {
        sdable_core::project_storage::PROJECT_LAYOUT_VERSION as u32
    }
    fn committed_version(&self) -> Result<u32, AppError> {
        upgrade::version(&self.reader()?).map_err(|e| PREPARATION_SCOPE.source(e))
    }
    fn validate_committed(&self, version: u32) -> Result<(), AppError> {
        upgrade::inspect(&self.reader()?, &self.paths.project_id, version)
            .map_err(|e| PREPARATION_SCOPE.source(e))
    }
    fn registered_steps(&self) -> Result<Vec<StorageUpgradeStep>, AppError> {
        Ok(upgrade::STEPS
            .iter()
            .map(|step| StorageUpgradeStep {
                id: step.id.into(),
                source_version: step.from,
                target_version: step.to,
            })
            .collect())
    }
    fn execute_step(
        &self,
        step: &StorageUpgradeStep,
        phase: &mut dyn FnMut(String) -> Result<(), AppError>,
    ) -> Result<(), AppError> {
        let definition = upgrade::step_from(i64::from(step.source_version))
            .ok_or_else(|| PREPARATION_SCOPE.message("Project upgrade source is unregistered"))?;
        phase("Backup".into())?;
        let staged = tempfile::Builder::new()
            .prefix(".project-upgrade-")
            .tempfile_in(&self.paths.root)
            .map_err(|e| PREPARATION_SCOPE.source(e))?;
        crate::application_storage::backup_database(&self.reader()?, staged.path())?;
        let backup = self.paths.root.join(format!(
            "project-before-upgrade-{}.sqlite3",
            uuid::Uuid::new_v4()
        ));
        staged
            .persist_noclobber(&backup)
            .map_err(|e| PREPARATION_SCOPE.source(e))?;
        std::fs::File::open(&self.paths.root)
            .and_then(|dir| dir.sync_all())
            .map_err(|e| PREPARATION_SCOPE.source(e))?;
        phase("Convert".into())?;
        let mut db =
            Connection::open_with_flags(&self.paths.database, OpenFlags::SQLITE_OPEN_READ_WRITE)
                .map_err(|e| PREPARATION_SCOPE.source(e))?;
        upgrade::migrate(&mut db, &self.paths.project_id, definition)
            .map_err(|e| PREPARATION_SCOPE.source(e))
    }
}

pub(super) fn prepare(
    project: &Project,
    paths: &ProjectDataPaths,
    phase: &mut dyn FnMut(PreparationPhase) -> Result<(), AppError>,
    update: &mut dyn FnMut(StorageUpgradeObjectSnapshot) -> Result<(), AppError>,
) -> Result<(), AppError> {
    phase(PreparationPhase::Inspect)?;
    if project_requires_upgrade(project)? {
        let _lease = WriterLease::try_acquire(
            &project_lease_path(project).map_err(|e| PREPARATION_SCOPE.source(e))?,
        )
        .map_err(|e| PREPARATION_SCOPE.source(e))?;
        paths
            .validate_for_maintenance()
            .map_err(|e| PREPARATION_SCOPE.source(e))?;
        run_numeric_package(&Package { paths }, update)?;
    } else {
        let version = sdable_core::project_storage::PROJECT_LAYOUT_VERSION.to_string();
        let mut object = StorageUpgradeObjectSnapshot::new(
            "project.layout",
            &version,
            &version,
            Some(version.clone()),
            vec![],
        );
        object.complete(version);
        update(object)?;
    }
    phase(PreparationPhase::Open)
}

#[cfg(test)]
pub(crate) mod copy_tests;
