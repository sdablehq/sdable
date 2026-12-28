use super::*;
use sdable_core::error::ErrorScope;
use std::path::Path;

const REGISTRATION_SCOPE: ErrorScope = ErrorScope::named("register_project");
pub(crate) mod removal;

const REMOVAL_SCOPE: ErrorScope = ErrorScope::named("unregister_project");

#[tauri::command(root = "crate")]
pub async fn register_project(
    app: tauri::AppHandle,
    source_path: String,
    consent_confirmed: bool,
) -> Result<ProjectView, crate::response::CommandError> {
    crate::command_error_scope!("register_project", async {
        let registration_app = app.clone();
        let project = crate::control_plane::blocking::run("Project registration", move || {
            let state = registration_app.state::<RegistryState>();
            register_project_inner(&state, source_path, consent_confirmed)
        })
        .await?;
        crate::startup_preparation::StartupPreparation::start_project(
            app.clone(),
            project.clone(),
            false,
        )?;
        Ok(ProjectView::from(&project))
    })
}

fn register_project_inner(
    state: &RegistryState,
    source_path: String,
    consent_confirmed: bool,
) -> Result<Project, sdable_core::error::ErrorInput> {
    state.git.execute_sync(|git| {
        register_source(
            git,
            &state.registry,
            &state.project_removals,
            &state.management_root,
            Path::new(&source_path),
            consent_confirmed,
        )
        .map_err(ErrorInput::from)
    })
}

fn register_source(
    git: &crate::git::GitSession,
    registry_owner: &crate::config_store::ConfigurationStore<ProjectRegistry>,
    removals: &Mutex<sdable_core::project_storage::ProjectRemovalStore>,
    management_root: &Path,
    source_path: &Path,
    consent_confirmed: bool,
) -> Result<Project, crate::response::AppError> {
    let registry = registry_owner
        .lock()
        .map_err(|_| REGISTRATION_SCOPE.message("Project registry lock poisoned"))?;
    let source = source_path.to_path_buf().canonicalize().map_err(|error| {
        REGISTRATION_SCOPE.capture(
            sdable_core::RegistryError::SourceMissing(source_path.to_path_buf()).with_cause(error),
        )
    })?;
    let existing = registry
        .projects()
        .iter()
        .find(|project| project.source_path == source)
        .cloned();
    let id = existing
        .as_ref()
        .map(|project| project.id.clone())
        .unwrap_or_else(|| sdable_core::project_id(&source));
    if removals
        .lock()
        .map_err(|_| REGISTRATION_SCOPE.message("Project removal lock poisoned"))?
        .pending(&id)
        .map_err(|error| REGISTRATION_SCOPE.source(error))?
        .is_some()
    {
        return Err(REGISTRATION_SCOPE
            .message("Project removal is pending; resume the original removal first"));
    }
    if let Some(existing) = existing {
        return Ok(existing);
    }
    drop(registry);
    let project =
        prepare_registration_resources(git, &source, management_root, consent_confirmed, true)
            .map_err(|error| REGISTRATION_SCOPE.capture(error))?;
    let mut registry = registry_owner
        .lock()
        .map_err(|_| REGISTRATION_SCOPE.message("Project registry lock poisoned"))?;
    if let Some(existing) = registry
        .projects()
        .iter()
        .find(|entry| entry.source_path == source)
    {
        return Ok(existing.clone());
    }
    if removals
        .lock()
        .map_err(|_| REGISTRATION_SCOPE.message("Project removal lock poisoned"))?
        .pending(&id)
        .map_err(|error| REGISTRATION_SCOPE.source(error))?
        .is_some()
    {
        return Err(REGISTRATION_SCOPE.message("Project removal began during registration"));
    }
    crate::project_data::prepare_new(&project)?;
    let mut next = registry.clone();
    next.register(project.clone())
        .map_err(|error| REGISTRATION_SCOPE.capture(error))?;
    registry
        .commit(next)
        .map_err(|error| REGISTRATION_SCOPE.capture(error))?;
    Ok(project)
}

