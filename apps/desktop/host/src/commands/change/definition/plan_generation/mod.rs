use super::*;
use crate::control_plane::project_handle::ProjectLifecycle;
use sdable_core::error::{ErrorInput, ErrorScope};
use sdable_core::session::DefinitionPlanRepository;
mod recovery;
mod submission;
pub(super) use submission::{is_generating, observe_submission};

pub(super) fn recover_project(
    state: &RegistryState,
    project: &ProjectId,
    recovery: Option<&Arc<ProjectLifecycle>>,
) -> Result<(), ErrorInput> {
    let database = state.sessions.store_path_with_recovery(project, recovery)?;
    let repo = DefinitionPlanRepository::open(&database, project).map_err(ErrorInput::source)?;
    let git = state.git.maintenance_session();
    let mut failures = Vec::new();
    for generation in repo
        .outstanding_material_generations()
        .map_err(ErrorInput::source)?
    {
        match recovery::material_generation(&git, &database, project, &generation.owner) {
            Ok(true) => {}
            Ok(false) => {
                let mut error = ErrorScope::named("defineChangeFailed")
                    .message("Definition material is still in use");
                error.context["materialOwner"] = serde_json::json!(generation.owner);
                error.context["materialGeneration"] = serde_json::json!(generation.generation);
                failures.push(error.into());
            }
            Err(error) => failures.push(error),
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(ErrorInput::combined(
            "Project plan resources could not be released",
            failures,
        ))
    }
}

pub(crate) fn cancel_material(
    database: &std::path::Path,
    project: &ProjectId,
    plan: &str,
) -> Result<(), ErrorInput> {
    let mut repo = DefinitionPlanRepository::open(database, project).map_err(ErrorInput::source)?;
    if let Some(generation) = repo.material_generation(plan).map_err(ErrorInput::source)? {
        let cleanup = generation
            .cleanup_request
            .clone()
            .unwrap_or_else(|| format!("definition-material-cleanup:{}", generation.generation));
        repo.close_material_generation(plan, &generation.generation, &cleanup)
            .map_err(ErrorInput::source)?;
        super::definition_materials::temporary::cancellation::signal(
            database,
            plan,
            &generation.generation,
        )?;
    }
    Ok(())
}

pub(super) fn signal_project_materials(
    state: &RegistryState,
    project: &ProjectId,
    recovery: Option<&Arc<ProjectLifecycle>>,
) -> Result<(), ErrorInput> {
    let database = state.sessions.store_path_with_recovery(project, recovery)?;
    let repo = DefinitionPlanRepository::open(&database, project).map_err(ErrorInput::source)?;
    let mut failures = Vec::new();
    for generation in repo
        .outstanding_material_generations()
        .map_err(ErrorInput::source)?
    {
        if let Err(error) = cancel_material(&database, project, &generation.owner) {
            failures.push(error);
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(ErrorInput::combined(
            "Plan material cancellation failed",
            failures,
        ))
    }
}
