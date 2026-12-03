use super::*;
use crate::control_plane::behavior::transfer::{self, PrincipleTransfer, TransferPointer};
use sdable_core::{
    ProjectRegistry,
    configuration_storage::SqliteConfiguration,
    principle::{PrincipleScope, PrincipleStore},
    project_storage::{ProjectDataPaths, ProjectDatabase, project_lease_path},
};

fn backup_database(source: &Path, target: &Path) -> Result<()> {
    let db =
        Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(error)?;
    persistence::backup_database(&db, target)
}

pub(super) fn recover(root: &Path, git: &std::sync::Arc<crate::git::Git>) -> Result<()> {
    let pointer_path = root.join("global-principles.transfer.json");
    let Some(pointer) = transfer::read_optional::<TransferPointer>(&pointer_path)? else {
        return Ok(());
    };
    if pointer.schema_version != 1 {
        return Err("Unsupported Principle transfer pointer".into());
    }
    let app_database = database_path(root);
    let db = Connection::open_with_flags(&app_database, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(error)?;
    let registry_value = configuration::read_value(&db, &ProjectRegistry::storage_identity())
        .map_err(error)?
        .value;
    let registry: ProjectRegistry = serde_json::from_value(registry_value).map_err(error)?;
    registry
        .validate_storage()
        .map_err(ApplicationStorageFailure::message)?;
    let removals =
        sdable_core::project_storage::pending_removals_for_maintenance(&db).map_err(error)?;
    drop(db);
    let project = registry
        .projects()
        .iter()
        .find(|p| p.id == pointer.project_id)
        .ok_or("Pending Principle transfer has no registered Project")?;
    let removal = removals
        .iter()
        .find(|receipt| receipt.project_id == project.id);
    if removal.is_some_and(|receipt| {
        matches!(
            receipt.phase,
            sdable_core::project_storage::RemovalPhase::RemovingData
                | sdable_core::project_storage::RemovalPhase::DataRemoved
        )
    }) {
        return Err(ApplicationStorageFailure::message(
            "Pending Principle transfer cannot access Project data after its original removal began deleting it",
        ));
    }
    let paths = ProjectDataPaths::for_project(project).map_err(error)?;
    let receipt_path = paths.principles.with_extension("transfer.json");
    let mut receipt = transfer::read_optional::<PrincipleTransfer>(&receipt_path)?.ok_or(
        "Pending Principle transfer Project is unavailable or its original receipt is missing",
    )?;
    transfer::validate(&project.id, &receipt)?;
    if receipt.applied {
        transfer::remove_durable(&pointer_path)?;
        return Ok(transfer::remove_durable(&receipt_path)?);
    }
    if removal.is_none() {
        git.discover_registered_project(project, None)
            .map_err(|cause| {
                sdable_core::error::ErrorScope::named("projectPreparation").capture(cause)
            })?;
    }
    sdable_core::storage_compatibility::prepare_project(project, &mut |_| Ok(()))?;
    let _project_owner =
        WriterLease::try_acquire(&project_lease_path(project).map_err(error)?).map_err(error)?;
    let paths = ProjectDataPaths::for_project(project).map_err(error)?;
    paths.validate_active().map_err(error)?;
    drop(ProjectDatabase::open(&paths.database, &project.id).map_err(error)?);
    let global = SqliteConfiguration::open(
        &app_database,
        PrincipleStore::global_storage_identity(),
        PrincipleStore::validate_application_storage,
    )
    .map_err(error)?;
    let project_id = project.id.clone();
    let local = SqliteConfiguration::open(
        &paths.database,
        PrincipleStore::storage_identity(&project.id),
        move |value: &PrincipleStore| {
            value
                .validate_current()
                .and_then(|_| value.validate_project_owner(&project_id))
        },
    )
    .map_err(error)?;
    let (source_store, target_store) = if receipt.before.scope == PrincipleScope::Global {
        (&global, &local)
    } else {
        (&local, &global)
    };
    let source = source_store.verified_snapshot().map_err(error)?;
    let target = target_store.verified_snapshot().map_err(error)?;
    let old = source
        .value
        .records()
        .iter()
        .find(|r| r.key == receipt.before.key);
    let new = target
        .value
        .records()
        .iter()
        .find(|r| r.key == receipt.after.key);
    if old.is_some_and(|r| r != &receipt.before)
        || new.is_some_and(|r| r != &receipt.after)
        || (old.is_none() && new.is_none())
    {
        return Err("Pending Principle transfer conflicts with its original values".into());
    }
    let source_paths = [
        paths.database.clone(),
        paths.database.with_extension("sqlite3-wal"),
        app_database.clone(),
        app_database.with_extension("sqlite3-wal"),
    ];
    let mut backup_bytes = 0u64;
    for path in source_paths {
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_file() && !meta.file_type().is_symlink() => {
                backup_bytes = backup_bytes
                    .checked_add(meta.len())
                    .ok_or("Transfer backup size overflow")?;
            }
            Ok(_) => {
                return Err(ApplicationStorageFailure::message(format!(
                    "Unsafe transfer source: {}",
                    path.display()
                )));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(cause) => return Err(error(cause)),
        }
    }
    sdable_core::storage_compatibility::preflight_storage_space(
        root,
        backup_bytes
            .checked_mul(2)
            .and_then(|n| n.checked_add(64 * 1024 * 1024))
            .ok_or("Transfer backup size overflow")?,
    )
    .map_err(error)?;
    let backup = root.join("state/migrations").join(format!(
        "transfer-{}",
        Revision::fresh().map_err(error)?.as_str()
    ));
    persistence::publish_new(
        &backup.join("request.json"),
        &fs::read(&receipt_path).map_err(error)?,
    )?;
    backup_database(&app_database, &backup.join("global.sqlite3"))?;
    backup_database(&paths.database, &backup.join("project.sqlite3"))?;
    persistence::sync(&backup)?;
    if new.is_none() {
        target_store
            .update(&target.revision, |store| {
                store
                    .compare_exchange_record(None, Some(&receipt.after))
                    .map(|_| ())
            })
            .map_err(error)?;
    }
    if old.is_some() {
        source_store
            .update(&source.revision, |store| {
                store
                    .compare_exchange_record(Some(&receipt.before), None)
                    .map(|_| ())
            })
            .map_err(error)?;
    }
    receipt.applied = true;
    transfer::write_json(&receipt_path, &receipt, false)?;
    transfer::remove_durable(&pointer_path)?;
    Ok(transfer::remove_durable(&receipt_path)?)
}

#[cfg(test)]
mod tests;
