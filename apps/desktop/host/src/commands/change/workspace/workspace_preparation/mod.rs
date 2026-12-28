use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::runtime::{
    WorkspacePreparation, WorkspacePreparationBasis, WorkspacePreparationStatus,
};

static PREPARATION_SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspacePreparationSettings {
    command: String,
}

#[tauri::command(async, root = "crate")]
pub async fn get_workspace_preparation(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<WorkspacePreparationSettings, crate::response::CommandError> {
    crate::command_error_scope!("get_workspace_preparation", async {
        crate::control_plane::blocking::run("Workspace preparation read", move || {
            get_workspace_preparation_inner(&app.state::<RegistryState>(), project_id)
        })
        .await
    })
}

pub(super) fn get_workspace_preparation_inner(
    state: &RegistryState,
    project_id: String,
) -> Result<WorkspacePreparationSettings, ErrorInput> {
    let project = ProjectId::from(project_id);
    ensure_registered_project(state, &project)?;
    let store = state.runtime.snapshot(&project)?;
    Ok(WorkspacePreparationSettings {
        command: store.workspace_command(&project),
    })
}

#[tauri::command(async, root = "crate")]
pub async fn get_attempt_preparation(
    app: tauri::AppHandle,
    project_id: String,
    attempt_id: String,
) -> Result<Option<WorkspacePreparation>, crate::response::CommandError> {
    crate::command_error_scope!("get_attempt_preparation", async {
        crate::control_plane::blocking::run("Attempt preparation receipt", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let store = state.runtime.snapshot(&project)?;
            Ok(store.workspace_preparation(&sdable_core::authority::AttemptId::from(attempt_id)))
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn set_workspace_preparation(
    app: tauri::AppHandle,
    project_id: String,
    command: String,
) -> Result<WorkspacePreparationSettings, crate::response::CommandError> {
    crate::command_error_scope!("set_workspace_preparation", async {
        crate::control_plane::blocking::run("Workspace preparation update", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id.clone());
            ensure_registered_project(&state, &project)?;
            state.runtime.update_store(&project, |store| {
                (store.set_workspace_command(project.clone(), command)).map_err(ErrorInput::message)
            })?;
            emit_preview_projection_invalidation(&state, &ProjectId::from(project_id.clone()));
            get_workspace_preparation_inner(&state, project_id)
        })
        .await
    })
}

#[cfg(feature = "definition-command-test-support")]
pub(super) async fn prepare_attempt_workspace(
    state: &RegistryState,
    project: &ProjectId,
    attempt_id: &sdable_core::authority::AttemptId,
) -> Result<(), ErrorInput> {
    prepare_attempt_workspace_with_command(state, project, attempt_id, None).await
}

pub(super) async fn prepare_attempt_workspace_with_command(
    state: &RegistryState,
    project: &ProjectId,
    attempt_id: &sdable_core::authority::AttemptId,
    accepted_command: Option<String>,
) -> Result<(), ErrorInput> {
    let _slot = PREPARATION_SLOTS
        .acquire()
        .await
        .map_err(|_| "Workspace preparation scheduler closed")?;
    let fact_app = state.app_handle.clone();
    let fact_project = project.clone();
    let fact_attempt = attempt_id.clone();
    let (attempt, basis) = control_plane::blocking::run("Workspace preparation facts", move || {
        let state = fact_app.state::<RegistryState>();
        let attempt = preview_runtime_attempt(&state, &fact_project, &fact_attempt)?;
        let basis = preparation_basis(&state, &fact_project, &attempt)?;
        Ok((attempt, basis))
    })
    .await?;
    let workspace =
        super::workspace_resolution::verified_attempt_workspace_async(state, project, &attempt)
            .await?
            .path;
    let node = node_runtime_configuration(state)?
        .execution_status()
        .ok()
        .and_then(|status| sdable_core::node_runtime::node_execution_basis(&status));
    let digest = node
        .as_ref()
        .map(|basis| basis.digest.clone())
        .unwrap_or_default();
    let update_app = state.app_handle.clone();
    let update_project = project.clone();
    let update_attempt = attempt_id.clone();
    let update_workspace = workspace.clone();
    let update_basis = basis.clone();
    let run = control_plane::blocking::run("Workspace preparation admission", move || {
        let state = update_app.state::<RegistryState>();
        let run = state.runtime.update_store(&update_project, |store| {
            store.begin_workspace_preparation_with_command(
                &update_project,
                &update_attempt,
                &update_workspace,
                &update_basis,
                digest,
                now_ms(),
                accepted_command,
            ).map_err(ErrorInput::message)
        })?;
        if let Some(run) = &run {
            state.runtime.observe_workspace_preparation(run)?;
        }
        Ok(run)
    })
    .await?;
    let Some(mut run) = run else {
        return Ok(());
    };
    if run.status == WorkspacePreparationStatus::Skipped {
        return Ok(());
    }
    emit_preview_projection_invalidation(state, project);
    let command = run.command.clone();
    let result = run_workspace_command(
        &workspace,
        &command,
        node.as_ref(),
        std::time::Duration::from_secs(
            sdable_core::action::startup::WORKSPACE_PREPARATION_TIMEOUT_SECONDS,
        ),
    )
    .await;
    let result = if result.as_ref().is_ok_and(|output| output.status.success()) {
        super::workspace_resolution::verified_attempt_workspace_async(state, project, &attempt)
            .await.and_then(|verified| {
                if verified.path != workspace {return Err("Workspace changed while running preparation".into());}
                result
            })
    } else { result };
    settle_preparation(&mut run, result, now_ms());
    let settle_app = state.app_handle.clone();
    let settle_project = project.clone();
    let settle_attempt = attempt_id.clone();
    control_plane::blocking::run("Workspace preparation settlement", move || {
        let state = settle_app.state::<RegistryState>();
        finish_preparation(
            run,
            |run| {
                state.runtime.update_store(&settle_project, |store| {
                    store
                        .finish_workspace_preparation(run.clone())
                        .map_err(ErrorInput::message)
                })?;
                state.runtime.observe_workspace_preparation(&run)?;
                emit_preview_projection_invalidation(&state, &settle_project);
                Ok(())
            },
            || {
                let current = preview_runtime_attempt(&state, &settle_project, &settle_attempt)?;
                if preparation_basis(&state, &settle_project, &current)? != basis {
                    return Err("Workspace changed during preparation; resume the Change".into());
                }
                Ok(())
            },
        )
    })
    .await
}

fn preparation_basis(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &sdable_core::authority::AttemptRecord,
) -> Result<WorkspacePreparationBasis, ErrorInput> {
    let change = state.change.authority.read_owned(project, |authority| {
        authority
            .change(project, &attempt.change_id)
            .map_err(ErrorInput::from)
    })?;
    basis_for_change(&change, attempt)
}

pub(super) fn basis_for_change(
    change: &sdable_core::authority::ChangeRecord,
    attempt: &sdable_core::authority::AttemptRecord,
) -> Result<WorkspacePreparationBasis, ErrorInput> {
    let workspace_id = change
        .workspace
        .id
        .clone()
        .ok_or("Change has no Workspace identity")?;
    if change.attempt_id.as_ref() != Some(&attempt.id)
        || attempt.workspace_id.as_ref() != Some(&workspace_id)
    {
        return Err("Attempt preparation binding changed".into());
    }
    Ok(WorkspacePreparationBasis {
        workspace_id,
        revision: change.workspace.revision,
    })
}

fn finish_preparation(
    run: WorkspacePreparation,
    persist: impl FnOnce(WorkspacePreparation) -> Result<(), ErrorInput>,
    recheck_ownership: impl FnOnce() -> Result<(), ErrorInput>,
) -> Result<(), ErrorInput> {
    let primary = run.error.as_ref().map(|summary| {
        run.diagnostic
            .as_ref()
            .and_then(crate::response::error_from_response)
            .map(ErrorInput::from)
            .unwrap_or_else(|| ErrorInput::message(summary.clone()))
    });
    let handling = persist(run).and_then(|()| recheck_ownership()).err();
    match (primary, handling) {
        (Some(primary), Some(handling)) => Err(ErrorInput::combined(
            "Workspace preparation and settlement failed",
            vec![primary, handling],
        )),
        (Some(error), None) | (None, Some(error)) => Err(error),
        (None, None) => Ok(()),
    }
}

pub(super) async fn run_workspace_command(
    workspace: &std::path::Path,
    command: &str,
    node: Option<&sdable_core::node_runtime::NodeExecutionBasis>,
    timeout: std::time::Duration,
) -> Result<std::process::Output, ErrorInput> {
    let mut process = std::process::Command::new("/bin/sh");
    process.args(["-c", command]).current_dir(workspace);
    if let Some(node) = node {
        node.configure_command(&mut process)
            .map_err(sdable_core::error::ErrorInput::message)?;
    }
    control_plane::process::output_with_timeout_async(process, timeout, "Workspace preparation")
        .await
}

fn settle_preparation(
    run: &mut WorkspacePreparation,
    result: Result<std::process::Output, ErrorInput>,
    now: u64,
) {
    run.finished_at_ms = Some(now);
    match result {
        Ok(output) => {
            run.exit_code = output.status.code();
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            run.output_truncated = text.chars().count() > 16_000;
            run.output = text
                .chars()
                .rev()
                .take(16_000)
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            run.status = if output.status.success() {
                WorkspacePreparationStatus::Succeeded
            } else {
                WorkspacePreparationStatus::Failed
            };
            run.error = (!output.status.success())
                .then(|| format!("Command exited with {}", output.status));
            run.diagnostic = run.error.as_ref().map(|error| {
                crate::response::diagnostic(
                    "previewServiceStartupFailed",
                    ErrorInput::message(error.clone()),
                )
            });
        }
        Err(error) => {
            run.status = WorkspacePreparationStatus::Failed;
            run.diagnostic = Some(crate::response::diagnostic(
                "previewServiceStartupFailed",
                error.clone(),
            ));
            let error = error.as_error().to_string();
            run.error = Some(error.chars().take(1_024).collect());
            if error.chars().count() > 1_024 {
                run.output_truncated = error.chars().count() > 16_000;
                run.output = error
                    .chars()
                    .rev()
                    .take(16_000)
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect();
            }
        }
    }
}

#[cfg(all(test, unix))]
mod tests;
