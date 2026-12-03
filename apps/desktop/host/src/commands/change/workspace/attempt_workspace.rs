use super::*;
use sdable_core::error::ErrorInput;

#[tauri::command(root = "crate")]
pub async fn reveal_attempt_worktree(
    app: tauri::AppHandle,
    project_id: String,
    attempt_id: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("reveal_attempt_worktree", async {
        let project_id = ProjectId::from(project_id);
        let attempt_id = sdable_core::authority::AttemptId::from(attempt_id);
        ensure_registered_project(&app.state::<RegistryState>(), &project_id)?;
        let read_project = project_id.clone();
        let read_attempt = attempt_id.clone();
        let read_app = app.clone();
        let attempt =
            crate::control_plane::blocking::run("Attempt workspace observation", move || {
                let state = read_app.state::<RegistryState>();
                state
                    .change
                    .authority
                    .read_owned(&read_project, |repository| {
                        repository
                            .attempt(&read_attempt)
                            .map_err(ErrorInput::from)?
                            .ok_or_else(|| ErrorInput::message("attempt is not registered"))
                    })
            })
            .await?;
        if attempt.project_id != project_id {
            return Err("attempt does not belong to this project".into());
        }
        let state = app.state::<RegistryState>();
        let workspace = super::workspace_resolution::verified_attempt_workspace_async(
            &state,
            &project_id,
            &attempt,
        )
        .await?;
        reveal_path(&workspace.path).await
    })
}
