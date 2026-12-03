use super::*;
use std::path::Path;

pub(super) fn material_generation(
    git: &crate::git::GitSession,
    database: &Path,
    project: &ProjectId,
    plan: &str,
) -> Result<bool, ErrorInput> {
    let mut repo = DefinitionPlanRepository::open(database, project).map_err(ErrorInput::source)?;
    let Some(generation) = repo.material_generation(plan).map_err(ErrorInput::source)? else {
        return Ok(true);
    };
    let cleanup = generation
        .cleanup_request
        .clone()
        .unwrap_or_else(|| format!("definition-material-cleanup:{}", generation.generation));
    repo.close_material_generation(plan, &generation.generation, &cleanup)
        .map_err(ErrorInput::source)?;
    if super::super::definition_materials::temporary::cancellation::signal(
        database,
        plan,
        &generation.generation,
    )? {
        return Ok(false);
    }
    let context = super::super::definition_materials::temporary::MaterialContext {
        on_started: None,
        project_id: project,
        change_id: None,
        database_path: database,
        owner: plan,
        request_id: &generation.request_id,
    };
    super::super::definition_materials::temporary::recover_material(
        git,
        &generation.basis.source,
        &context,
    )?;
    Ok(true)
}

#[cfg(test)]
mod tests;
