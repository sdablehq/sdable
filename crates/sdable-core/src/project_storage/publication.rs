use super::{filesystem as disk, *};
use rusqlite::OpenFlags;
use sha2::{Digest, Sha256};
use std::{fs, io};

pub const ACTIVATION_SCHEMA_VERSION: u32 = 1;
const SCHEMA_VERSION: u32 = ACTIVATION_SCHEMA_VERSION;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PublicationKind {
    NewProject,
    ExplicitImport,
    MaintenanceUpgrade,
    BackupRestore,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActivationManifest {
    pub schema_version: u32,
    pub project_id: ProjectId,
    pub publication_id: String,
    pub kind: PublicationKind,
}

pub struct PreparedProjectData {
    target: ProjectDataPaths,
    staging: ProjectDataPaths,
    manifest: ActivationManifest,
}
impl PreparedProjectData {
    pub fn create_or_resume(project: &Project, publication_id: &str) -> Result<Self> {
        let prepared = Self::layout(project, publication_id)?;
        if prepared.target.root.try_exists().map_err(failure)?
            || prepared.staging.root.try_exists().map_err(failure)?
        {
            Self::resume(project, publication_id)
        } else {
            Self::create(project, publication_id)
        }
    }
    pub fn create(project: &Project, publication_id: &str) -> Result<Self> {
        let prepared = Self::layout(project, publication_id)?;
        if prepared.target.root.try_exists().map_err(failure)? {
            return Err(ProjectStorageError::Conflict(
                "Project data destination already exists".into(),
            ));
        }
        let parent = native_filesystem::prepare_directory_sync(&prepared.target.management_root)
            .map_err(failure)?;
        fs::create_dir(&prepared.staging.root).map_err(failure)?;
        disk::write_new_json(
            &prepared.staging.root.join("preparation.json"),
            &prepared.manifest,
        )?;
        for directory in [
            &prepared.staging.resources,
            &prepared.staging.action_journal,
        ] {
            fs::create_dir(directory).map_err(failure)?;
        }
        disk::sync_directory(&prepared.staging.root)?;
        parent.sync_all().map_err(failure)?;
        Ok(prepared)
    }
    pub fn resume(project: &Project, publication_id: &str) -> Result<Self> {
        let prepared = Self::layout(project, publication_id)?;
        if prepared.target.root.try_exists().map_err(failure)? {
            prepared.matches_active()?;
        } else {
            disk::check_path(
                &prepared.staging.management_root,
                &prepared.staging.root,
                true,
            )?;
            let prior: ActivationManifest =
                disk::read_json(&prepared.staging.root.join("preparation.json"))?;
            if prior != prepared.manifest {
                return Err(ProjectStorageError::Conflict(
                    "Staging publication identity changed".into(),
                ));
            }
        }
        Ok(prepared)
    }
    pub fn paths(&self) -> Result<&ProjectDataPaths> {
        if self.target.root.try_exists().map_err(failure)? {
            return Err(ProjectStorageError::Conflict(
                "Publication already has a destination".into(),
            ));
        }
        disk::check_path(&self.staging.management_root, &self.staging.root, true)?;
        Ok(&self.staging)
    }
    pub fn prepare_new_paths(&self) -> Result<&ProjectDataPaths> {
        let paths = self.paths()?;
        disk::check_tree(&paths.root)?;
        for entry in fs::read_dir(&paths.root).map_err(failure)? {
            let path = entry.map_err(failure)?.path();
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| ProjectStorageError::UnsafePath(path.clone()))?;
            let directory = matches!(name, "resources" | "action-journal");
            let file = matches!(
                name,
                "preparation.json"
                    | "activation.json"
                    | "activation.pending"
                    | "project.sqlite3"
                    | "project.sqlite3-wal"
                    | "project.sqlite3-shm"
                    | "project.sqlite3-journal"
            );
            if !(directory && path.is_dir() || file && path.is_file()) {
                return Err(ProjectStorageError::UnsafePath(path));
            }
        }
        for directory in [&paths.resources, &paths.action_journal] {
            if directory.exists() && fs::read_dir(directory).map_err(failure)?.next().is_some() {
                return Err(ProjectStorageError::Conflict(format!(
                    "New Project staging directory has unexpected content: {}",
                    directory.display()
                )));
            }
        }
        for directory in [&paths.resources, &paths.action_journal] {
            if !directory.exists() {
                fs::create_dir(directory).map_err(failure)?;
            }
        }
        disk::sync_directory(&paths.root)?;
        Ok(paths)
    }
    pub fn is_published(&self) -> Result<bool> {
        if !self.target.root.try_exists().map_err(failure)? {
            return Ok(false);
        }
        self.matches_active().map(|_| true)
    }
    pub fn seal_and_publish(
        &self,
        verify: impl FnOnce(&ProjectDataPaths) -> Result<()>,
    ) -> Result<ActivationManifest> {
        if self.target.root.try_exists().map_err(failure)? {
            let active = self.matches_active()?;
            disk::sync_directory(&self.target.management_root)?;
            return Ok(active);
        }
        disk::check_tree(&self.staging.root)?;
        let prior: ActivationManifest =
            disk::read_json(&self.staging.root.join("preparation.json"))?;
        if prior != self.manifest {
            return Err(ProjectStorageError::Conflict(
                "Staging publication identity changed".into(),
            ));
        }
        super::fence_existing(&self.staging.database)?;
        validate_collection(&self.staging)?;
        verify(&self.staging)?;
        disk::check_tree(&self.staging.root)?;
        checkpoint(&self.staging.database, &self.manifest.project_id)?;
        disk::check_tree(&self.staging.root)?;
        if self.staging.activation.try_exists().map_err(failure)? {
            let existing: ActivationManifest = disk::read_json(&self.staging.activation)?;
            if existing != self.manifest {
                return Err(ProjectStorageError::Conflict(
                    "Staging activation identity changed".into(),
                ));
            }
        } else {
            let temporary = self.staging.root.join("activation.pending");
            if temporary.try_exists().map_err(failure)? {
                disk::check_path(&self.staging.management_root, &temporary, true)?;
                fs::remove_file(&temporary).map_err(failure)?;
            }
            disk::write_new_json(&temporary, &self.manifest)?;
            disk::rename_exclusive(&temporary, &self.staging.activation)?;
        }
        disk::sync_tree(&self.staging.root)?;
        disk::check_path(&self.target.management_root, &self.target.root, false)?;
        let parent = native_filesystem::prepare_directory_sync(&self.target.management_root)
            .map_err(failure)?;
        disk::rename_exclusive(&self.staging.root, &self.target.root)?;
        parent.sync_all().map_err(failure)?;
        self.target.validate_active()
    }
    fn layout(project: &Project, publication_id: &str) -> Result<Self> {
        if publication_id.trim().is_empty() {
            return Err(ProjectStorageError::Invalid(
                "Publication identity is empty".into(),
            ));
        }
        let target = ProjectDataPaths::for_project(project)?;
        super::replacement::refuse_pending(&target)?;
        let suffix = format!("{:x}", Sha256::digest(publication_id.as_bytes()));
        let staging = ProjectDataPaths::at(
            &project.id,
            &target.management_root,
            target
                .management_root
                .join(format!(".data-staging-{suffix}")),
        )?;
        Ok(Self {
            target,
            staging,
            manifest: ActivationManifest {
                schema_version: SCHEMA_VERSION,
                project_id: project.id.clone(),
                publication_id: publication_id.into(),
                kind: PublicationKind::NewProject,
            },
        })
    }
    fn matches_active(&self) -> Result<ActivationManifest> {
        let active = self.target.validate_active()?;
        if active != self.manifest {
            return Err(ProjectStorageError::Conflict(
                "Destination belongs to another publication".into(),
            ));
        }
        Ok(active)
    }
}

