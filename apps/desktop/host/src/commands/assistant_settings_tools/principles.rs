use super::*;

fn principle_application(
    state: &RegistryState,
    project_id: &ProjectId,
    key: &str,
) -> Result<PrincipleApplication, ErrorInput> {
    let principles = state.change.behavior.snapshot(project_id)?;
    let principle = principles
        .applicable_to(project_id)
        .into_iter()
        .find(|principle| principle.key == key)
        .ok_or_else(|| agents::tool_rejection(format!("Principle is not registered: {key}")))?;
    match principle.scope {
        PrincipleScope::Project { project_id: owner } if owner == *project_id => {
            Ok(principle.application)
        }
        _ => Err(agents::tool_rejection(
            "Project Assistant cannot change a global Principle",
        )),
    }
}

fn require_allowed_principle(
    allowed_principle_key: Option<&str>,
    key: &str,
) -> Result<(), ErrorInput> {
    match allowed_principle_key {
        Some(allowed) if allowed != key => Err(agents::tool_rejection(
            "This Session belongs to another Principle; open the target Principle Chat Space",
        )),
        _ => Ok(()),
    }
}

fn read_principles_from_chat(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    allowed_principle_key: Option<&str>,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {}
    serde_json::from_value::<Input>(arguments)
        .map_err(|error| agents::tool_rejection(format!("Invalid Principle read: {error}")))?;
    let state = app.state::<RegistryState>();
    ensure_registered_project(&state, project_id)?;
    let principles = state
        .change
        .behavior
        .snapshot(project_id)?
        .applicable_to(project_id)
        .into_iter()
        .filter(|principle| allowed_principle_key.is_none_or(|key| principle.key == key))
        .collect::<Vec<_>>();
    serde_json::to_value(principles).map_err(ErrorInput::from)
}

fn update_principle_from_chat(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    allowed_principle_key: Option<&str>,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Input {
        key: String,
        expected_revision: u64,
        title: String,
        content: String,
    }
    let input: Input = serde_json::from_value(arguments)
        .map_err(|error| agents::tool_rejection(format!("Invalid Principle update: {error}")))?;
    let state = app.state::<RegistryState>();
    ensure_registered_project(&state, project_id)?;
    require_allowed_principle(allowed_principle_key, &input.key)?;
    let application = principle_application(&state, project_id, &input.key)?;
    state
        .change
        .behavior
        .update_principle(
            project_id,
            &input.key,
            input.expected_revision,
            "project",
            application,
            input.title,
            input.content,
        )
        .and_then(|record| serde_json::to_value(record).map_err(ErrorInput::from))
}

fn delete_principle_from_chat(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    allowed_principle_key: Option<&str>,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Input {
        key: String,
        expected_revision: u64,
    }
    let input: Input = serde_json::from_value(arguments)
        .map_err(|error| agents::tool_rejection(format!("Invalid Principle delete: {error}")))?;
    let state = app.state::<RegistryState>();
    ensure_registered_project(&state, project_id)?;
    require_allowed_principle(allowed_principle_key, &input.key)?;
    principle_application(&state, project_id, &input.key)?;
    state
        .change
        .behavior
        .delete_principle(project_id, &input.key, input.expected_revision)
        .and_then(|record| serde_json::to_value(record).map_err(ErrorInput::from))
}

pub(super) fn append_tools(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    tools: &mut Vec<agents::DynamicTool>,
    selected: &[agents::ToolName],
) {
    let has = |tool: agents::SdableTool| selected.iter().any(|name| name.as_str() == tool.as_str());
    let allowed_principle_key = match session.subject.as_ref() {
        Some(sdable_core::session::SessionSubject::Principle { key }) => Some(key.clone()),
        _ => None,
    };
    if has(agents::SdableTool::ReadPrinciples) {
        let tool_app = app.clone();
        let project_id = session.project_id.clone();
        let allowed = allowed_principle_key.clone();
        tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::read_only(Some(false)),
            name: READ_PRINCIPLES_TOOL.into(),
            description: ("Read the current applicable project Principles before proposing or changing one. Each record identifies its key, current revision, scope and complete content. This read does not create, bind or confirm a Principle.").to_string(),
            input_schema: serde_json::json!({"type":"object","additionalProperties":false,"properties":{}}),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| read_principles_from_chat(&tool_app, &project_id, allowed.as_deref(), arguments)),
        });
    }
    if has(agents::SdableTool::UpdatePrinciple) {
        let tool_app = app.clone();
        let project_id = session.project_id.clone();
        let allowed = allowed_principle_key.clone();
        tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, Some(true), None, Some(false)),
            name: UPDATE_PRINCIPLE_TOOL.into(),
            description: ("Replace one project Principle only after reading the current record and receiving explicit Human agreement to the exact title and complete content. Pass the inspected expectedRevision and key. A Project Session cannot change a global Principle; a Principle-bound Session can change only its own key. Agent discussion is candidate material; this tool records only Human-confirmed project Principles.").to_string(),
            input_schema: serde_json::json!({"type":"object","additionalProperties":false,"required":["key","expectedRevision","title","content"],"properties":{
                "key":{"type":"string","minLength":1},
                "expectedRevision":{"type":"integer","minimum":1},
                "title":{"type":"string","minLength":1},
                "content":{"type":"string","minLength":1}
            }}),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| update_principle_from_chat(&tool_app, &project_id, allowed.as_deref(), arguments)),
        });
    }
    if has(agents::SdableTool::DeletePrinciple) {
        let tool_app = app.clone();
        let project_id = session.project_id.clone();
        let allowed = allowed_principle_key.clone();
        tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, Some(true), None, Some(false)),
            name: DELETE_PRINCIPLE_TOOL.into(),
            description: ("Delete one project Principle only after reading the current record and receiving explicit Human confirmation of the exact key and expectedRevision. A Project Session cannot delete a global Principle; a Principle-bound Session can delete only its own key. Deletion does not confirm or apply any Definition revision.").to_string(),
            input_schema: serde_json::json!({"type":"object","additionalProperties":false,"required":["key","expectedRevision"],"properties":{
                "key":{"type":"string","minLength":1},
                "expectedRevision":{"type":"integer","minimum":1}
            }}),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| delete_principle_from_chat(&tool_app, &project_id, allowed.as_deref(), arguments)),
        });
    }
}