#[tauri::command(root = "crate")]
pub async fn unregister_project(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<ProjectView, crate::response::CommandError> {
    crate::command_error_scope!("unregister_project", crate::response::AppError, async {
        unregister_project_inner(app, project_id).await
    })
}

async fn unregister_project_inner(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<ProjectView, crate::response::AppError> {
    let state = app.state::<RegistryState>();
    let id = ProjectId::from(project_id.clone());
    let project = {
        let registry = state
            .registry
            .lock()
            .map_err(|_| REMOVAL_SCOPE.message("Project registry lock poisoned"))?;
        registry
            .projects()
            .iter()
            .find(|project| project.id == id)
            .cloned()
            .ok_or_else(|| REMOVAL_SCOPE.message("Project is not registered"))?
    };
    project
        .validate_management_root(&state.management_root)
        .map_err(|error| REMOVAL_SCOPE.capture(error))?;
    sdable_core::validate_project_control_removal(&project.source_path, &project.id)
        .map_err(|error| REMOVAL_SCOPE.capture(error))?;
    let new_removal = state
        .project_removals
        .lock()
        .map_err(|_| REMOVAL_SCOPE.message("Project removal lock poisoned"))?
        .pending(&id)
        .map_err(|error| REMOVAL_SCOPE.source(error))?
        .is_none();
    if new_removal {
        state
            .change
            .behavior
            .ensure_removable(&id)
            .map_err(|error| REMOVAL_SCOPE.capture(error))?;
        let git = state.git.clone();
        let checked_project = project.clone();
        crate::control_plane::blocking::run("Project removal Git admission", move || {
            git.require_project_receipts_settled(&checked_project)
        })
        .await
        .map_err(|error| REMOVAL_SCOPE.capture(error))?;
    }
    let (_stop_guard, receipt) = state
        .exit_coordinator
        .admit(|| {
            let guard = begin_project_execution_stop(&state, &id)?;
            let receipt = {
                let mut removals = state
                    .project_removals
                    .lock()
                    .map_err(|_| REMOVAL_SCOPE.message("Project removal lock poisoned"))?;
                if let Some(pending) = removals
                    .pending(&id)
                    .map_err(|error| REMOVAL_SCOPE.source(error))?
                {
                    pending
                } else {
                    let request_id = format!(
                        "remove:{}:{}:{}",
                        id.as_str(),
                        std::process::id(),
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_err(|error| REMOVAL_SCOPE.source(error))?
                            .as_nanos()
                    );
                    removals
                        .begin(&project, &request_id)
                        .map_err(|error| REMOVAL_SCOPE.source(error))?
                }
            };
            crate::startup_preparation::StartupPreparation::begin_explicit_removal(
                &app, &project, &receipt,
            )?;
            Ok((guard, receipt))
        })
        .map_err(|error| REMOVAL_SCOPE.capture(error))?;
    let result = crate::response::unwind::future(
        "projectRemoval",
        std::panic::AssertUnwindSafe(removal::resume_under_fence(
            &app,
            &state,
            Some(&project),
            &receipt,
        )),
    )
    .await
    .and_then(std::convert::identity);
    crate::startup_preparation::StartupPreparation::finish_explicit_removal(
        &app,
        &id,
        &receipt.request_id,
        result,
    )?;
    Ok(ProjectView::from(&project))
}

pub(crate) fn prepare_registration_resources(
    git: &crate::git::GitSession,
    selected_path: &Path,
    management_root: &Path,
    consent_confirmed: bool,
    initialize_missing_git: bool,
) -> Result<Project, sdable_core::RegistryError> {
    use sdable_core::{ProjectRegistry, RegistryError};
    if !consent_confirmed {
        return Err(RegistryError::ConsentRequired);
    }

    let source_path = selected_path.canonicalize().map_err(|error| {
        RegistryError::SourceMissing(selected_path.to_path_buf()).with_cause(error)
    })?;
    if !source_path.is_dir() {
        return Err(RegistryError::SourceNotDirectory(source_path));
    }

    let id = sdable_core::project_id(&source_path);

    let existing_sdable_path = sdable_core::inspect_project_control(&source_path, &id)?;
    let candidate = ProjectRegistry::prepare_registration(
        source_path.clone(),
        management_root,
        sdable_core::GitStatus::Existing,
    );
    git.discover_registration_project(&candidate)
        .map_err(|error| {
            RegistryError::Persistence("Git receipt discovery failed".into()).with_cause(error)
        })?;
    let git_status = git
        .with_business_scope(id.clone(), None)
        .initialize_for_registration(&source_path, initialize_missing_git)
        .map_err(|error| RegistryError::from_cause(RegistryError::GitInitFailed, error))?;

    let _sdable_path = match existing_sdable_path {
        Some(path) => path,
        None => sdable_core::ensure_project_control(&source_path, &id)?,
    };

    std::fs::create_dir_all(&candidate.management_path)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;

    Ok(ProjectRegistry::prepare_registration(
        source_path,
        management_root,
        git_status,
    ))
}

pub(crate) fn rebind_project_source(
    git: &crate::git::GitSession,
    registry: &mut ProjectRegistry,
    id: &ProjectId,
    selected: &Path,
) -> Result<Project, sdable_core::RegistryError> {
    use sdable_core::RegistryError;
    let source = selected
        .canonicalize()
        .map_err(|error| RegistryError::SourceMissing(selected.to_path_buf()).with_cause(error))?;
    if !source.is_dir() {
        return Err(RegistryError::SourceNotDirectory(source));
    }
    let manifest = sdable_core::load_sdable_manifest(&source)?;
    let mut next = registry.clone();
    let project = next.rebind_project(id, source.clone(), &manifest)?;
    sdable_core::inspect_project_control(&source, id)?.ok_or_else(|| {
        RegistryError::ProjectControlConflict(sdable_core::project_sdable_path(&source))
    })?;
    git.discover_project(&project).map_err(|error| {
        RegistryError::Persistence("Git receipt discovery failed".into()).with_cause(error)
    })?;
    git.with_business_scope(id.clone(), None)
        .initialize(&source, false)
        .map_err(|error| RegistryError::from_cause(RegistryError::GitInitFailed, error))?;
    *registry = next;
    Ok(project)
}

#[cfg(test)]
pub(crate) mod tests;
