use super::*;
use sdable_core::error::ErrorScope;
use sdable_core::managed_storage::{Identity, ManagedJson, Revision, read_current};
mod storage;
pub(crate) use storage::format_manifest;

const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Material {
    pub version: String,
    pub digest: String,
}

impl From<&InstalledManifest> for Material {
    fn from(manifest: &InstalledManifest) -> Self {
        Self {
            version: manifest.version.clone(),
            digest: manifest.sha256.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum OperationPhase {
    Preparing,
    Retiring,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct MaterialOperation {
    pub request_id: String,
    pub previous: Option<Material>,
    pub candidate: Option<Material>,
    pub retire: Vec<Material>,
    pub phase: OperationPhase,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct InstallRecord {
    pub active: Option<Material>,
    pub inactive: Vec<Material>,
    pub operation: Option<MaterialOperation>,
    pub last_failure: Option<serde_json::Value>,
}

impl InstallRecord {
    fn validate(&self) -> Result<(), String> {
        if self
            .last_failure
            .as_ref()
            .is_some_and(|response| crate::response::error_from_response(response).is_none())
        {
            return Err("Preview Bundle installation diagnostic is invalid".into());
        }
        fn valid_material(material: &Material) -> bool {
            parse_bundle_version(&material.version).is_ok()
                && material.digest.len() == 64
                && material.digest.bytes().all(|byte| byte.is_ascii_hexdigit())
        }
        let mut seen = std::collections::BTreeSet::new();
        for material in self.active.iter().chain(&self.inactive) {
            if !valid_material(material) || !seen.insert(material.version.as_str()) {
                return Err("Preview Bundle installation record has invalid material".into());
            }
        }
        if let Some(operation) = &self.operation {
            let mut expected_retire = self.inactive.clone();
            if let Some(previous) = &operation.previous {
                expected_retire.push(previous.clone());
            }
            if operation.request_id.len() != 48
                || !operation
                    .request_id
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit())
                || operation
                    .candidate
                    .as_ref()
                    .is_some_and(|item| !valid_material(item))
                || operation.candidate.is_none()
                    && (operation.phase != OperationPhase::Retiring || operation.previous.is_none())
                || operation
                    .previous
                    .as_ref()
                    .is_some_and(|item| !valid_material(item))
                || operation.retire != expected_retire
                || operation.previous != self.active && operation.phase == OperationPhase::Preparing
            {
                return Err("Preview Bundle installation operation is invalid".into());
            }
            if operation.phase == OperationPhase::Retiring && operation.candidate != self.active {
                return Err("Preview Bundle retirement differs from active material".into());
            }
        }
        Ok(())
    }
}

fn identity(id: PreviewBundleId) -> Identity {
    Identity::application(
        format!("preview-bundle-installation.{}", id.as_str()),
        SCHEMA_VERSION,
    )
}

fn sync_directory(path: &Path) -> Result<(), ErrorInput> {
    fs::File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|error| {
            ErrorInput::from(error).context("Could not sync Bundle material directory")
        })
}

pub(super) fn record_path(root: &Path, id: PreviewBundleId) -> PathBuf {
    root.join(format!(".{}-installation.json", id.as_str()))
}

pub(super) fn read_record(
    root: &Path,
    id: PreviewBundleId,
) -> Result<Option<InstallRecord>, ErrorInput> {
    let path = record_path(root, id);
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => {
            Err(ErrorInput::from(error).context("Could not inspect Bundle installation record"))
        }
        Ok(_) => read_current(&path, &identity(id), InstallRecord::validate)
            .map(|snapshot| Some(snapshot.value))
            .map_err(|error| {
                ErrorInput::from(error).context("Could not read Bundle installation record")
            }),
    }
}

pub(super) fn cleanup_with_handling(primary: ErrorInput, handling: ErrorInput) -> ErrorInput {
    with_handling(
        ErrorScope::named("previewBundleCleanupFailed"),
        primary,
        handling,
    )
}

pub(super) fn publication_with_handling(primary: ErrorInput, handling: ErrorInput) -> ErrorInput {
    with_handling(ErrorScope::named("storageMaintenance"), primary, handling)
}

fn with_handling(scope: ErrorScope, primary: ErrorInput, handling: ErrorInput) -> ErrorInput {
    let mut primary = crate::response::transport_error(scope, primary);
    primary.handling_failed(crate::response::transport_error(
        ErrorScope::named("storageMaintenance"),
        handling,
    ));
    ErrorInput::from(primary)
}

pub(super) fn create_record(
    root: &Path,
    id: PreviewBundleId,
    value: InstallRecord,
) -> Result<(), ErrorInput> {
    value
        .validate()
        .map_err(sdable_core::error::ErrorInput::message)?;
    ManagedJson::create(
        record_path(root, id),
        identity(id),
        value,
        InstallRecord::validate,
    )
    .map(|_| ())
    .map_err(ErrorInput::from)
}

pub(super) fn new_request_id() -> Result<String, ErrorInput> {
    Revision::fresh()
        .map(|revision| revision.as_str().to_string())
        .map_err(ErrorInput::from)
}

pub(crate) fn prepare_installations(root: &Path) -> Result<(), ErrorInput> {
    let config = crate::application_configuration::ApplicationConfiguration::embedded()
        .map_err(ErrorInput::from)?;
    let registry = PreviewBundleRegistry::from_configuration(
        root.to_path_buf(),
        config.delivery.preview(config.environment),
    );
    let _guard = registry.service_guard(true)?;
    for id in [PreviewBundleId::Web, PreviewBundleId::Tauri] {
        if read_record(root, id)?.is_none() {
            registry.require_empty_bundle_root(id)?;
            continue;
        }
        if let Err(error) = registry.recover_installation(id) {
            let retiring = registry.install_record(id)?.is_some_and(|record| {
                record
                    .operation
                    .as_ref()
                    .is_some_and(|operation| operation.phase == OperationPhase::Retiring)
            });
            if !retiring {
                return Err(error);
            }
            if let Err(handling) = registry.note_retirement_failure(id, &error) {
                return Err(cleanup_with_handling(error, handling));
            }
        }
    }
    Ok(())
}

impl PreviewBundleRegistry {
    fn write_record(
        &self,
        id: PreviewBundleId,
        expected: &InstallRecord,
        candidate: InstallRecord,
    ) -> Result<InstallRecord, ErrorInput> {
        let root = &self.root;
        candidate
            .validate()
            .map_err(sdable_core::error::ErrorInput::message)?;
        let path = record_path(root, id);
        let owner =
            ManagedJson::<InstallRecord>::open(&path, identity(id), InstallRecord::validate)
                .map_err(ErrorInput::from)?;
        let snapshot = owner.verified_snapshot().map_err(ErrorInput::from)?;
        if &snapshot.value != expected {
            return Err("Preview Bundle installation changed during operation".into());
        }
        let result = owner.update(&snapshot.revision, |value| {
            *value = candidate.clone();
            Ok(())
        });
        let committed = match result {
            Ok(snapshot) => Ok(snapshot.value),
            Err(error) => {
                match read_record(root, id) {
                    Ok(observed) if observed.as_ref() == Some(&candidate) => Ok(candidate),
                    Ok(_) => Err(ErrorInput::from(error)
                        .context("Bundle installation publication did not commit")),
                    Err(handling) => Err(with_handling(
                        ErrorScope::named("storageMaintenance"),
                        ErrorInput::from(error)
                            .context("Bundle installation publication could not be confirmed"),
                        handling,
                    )),
                }
            }
        }?;
        self.invalidate_observations();
        Ok(committed)
    }

    pub(super) fn install_record(
        &self,
        id: PreviewBundleId,
    ) -> Result<Option<InstallRecord>, ErrorInput> {
        read_record(&self.root, id)
    }

    pub(super) fn active_material(
        &self,
        id: PreviewBundleId,
    ) -> Result<Option<Material>, ErrorInput> {
        let result = (|| -> Result<Option<Material>, ErrorInput> {
            let record = self.install_record(id)?;
            Ok(record.and_then(|record| record.active))
        })();
        result.map_err(|error| super::materials::MaterialsFailure::from(error).into())
    }

    fn require_empty_bundle_root(&self, id: PreviewBundleId) -> Result<(), ErrorInput> {
        let mut entries = match fs::read_dir(self.bundle_root(id)) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.into()),
        };
        if entries.next().transpose().map_err(ErrorInput::from)?.is_some() {
            return Err(
                "Preview Bundle material has no installation record; original files retained"
                    .into(),
            );
        }
        Ok(())
    }

