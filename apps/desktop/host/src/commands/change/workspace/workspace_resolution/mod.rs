use super::*;
use sdable_core::error::ErrorInput;

pub(super) fn node_runtime_configuration(
    state: &RegistryState,
) -> Result<sdable_core::node_runtime::NodeRuntimeConfiguration, ErrorInput> {
    state
        .node_runtime_configuration
        .verified()
        .map(|configuration| configuration.clone())
}
pub(super) fn selected_node_command(state: &RegistryState) -> Result<Option<PathBuf>, ErrorInput> {
    let configuration = node_runtime_configuration(state)?;
    Ok(Some(configuration.execution_command()?.to_path_buf()))
}
pub(super) fn verified_change_workspace(
    git: &crate::git::GitSession,
    source_path: &std::path::Path,
    change: &sdable_core::authority::ChangeRecord,
) -> Result<crate::git::VerifiedWorkspace, ErrorInput> {
    change_workspace_for(
        git,
        source_path,
        change,
        crate::git::WorkspaceUse::SettledMaterial,
    )
}

pub(super) fn verified_change_execution_workspace(
    git: &crate::git::GitSession,
    source_path: &std::path::Path,
    change: &sdable_core::authority::ChangeRecord,
) -> Result<crate::git::VerifiedWorkspace, ErrorInput> {
    let workspace = change_workspace_for(git, source_path, change, crate::git::WorkspaceUse::Working)?;
    git.check_workspace_files(&workspace.path).map_err(ErrorInput::source)?;
    git.remember_execution_workspace(source_path, &workspace)
        .map_err(ErrorInput::source)?;
    Ok(workspace)
}

pub(super) fn verified_definition_projection_workspace(
    git: &crate::git::GitSession,
    source_path: &std::path::Path,
    change: &sdable_core::authority::ChangeRecord,
) -> Result<crate::git::VerifiedWorkspace, ErrorInput> {
    change_workspace_for(git, source_path, change, crate::git::WorkspaceUse::DefinitionProjection)
}

pub(super) async fn verified_change_execution_workspace_async(
    git: Arc<crate::git::Git>,
    source: PathBuf,
    change: sdable_core::authority::ChangeRecord,
) -> Result<crate::git::VerifiedWorkspace, ErrorInput> {
    git.execute("Execution Workspace verification", move |git| {
        verified_change_execution_workspace(git, &source, &change)
    })
    .await
}

pub(super) fn change_execution_directory(
    git: &crate::git::GitSession,
    source: &std::path::Path,
    change: &sdable_core::authority::ChangeRecord,
) -> Result<PathBuf, ErrorInput> {
    if change.workspace.state == sdable_core::authority::WorkspaceState::Active {
        let workspace = change
            .workspace
            .id
            .as_ref()
            .ok_or_else(|| ErrorInput::message("Change has no Workspace identity"))?;
        git.execution_workspace_directory(source, workspace.as_str())
            .map_err(ErrorInput::source)
    } else {
        Ok(source.to_path_buf())
    }
}

pub(crate) fn schedule_project_execution_workspaces(state: &RegistryState, project: &ProjectId) {
    use crate::control_plane::task_supervisor::{TaskLifetime, report, supervisor};
    let scope = sdable_core::error::ErrorScope::named("projectExecutionWorkspaceRestore");
    let app = state.app_handle.clone();
    let work_app = app.clone();
    let project = project.clone();
    let result = supervisor(&app).and_then(|owner| {
        owner.submit_reported("projectExecutionWorkspaceRestore", TaskLifetime::Work, async move {
            control_plane::blocking::run("Restore Project Agent workspaces", move || {
                let state = work_app.state::<RegistryState>();
                let source = registered_project_source(&state, &project)?;
                let mut after = String::new();
                loop {
                    let page = state.change.authority.read_owned(&project, |repository| {
                        repository.running_change_ids_page(&project, &after, 32)?
                            .into_iter().map(|id| repository.change(&project, &id).map_err(ErrorInput::from))
                            .collect::<Result<Vec<_>, _>>()
                    })?;
                    if page.is_empty() {
                        return Ok(());
                    }
                    for change in page {
                        after = change.id.as_str().to_owned();
                        if change.workspace.state == sdable_core::authority::WorkspaceState::Active {
                            let _ = state.git.execute_sync(|git| change_execution_directory(git, &source, &change));
                        }
                    }
                }
            }).await.map_err(|error| scope.capture(error))
        })
    });
    if let Err(error) = result {
        if !crate::response::NotAdmitted::in_input(&ErrorInput::from(error.clone())).is_some() {
            report(&app, error);
        }
    }
}

