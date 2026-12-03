use super::*;
use sdable_core::error::ErrorInput;

#[tauri::command(root = "crate")]
pub async fn get_rework_review_basis(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
) -> Result<sdable_core::authority::ReworkReviewBasis, crate::response::CommandError> {
    crate::command_error_scope!("get_rework_review_basis", async {
        crate::control_plane::blocking::run("Rework review basis", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let change = sdable_core::authority::ChangeId::from(change_id);
            state.change.authority.read_owned(&project, |authority| {
                authority.rework_review_basis(&project, &change)
            })
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub async fn get_chat_ready_basis(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
) -> Result<Option<sdable_core::authority::ChatReadyBasis>, crate::response::CommandError> {
    crate::command_error_scope!("get_chat_ready_basis", async {
        crate::control_plane::blocking::run("Chat Ready basis", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let change = sdable_core::authority::ChangeId::from(change_id);
            state.change.authority.read_owned(&project, |authority| {
                authority.chat_ready_basis(&project, &change)
            })
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn get_change_review(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
) -> Result<Option<sdable_core::authority::review::ReviewDraft>, crate::response::CommandError> {
    crate::command_error_scope!("get_change_review", async {
        crate::control_plane::blocking::run("get_change_review", move || {
            let state = app.state::<RegistryState>();
            state
                .change
                .authority
                .read_owned(&ProjectId::from(project_id.clone()), |repository| {
                    repository
                        .review_draft(
                            &ProjectId::from(project_id),
                            &sdable_core::authority::ChangeId::from(change_id),
                        )
                        .map_err(ErrorInput::from)
                })
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn save_change_review(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    candidate_basis: String,
    expected_draft_version: u64,
    comments: sdable_core::authority::review::ReviewComments,
    command_id: String,
) -> Result<sdable_core::authority::review::ReviewDraft, crate::response::CommandError> {
    crate::command_error_scope!("save_change_review", async {
        crate::control_plane::blocking::run("save_change_review", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let id = sdable_core::authority::ChangeId::from(change_id);
            let _execution_start = begin_project_execution_start(&state, &project)?;
            let draft = state.change.authority.write_owned(&project, |authority| {
                let mut next = authority
                    .begin_change(
                        &project,
                        &id,
                        &[sdable_core::authority::CommandId::from(command_id.clone())],
                        &[],
                    )
                    .map_err(ErrorInput::from)?;
                let draft = next.save_review_draft(
                    &project,
                    &id,
                    &candidate_basis,
                    expected_draft_version,
                    comments,
                    sdable_core::authority::CommandId::from(command_id),
                )?;
                next.commit().map_err(ErrorInput::from)?;
                Ok::<_, ErrorInput>(draft)
            })?;
            emit_change_resource_projection_invalidation(&state, &project, &id);
            state.publish_change_summaries(&project, std::slice::from_ref(&id));
            Ok(draft)
        })
        .await
    })
}
