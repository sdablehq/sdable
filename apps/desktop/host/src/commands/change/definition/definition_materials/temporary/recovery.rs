use super::*;
use sdable_core::session::DefinitionPlanRepository;

#[derive(Debug)]
struct MaterialInUse(ErrorInput);

impl std::fmt::Display for MaterialInUse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.0.as_error(), f)
    }
}
impl std::error::Error for MaterialInUse {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.0.as_error())
    }
}

pub(super) fn in_use(error: ErrorInput) -> ErrorInput {
    ErrorInput::source(MaterialInUse(error))
}

pub(crate) fn recover_project_materials(
    git: &GitSession,
    source: &Path,
    project_id: &sdable_core::ProjectId,
    database_path: &Path,
) -> Result<Vec<ErrorInput>, ErrorInput> {
    let repo =
        DefinitionPlanRepository::open(database_path, project_id).map_err(ErrorInput::source)?;
    let outstanding = repo
        .outstanding_material_generations()
        .map_err(ErrorInput::source)?;
    drop(repo);
    let mut retained = Vec::new();
    let result = (|| -> Result<(), ErrorInput> {
        for generation in outstanding {
            let context = MaterialContext {
                on_started: None,
                project_id,
                change_id: None,
                database_path,
                owner: &generation.owner,
                request_id: &generation.request_id,
            };
            match recover_material_expected(git, source, &context, Some(&generation.generation)) {
                Ok(()) => {}
                Err(error)
                    if error.find_source::<MaterialInUse>().is_some()
                        && !error.has_handling_failure() =>
                {
                    let repo = DefinitionPlanRepository::open(database_path, project_id).map_err(
                        |failure| with_cleanup(error.clone(), ErrorInput::source(failure)),
                    )?;
                    let current =
                        repo.material_generation(&generation.owner)
                            .map_err(|failure| {
                                with_cleanup(error.clone(), ErrorInput::source(failure))
                            })?;
                    if !current.is_some_and(|current| {
                        current.owner == generation.owner
                            && current.generation == generation.generation
                            && current.request_id == generation.request_id
                            && current.basis == generation.basis
                            && matches!(
                                current.phase,
                                sdable_core::session::DefinitionMaterialPhase::Closing
                                    | sdable_core::session::DefinitionMaterialPhase::CleanupProven
                            )
                    }) {
                        return Err(with_cleanup(
                            error,
                            failure(
                                "Occupied Definition material no longer has its original closed generation",
                            ),
                        ));
                    }
                    let mut diagnostic = ErrorScope::named("defineChangeFailed").capture(error);
                    diagnostic.context["projectId"] = serde_json::json!(project_id);
                    diagnostic.context["materialOwner"] = serde_json::json!(generation.owner);
                    diagnostic.context["materialGeneration"] =
                        serde_json::json!(generation.generation);
                    diagnostic.context["materialRequest"] =
                        serde_json::json!(generation.request_id);
                    retained.push(diagnostic.into());
                }
                Err(error) => return Err(error),
            }
        }
        Ok(())
    })();
    match result {
        Ok(()) => Ok(retained),
        Err(error) => Err(retained.into_iter().fold(error, with_cleanup)),
    }
}
