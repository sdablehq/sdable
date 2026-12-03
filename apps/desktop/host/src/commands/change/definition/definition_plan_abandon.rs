use super::*;
use crate::control_plane::session_realtime::publish_project_plan_view;
use sdable_core::error::ErrorInput;
use sdable_core::session::SessionId;

#[tauri::command(async, root = "crate")]
pub async fn abandon_definition_plan(
    state: State<'_, RegistryState>,
    project_id: String,
    plan_id: String,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("abandon_definition_plan", async {
        crate::control_plane::blocking::run("abandon_definition_plan", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let repository = super::project_plan_confirmation::repository(&state, &project)?;
            repository
                .abandon_project_plan(&plan_id, |linked| {
                    publish_project_plan_view(
                        &state,
                        &project,
                        &SessionId::from(linked.to_owned()),
                        &plan_id,
                        None,
                    );
                })
                .map_err(ErrorInput::source)?;
            Ok(serde_json::json!({"kind":"abandoned","planId":plan_id}))
        })
        .await
    })
}
