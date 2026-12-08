use super::{ErrorInput, Path, ProjectPlanVersion, RegistryState, SchemaBinding};
use crate::commands::definition_materials::{self, temporary::MaterialContext};
use sdable_core::error::OperationRejection;
use sdable_core::git_material::UNBORN_HEAD;
use sdable_core::openspec::{
    OpenSpecRuntimeError, ProjectGovernanceMode, governance_selection, resolve_schema,
};

pub(super) fn recover_binding(
    state: &RegistryState,
    source: &Path,
    node: Option<&Path>,
    context: &MaterialContext<'_>,
    version: &ProjectPlanVersion,
    current: &SchemaBinding,
) -> Result<SchemaBinding, ErrorInput> {
    let Some(commit) = version
        .material_commit
        .as_deref()
        .filter(|commit| *commit != UNBORN_HEAD)
    else {
        return Err(unverifiable(
            current,
            "Its registered version has no fixed Git commit.",
            None,
        ));
    };
    state.git.execute_sync(|git| {
        definition_materials::temporary::with_material(
            git,
            source,
            context,
            commit,
            version.source_ref.as_deref().unwrap_or("HEAD"),
            |_git, workspace, executor| {
                let selection = governance_selection(workspace)
                    .map_err(|error| material_error(current, error))?;
                if selection.mode != ProjectGovernanceMode::External {
                    return Err(unverifiable(
                        current,
                        &format!(
                            "Its fixed Git material selects {}, but the original package binding is unavailable.",
                            selection.schema
                        ),
                        None,
                    ));
                }
                let historical = resolve_schema(
                    executor, workspace, &state.resource_dir, node, &selection.schema,
                )
                .map_err(|error| material_error(current, error))?;
                Ok(historical.workflow().binding().clone())
            },
        )
    })
}

fn material_error(current: &SchemaBinding, error: OpenSpecRuntimeError) -> ErrorInput {
    let detail = error.to_string();
    unverifiable(current, &detail, Some(error.into_definition_error()))
}

fn unverifiable(current: &SchemaBinding, detail: &str, source: Option<ErrorInput>) -> ErrorInput {
    let message = format!(
        "This Plan has no verifiable workflow identity. {detail} Read its original versions or create a new Plan under the current workflow {}.",
        current.schema
    );
    ErrorInput::source(OperationRejection {
        message: message.clone(),
        data: Some(serde_json::json!({
            "reason": "plan-schema-unverifiable",
            "planSchemaBinding": null,
            "currentSchemaBinding": current,
            "issues": [{"path": "planId", "message": message}],
        })),
        source: source.map(ErrorInput::into_error),
    })
}
