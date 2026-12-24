use super::{filesystem as disk, *};
use std::{fs, io, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RemovalPhase {
    Requested,
    Quiesced,
    RemovingData,
    DataRemoved,
    Completed,
}
impl RemovalPhase {
    fn key(self) -> &'static str {
        match self {
            Self::Requested => "requested",
            Self::Quiesced => "quiesced",
            Self::RemovingData => "removingData",
            Self::DataRemoved => "dataRemoved",
            Self::Completed => "completed",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemovalReceipt {
    pub project_id: ProjectId,
    pub request_id: String,
    pub management_root: PathBuf,
    pub publication_id: Option<String>,
    pub phase: RemovalPhase,
    directory_identity: Option<(String, String)>,
}

pub fn initialize_removal_schema(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE project_removal_requests (
        project_id TEXT NOT NULL, request_id TEXT NOT NULL,
        phase TEXT NOT NULL CHECK(phase IN ('requested','quiesced','removingData','dataRemoved','completed')),
        receipt TEXT NOT NULL, PRIMARY KEY(project_id,request_id));
        CREATE UNIQUE INDEX project_removal_pending ON project_removal_requests(project_id) WHERE phase<>'completed';").map_err(failure)
}

pub struct ProjectRemovalStore {
    db: Connection,
    path: PathBuf,
    _lease: crate::managed_storage::WriterLease,
}
impl ProjectRemovalStore {
    pub fn open(path: &Path) -> Result<Self> {
        let metadata = fs::symlink_metadata(path).map_err(failure)?;
        if !metadata.is_file() || native_filesystem::is_link(&metadata) {
            return Err(ProjectStorageError::UnsafePath(path.into()));
        }
        let path = path.canonicalize().map_err(failure)?;
        let lease =
            crate::managed_storage::WriterLease::try_acquire(&path.with_extension("removals"))
                .map_err(failure)?;
        let db = Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(failure)?;
        db.busy_timeout(Duration::from_secs(5)).map_err(failure)?;
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;")
            .map_err(failure)?;
        db.prepare("SELECT project_id,request_id,phase,receipt FROM project_removal_requests")
            .map_err(failure)?;
        Ok(Self {
            db,
            path,
            _lease: lease,
        })
    }
    #[cfg(test)]
    pub fn open_or_create(boundary: &Path) -> Result<Self> {
        let path = boundary.join("app.sqlite3");
        if !path.exists() {
            let db = Connection::open(&path).map_err(failure)?;
            initialize_removal_schema(&db)?;
        }
        Self::open(&path)
    }
    pub fn begin(&mut self, project: &Project, request_id: &str) -> Result<RemovalReceipt> {
        if request_id.trim().is_empty() {
            return Err(ProjectStorageError::Invalid(
                "Removal request identity is empty".into(),
            ));
        }
        if let Some(prior) = self.receipt(&project.id, request_id)? {
            return Ok(prior);
        }
        let paths = ProjectDataPaths::for_project(project)?;
        if self.path.starts_with(&paths.management_root) {
            return Err(ProjectStorageError::UnsafePath(self.path.clone()));
        }
        native_filesystem::prepare_directory_sync(&paths.management_root).map_err(failure)?;
        let (publication_id, directory_identity) = match fs::symlink_metadata(&paths.root) {
            Ok(_) => {
                let manifest = paths.validate_active()?;
                (
                    Some(manifest.publication_id),
                    Some(disk::directory_identity(&paths.root)?),
                )
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (None, None),
            Err(e) => return Err(failure(e)),
        };
        let receipt = RemovalReceipt {
            project_id: project.id.clone(),
            request_id: request_id.into(),
            management_root: paths.management_root,
            publication_id,
            directory_identity,
            phase: RemovalPhase::Requested,
        };
        let transaction = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failure)?;
        transaction.execute(
            "INSERT INTO project_removal_requests(project_id,request_id,phase,receipt) VALUES(?1,?2,?3,?4)",
            (project.id.as_str(), request_id, receipt.phase.key(), serde_json::to_string(&receipt).map_err(failure)?),
        ).map_err(failure)?;
        transaction.commit().map_err(failure)?;
        Ok(receipt)
    }
    pub fn receipt(&self, project: &ProjectId, request_id: &str) -> Result<Option<RemovalReceipt>> {
        let row: Option<(String, String)> = self.db.query_row(
            "SELECT phase,receipt FROM project_removal_requests WHERE project_id=?1 AND request_id=?2",
            (project.as_str(), request_id), |r| Ok((r.get(0)?, r.get(1)?)),
        ).optional().map_err(failure)?;
        row.map(|(phase, json)| decode_receipt(project.as_str(), request_id, &phase, &json))
            .transpose()
    }
    pub fn pending(&self, project: &ProjectId) -> Result<Option<RemovalReceipt>> {
        let row: Option<(String, String, String)> = self.db.query_row(
            "SELECT request_id,phase,receipt FROM project_removal_requests WHERE project_id=?1 AND phase<>'completed'",
            [project.as_str()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        ).optional().map_err(failure)?;
        row.map(|(request, phase, json)| decode_receipt(project.as_str(), &request, &phase, &json))
            .transpose()
    }
    pub fn pending_page(
        &self,
        after_project: Option<&ProjectId>,
        limit: u32,
    ) -> Result<Vec<RemovalReceipt>> {
        if !(1..=100).contains(&limit) {
            return Err(ProjectStorageError::Invalid(
                "Removal page size must be 1..=100".into(),
            ));
        }
        let mut statement = self
            .db
            .prepare(
                "SELECT project_id,request_id,phase,receipt FROM project_removal_requests
             WHERE phase<>'completed' AND project_id>?1 ORDER BY project_id LIMIT ?2",
            )
            .map_err(failure)?;
        let rows = statement
            .query_map((after_project.map_or("", ProjectId::as_str), limit), |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .map_err(failure)?;
        rows.map(|row| {
            let (project, request, phase, json) = row.map_err(failure)?;
            decode_receipt(&project, &request, &phase, &json)
        })
        .collect()
    }
    pub fn confirm_quiesced(
        &mut self,
        project: &ProjectId,
        request_id: &str,
    ) -> Result<RemovalReceipt> {
        let receipt = self.required(project, request_id)?;
        if receipt.phase != RemovalPhase::Requested {
            return Ok(receipt);
        }
        self.advance(receipt, RemovalPhase::Quiesced)
    }
    pub fn remove_data(&mut self, project: &ProjectId, request_id: &str) -> Result<RemovalReceipt> {
        let mut receipt = self.required(project, request_id)?;
        match receipt.phase {
            RemovalPhase::Requested => {
                return Err(ProjectStorageError::Conflict(
                    "Project quiescence has not been confirmed".into(),
                ));
            }
            RemovalPhase::DataRemoved | RemovalPhase::Completed => return Ok(receipt),
            RemovalPhase::Quiesced => {
                verify_removal_target(&receipt, true)?;
                if receipt.management_root.try_exists().map_err(failure)? {
                    native_filesystem::prepare_directory_sync(&receipt.management_root)
                        .map_err(failure)?;
                }
                receipt = self.advance(receipt, RemovalPhase::RemovingData)?;
            }
            RemovalPhase::RemovingData => {}
        }
        if verify_removal_target(&receipt, false)? {
            let parent = native_filesystem::prepare_directory_sync(&receipt.management_root)
                .map_err(failure)?;
            let root = receipt.management_root.join("data");
            let database = root.join("project.sqlite3");
            if database.exists() {
                super::fence_existing(&database)?;
            }
            disk::check_tree(&root)?;
            fs::remove_dir_all(&root).map_err(failure)?;
            parent.sync_all().map_err(failure)?;
        } else if receipt.management_root.try_exists().map_err(failure)? {
            disk::existing_directory(&receipt.management_root)?;
            disk::sync_directory(&receipt.management_root)?;
        }
        self.advance(receipt, RemovalPhase::DataRemoved)
    }
    pub fn complete(&mut self, project: &ProjectId, request_id: &str) -> Result<RemovalReceipt> {
        let receipt = self.required(project, request_id)?;
        if receipt.phase == RemovalPhase::Completed {
            return Ok(receipt);
        }
        if receipt.phase != RemovalPhase::DataRemoved {
            return Err(ProjectStorageError::Conflict(
                "Project data removal is not complete".into(),
            ));
        }
        self.advance(receipt, RemovalPhase::Completed)
    }
    fn required(&self, project: &ProjectId, request_id: &str) -> Result<RemovalReceipt> {
        self.receipt(project, request_id)?.ok_or_else(|| {
            ProjectStorageError::Invalid("Removal request was not durably accepted".into())
        })
    }
    fn advance(&mut self, prior: RemovalReceipt, phase: RemovalPhase) -> Result<RemovalReceipt> {
        let mut next = prior.clone();
        next.phase = phase;
        let transaction = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failure)?;
        let changed = transaction
            .execute(
                "UPDATE project_removal_requests SET phase=?1,receipt=?2
             WHERE project_id=?3 AND request_id=?4 AND phase=?5 AND receipt=?6",
                (
                    phase.key(),
                    serde_json::to_string(&next).map_err(failure)?,
                    prior.project_id.as_str(),
                    &prior.request_id,
                    prior.phase.key(),
                    serde_json::to_string(&prior).map_err(failure)?,
                ),
            )
            .map_err(failure)?;
        if changed != 1 {
            return Err(ProjectStorageError::Conflict(
                "Removal request changed concurrently; reload the original request".into(),
            ));
        }
        transaction.commit().map_err(failure)?;
        Ok(next)
    }
}
fn decode_receipt(project: &str, request: &str, phase: &str, json: &str) -> Result<RemovalReceipt> {
    let receipt: RemovalReceipt = serde_json::from_str(json).map_err(failure)?;
    if receipt.project_id.as_str() != project
        || receipt.request_id != request
        || receipt.phase.key() != phase
    {
        return Err(ProjectStorageError::Invalid(
            "Removal receipt identity or phase is inconsistent".into(),
        ));
    }
    if !receipt.management_root.is_absolute()
        || receipt
            .management_root
            .components()
            .any(|part| matches!(part, std::path::Component::ParentDir))
    {
        return Err(ProjectStorageError::UnsafePath(receipt.management_root));
    }
    Ok(receipt)
}

pub fn validate_removal_receipts(db: &Connection) -> Result<()> {
    let mut query = db
        .prepare("SELECT project_id,request_id,phase,receipt FROM project_removal_requests")
        .map_err(failure)?;
    let mut rows = query.query([]).map_err(failure)?;
    while let Some(row) = rows.next().map_err(failure)? {
        let project: String = row.get(0).map_err(failure)?;
        let request: String = row.get(1).map_err(failure)?;
        let phase: String = row.get(2).map_err(failure)?;
        let json: String = row.get(3).map_err(failure)?;
        if project.trim().is_empty() || request.trim().is_empty() {
            return Err(ProjectStorageError::Invalid(
                "Empty removal receipt identity".into(),
            ));
        }
        let receipt = decode_receipt(&project, &request, &phase, &json)?;
        let fields: serde_json::Value = serde_json::from_str(&json).map_err(failure)?;
        if serde_json::to_value(&receipt).map_err(failure)? != fields
            || receipt.publication_id.is_some() != receipt.directory_identity.is_some()
        {
            return Err(ProjectStorageError::Invalid(
                "Unexpected recorded Removal receipt fields".into(),
            ));
        }
    }
    Ok(())
}

pub fn pending_removals_for_maintenance(db: &Connection) -> Result<Vec<RemovalReceipt>> {
    let mut statement = db.prepare("SELECT project_id,request_id,phase,receipt FROM project_removal_requests WHERE phase<>'completed' ORDER BY project_id").map_err(failure)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(failure)?;
    rows.map(|row| {
        let (project, request, phase, receipt) = row.map_err(failure)?;
        decode_receipt(&project, &request, &phase, &receipt)
    })
    .collect()
}
fn verify_removal_target(receipt: &RemovalReceipt, require_manifest: bool) -> Result<bool> {
    let root = receipt.management_root.join("data");
    match fs::symlink_metadata(&root) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(failure(e)),
        Ok(_) => {}
    }
    disk::check_path(&receipt.management_root, &root, true)?;
    let actual_identity = disk::directory_identity(&root)?;
    if receipt.directory_identity.as_ref() != Some(&actual_identity) {
        return Err(ProjectStorageError::Conflict(
            "Project data incarnation changed after removal admission".into(),
        ));
    }
    if require_manifest {
        let paths = ProjectDataPaths::at(&receipt.project_id, &receipt.management_root, root)?;
        let manifest = paths.validate_active()?;
        if Some(&manifest.publication_id) != receipt.publication_id.as_ref() {
            return Err(ProjectStorageError::Conflict(
                "Project data publication changed after removal admission".into(),
            ));
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests;