    pub(super) fn installation_operation(&self, id: PreviewBundleId) -> (bool, Option<ErrorInput>) {
        let Some(record) = self.install_record(id).ok().flatten() else {
            return (false, None);
        };
        let Some(operation) = record.operation else {
            return (false, None);
        };
        match operation.phase {
            OperationPhase::Preparing => (
                false,
                Some("Preview Bundle material operation needs recovery before use".into()),
            ),
            OperationPhase::Retiring => (
                true,
                Some(
                    record
                        .last_failure
                        .as_ref()
                        .and_then(crate::response::error_from_response)
                        .map(ErrorInput::from)
                        .unwrap_or_else(|| {
                            ErrorInput::from(
                                ErrorScope::named("previewBundleCleanupFailed")
                                    .message("Preview Bundle material cleanup remains pending"),
                            )
                        }),
                ),
            ),
        }
    }

    pub(super) fn ensure_active_reference(
        &self,
        reference: &sdable_core::runtime::ServiceBundleReference,
    ) -> Result<(), ErrorInput> {
        let id = PreviewBundleId::parse(&reference.id)?;
        let record = self
            .install_record(id)?
            .ok_or("Preview Bundle is not installed")?;
        if record
            .operation
            .as_ref()
            .is_some_and(|operation| operation.phase == OperationPhase::Preparing)
        {
            return Err("Preview Bundle installation needs recovery before use".into());
        }
        if record.active.as_ref().is_none_or(|active| {
            active.version != reference.version || active.digest != reference.digest
        }) {
            return Err("Frozen Bundle is not the active installed version".into());
        }
        Ok(())
    }

