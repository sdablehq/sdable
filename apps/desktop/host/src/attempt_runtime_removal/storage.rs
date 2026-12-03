use super::*;
use crate::{
    response::AppError,
    storage_upgrade::{StorageUpgradePackage, StorageUpgradeStep},
};
use sdable_core::managed_storage::read_envelope_header;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
const STORAGE_SCOPE: ErrorScope = ErrorScope::named("storageMaintenance");

pub(crate) fn format_manifest() -> Value {
    json!({"kind":KIND,"scope":"runtime.projectAttempt","currentDataVersion":VERSION,
        "supportedSources":[],"steps":[],"sourceFixtures":[]})
}
fn scope_paths(root: &Path) -> Result<Vec<PathBuf>, ErrorInput> {
    let directory = root.join("removals");
    if !directory_exists(&directory)? {
        return Ok(Vec::new());
    }
    let mut paths = Vec::new();
    for entry in fs::read_dir(directory).map_err(ErrorInput::from)? {
        let entry = entry.map_err(ErrorInput::from)?;
        let name = entry.file_name();
        let name = name.to_str().ok_or("Unknown Attempt removal identity")?;
        if name.len() != 64
            || !name.bytes().all(|byte| byte.is_ascii_hexdigit())
            || !entry.file_type().map_err(ErrorInput::from)?.is_dir()
        {
            return Err("Unknown or redirected Attempt removal scope".into());
        }
        paths.push(entry.path());
    }
    paths.sort();
    Ok(paths)
}
fn read_at(root: &Path, directory: &Path) -> Result<Option<AttemptRemovalReceipt>, ErrorInput> {
    let path = directory.join("receipt.json");
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == ErrorKind::NotFound => {
            transient_files(directory, false)?;
            return Ok(None);
        }
        Err(error) => return Err(error.into()),
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {}
        Ok(_) => return Err("Attempt removal receipt is not a regular file".into()),
    }
    let scope = directory
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Invalid removal scope")?;
    let receipt: AttemptRemovalReceipt =
        read_current(&path, &Identity::runtime(KIND, scope, VERSION), |receipt| {
            validate(root, receipt)
        })
        .map_err(ErrorInput::from)?
        .value;
    if scope_directory(root, &receipt.project_id, &receipt.attempt_id) != directory {
        return Err("Attempt removal receipt is stored under another scope".into());
    }
    Ok(Some(receipt))
}
struct RemovalPackage<'a> {
    root: &'a Path,
    directory: &'a Path,
    project: &'a ProjectId,
    object: String,
}
impl StorageUpgradePackage for RemovalPackage<'_> {
    fn object_id(&self) -> &str {
        &self.object
    }
    fn target_version(&self) -> u32 {
        VERSION
    }
    fn committed_version(&self) -> Result<u32, AppError> {
        read_envelope_header(&self.directory.join("receipt.json"))
            .map(|header| header.schema_version)
            .map_err(|error| STORAGE_SCOPE.source(error))
    }
    fn validate_committed(&self, version: u32) -> Result<(), AppError> {
        if version != VERSION {
            return Err(STORAGE_SCOPE.message("Unsupported Attempt removal version"));
        }
        let receipt = read_at(self.root, self.directory)
            .map_err(|error| STORAGE_SCOPE.capture(error))?
            .ok_or_else(|| STORAGE_SCOPE.message("Attempt removal receipt disappeared"))?;
        if &receipt.project_id != self.project {
            return Err(STORAGE_SCOPE.message("Attempt removal belongs to another Project"));
        }
        Ok(())
    }
    fn registered_steps(&self) -> Result<Vec<StorageUpgradeStep>, AppError> {
        Ok(Vec::new())
    }
    fn execute_step(
        &self,
        _: &StorageUpgradeStep,
        _: &mut dyn FnMut(String) -> Result<(), AppError>,
    ) -> Result<(), AppError> {
        Err(STORAGE_SCOPE.message("No numeric Attempt removal migration is registered"))
    }
}
pub(crate) fn prepare_project(root: &Path, project: &ProjectId) -> Result<(), AppError> {
    for directory in scope_paths(root).map_err(|error| STORAGE_SCOPE.capture(error))? {
        if read_at(root, &directory)
            .map_err(|error| STORAGE_SCOPE.capture(error))?
            .is_none()
        {
            continue;
        }
        let package = RemovalPackage {
            root,
            directory: &directory,
            project,
            object: format!("preview.attempt-removal:{}", directory.display()),
        };
        crate::storage_upgrade::run_numeric_package(&package, &mut |_| Ok(()))?;
    }
    Ok(())
}
pub(crate) fn inspect(root: &Path) -> Result<Value, ErrorInput> {
    let mut entries = Vec::new();
    let mut blockers = Vec::new();
    for directory in scope_paths(root)? {
        match read_at(root, &directory) {
            Ok(Some(receipt)) => {
                let bytes = fs::read(directory.join("receipt.json")).map_err(ErrorInput::from)?;
                entries.push(json!({"relativePath":format!("removals/{}/receipt.json",
                    directory.file_name().unwrap().to_string_lossy()), "kind":KIND,
                    "source":"current","currentDataVersion":VERSION,
                    "projectId":receipt.project_id,"attemptId":receipt.attempt_id,
                    "pendingRemoval":true,"action":"none","digest":format!("{:x}",Sha256::digest(bytes))}));
            }
            Ok(None) => {}
            Err(error) => blockers.push(json!({"relativePath":directory.strip_prefix(root)
                .map_err(ErrorInput::source)?.to_string_lossy(),"reason":error.as_error().to_string(),
                "diagnostics":crate::response::diagnostic("storageMaintenance",error)})),
        }
    }
    Ok(json!({"entries":entries,"blockers":blockers,"formats":[format_manifest()]}))
}
