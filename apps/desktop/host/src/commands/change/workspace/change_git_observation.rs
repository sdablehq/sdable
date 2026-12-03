use super::*;
use sdable_core::error::ErrorInput;

#[tauri::command(root = "crate")]
pub async fn get_change_git_graph(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
) -> Result<crate::git::History, crate::response::CommandError> {
    crate::command_error_scope!("get_change_git_graph", async {
        let owner_app = app.clone();
        let (source, reference, commit) =
            crate::control_plane::blocking::run("Git history owner read", move || {
                let state = owner_app.state::<RegistryState>();
                let project = ProjectId::from(project_id);
                let change_id = sdable_core::authority::ChangeId::from(change_id);
                state.change.authority.read_owned(&project, |authority| {
                    let change = authority.change(&project, &change_id)?;
                    let source = registered_project_source(&state, &project)?;
                    let reference = change
                        .destination_ref
                        .clone()
                        .ok_or("Change has no explicit changeRef")?;
                    let commit = change
                        .observation
                        .as_ref()
                        .ok_or("Change has no precise Git observation")?
                        .commit
                        .clone();
                    Ok((source, reference, commit))
                })
            })
            .await?;
        observe_git_history(&app, source, reference, commit).await
    })
}

#[derive(serde::Serialize)]
pub(crate) struct DraftStartRead {
    change: sdable_core::authority::DraftStartBasis,
    graph: crate::git::History,
}

#[tauri::command(root = "crate")]
pub async fn get_draft_start_basis(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    minimum_revision: u64,
) -> Result<Option<DraftStartRead>, crate::response::CommandError> {
    crate::command_error_scope!("get_draft_start_basis", async {
        let owner_app = app.clone();
        let material = crate::control_plane::blocking::run("Draft start owner read", move || {
            let state = owner_app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let change = sdable_core::authority::ChangeId::from(change_id);
            let source = registered_project_source(&state, &project)?;
            let basis = state.change.authority.read_owned(&project, |authority| {
                authority.draft_start_basis(&project, &change, minimum_revision)
            })?;
            Ok::<_, ErrorInput>(basis.map(|basis| (source, basis)))
        })
        .await?;
        let Some((source, change)) = material else {
            return Ok(None);
        };
        if change.description.trim().is_empty() {
            return Ok(None);
        }
        let reference = change
            .destination_ref
            .clone()
            .ok_or("Change has no explicit changeRef")?;
        let commit = change
            .observation
            .as_ref()
            .ok_or("Change has no precise Git observation")?
            .commit
            .clone();
        let graph = observe_git_history(&app, source, reference, commit).await?;
        Ok(Some(DraftStartRead { change, graph }))
    })
}

async fn observe_git_history(
    app: &tauri::AppHandle,
    source: std::path::PathBuf,
    reference: String,
    commit: String,
) -> Result<crate::git::History, ErrorInput> {
    let git = app.state::<RegistryState>().git.clone();
    git.execute("Git history observation", move |git| {
        git.history(&source, &reference, &commit)
            .map_err(ErrorInput::source)
    })
    .await
}
