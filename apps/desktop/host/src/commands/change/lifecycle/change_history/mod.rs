use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::{
    authority::ChangeId,
    change_history::{
        HistoryData, HistoryEvent, HistoryMemberPage, HistoryMemberQuery, HistoryNodePage,
        HistoryNodeQuery, HistoryNodesById, HistoryPage, HistoryQuery, HistoryStepPage,
        HistoryStepQuery,
    },
};

fn read_history_image(root: &std::path::Path, event: &mut HistoryEvent) -> Result<(), ErrorInput> {
    let HistoryData::EvidenceRecorded { record } = &mut event.data else {
        return Ok(());
    };
    if record.kind != sdable_core::evidence::EvidenceKind::Image {
        return Ok(());
    }
    let original =
        sdable_core::evidence::resources::read_from(root, &record.content).map_err(|error| {
            error.context(format!(
                "History event {} image unavailable",
                event.summary.event_id
            ))
        })?;
    let digest = sdable_core::evidence::resources::content_hash(record.kind, &original).map_err(
        |error| {
            ErrorInput::source(error).context(format!(
                "History event {} image unreadable",
                event.summary.event_id
            ))
        },
    )?;
    if digest != record.content_hash {
        return Err(sdable_core::error::ErrorInput::message(format!(
            "History event {} image digest mismatch",
            event.summary.event_id
        )));
    }
    record.content = original;
    Ok(())
}

#[tauri::command(async, root = "crate")]
pub async fn get_change_history(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    query: HistoryQuery,
) -> Result<HistoryPage, crate::response::CommandError> {
    crate::command_error_scope!("get_change_history", async {
        crate::control_plane::blocking::run("get_change_history", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            state.change.authority.read_owned(&project, |repository| {
                repository
                    .change_history(&project, &ChangeId::from(change_id), &query)
                    .map_err(ErrorInput::from)
            })
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn get_change_history_detail(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    event_id: String,
    history_version: u64,
) -> Result<HistoryEvent, crate::response::CommandError> {
    crate::command_error_scope!("get_change_history_detail", async {
        crate::control_plane::blocking::run("get_change_history_detail", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let mut event = state.change.authority.read_owned(&project, |repository| {
                repository
                    .change_history_detail(
                        &project,
                        &ChangeId::from(change_id),
                        &event_id,
                        history_version,
                    )
                    .map_err(ErrorInput::from)
            })?;
            if matches!(&event.data, HistoryData::EvidenceRecorded { .. }) {
                let root = state.change.image_resources(&project)?;
                read_history_image(&root, &mut event)?;
            }
            Ok::<_, ErrorInput>(event)
        })
        .await
    })
}

#[cfg(test)]
mod tests;

#[tauri::command(async, root = "crate")]
pub async fn get_change_history_nodes(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    query: HistoryNodeQuery,
) -> Result<HistoryNodePage, crate::response::CommandError> {
    crate::command_error_scope!("get_change_history_nodes", async {
        crate::control_plane::blocking::run("get_change_history_nodes", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            state.change.authority.read_owned(&project, |repository| {
                repository
                    .change_history_nodes(&project, &ChangeId::from(change_id), &query)
                    .map_err(ErrorInput::from)
            })
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn get_change_history_nodes_by_id(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    history_version: u64,
    node_ids: Vec<String>,
) -> Result<HistoryNodesById, crate::response::CommandError> {
    crate::command_error_scope!("get_change_history_nodes_by_id", async {
        crate::control_plane::blocking::run("get_change_history_nodes_by_id", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            state.change.authority.read_owned(&project, |repository| {
                repository
                    .change_history_nodes_by_id(
                        &project,
                        &ChangeId::from(change_id),
                        history_version,
                        &node_ids,
                    )
                    .map_err(ErrorInput::from)
            })
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn get_change_history_steps(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    query: HistoryStepQuery,
) -> Result<HistoryStepPage, crate::response::CommandError> {
    crate::command_error_scope!("get_change_history_steps", async {
        crate::control_plane::blocking::run("get_change_history_steps", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            state.change.authority.read_owned(&project, |repository| {
                repository
                    .change_history_steps(&project, &ChangeId::from(change_id), &query)
                    .map_err(ErrorInput::from)
            })
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn get_change_history_members(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    query: HistoryMemberQuery,
) -> Result<HistoryMemberPage, crate::response::CommandError> {
    crate::command_error_scope!("get_change_history_members", async {
        crate::control_plane::blocking::run("get_change_history_members", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            state.change.authority.read_owned(&project, |repository| {
                repository
                    .change_history_members(&project, &ChangeId::from(change_id), &query)
                    .map_err(ErrorInput::from)
            })
        })
        .await
    })
}
