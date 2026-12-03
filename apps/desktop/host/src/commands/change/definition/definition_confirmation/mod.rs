use super::*;
use sdable_core::error::{ErrorInput, ErrorScope};
#[cfg(test)]
use sdable_core::session::SessionId;

mod save_owner;
pub(super) use save_owner::SaveOwner;
#[cfg(test)]
mod owned_tests;

fn registry_has_save_owner(
    registry: &crate::ExecutionRegistry,
    project: &sdable_core::ProjectId,
    command_id: &str,
) -> bool {
    registry
        .definition_save_owners
        .contains_key(&(project.clone(), command_id.to_owned()))
}

pub(super) fn save_owner_active(
    state: &RegistryState,
    project: &sdable_core::ProjectId,
    command_id: &str,
) -> bool {
    state
        .execution_registry
        .lock()
        .map(|registry| registry_has_save_owner(&registry, project, command_id))
        .unwrap_or(true)
}

#[tauri::command(root = "crate")]
pub fn get_definition_save_command(
    state: State<'_, RegistryState>,
    project_id: String,
    command_id: String,
    output_locale: sdable_core::session_context::OutputLocale,
) -> crate::response::AppResponse {
    let result: Result<_, ErrorInput> = (|| {
        let project = ProjectId::from(project_id);
        ensure_registered_project(&state, &project)?;
        let repository = super::project_plan_confirmation::repository(&state, &project)?;
        repository
            .project_plan_confirmation(&command_id)
            .map_err(ErrorInput::source)?
            .map(|command| {
                super::project_plan_confirmation::projection(
                    &state,
                    &project,
                    &command,
                    output_locale,
                )
            })
            .transpose()
    })();
    crate::response::AppResponse::from_scoped_result(
        ErrorScope::named("get_definition_save_command"),
        output_locale,
        result,
    )
}

#[tauri::command(root = "crate")]
pub async fn confirm_definition_review(
    app: tauri::AppHandle,
    project_id: String,
    plan_id: String,
    proposal_event_id: String,
    fingerprint: String,
    command_id: String,
    output_locale: sdable_core::session_context::OutputLocale,
) -> crate::response::AppResponse {
    let result = control_plane::blocking::run("Definition confirmation", move || {
        let state = app.state::<RegistryState>();
        let project = ProjectId::from(project_id);
        ensure_registered_project(&state, &project)?;
        super::project_plan_confirmation::confirm(
            &app,
            &state,
            &project,
            &plan_id,
            &proposal_event_id,
            &fingerprint,
            &command_id,
            output_locale,
        )
    })
    .await;
    crate::response::AppResponse::from_scoped_result(
        ErrorScope::named("confirm_definition_review"),
        output_locale,
        result,
    )
}

pub(super) fn original_material_locale(
    review: &sdable_core::session::DefinitionReviewBundle,
) -> Result<sdable_core::session_context::OutputLocale, ErrorInput> {
    match review.locale.as_str() {
        "zh-CN" => Ok(sdable_core::session_context::OutputLocale::ZhCn),
        "en-US" => Ok(sdable_core::session_context::OutputLocale::EnUs),
        _ => Err("Original Definition review locale is unsupported".into()),
    }
}
