pub(crate) mod definition;
pub(crate) const CURRENT_VERSION: u32 = definition::CURRENT_VERSION;
mod object_receipts;
mod persistence;
pub(crate) use persistence::backup_database;
mod sources;
#[cfg(test)]
mod tests;
mod transfers;
use crate::{
    storage_maintenance::apps::ApplicationStore, storage_upgrade::StorageUpgradeObjectSnapshot,
};
use rusqlite::{Connection, OpenFlags};
use sdable_core::{
    configuration_storage as configuration,
    managed_storage::{Revision, WriterLease},
    storage_compatibility::PreparationPhase,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

const PREPARATION_SCOPE: sdable_core::error::ErrorScope =
    sdable_core::error::ErrorScope::named("startupPreparation");
type PreparationResult<T> = std::result::Result<T, crate::response::AppError>;

sdable_core::module_failure!(pub(crate) ApplicationStorageFailure, "applicationBackup");
type Result<T> = std::result::Result<T, ApplicationStorageFailure>;
fn error(value: impl std::error::Error + Send + Sync + 'static) -> ApplicationStorageFailure {
    ApplicationStorageFailure::source(value)
}
pub(crate) fn database_path(root: &Path) -> PathBuf {
    root.join("state/app.sqlite3")
}
pub(crate) fn acquire(root: &Path) -> Result<WriterLease> {
    WriterLease::try_acquire(&root.join("state/application")).map_err(error)
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Receipt {
    version: u32,
    #[serde(skip_serializing_if = "is_historical_layout")]
    target_layout: u32,
    request: String,
    step_checksum: String,
    sources: BTreeMap<String, Option<String>>,
    barrier: bool,
    staged: Option<String>,
    target_checksum: Option<String>,
    completed: bool,
    restore_started: bool,
    restored: bool,
}
fn is_historical_layout(value: &u32) -> bool {
    *value == 1
}
impl<'de> Deserialize<'de> for Receipt {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        let mut value = serde_json::Value::deserialize(deserializer)?;
        let object = value
            .as_object_mut()
            .ok_or_else(|| serde::de::Error::custom("Application receipt is not an object"))?;
        let version = object
            .get("version")
            .and_then(serde_json::Value::as_u64)
            .ok_or_else(|| serde::de::Error::custom("Missing application receipt version"))?;
        let required = [
            "version",
            "request",
            "stepChecksum",
            "sources",
            "barrier",
            "staged",
            "targetChecksum",
            "completed",
        ];
        let optional = ["restoreStarted", "restored"];
        if !matches!(version, 1 | 2)
            || required.iter().any(|k| !object.contains_key(*k))
            || object.keys().any(|k| {
                !required.contains(&k.as_str())
                    && !optional.contains(&k.as_str())
                    && !(version == 2 && k == "targetLayout")
            })
        {
            return Err(serde::de::Error::custom(
                "Unknown application receipt fields or version",
            ));
        }
        let target_layout = if version == 1 {
            1
        } else {
            match object
                .get("targetLayout")
                .and_then(serde_json::Value::as_u64)
            {
                Some(layout @ 2..=6) => layout as u32,
                _ => {
                    return Err(serde::de::Error::custom(
                        "Invalid application receipt target",
                    ));
                }
            }
        };
        fn take<T: serde::de::DeserializeOwned, E: serde::de::Error>(
            object: &mut serde_json::Map<String, serde_json::Value>,
            name: &str,
        ) -> std::result::Result<T, E> {
            serde_json::from_value(
                object
                    .remove(name)
                    .ok_or_else(|| E::custom(format!("Missing receipt {name}")))?,
            )
            .map_err(E::custom)
        }
        Ok(Self {
            version: version as u32,
            target_layout,
            request: take(object, "request")?,
            step_checksum: take(object, "stepChecksum")?,
            sources: take(object, "sources")?,
            barrier: take(object, "barrier")?,
            staged: take(object, "staged")?,
            target_checksum: take(object, "targetChecksum")?,
            completed: take(object, "completed")?,
            restore_started: if object.contains_key("restoreStarted") {
                take(object, "restoreStarted")?
            } else {
                false
            },
            restored: if object.contains_key("restored") {
                take(object, "restored")?
            } else {
                false
            },
        })
    }
}
fn receipt_path(root: &Path) -> PathBuf {
    root.join("state/migrations/application.json")
}
fn archive(root: &Path, receipt: &Receipt) -> PathBuf {
    root.join("state/migrations").join(&receipt.request)
}

#[cfg(test)]
pub(crate) fn is_current(root: &Path) -> Result<bool> {
    let path = database_path(root);
    if !path.try_exists().map_err(error)? {
        return Ok(false);
    }
    validate_database(&path)?;
    Ok(true)
}
#[cfg(test)]
fn validate_database(path: &Path) -> Result<String> {
    definition::validate_path(path, definition::CURRENT_VERSION)
}
fn valid_request(request: &str) -> bool {
    request.len() == 48 && request.bytes().all(|b| b.is_ascii_hexdigit())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OriginalRequest {
    request_id: String,
    phase: &'static str,
}

impl OriginalRequest {
    pub(crate) fn diagnostic(&self) -> crate::response::AppError {
        let mut error = PREPARATION_SCOPE.message(format!(
            "Application request {} ({}): use its original environment; original data was preserved",
            self.request_id, self.phase
        ));
        error.context = serde_json::json!(self);
        error
    }
}

#[derive(Debug)]
pub(crate) enum ActivationError {
    Original(OriginalRequest),
    Failure(crate::response::AppError),
}

impl From<crate::response::AppError> for ActivationError {
    fn from(error: crate::response::AppError) -> Self {
        Self::Failure(error)
    }
}

impl From<ActivationError> for crate::response::AppError {
    fn from(error: ActivationError) -> Self {
        match error {
            ActivationError::Original(request) => request.diagnostic(),
            ActivationError::Failure(error) => error,
        }
    }
}

fn open_receipt(path: &Path) -> std::result::Result<Option<Receipt>, ActivationError> {
    let prior =
        persistence::read_receipt(path).map_err(|error| PREPARATION_SCOPE.capture(error))?;
    if let Some(prior) = &prior {
        if !valid_request(&prior.request) {
            return Err(PREPARATION_SCOPE
                .message("Invalid application preparation receipt")
                .into());
        }
        let phase = if prior.restored {
            Some("restored")
        } else if prior.restore_started {
            Some("restoreStarted")
        } else if !prior.completed
            && (prior.target_layout != CURRENT_VERSION || !prior.sources.is_empty())
        {
            Some("preparing")
        } else {
            None
        };
        if let Some(phase) = phase {
            return Err(ActivationError::Original(OriginalRequest {
                request_id: prior.request.clone(),
                phase,
            }));
        }
    }
    Ok(prior)
}

fn require_first_use(root: &Path) -> std::result::Result<(), ActivationError> {
    if let Some(request) =
        object_receipts::inspect(root).map_err(|error| PREPARATION_SCOPE.capture(error))?
    {
        return Err(ActivationError::Original(request));
    }
    if database_path(root)
        .try_exists()
        .map_err(|error| PREPARATION_SCOPE.source(error))?
    {
        return Err(PREPARATION_SCOPE
            .message("Application database has no activation receipt; original data was preserved")
            .into());
    }
    Ok(sources::require_first_use(root).map_err(|error| PREPARATION_SCOPE.capture(error))?)
}

fn activated_package<'a>(
    root: &Path,
    database: &'a Path,
    generation: &'a str,
) -> PreparationResult<definition::Package<'a>> {
    sources::verify_barrier(root, generation).map_err(|error| PREPARATION_SCOPE.capture(error))?;
    Ok(definition::Package {
        path: database,
        generation,
    })
}

