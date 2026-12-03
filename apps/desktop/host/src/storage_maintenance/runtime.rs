use crate::response::AppError;
use sdable_core::error::ErrorScope;
use tauri::Manager;

const MAINTENANCE_SCOPE: ErrorScope = ErrorScope::named("storageMaintenance");
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn inspect_roots(roots: &BTreeSet<std::path::PathBuf>) -> Result<Value, AppError> {
    use sha2::{Digest, Sha256};
    let mut entries = Vec::new();
    let mut blockers = Vec::new();
    for root in roots {
        let projection = crate::resource_owner::inspect_storage(root)
            .map_err(|error| MAINTENANCE_SCOPE.capture(error))?;
        for value in projection["entries"].as_array().into_iter().flatten() {
            let mut value = value.clone();
            value["relativePath"] = json!(format!(
                "{} / {}",
                root.display(),
                value["relativePath"].as_str().unwrap_or_default()
            ));
            entries.push(value);
        }
        for value in projection["blockers"].as_array().into_iter().flatten() {
            let mut value = value.clone();
            value["relativePath"] = json!(format!(
                "{} / {}",
                root.display(),
                value["relativePath"].as_str().unwrap_or_default()
            ));
            blockers.push(value);
        }
    }
    let status = if !blockers.is_empty() {
        "blocked"
    } else {
        "ready"
    };
    let bytes = serde_json::to_vec(&(&entries, &blockers))
        .map_err(|error| MAINTENANCE_SCOPE.source(error))?;
    Ok(
        json!({"schemaVersion":1,"planId":format!("{:x}",Sha256::digest(bytes)),"maintenanceAvailable":true,
        "status":status,"entries":entries,"blockers":blockers}),
    )
}

#[tauri::command(root = "crate")]
pub(crate) fn inspect_runtime_storage(
    app: tauri::AppHandle,
) -> Result<Value, crate::response::CommandError> {
    crate::command_error_scope!("storageMaintenance", crate::response::AppError, {
        let root = app
            .path()
            .app_data_dir()
            .map_err(|error| MAINTENANCE_SCOPE.source(error))?;
        let mut roots = BTreeSet::from([root.join("preview-runtime")]);
        if let Some(state) = app.try_state::<crate::RegistryState>() {
            let registered = state
                .registry
                .lock()
                .map_err(|error| MAINTENANCE_SCOPE.capture(error))?
                .projects()
                .to_vec();
            for project in registered {
                let paths = sdable_core::project_storage::ProjectDataPaths::for_project(&project)
                    .map_err(|error| MAINTENANCE_SCOPE.source(error))?;
                roots.insert(paths.resources.join("runtime"));
            }
        }
        inspect_roots(&roots)
    })
}

#[cfg(test)]
mod tests;