pub(super) fn validate_active(paths: &ProjectDataPaths) -> Result<ActivationManifest> {
    super::replacement::refuse_pending(paths)?;
    let manifest = validate_active_unfenced(paths)?;
    let db = super::database::ProjectDatabase::open(&paths.database, &paths.project_id)?;
    drop(db);
    Ok(manifest)
}

pub(super) fn validate_active_unfenced(paths: &ProjectDataPaths) -> Result<ActivationManifest> {
    disk::check_path(&paths.management_root, &paths.activation, false)?;
    let manifest: ActivationManifest = match fs::read(&paths.activation) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(failure)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(ProjectStorageError::NotActivated(paths.root.clone()));
        }
        Err(e) => return Err(failure(e)),
    };
    if manifest.schema_version != SCHEMA_VERSION || manifest.publication_id.trim().is_empty() {
        return Err(ProjectStorageError::Invalid(
            "Unsupported or incomplete Project activation manifest".into(),
        ));
    }
    if manifest.project_id != paths.project_id {
        return Err(ProjectStorageError::OwnerMismatch {
            expected: paths.project_id.as_str().into(),
            actual: manifest.project_id.as_str().into(),
        });
    }
    validate_collection(paths)?;
    Ok(manifest)
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ImportPublicationReceipt {
    schema_version: u32,
    project_id: ProjectId,
    publication_id: String,
    #[serde(rename = "sources")]
    _sources: std::collections::BTreeMap<PathBuf, String>,
    #[serde(rename = "materials")]
    _materials: std::collections::BTreeMap<PathBuf, String>,
}

