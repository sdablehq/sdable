use super::*;

fn guide_projection(
    state: &RegistryState,
    project_id: &ProjectId,
) -> Result<serde_json::Value, ErrorInput> {
    serde_json::to_value(state.guide.snapshot(project_id)?.for_project(project_id))
        .map_err(ErrorInput::from)
}

fn read_guides_from_chat(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {}
    serde_json::from_value::<Input>(arguments)
        .map_err(|error| agents::tool_rejection(format!("Invalid Guide read: {error}")))?;
    let state = app.state::<RegistryState>();
    ensure_registered_project(&state, project_id)?;
    guide_projection(&state, project_id)
}

fn create_guide_from_chat(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        title: String,
        body: String,
    }
    let input: Input = serde_json::from_value(arguments)
        .map_err(|error| agents::tool_rejection(format!("Invalid Guide create: {error}")))?;
    let state = app.state::<RegistryState>();
    ensure_registered_project(&state, project_id)?;
    let result = state.guide.update(project_id, |store| {
        store
            .create_draft(
                project_id.clone(),
                None,
                None,
                sdable_core::guide::GuideSource::AgentDiscovered,
                input.title,
                input.body,
            )
            .map_err(ErrorInput::from)
    })?;
    emit_change_projection_invalidation(&state, project_id);
    serde_json::to_value(result).map_err(ErrorInput::from)
}

fn update_guide_from_chat(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Input {
        id: String,
        expected_revision: u64,
        title: String,
        body: String,
    }
    let input: Input = serde_json::from_value(arguments)
        .map_err(|error| agents::tool_rejection(format!("Invalid Guide update: {error}")))?;
    let state = app.state::<RegistryState>();
    ensure_registered_project(&state, project_id)?;
    let result = state.guide.update(project_id, |store| {
        store
            .update(
                project_id,
                &input.id,
                input.expected_revision,
                None,
                None,
                input.title,
                input.body,
            )
            .map_err(ErrorInput::from)
    })?;
    emit_change_projection_invalidation(&state, project_id);
    serde_json::to_value(result).map_err(ErrorInput::from)
}

fn delete_guide_from_chat(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Input {
        id: String,
        expected_revision: u64,
    }
    let input: Input = serde_json::from_value(arguments)
        .map_err(|error| agents::tool_rejection(format!("Invalid Guide delete: {error}")))?;
    let state = app.state::<RegistryState>();
    ensure_registered_project(&state, project_id)?;
    let result = state.guide.update(project_id, |store| {
        store
            .delete(project_id, &input.id, input.expected_revision, None)
            .map_err(ErrorInput::from)
    })?;
    emit_change_projection_invalidation(&state, project_id);
    serde_json::to_value(result).map_err(ErrorInput::from)
}

pub(super) fn append_tools(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    tools: &mut Vec<agents::DynamicTool>,
    selected: &[agents::ToolName],
) {
    let has = |tool: agents::SdableTool| selected.iter().any(|name| name.as_str() == tool.as_str());
    if has(agents::SdableTool::ReadGuides) {
        let tool_app = app.clone();
        let project_id = session.project_id.clone();
        tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::read_only(Some(false)),
            name: READ_GUIDES_TOOL.into(),
            description: ("Read the current project Guide catalog before proposing or changing a Guide. Records identify their id, revision, status and complete content. Reading does not create, update, confirm or accept a Guide.").to_string(),
            input_schema: serde_json::json!({"type":"object","additionalProperties":false,"properties":{}}),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| read_guides_from_chat(&tool_app, &project_id, arguments)),
        });
    }
    if has(agents::SdableTool::CreateGuide) {
        let tool_app = app.clone();
        let project_id = session.project_id.clone();
        tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, Some(false), Some(false), Some(false)),
            name: CREATE_GUIDE_TOOL.into(),
            description: ("Create one Guide only after the Human confirms the exact semantic procedure. Guide owns the semantic path from an initial scene to a target scene; do not store selectors, coordinates, ports, passwords, tokens, or absolute paths. The record remains Draft until Human Accept and does not confirm a Definition.").to_string(),
            input_schema: serde_json::json!({"type":"object","additionalProperties":false,"required":["title","body"],"properties":{
                "title":{"type":"string","minLength":1},
                "body":{"type":"string","minLength":1,"description":"Natural Markdown guidance: useful starting conditions, steps, arrival signs and side effects. No fixed template required."}
            }}),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| create_guide_from_chat(&tool_app, &project_id, arguments)),
        });
    }
    if has(agents::SdableTool::UpdateGuide) {
        let tool_app = app.clone();
        let project_id = session.project_id.clone();
        tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, Some(true), None, Some(false)),
            name: UPDATE_GUIDE_TOOL.into(),
            description: ("Replace one Guide only after reading its current record and receiving explicit Human confirmation of the exact id, expectedRevision, title and complete body. Agent-updated records remain Draft until Human Accept. Never store selectors, coordinates, ports, passwords, tokens, or absolute paths.").to_string(),
            input_schema: serde_json::json!({"type":"object","additionalProperties":false,"required":["id","expectedRevision","title","body"],"properties":{
                "id":{"type":"string","minLength":1},
                "expectedRevision":{"type":"integer","minimum":1},
                "title":{"type":"string","minLength":1},
                "body":{"type":"string","minLength":1,"description":"Natural Markdown guidance: useful starting conditions, steps, arrival signs and side effects. No fixed template required."}
            }}),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| update_guide_from_chat(&tool_app, &project_id, arguments)),
        });
    }
    if has(agents::SdableTool::DeleteGuide) {
        let tool_app = app.clone();
        let project_id = session.project_id.clone();
        tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, Some(true), None, Some(false)),
            name: DELETE_GUIDE_TOOL.into(),
            description: ("Delete one Guide only after reading the current record and receiving explicit Human confirmation of the exact id and expectedRevision. Deletion does not accept, publish or replace any other Guide revision.").to_string(),
            input_schema: serde_json::json!({"type":"object","additionalProperties":false,"required":["id","expectedRevision"],"properties":{
                "id":{"type":"string","minLength":1},
                "expectedRevision":{"type":"integer","minimum":1}
            }}),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| delete_guide_from_chat(&tool_app, &project_id, arguments)),
        });
    }
}