pub(crate) fn inspect_activation(
    root: &Path,
) -> std::result::Result<sdable_core::storage_compatibility::CompatibilityClass, ActivationError> {
    use crate::storage_upgrade::StorageUpgradePackage;
    use sdable_core::storage_compatibility::CompatibilityClass;
    let Some(receipt) = open_receipt(&receipt_path(root))? else {
        require_first_use(root)?;
        return Ok(CompatibilityClass::Missing);
    };
    if !receipt.completed {
        return Ok(CompatibilityClass::Pending);
    }
    let database = database_path(root);
    let package = activated_package(root, &database, &receipt.request)?;
    let version = package.committed_version()?;
    package.validate_committed(version)?;
    Ok(if version == CURRENT_VERSION {
        CompatibilityClass::Current
    } else {
        CompatibilityClass::Upgradeable
    })
}

pub(crate) struct OpenedApplication {
    pub(crate) root: PathBuf,
    pub(crate) database: PathBuf,
    pub(crate) lease: WriterLease,
}

#[cfg(test)]
pub(crate) fn prepare_application(
    root: &Path,
    on_phase: &mut dyn FnMut(PreparationPhase) -> PreparationResult<()>,
) -> PreparationResult<()> {
    let git = crate::git::Git::new(crate::control_plane::process::command_executor_for_cleanup());
    open_application_with_git(root, &git, on_phase, &mut |_| Ok(())).map(|_| ())
}