    pub(super) fn begin_material_operation(
        &self,
        id: PreviewBundleId,
        candidate: Material,
    ) -> Result<MaterialOperation, ErrorInput> {
        let before = match self.install_record(id)? {
            Some(record) => record,
            None => {
                self.require_empty_bundle_root(id)?;
                create_record(&self.root, id, InstallRecord::default())?;
                InstallRecord::default()
            }
        };
        if before.operation.is_some() {
            return Err("Preview Bundle material operation needs recovery".into());
        }
        let destination = self.bundle_dir(id, &candidate.version);
        match fs::symlink_metadata(&destination) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Ok(_) => return Err("Preview Bundle candidate version already exists".into()),
            Err(error) => return Err(ErrorInput::from(error)),
        }
        let mut retire = before.inactive.clone();
        if let Some(previous) = &before.active {
            retire.push(previous.clone());
        }
        let operation = MaterialOperation {
            request_id: new_request_id()?,
            previous: before.active.clone(),
            candidate: Some(candidate),
            retire,
            phase: OperationPhase::Preparing,
        };
        let mut next = before.clone();
        next.operation = Some(operation.clone());
        next.last_failure = None;
        self.write_record(id, &before, next)?;
        Ok(operation)
    }

    pub(super) fn begin_uninstall_operation(
        &self,
        id: PreviewBundleId,
    ) -> Result<MaterialOperation, ErrorInput> {
        let before = self
            .install_record(id)?
            .ok_or("Preview Bundle installation needs registered maintenance")?;
        if before.operation.is_some() {
            return Err("Preview Bundle material operation needs recovery".into());
        }
        let previous = before
            .active
            .clone()
            .ok_or("Preview Bundle is not installed")?;
        let mut retire = before.inactive.clone();
        retire.push(previous.clone());
        let operation = MaterialOperation {
            request_id: new_request_id()?,
            previous: Some(previous),
            candidate: None,
            retire,
            phase: OperationPhase::Retiring,
        };
        let mut next = before.clone();
        next.active = None;
        next.operation = Some(operation.clone());
        next.last_failure = None;
        self.write_record(id, &before, next)?;
        Ok(operation)
    }

    pub(super) fn commit_material_operation(
        &self,
        id: PreviewBundleId,
        operation: &MaterialOperation,
    ) -> Result<(), ErrorInput> {
        let before = self
            .install_record(id)?
            .ok_or("Bundle installation record is missing")?;
        if before.operation.as_ref() != Some(operation) || before.active != operation.previous {
            return Err("Bundle material operation changed before publication".into());
        }
        let mut next = before.clone();
        next.active = operation.candidate.clone();
        next.operation.as_mut().unwrap().phase = OperationPhase::Retiring;
        self.write_record(id, &before, next).map(|_| ())
    }

    fn remove_operation_file(&self, path: &Path) -> Result<(), ErrorInput> {
        match fs::symlink_metadata(path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(ErrorInput::from(error)),
            Ok(metadata) if metadata.is_file() => fs::remove_file(path).map_err(ErrorInput::from),
            Ok(_) => Err("Unexpected Bundle operation file shape".into()),
        }
    }

    fn remove_material(
        &self,
        id: PreviewBundleId,
        material: &Material,
        request_id: &str,
    ) -> Result<(), ErrorInput> {
        let path = self.bundle_dir(id, &material.version);
        let retired = self
            .bundle_root(id)
            .join(format!(".retired-{request_id}-{}", material.version));
        match fs::symlink_metadata(&retired) {
            Ok(metadata) => {
                if !metadata.is_dir() || metadata.file_type().is_symlink() || path.exists() {
                    return Err("Bundle retirement has conflicting directory identities".into());
                }
                return fs::remove_dir_all(retired).map_err(|error| {
                    ErrorInput::from(error).context("Could not finish Bundle retirement")
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(ErrorInput::from(error)),
        }
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(ErrorInput::from(error)),
            Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
            Ok(_) => return Err("Bundle material is not a regular directory".into()),
        }
        #[derive(Deserialize)]
        struct RetirementIdentity {
            id: String,
            version: String,
            sha256: String,
        }
        let manifest: RetirementIdentity = Self::read_manifest_at(&path)?;
        if manifest.id != id.as_str()
            || manifest.version != material.version
            || manifest.sha256 != material.digest
        {
            return Err("Bundle material identity changed before retirement".into());
        }
        fs::rename(&path, &retired).map_err(|error| {
            ErrorInput::from(error).context("Could not stage Bundle retirement")
        })?;
        fs::remove_dir_all(retired).map_err(|error| {
            ErrorInput::from(error).context("Could not retire old Bundle material")
        })
    }

    fn recover_preparing(
        &self,
        id: PreviewBundleId,
        before: InstallRecord,
        operation: &MaterialOperation,
    ) -> Result<(), ErrorInput> {
        let staging = self
            .bundle_root(id)
            .join(format!(".staging-{}", operation.request_id));
        match fs::symlink_metadata(&staging) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(ErrorInput::from(error)),
            Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {
                fs::remove_dir_all(staging).map_err(ErrorInput::from)?;
            }
            Ok(_) => return Err("Unexpected Bundle staging shape".into()),
        }
        self.remove_operation_file(&self.root.join(format!(
            ".{}-download-{}.tar.gz",
            id.as_str(),
            operation.request_id
        )))?;
        if let Some(candidate) = &operation.candidate {
            if before.active.as_ref() != Some(candidate) {
                self.remove_material(id, candidate, &operation.request_id)?;
            }
        }
        sync_directory(&self.bundle_root(id))?;
        let mut settled = before.clone();
        settled.operation = None;
        settled.last_failure = Some(crate::response::diagnostic(
            "storageMaintenance",
            "Bundle material operation stopped before activity changed",
        ));
        self.write_record(id, &before, settled)?;
        Ok(())
    }

    fn recover_retiring(
        &self,
        id: PreviewBundleId,
        before: InstallRecord,
        operation: &MaterialOperation,
    ) -> Result<(), ErrorInput> {
        self.remove_operation_file(&self.root.join(format!(
            ".{}-download-{}.tar.gz",
            id.as_str(),
            operation.request_id
        )))?;
        for material in &operation.retire {
            if before.active.as_ref() == Some(material) {
                return Err("Retirement would remove active Bundle material".into());
            }
            self.remove_material(id, material, &operation.request_id)?;
        }
        if operation.candidate.is_none() {
            match fs::remove_dir(self.bundle_root(id)) {
                Ok(()) => sync_directory(&self.root)?,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(ErrorInput::from(error)
                        .context("Could not finish Preview Bundle uninstall cleanup"));
                }
            }
        } else {
            sync_directory(&self.bundle_root(id))?;
        }
        let mut settled = before.clone();
        settled.inactive.clear();
        settled.operation = None;
        settled.last_failure = None;
        self.write_record(id, &before, settled)?;
        Ok(())
    }

    pub(super) fn recover_installation(&self, id: PreviewBundleId) -> Result<(), ErrorInput> {
        let Some(before) = self.install_record(id)? else {
            return Ok(());
        };
        let Some(operation) = before.operation.clone() else {
            return Ok(());
        };
        match operation.phase {
            OperationPhase::Preparing => self.recover_preparing(id, before, &operation),
            OperationPhase::Retiring => self.recover_retiring(id, before, &operation),
        }
    }

    pub(super) fn note_retirement_failure(
        &self,
        id: PreviewBundleId,
        error: &ErrorInput,
    ) -> Result<(), ErrorInput> {
        let before = self
            .install_record(id)?
            .ok_or("Bundle installation record is missing")?;
        if before
            .operation
            .as_ref()
            .is_none_or(|operation| operation.phase != OperationPhase::Retiring)
        {
            return Err("Bundle retirement is not pending".into());
        }
        if before.last_failure.is_some() {
            return Ok(());
        }
        let mut next = before.clone();
        next.last_failure = Some(crate::response::diagnostic(
            "previewBundleCleanupFailed",
            error.clone(),
        ));
        self.write_record(id, &before, next).map(|_| ())
    }
}

#[cfg(test)]
mod tests;
