use super::*;
use sdable_core::error::ErrorInput;
use std::path::Path;

#[tauri::command(root = "crate")]
pub fn get_node_runtime_status(
    state: State<'_, RegistryState>,
) -> Result<super::execution_readiness::RuntimeStatusReport, crate::response::CommandError> {
    crate::command_error_scope!("probe_openspec_runtime", {
        let configuration = node_runtime_configuration(&state)?;
        Ok(
            super::execution_readiness::RuntimeStatusReport::from_configuration(
                &state.resource_dir,
                &configuration,
            ),
        )
    })
}

#[tauri::command(root = "crate")]
pub async fn probe_openspec_runtime(
    state: State<'_, RegistryState>,
) -> Result<super::execution_readiness::RuntimeStatusReport, crate::response::CommandError> {
    crate::command_error_scope!("probe_openspec_runtime", async {
        let operation_revision = begin_node_runtime_operation(&state)?;
        let mut next = node_runtime_configuration(&state)?;
        let input = next.clone();
        let resources = state.resource_dir.clone();
        let runtime = crate::control_plane::blocking::run("Explicit Node discovery", move || {
            sdable_core::openspec::probe_runtime_checked(
                crate::control_plane::process::command_executor().as_ref(),
                &resources,
                &input,
            )
        })
        .await?;
        next.record_discovered(&runtime.node);
        let execution = sdable_core::openspec::read_runtime(&state.resource_dir, &next);
        commit_node_runtime_configuration(
            &state.app_handle,
            &state,
            operation_revision,
            next,
            &execution,
        )
        .await?;
        Ok(runtime.into())
    })
}

#[tauri::command(root = "crate")]
pub async fn reveal_node_runtime_directory(
    command: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("reveal_node_runtime_directory", async {
        let path = std::path::Path::new(&command);
        if !path.is_absolute() {
            return Err("Node command must be an absolute path".into());
        }
        let directory = path
            .parent()
            .ok_or("Node command has no parent directory")?;
        reveal_path(directory).await
    })
}

#[tauri::command(root = "crate")]
pub async fn select_node_runtime(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
    command: Option<String>,
) -> Result<super::execution_readiness::RuntimeStatusReport, crate::response::CommandError> {
    crate::command_error_scope!("select_node_runtime", async {
        let selected_command = command
            .map(PathBuf::from)
            .filter(|path| !path.as_os_str().is_empty());
        let mut next = node_runtime_configuration(&state)?;
        if let Some(report) =
            reuse_confirmed_node_selection(&state.resource_dir, &next, selected_command.as_deref())
        {
            return Ok(report);
        }
        let operation_revision = begin_node_runtime_operation(&state)?;
        next.select(selected_command);
        let runtime = commit_checked_node_runtime_selection(
            state.resource_dir.clone(),
            next,
            async |next, runtime| {
                commit_node_runtime_configuration(&app, &state, operation_revision, next, runtime)
                    .await
            },
        )
        .await?;
        Ok(runtime.into())
    })
}

#[tauri::command(root = "crate")]
pub async fn choose_node_runtime(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
) -> Result<Option<super::execution_readiness::RuntimeStatusReport>, crate::response::CommandError>
{
    crate::command_error_scope!("choose_node_runtime", async {
        let selected = app
            .dialog()
            .file()
            .set_title("Select Node executable")
            .blocking_pick_file();
        let Some(selected) = selected else {
            return Ok(None);
        };
        let path = selected.into_path().map_err(|error| {
            let detail = format!("Node executable picker: {error}");
            ErrorInput::source(error).context(detail)
        })?;
        let mut next = node_runtime_configuration(&state)?;
        if let Some(report) =
            reuse_confirmed_node_selection(&state.resource_dir, &next, Some(&path))
        {
            return Ok(Some(report));
        }
        let operation_revision = begin_node_runtime_operation(&state)?;
        next.add_and_select(path);
        let runtime = commit_checked_node_runtime_selection(
            state.resource_dir.clone(),
            next,
            async |next, runtime| {
                commit_node_runtime_configuration(&app, &state, operation_revision, next, runtime)
                    .await
            },
        )
        .await?;
        Ok(Some(runtime.into()))
    })
}

fn reuse_confirmed_node_selection(
    resource_dir: &Path,
    configuration: &sdable_core::node_runtime::NodeRuntimeConfiguration,
    selected: Option<&Path>,
) -> Option<super::execution_readiness::RuntimeStatusReport> {
    (configuration.selected_command() == selected).then(|| {
        super::execution_readiness::RuntimeStatusReport::from_configuration(
            resource_dir,
            configuration,
        )
    })
}

async fn commit_checked_node_runtime_selection(
    resource_dir: PathBuf,
    next: sdable_core::node_runtime::NodeRuntimeConfiguration,
    commit: impl AsyncFnOnce(
        sdable_core::node_runtime::NodeRuntimeConfiguration,
        &sdable_core::openspec::OpenSpecRuntimeStatus,
    ) -> Result<(), ErrorInput>,
) -> Result<sdable_core::openspec::OpenSpecRuntimeStatus, ErrorInput> {
    let runtime = sdable_core::openspec::read_runtime(&resource_dir, &next);
    commit(next, &runtime).await?;
    Ok(runtime)
}

#[cfg(all(test, unix))]
mod node_selection_tests;
