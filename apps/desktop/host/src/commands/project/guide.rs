use super::*;
use sdable_core::error::ErrorInput;

pub(super) fn guide_requirement(
    authority: &crate::control_plane::change::ProjectAuthorityRegistry,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    requirement_id: &sdable_core::authority::RequirementId,
) -> Result<(), ErrorInput> {
    let belongs = authority.read_owned(project_id, |authority| {
        let change = authority
            .change(project_id, change_id)
            .map_err(ErrorInput::from)?;
        Ok(change
            .requirements
            .iter()
            .any(|requirement| &requirement.id == requirement_id))
    })?;
    if !belongs {
        return Err(agents::tool_rejection(
            "Requirement does not belong to Change",
        ));
    }
    Ok(())
}

pub(super) fn record_guide_from_agent(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    let state = app.state::<RegistryState>();
    let result = record_guide(
        &state.change.authority,
        &state.guide,
        project_id,
        change_id,
        arguments,
    )?;
    emit_change_projection_invalidation(&state, project_id);
    Ok(result)
}

pub(super) fn record_guide(
    authority: &crate::control_plane::change::ProjectAuthorityRegistry,
    guide: &crate::control_plane::guide::GuideController,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    let requirement_id = arguments
        .get("requirementKey")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| agents::tool_rejection("requirementKey is required"))?;
    let requirement_id = sdable_core::authority::RequirementId::from(requirement_id);
    guide_requirement(authority, project_id, change_id, &requirement_id)?;
    let mode = arguments
        .get("mode")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("create");
    guide.update(&project_id, |store| match mode {
        "use" => {
            let id = arguments
                .get("guideId")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| agents::tool_rejection("guideId is required for use"))?;
            let revision = arguments
                .get("guideRevision")
                .and_then(serde_json::Value::as_u64)
                .ok_or_else(|| agents::tool_rejection("guideRevision is required for use"))?;
            (store
                .record_use(project_id, change_id.clone(), requirement_id, id, revision)
                .map_err(ErrorInput::from)
                .and_then(|impact| serde_json::to_value(impact).map_err(ErrorInput::from)))
            .map_err(ErrorInput::from)
        }
        "create" | "update" => {
            let strings = |key: &str| {
                arguments
                    .get(key)
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string)
                    .ok_or_else(|| agents::tool_rejection(format!("{key} is required")))
            };
            let title = strings("title")?;
            let body = strings("body")?;
            let record = if mode == "update" {
                let id = strings("guideId")?;
                let revision = arguments
                    .get("guideRevision")
                    .and_then(serde_json::Value::as_u64)
                    .ok_or_else(|| {
                        agents::tool_rejection("guideRevision is required for update")
                    })?;
                store.update(
                    project_id,
                    &id,
                    revision,
                    Some(change_id.clone()),
                    Some(requirement_id),
                    title,
                    body,
                )
            } else {
                store.create_draft(
                    project_id.clone(),
                    Some(change_id.clone()),
                    Some(requirement_id),
                    sdable_core::guide::GuideSource::AgentDiscovered,
                    title,
                    body,
                )
            }?;
            serde_json::to_value(record).map_err(ErrorInput::from)
        }
        _ => Err(agents::tool_rejection(
            "Guide mode must be create, update or use",
        )),
    })
}