pub(super) fn session_execution_workspace(
    state: &RegistryState,
    session: &sdable_core::session::AgentSession,
) -> Result<PathBuf, ErrorInput> {
    if let Some((_, workspace)) = session.provider_binding() {
        return Ok(PathBuf::from(workspace));
    }
    scoped_execution_workspace(state, &session.project_id, session.change_id())
}

pub(super) fn scoped_execution_workspace(
    state: &RegistryState,
    project: &ProjectId,
    change: Option<&sdable_core::authority::ChangeId>,
) -> Result<PathBuf, ErrorInput> {
    let source = registered_project_source(state, project)?;
    let Some(change_id) = change else {
        return Ok(source);
    };
    super::workspace_recovery::require_registered(state, project, change_id)?;
    let change = state.change.authority.read_owned(project, |authority| {
        authority
            .change(project, change_id)
            .map_err(ErrorInput::from)
    })?;
    state
        .git
        .execute_sync(|git| change_execution_directory(git, &source, &change))
}

pub(super) fn change_workspace_for(
    git: &crate::git::GitSession,
    source_path: &std::path::Path,
    change: &sdable_core::authority::ChangeRecord,
    usage: crate::git::WorkspaceUse,
) -> Result<crate::git::VerifiedWorkspace, ErrorInput> {
    let workspace_id = change
        .workspace
        .id
        .as_ref()
        .ok_or_else(|| "Change has no Workspace identity")?;
    git.verify_workspace_for(source_path, workspace_id.as_str(), usage)
        .map_err(ErrorInput::source)
}

pub(super) fn ensure_workspace_at_commit(
    git: &crate::git::GitSession,
    source_path: &std::path::Path,
    workspace_id: &str,
    execution_commit: &str,
    unborn_ref: Option<&str>,
) -> Result<crate::git::VerifiedWorkspace, ErrorInput> {
    git.ensure_workspace_at_commit(source_path, workspace_id, execution_commit, unborn_ref)
        .map_err(ErrorInput::source)
}
pub(super) fn verified_attempt_workspace(
    state: &RegistryState,
    project_id: &ProjectId,
    attempt: &sdable_core::authority::AttemptRecord,
) -> Result<crate::git::VerifiedWorkspace, ErrorInput> {
    let (source, change) = attempt_workspace_material(state, project_id, attempt)?;
    state
        .git
        .execute_sync(|git| verified_change_execution_workspace(git, &source, &change))
}

pub(super) async fn verified_attempt_workspace_async(
    state: &RegistryState,
    project_id: &ProjectId,
    attempt: &sdable_core::authority::AttemptRecord,
) -> Result<crate::git::VerifiedWorkspace, ErrorInput> {
    let fact_app = state.app_handle.clone();
    let fact_project = project_id.clone();
    let fact_attempt = attempt.clone();
    let (source, change) = control_plane::blocking::run("Attempt workspace material", move || {
        attempt_workspace_material(
            &fact_app.state::<RegistryState>(),
            &fact_project,
            &fact_attempt,
        )
    })
    .await?;
    verified_change_execution_workspace_async(state.git.clone(), source, change).await
}

fn attempt_workspace_material(
    state: &RegistryState,
    project_id: &ProjectId,
    attempt: &sdable_core::authority::AttemptRecord,
) -> Result<(PathBuf, sdable_core::authority::ChangeRecord), ErrorInput> {
    super::workspace_recovery::require_registered(state, project_id, &attempt.change_id)?;
    let source = registered_project_source(state, project_id)?;
    let change = state
        .change
        .authority
        .read_owned(project_id, |authority| {
            authority
                .change(project_id, &attempt.change_id)
                .map_err(ErrorInput::from)
        })
        .map_err(ErrorInput::from)?;
    if attempt.workspace_id.as_ref() != change.workspace.id.as_ref() {
        return Err("Attempt is not bound to the Change Workspace".into());
    }
    Ok((source, change))
}

pub(super) fn registered_project_source(
    state: &RegistryState,
    project_id: &ProjectId,
) -> Result<PathBuf, ErrorInput> {
    (state
        .registry
        .lock()?
        .projects()
        .iter()
        .find(|project| &project.id == project_id)
        .map(|project| project.source_path.clone())
        .ok_or_else(|| "project is not registered".to_string()))
    .map_err(ErrorInput::message)
}
pub(super) fn begin_node_runtime_operation(state: &RegistryState) -> Result<u64, ErrorInput> {
    let mut revision = state
        .node_runtime_operation_revision
        .lock()
        .map_err(|_| "Node runtime action execution lock poisoned")?;
    *revision = revision.saturating_add(1);
    Ok(*revision)
}

#[cfg(test)]
mod tests;