pub(crate) fn open_application_with_git(
    root: &Path,
    git: &std::sync::Arc<crate::git::Git>,
    on_phase: &mut dyn FnMut(PreparationPhase) -> PreparationResult<()>,
    on_upgrade: &mut dyn FnMut(StorageUpgradeObjectSnapshot) -> PreparationResult<()>,
) -> PreparationResult<OpenedApplication> {
    on_phase(PreparationPhase::Inspect).map_err(|error| PREPARATION_SCOPE.capture(error))?;
    fs::create_dir_all(root).map_err(|error| PREPARATION_SCOPE.source(error))?;
    let lease = acquire(root).map_err(|error| PREPARATION_SCOPE.capture(error))?;
    let receipt_file = receipt_path(root);
    let prior = open_receipt(&receipt_file)?;
    if let Some(receipt) = prior.as_ref().filter(|receipt| receipt.completed) {
        reopen_activated_application(root, &receipt.request, git, on_phase, on_upgrade)?;
        return Ok(OpenedApplication {
            root: root.to_owned(),
            database: database_path(root),
            lease,
        });
    }
    let registry = ApplicationStore::Projects.path(root);
    let barrier_lease =
        WriterLease::try_acquire(&registry).map_err(|error| PREPARATION_SCOPE.source(error))?;
    let mut object = StorageUpgradeObjectSnapshot::new(
        "application.layout",
        "new",
        CURRENT_VERSION.to_string(),
        None,
        Vec::new(),
    );
    on_upgrade(object.clone()).map_err(|error| PREPARATION_SCOPE.capture(error))?;
    let mut receipt = if let Some(prior) = prior {
        on_phase(PreparationPhase::Resume).map_err(|error| PREPARATION_SCOPE.capture(error))?;
        prior
    } else {
        require_first_use(root)?;
        let next = Receipt {
            version: 2,
            target_layout: CURRENT_VERSION,
            request: Revision::fresh()
                .map_err(|error| PREPARATION_SCOPE.source(error))?
                .as_str()
                .to_owned(),
            step_checksum: String::new(),
            sources: BTreeMap::new(),
            barrier: false,
            staged: None,
            target_checksum: None,
            completed: false,
            restore_started: false,
            restored: false,
        };
        persistence::save_receipt(&receipt_file, &next)
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        next
    };
    if registry
        .try_exists()
        .map_err(|error| PREPARATION_SCOPE.source(error))?
    {
        sources::verify_barrier(root, &receipt.request)
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
    } else if receipt.barrier {
        return Err(PREPARATION_SCOPE.message("Application activation barrier is missing"));
    } else {
        sources::publish_barrier(&barrier_lease, &receipt.request)
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
    }
    if !receipt.barrier {
        receipt.barrier = true;
        persistence::save_receipt(&receipt_file, &receipt)
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
    }
    if database_path(root).exists() {
        let digest = persistence::digest_file(&database_path(root))
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        if receipt.target_checksum.as_ref() != Some(&digest) {
            return Err(PREPARATION_SCOPE
                .message("Published application database differs from its recovery receipt"));
        }
    } else {
        if receipt.staged.is_none() {
            let name = format!(
                "prepared-{}.sqlite3",
                Revision::fresh()
                    .map_err(|error| PREPARATION_SCOPE.source(error))
                    .map_err(|error| PREPARATION_SCOPE.capture(error))?
                    .as_str()
            );
            let path = archive(root, &receipt).join(&name);
            fs::create_dir_all(archive(root, &receipt))
                .map_err(|error| PREPARATION_SCOPE.source(error))?;
            sources::create_database(&path, &receipt.request)
                .map_err(|error| PREPARATION_SCOPE.capture(error))?;
            on_phase(PreparationPhase::Verify).map_err(|error| PREPARATION_SCOPE.capture(error))?;
            if definition::validate_path(&path, receipt.target_layout)
                .map_err(|error| PREPARATION_SCOPE.capture(error))?
                != receipt.request
            {
                return Err(PREPARATION_SCOPE.message("Staged application owner differs"));
            }
            receipt.target_checksum = Some(
                persistence::digest_file(&path)
                    .map_err(|error| PREPARATION_SCOPE.capture(error))?,
            );
            receipt.staged = Some(name);
            persistence::save_receipt(&receipt_file, &receipt)
                .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        }
        on_phase(PreparationPhase::Verify).map_err(|error| PREPARATION_SCOPE.capture(error))?;
        let name = receipt
            .staged
            .as_ref()
            .ok_or("Missing prepared target")
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        if !name.starts_with("prepared-")
            || !name.ends_with(".sqlite3")
            || name.contains('/')
            || name.contains('\\')
        {
            return Err(PREPARATION_SCOPE.message("Unsafe staged application path"));
        }
        let path = archive(root, &receipt).join(name);
        if receipt.target_checksum.as_ref()
            != Some(
                &persistence::digest_file(&path)
                    .map_err(|error| PREPARATION_SCOPE.capture(error))?,
            )
        {
            return Err(PREPARATION_SCOPE.message("Staged application checksum mismatch"));
        }
        on_phase(PreparationPhase::Publish).map_err(|error| PREPARATION_SCOPE.capture(error))?;
        object.phase("Publish");
        on_upgrade(object.clone()).map_err(|error| PREPARATION_SCOPE.capture(error))?;
        persistence::publish_new(
            &database_path(root),
            &fs::read(&path)
                .map_err(|error| PREPARATION_SCOPE.source(error))
                .map_err(|error| PREPARATION_SCOPE.capture(error))?,
        )
        .map_err(|error| PREPARATION_SCOPE.capture(error))?;
    }
    let package = definition::Package {
        path: &database_path(root),
        generation: &receipt.request,
    };
    crate::storage_upgrade::run_numeric_package(&package, on_upgrade)
        .map_err(|e| PREPARATION_SCOPE.capture(e))?;
    receipt.completed = true;
    persistence::save_receipt(&receipt_file, &receipt)
        .map_err(|error| PREPARATION_SCOPE.capture(error))?;
    on_phase(PreparationPhase::Open).map_err(|error| PREPARATION_SCOPE.capture(error))?;
    Ok(OpenedApplication {
        root: root.to_path_buf(),
        database: database_path(root),
        lease,
    })
}

fn reopen_activated_application(
    root: &Path,
    generation: &str,
    git: &std::sync::Arc<crate::git::Git>,
    on_phase: &mut dyn FnMut(PreparationPhase) -> PreparationResult<()>,
    on_upgrade: &mut dyn FnMut(StorageUpgradeObjectSnapshot) -> PreparationResult<()>,
) -> PreparationResult<()> {
    let database = database_path(root);
    let package = activated_package(root, &database, generation)?;
    crate::storage_upgrade::run_numeric_package(&package, on_upgrade)
        .map_err(|error| PREPARATION_SCOPE.capture(error))?;
    if root.join("global-principles.transfer.json").exists() {
        on_phase(PreparationPhase::Resume).map_err(|error| PREPARATION_SCOPE.capture(error))?;
        transfers::recover(root, git).map_err(|error| PREPARATION_SCOPE.capture(error))?;
    }
    on_phase(PreparationPhase::Open).map_err(|error| PREPARATION_SCOPE.capture(error))
}

pub(crate) fn format_manifest() -> serde_json::Value {
    definition::manifest()
}

#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/v1_storage_copies.rs"]
mod v1_storage_copies;

#[cfg(test)]
mod principle_key_tests;