#[tauri::command(async, root = "crate")]
pub async fn list_project_scenario_guides(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<Vec<sdable_core::guide::GuideRecord>, crate::response::CommandError> {
    crate::command_error_scope!("list_project_scenario_guides", async {
        crate::control_plane::blocking::run("list_project_scenario_guides", move || {
            let state = app.state::<RegistryState>();
            let project_id = ProjectId::from(project_id);
            ensure_registered_project(&state, &project_id)?;
            Ok::<_, ErrorInput>(state.guide.snapshot(&project_id)?.for_project(&project_id))
        })
        .await
    })
}

#[allow(clippy::too_many_arguments)]
#[tauri::command(async, root = "crate")]
pub async fn create_guide(
    app: tauri::AppHandle,
    project_id: String,
    change_id: Option<String>,
    requirement_id: Option<String>,
    source: sdable_core::guide::GuideSource,
    title: String,
    body: String,
) -> Result<sdable_core::guide::GuideRecord, crate::response::CommandError> {
    crate::command_error_scope!("create_guide", async {
        crate::control_plane::blocking::run("create_guide", move || {
            let state = app.state::<RegistryState>();
            let project_id = ProjectId::from(project_id);
            ensure_registered_project(&state, &project_id)?;
            let change_id = change_id.map(sdable_core::authority::ChangeId::from);
            let requirement_id = requirement_id.map(sdable_core::authority::RequirementId::from);
            if let (Some(change_id), Some(requirement_id)) = (&change_id, &requirement_id) {
                guide_requirement(
                    &state.change.authority,
                    &project_id,
                    change_id,
                    requirement_id,
                )?;
            }
            let direct = change_id.is_none();
            let result = state.guide.update(&project_id, |store| {
                let record = store.create_draft(
                    project_id.clone(),
                    change_id,
                    requirement_id,
                    source,
                    title,
                    body,
                )?;
                if direct {
                    (store.accept_direct(&project_id, &record.id, record.revision, now_ms()))
                        .map_err(ErrorInput::from)
                } else {
                    Ok(record)
                }
            })?;
            emit_change_projection_invalidation(&state, &project_id);
            Ok::<_, ErrorInput>(result)
        })
        .await
    })
}

#[allow(clippy::too_many_arguments)]
#[tauri::command(async, root = "crate")]
pub async fn update_guide(
    app: tauri::AppHandle,
    project_id: String,
    id: String,
    expected_revision: u64,
    change_id: Option<String>,
    requirement_id: Option<String>,
    title: String,
    body: String,
) -> Result<sdable_core::guide::GuideRecord, crate::response::CommandError> {
    crate::command_error_scope!("update_guide", async {
        crate::control_plane::blocking::run("update_guide", move || {
            let state = app.state::<RegistryState>();
            let project_id = ProjectId::from(project_id);
            ensure_registered_project(&state, &project_id)?;
            let change_id = change_id.map(sdable_core::authority::ChangeId::from);
            let requirement_id = requirement_id.map(sdable_core::authority::RequirementId::from);
            if let (Some(change_id), Some(requirement_id)) = (&change_id, &requirement_id) {
                guide_requirement(
                    &state.change.authority,
                    &project_id,
                    change_id,
                    requirement_id,
                )?;
            }
            let direct = change_id.is_none();
            let result = state.guide.update(&project_id, |store| {
                let record = store.update(
                    &project_id,
                    &id,
                    expected_revision,
                    change_id,
                    requirement_id,
                    title,
                    body,
                )?;
                if direct {
                    (store.accept_direct(&project_id, &record.id, record.revision, now_ms()))
                        .map_err(ErrorInput::from)
                } else {
                    Ok(record)
                }
            })?;
            emit_change_projection_invalidation(&state, &project_id);
            Ok::<_, ErrorInput>(result)
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn accept_guide(
    app: tauri::AppHandle,
    project_id: String,
    id: String,
    expected_revision: u64,
) -> Result<sdable_core::guide::GuideRecord, crate::response::CommandError> {
    crate::command_error_scope!("accept_guide", async {
        crate::control_plane::blocking::run("accept_guide", move || {
            let state = app.state::<RegistryState>();
            let project_id = ProjectId::from(project_id);
            ensure_registered_project(&state, &project_id)?;
            let result = state.guide.update(&project_id, |store| {
                (store.accept_direct(&project_id, &id, expected_revision, now_ms()))
                    .map_err(ErrorInput::from)
            })?;
            emit_change_projection_invalidation(&state, &project_id);
            Ok::<_, ErrorInput>(result)
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn delete_guide(
    app: tauri::AppHandle,
    project_id: String,
    id: String,
    expected_revision: u64,
    change_id: Option<String>,
    requirement_id: Option<String>,
) -> Result<sdable_core::guide::GuideRecord, crate::response::CommandError> {
    crate::command_error_scope!("delete_guide", async {
        crate::control_plane::blocking::run("delete_guide", move || {
            let state = app.state::<RegistryState>();
            let project_id = ProjectId::from(project_id);
            ensure_registered_project(&state, &project_id)?;
            let impact = match (change_id, requirement_id) {
                (Some(change_id), Some(requirement_id)) => {
                    let change_id = sdable_core::authority::ChangeId::from(change_id);
                    let requirement_id =
                        sdable_core::authority::RequirementId::from(requirement_id);
                    guide_requirement(
                        &state.change.authority,
                        &project_id,
                        &change_id,
                        &requirement_id,
                    )?;
                    Some((change_id, requirement_id))
                }
                (None, None) => None,
                _ => {
                    return Err(agents::tool_rejection(
                        "Change and Requirement must be supplied together",
                    ));
                }
            };
            let result = state.guide.update(&project_id, |store| {
                (store.delete(&project_id, &id, expected_revision, impact))
                    .map_err(ErrorInput::from)
            })?;
            emit_change_projection_invalidation(&state, &project_id);
            Ok::<_, ErrorInput>(result)
        })
        .await
    })
}
