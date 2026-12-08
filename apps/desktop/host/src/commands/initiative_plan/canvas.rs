use super::*;
use sdable_core::initiative_plan::{InitiativeEditBasis, InitiativeMember};

#[tauri::command(async, root = "crate")]
pub async fn read_empty_initiatives(
    state: State<'_, RegistryState>,
    project_id: String,
) -> Result<Vec<sdable_core::initiative_plan::EmptyInitiativeSummary>, crate::response::CommandError>
{
    let app = state.app_handle.clone();
    crate::command_error_scope!("read_empty_initiatives", async {
        crate::control_plane::blocking::run("read_empty_initiatives", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            repository(&state, &project)?
                .empty_initiatives()
                .map_err(ErrorInput::source)
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn read_initiative_canvas(
    state: State<'_, RegistryState>,
    project_id: String,
    initiative_id: String,
) -> Result<sdable_core::initiative_plan::InitiativeMaterial, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("read_initiative_canvas", async {
        crate::control_plane::blocking::run("read_initiative_canvas", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            repository(&state, &project)?
                .read_initiative_material(&initiative_id)
                .map_err(ErrorInput::source)
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
#[allow(clippy::too_many_arguments)]
pub async fn update_initiative(
    state: State<'_, RegistryState>,
    project_id: String,
    request_id: String,
    initiative_id: String,
    title: String,
    description: String,
    members: Vec<InitiativeMember>,
    basis: InitiativeEditBasis,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("update_initiative", async {
        crate::control_plane::blocking::run("update_initiative", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let initiative = repository(&state, &project)?
                .update_initiative(InitiativeUpdate {
                    command_id: &request_id,
                    initiative_id: &initiative_id,
                    title: &title,
                    description: &description,
                    members: &members,
                    basis: Some(&basis),
                })
                .map_err(ErrorInput::source)?;
            let ids = basis
                .members
                .iter()
                .chain(&initiative.members)
                .map(|member| ChangeId::from(member.change_id.clone()))
                .collect::<std::collections::BTreeSet<_>>();
            state.publish_change_summaries(&project, &ids.into_iter().collect::<Vec<_>>());
            super::publish_review(&state, &project, &initiative_id);
            crate::commands::orchestration::wake_candidates(&state, &project);
            serde_json::to_value(initiative).map_err(ErrorInput::from)
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn check_initiative_canvas(
    state: State<'_, RegistryState>,
    project_id: String,
    initiative_id: String,
    members: Vec<InitiativeMember>,
    read_only: bool,
) -> Result<
    Option<sdable_core::initiative_plan::InitiativeCheckResult>,
    crate::response::CommandError,
> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("check_initiative_canvas", async {
        crate::control_plane::blocking::run("check_initiative_canvas", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            checks::candidate(&state, &project, &initiative_id, &members, read_only)
        })
        .await
    })
}