pub(super) fn validate_publication_metadata(
    paths: &ProjectDataPaths,
    activation: &ActivationManifest,
) -> Result<()> {
    let preparation = paths.root.join("preparation.json");
    paths.validate_path(&preparation, false)?;
    if preparation.try_exists().map_err(failure)? {
        let original: ActivationManifest = disk::read_json(&preparation)?;
        if original != *activation {
            return Err(ProjectStorageError::Conflict(
                "Preparation does not match the source activation".into(),
            ));
        }
    }
    let imported = paths.root.join("import-plan.json");
    paths.validate_path(&imported, false)?;
    if imported.try_exists().map_err(failure)? {
        let receipt: ImportPublicationReceipt = disk::read_json(&imported)?;
        if receipt.schema_version != 1
            || receipt.project_id != activation.project_id
            || receipt.publication_id != activation.publication_id
            || activation.kind != PublicationKind::ExplicitImport
        {
            return Err(ProjectStorageError::Conflict(
                "Import receipt does not match the source activation".into(),
            ));
        }
    }
    Ok(())
}

pub(super) fn validate_collection(paths: &ProjectDataPaths) -> Result<()> {
    for directory in [&paths.root, &paths.resources, &paths.action_journal] {
        disk::check_path(&paths.management_root, directory, true)?;
        disk::existing_directory(directory)?;
    }
    if paths.config.try_exists().map_err(failure)? {
        disk::check_path(&paths.management_root, &paths.config, true)?;
        disk::existing_directory(&paths.config)?;
        for name in ["principles.transfer.json", "principles.transfer.json.lock"] {
            let path = paths.config.join(name);
            paths.validate_path(&path, false)?;
            if path.try_exists().map_err(failure)?
                && !fs::metadata(&path).map_err(failure)?.is_file()
            {
                return Err(ProjectStorageError::UnsafePath(path));
            }
        }
    }
    ProjectDatabase::validate_database_paths(&paths.database)?;
    Ok(())
}
pub(super) fn checkpoint(path: &Path, project: &ProjectId) -> Result<()> {
    let db =
        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(failure)?;
    validate_owner(&db, project)?;
    let busy: i64 = db
        .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))
        .map_err(failure)?;
    if busy != 0 {
        return Err(ProjectStorageError::Conflict(
            "Staging database has active writers/readers".into(),
        ));
    }
    let integrity: String = db
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(failure)?;
    if integrity != "ok" {
        return Err(ProjectStorageError::Invalid(integrity));
    }
    if db
        .prepare("PRAGMA foreign_key_check")
        .map_err(failure)?
        .exists([])
        .map_err(failure)?
    {
        return Err(ProjectStorageError::Invalid(
            "Staging database has broken foreign keys".into(),
        ));
    }
    db.close().map_err(|(_, e)| failure(e))
}
