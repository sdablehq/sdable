use super::*;
use sdable_core::{
    error::ErrorInput,
    openspec::{OpenSpecCatalog, OpenSpecSpecDirectory, SemanticDocument},
};
use std::path::Path;
pub(crate) mod project_registration;
pub(crate) mod project_vision;

#[tauri::command(root = "crate")]
pub async fn inspect_project_openspec(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<OpenSpecSpecDirectory, crate::response::CommandError> {
    crate::command_error_scope!("inspect_project_semantics", async {
        let project_id = ProjectId::from(project_id);
        let source = {
            let state = app.state::<RegistryState>();
            registered_project_source(&state, &project_id)?
        };
        crate::control_plane::blocking::run("Read Project OpenSpec directory", move || {
            OpenSpecCatalog::directory(&source).map_err(ErrorInput::source)
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub async fn read_project_openspec_document(
    app: tauri::AppHandle,
    project_id: String,
    key: String,
) -> Result<SemanticDocument, crate::response::CommandError> {
    crate::command_error_scope!("inspect_project_semantics", async {
        let project_id = ProjectId::from(project_id);
        let (source, resource_dir) = {
            let state = app.state::<RegistryState>();
            (
                registered_project_source(&state, &project_id)?,
                state.resource_dir.clone(),
            )
        };
        let node = selected_node_command(&app.state::<RegistryState>())?;
        crate::control_plane::blocking::run("Read Project OpenSpec document", move || {
            OpenSpecCatalog::read_document(
                crate::control_plane::process::command_executor().as_ref(),
                &source,
                &key,
                &resource_dir,
                node.as_deref(),
            )
            .map_err(ErrorInput::source)
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub async fn list_project_principles(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<Vec<PrincipleRecord>, crate::response::CommandError> {
    crate::command_error_scope!("inspect_project_semantics", async {
        crate::control_plane::blocking::run("Read Project Principles", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            Ok(state
                .change
                .behavior
                .snapshot(&project)?
                .applicable_to(&project))
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub fn create_principle(
    state: State<'_, RegistryState>,
    project_id: String,
    scope: String,
    application: PrincipleApplication,
    title: String,
    content: String,
) -> Result<PrincipleRecord, crate::response::CommandError> {
    crate::command_error_scope!("create_principle", {
        let project_id = ProjectId::from(project_id);
        ensure_registered_project(&state, &project_id)?;
        state
            .change
            .behavior
            .create_principle(&project_id, &scope, application, title, content)
    })
}

#[tauri::command(root = "crate")]
pub fn update_principle(
    state: State<'_, RegistryState>,
    project_id: String,
    key: String,
    expected_revision: u64,
    scope: String,
    application: PrincipleApplication,
    title: String,
    content: String,
) -> Result<PrincipleRecord, crate::response::CommandError> {
    crate::command_error_scope!("update_principle", {
        let project_id = ProjectId::from(project_id);
        ensure_registered_project(&state, &project_id)?;
        state.change.behavior.update_principle(
            &project_id,
            &key,
            expected_revision,
            &scope,
            application,
            title,
            content,
        )
    })
}

#[tauri::command(root = "crate")]
pub fn delete_principle(
    state: State<'_, RegistryState>,
    project_id: String,
    key: String,
    expected_revision: u64,
) -> Result<PrincipleRecord, crate::response::CommandError> {
    crate::command_error_scope!("delete_principle", {
        let project_id = ProjectId::from(project_id);
        ensure_registered_project(&state, &project_id)?;
        state
            .change
            .behavior
            .delete_principle(&project_id, &key, expected_revision)
    })
}

#[tauri::command(root = "crate")]
pub async fn initialize_project_openspec(
    state: State<'_, RegistryState>,
    project_id: String,
    output_locale: sdable_core::session_context::OutputLocale,
    schema: String,
) -> Result<sdable_core::openspec::OpenSpecInitResult, crate::response::CommandError> {
    crate::command_error_scope!("initialize_project_openspec", async {
        let project_id = ProjectId::from(project_id);
        let source_path = {
            let registry = state.registry.lock()?;
            registry
                .projects()
                .iter()
                .find(|project| project.id == project_id)
                .ok_or_else(|| "project is not registered")?
                .source_path
                .clone()
        };
        let node_command = selected_node_command(&state)?;
        let resource_dir = state.resource_dir.clone();
        let language = match output_locale {
            sdable_core::session_context::OutputLocale::ZhCn => Some("Chinese"),
            sdable_core::session_context::OutputLocale::EnUs => None,
        };
        crate::control_plane::blocking::run("OpenSpec initialization", move || {
            sdable_core::openspec::resolve_schema(
                crate::control_plane::process::command_executor().as_ref(),
                &source_path,
                &resource_dir,
                node_command.as_deref(),
                &schema,
            )
            .map_err(ErrorInput::source)?;
            let result = sdable_core::openspec::init_project(
                crate::control_plane::process::command_executor().as_ref(),
                &source_path,
                &resource_dir,
                node_command.as_deref(),
                language,
            )
            .map_err(ErrorInput::source)?;
            sdable_core::openspec::select_project_schema(
                crate::control_plane::process::command_executor().as_ref(),
                &source_path,
                &resource_dir,
                node_command.as_deref(),
                &schema,
            )
            .map_err(ErrorInput::source)?;
            Ok(result)
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub async fn configure_project_openspec_schema(
    state: State<'_, RegistryState>,
    project_id: String,
    schema: String,
) -> Result<sdable_core::openspec::ProjectGovernanceSelection, crate::response::CommandError> {
    crate::command_error_scope!("configure_project_openspec_schema", async {
        let project_id = ProjectId::from(project_id);
        let source_path = {
            let registry = state.registry.lock()?;
            registry
                .projects()
                .iter()
                .find(|project| project.id == project_id)
                .ok_or_else(|| "project is not registered")?
                .source_path
                .clone()
        };
        let previous = sdable_core::openspec::governance_selection(&source_path)
            .map_err(ErrorInput::source)?
            .schema;
        let node = selected_node_command(&state)?;
        let resource_dir = state.resource_dir.clone();
        let database = state
            .project_data
            .lock()
            .map_err(|_| "Project data lock poisoned")?
            .get(&project_id)
            .filter(|project| project.is_active())
            .map(|project| project.paths.database.clone());
        let project = project_id.clone();
        let selection =
            crate::control_plane::blocking::run("Configure Project OpenSpec schema", move || {
                let select = || {
                    sdable_core::openspec::select_project_schema(
                        crate::control_plane::process::command_executor().as_ref(),
                        &source_path,
                        &resource_dir,
                        node.as_deref(),
                        &schema,
                    )
                    .map(sdable_core::openspec::ProjectGovernanceSelection::from)
                    .map_err(ErrorInput::source)
                };
                match database {
                    Some(database) => {
                        sdable_core::session::DefinitionPlanRepository::open(&database, &project)
                            .map_err(ErrorInput::source)?
                            .order_project_workflow_selection(select)
                            .map_err(ErrorInput::source)
                    }
                    None => select(),
                }
            })
            .await?;
        if previous != selection.schema {
            notify_project_plan_workflow_changed(&state, &project_id);
        }
        Ok(selection)
    })
}

fn notify_project_plan_workflow_changed(state: &RegistryState, project: &ProjectId) {
    let result = (|| -> Result<(), ErrorInput> {
        let database = super::definition_instructions::project_database_path(state, project)?;
        let repository = sdable_core::session::DefinitionPlanRepository::open(&database, project)
            .map_err(ErrorInput::source)?;
        for session in repository
            .project_plan_linked_sessions()
            .map_err(ErrorInput::source)?
        {
            crate::control_plane::session_realtime::publish_project_plan_workflow_changed(
                state,
                project,
                &sdable_core::session::SessionId::from(session),
            );
        }
        Ok(())
    })();
    if let Err(error) = result {
        let mut failure =
            sdable_core::error::ErrorScope::named("projectGovernanceNotification").capture(error);
        crate::runtime_log::host_diagnostics::record(&mut failure);
    }
}

#[tauri::command(root = "crate")]
pub async fn read_project_openspec_governance(
    state: State<'_, RegistryState>,
    project_id: String,
) -> Result<sdable_core::openspec::ProjectGovernanceSelection, crate::response::CommandError> {
    crate::command_error_scope!("read_project_openspec_governance", async {
        let project_id = ProjectId::from(project_id);
        let source_path = {
            let registry = state.registry.lock()?;
            registry
                .projects()
                .iter()
                .find(|project| project.id == project_id)
                .ok_or_else(|| "project is not registered")?
                .source_path
                .clone()
        };
        crate::control_plane::blocking::run("Read Project OpenSpec governance", move || {
            sdable_core::openspec::governance_selection(&source_path).map_err(ErrorInput::source)
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub async fn uninstall_project_openspec(
    state: State<'_, RegistryState>,
    project_id: String,
    confirmation: bool,
) -> Result<sdable_core::openspec::OpenSpecUninstallResult, crate::response::CommandError> {
    crate::command_error_scope!("uninstall_project_openspec", async {
        if !confirmation {
            return Err("explicit OpenSpec removal confirmation is required".into());
        }
        let project_id = ProjectId::from(project_id);
        let source_path = {
            let registry = state.registry.lock()?;
            registry
                .projects()
                .iter()
                .find(|project| project.id == project_id)
                .ok_or_else(|| "project is not registered")?
                .source_path
                .clone()
        };
        crate::control_plane::blocking::run("OpenSpec removal", move || {
            sdable_core::openspec::uninstall_project(&source_path).map_err(ErrorInput::source)
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub fn inspect_project_intake(
    state: State<'_, RegistryState>,
    source_path: String,
) -> Result<sdable_core::ProjectIntakePlan, crate::response::CommandError> {
    crate::command_error_scope!("inspect_project_intake", crate::response::AppError, {
        let registry = state.registry.lock().map_err(|_| {
            sdable_core::error::ErrorScope::named("projectRegistryAccess")
                .message("registry lock poisoned")
        })?;
        sdable_core::inspect_project_intake_source(&registry, PathBuf::from(source_path).as_path())
            .map_err(sdable_core::error::ScopedError::from)
    })
}

#[tauri::command(root = "crate")]
pub async fn rebind_project(
    app: tauri::AppHandle,
    project_id: String,
    source_path: String,
    consent_confirmed: bool,
) -> Result<ProjectView, crate::response::CommandError> {
    crate::command_error_scope!("rebind_project", async {
        crate::control_plane::blocking::run("Project source rebind", move || {
            let state = app.state::<RegistryState>();
            let preparation = app.state::<crate::startup_preparation::StartupPreparation>();
            state.git.execute_sync(|git| {
                rebind_project_inner(
                    git,
                    &state.registry,
                    &preparation,
                    &state.execution_registry,
                    project_id,
                    source_path,
                    consent_confirmed,
                    |work| state.exit_coordinator.admit(work),
                    |id| {
                        Ok(state
                            .project_data
                            .lock()
                            .map_err(|_| "Project data lock poisoned")?
                            .contains_key(id)
                            || state.sessions.has_project_turns(id))
                    },
                )
                .map_err(ErrorInput::from)
            })
        })
        .await
    })
}

fn rebind_project_inner(
    git: &crate::git::GitSession,
    store: &crate::config_store::ConfigurationStore<ProjectRegistry>,
    preparation: &crate::startup_preparation::StartupPreparation,
    execution: &Arc<Mutex<ExecutionRegistry>>,
    project_id: String,
    source_path: String,
    consent_confirmed: bool,
    admit: impl FnOnce(
        &mut dyn FnMut() -> Result<super::command_support::ProjectExecutionStopGuard, ErrorInput>,
    ) -> Result<super::command_support::ProjectExecutionStopGuard, ErrorInput>,
    mut has_live_data: impl FnMut(&ProjectId) -> Result<bool, ErrorInput>,
) -> Result<ProjectView, crate::response::AppError> {
    if !consent_confirmed {
        return Err(sdable_core::error::ScopedError::from(
            sdable_core::RegistryError::ConsentRequired,
        ));
    }
    let project_id = ProjectId::from(project_id);
    let _preparation_guard = admit(&mut || {
        let guard = preparation.project_rebind_guard(execution, &project_id)?;
        if has_live_data(&project_id)? {
            return Err(
                "Project still has active data or turns; close its work before rebinding".into(),
            );
        }
        Ok(guard)
    })
    .map_err(|error| {
        sdable_core::error::ErrorScope::named("projectRecoveryConflict").capture(error)
    })?;
    let registry = store.lock().map_err(|_| {
        sdable_core::error::ErrorScope::named("projectRegistryAccess")
            .message("registry lock poisoned")
    })?;
    let mut next = registry.clone();
    let old_source = next
        .projects()
        .iter()
        .find(|project| project.id == project_id)
        .ok_or_else(|| {
            sdable_core::error::ScopedError::from(sdable_core::RegistryError::ProjectNotFound(
                project_id.clone(),
            ))
        })?
        .source_path
        .clone();
    let expected_revision = registry
        .revision()
        .map_err(|e| sdable_core::error::ErrorScope::named("projectRecoveryConflict").capture(e))?
        .clone();
    drop(registry);
    let project = project_registration::rebind_project_source(
        git,
        &mut next,
        &project_id,
        PathBuf::from(source_path).as_path(),
    )
    .map_err(sdable_core::error::ScopedError::from)?;
    let mut registry = store.lock().map_err(|_| {
        sdable_core::error::ErrorScope::named("projectRegistryAccess")
            .message("registry lock poisoned")
    })?;
    let current_source = registry
        .projects()
        .iter()
        .find(|candidate| candidate.id == project_id)
        .map(|candidate| candidate.source_path.clone())
        .ok_or_else(|| {
            sdable_core::error::ErrorScope::named("projectRecoveryConflict")
                .message("project was removed during recovery")
        })?;
    if current_source != old_source {
        return Err(
            sdable_core::error::ErrorScope::named("projectRecoveryConflict")
                .message("project source changed during recovery; retry from the current registry"),
        );
    }
    registry
        .require_revision(&expected_revision)
        .map_err(|e| sdable_core::error::ErrorScope::named("projectRecoveryConflict").capture(e))?;
    registry.commit(next).map_err(|e| {
        sdable_core::error::ErrorScope::named("projectRegistryPersistence").capture(e)
    })?;
    git.forget_workspace_display(&old_source);
    git.forget_workspace_display(Path::new(&project.source_path));
    Ok(ProjectView::from(&project))
}

#[tauri::command(root = "crate")]
pub async fn reveal_project(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("reveal_project", async {
        let state = app.state::<RegistryState>();
        let source_path = {
            let registry = state.registry.lock()?;
            let project_id = sdable_core::ProjectId::from(project_id);
            registry
                .projects()
                .iter()
                .find(|project| project.id == project_id)
                .ok_or_else(|| "project is not registered")?
                .source_path
                .clone()
        };
        if !source_path.is_dir() {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "project folder is unavailable: {}",
                source_path.display()
            )));
        }
        reveal_path(&source_path).await
    })
}

#[cfg(test)]
mod execution_stop_tests;

pub(super) async fn reveal_path(path: &std::path::Path) -> Result<(), ErrorInput> {
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = Command::new("explorer");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = Command::new("xdg-open");
    command.arg(path);
    crate::control_plane::process::output_with_timeout_async(
        command,
        std::time::Duration::from_secs(15),
        "reveal project folder",
    )
    .await?
    .status
    .success()
    .then_some(())
    .ok_or_else(|| "file manager could not open the project folder".into())
}

#[cfg(test)]
mod rebind_tests;
