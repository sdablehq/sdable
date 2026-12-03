use super::*;
use sdable_core::error::{ErrorInput, ErrorScope, ScopedError};
use std::{io, path::Path};

const SCOPE: ErrorScope = ErrorScope::named("inspect_attempt_workspace_usage");

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceUsage {
    pub workspace_path: PathBuf,
    pub bytes: u64,
    pub files: u64,
}

#[tauri::command(root = "crate")]
#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Host caller awaits the owned blocking filesystem observation before settlement."
)]
pub async fn inspect_attempt_workspace_usage(
    app: tauri::AppHandle,
    project_id: String,
    attempt_id: String,
) -> Result<Option<WorkspaceUsage>, crate::response::CommandError> {
    crate::command_error_scope!("inspect_attempt_workspace_usage", async {
        tauri::async_runtime::spawn_blocking(move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let attempt = runtime_attempt(
                &state,
                &project,
                &sdable_core::authority::AttemptId::from(attempt_id),
            )?;
            let Some(_usage) = state
                .change
                .observe_workspace(&project, &attempt.change_id)?
            else {
                return Ok(None);
            };
            let workspace = verified_attempt_workspace(&state, &project, &attempt)?;
            inspect(&workspace.path)
                .map(Some)
                .map_err(ErrorInput::source)
        })
        .await
        .map_err(|error| {
            ErrorInput::from(crate::response::unwind::tauri_join_failure(
                "inspect_attempt_workspace_usage",
                error,
            ))
        })?
    })
}

fn inspect(workspace: &Path) -> Result<WorkspaceUsage, ScopedError> {
    let mut usage = WorkspaceUsage {
        workspace_path: workspace.into(),
        bytes: 0,
        files: 0,
    };
    let entries = std::fs::read_dir(workspace).map_err(|error| SCOPE.source(error))?;
    measure_entries(entries, &mut usage).map_err(|error| SCOPE.source(error))?;
    Ok(usage)
}

fn measure_entries(entries: std::fs::ReadDir, usage: &mut WorkspaceUsage) -> io::Result<()> {
    for entry in entries {
        let Some(entry) = present(entry)? else {
            continue;
        };
        measure_entry(&entry.path(), usage)?;
    }
    Ok(())
}

fn measure_entry(path: &Path, usage: &mut WorkspaceUsage) -> io::Result<()> {
    let Some(metadata) = present(path.symlink_metadata())? else {
        return Ok(());
    };
    if metadata.is_dir() {
        if let Some(entries) = present(std::fs::read_dir(path))? {
            measure_entries(entries, usage)?;
        }
    } else if metadata.is_file() {
        usage.bytes = usage.bytes.saturating_add(metadata.len());
        usage.files = usage.files.saturating_add(1);
    }
    Ok(())
}

fn present<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests;
