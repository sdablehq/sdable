use super::*;
use sdable_core::error::ErrorInput;

#[tauri::command(root = "crate")]
pub async fn inspect_project_git(
    state: State<'_, RegistryState>,
    project_id: String,
) -> Result<Vec<String>, crate::response::CommandError> {
    crate::command_error_scope!("inspect_project_git", async {
        let project_id = ProjectId::from(project_id);
        let source = registered_project_source(&state, &project_id)?;
        let git = state.git.clone();
        git.execute("List Project Git refs", move |git| {
            git.branch_refs(&source).map_err(ErrorInput::source)
        })
        .await
    })
}
