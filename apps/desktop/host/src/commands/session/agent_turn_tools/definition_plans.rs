use super::*;
use sdable_core::session::{AgentSession, TurnId};

pub(super) fn append(
    app: &tauri::AppHandle,
    session: &AgentSession,
    turn: &TurnId,
    selected: &[agents::ToolName],
    locale: sdable_core::session_context::OutputLocale,
    tools: &mut Vec<agents::DynamicTool>,
) {
    use agents::SdableTool;
    for (tool, target_required) in [
        (SdableTool::CreateDefinitionPlan, false),
        (SdableTool::EditDefinitionPlan, true),
    ] {
        if !selected.iter().any(|name| name.as_str() == tool.as_str()) {
            continue;
        }
        let app = app.clone();
        let session = session.clone();
        let turn = turn.clone();
        tools.push(agents::DynamicTool {
            name: tool.into(),
            effects: agents::ToolEffects::new(false, Some(target_required), None, Some(false)),
            description: if target_required {
                super::super::project_definition::edit_plan_description()
            } else {
                super::super::project_definition::create_plan_description()
            }
            .into(),
            input_schema: super::super::project_plan_submission::input_schema(target_required),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| {
                super::super::project_plan_submission::submit(
                    &app,
                    &session,
                    &turn,
                    locale,
                    arguments,
                    target_required,
                )
            }),
        });
    }
    if selected
        .iter()
        .any(|name| name.as_str() == SdableTool::ListDefinitionPlans.as_str())
    {
        let app = app.clone();
        let session = session.clone();
        tools.push(agents::DynamicTool {
            name: SdableTool::ListDefinitionPlans.into(),
            effects: agents::ToolEffects::new(true, Some(true), None, Some(false)),
            description: "List this authenticated Project Session's plans in stable creation order. Each item contains one plan's latest version, complete review, validation state and whether that version has been confirmed. History versions are not separate plans. Abandoned plans are excluded from the active collection. This is read-only.".into(),
            input_schema: serde_json::json!({"type":"object","additionalProperties":false,"properties":{}}),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| {
                if arguments.as_object().is_none_or(|object| !object.is_empty()) {
                    return Err(agents::tool_rejection("list accepts an empty object"));
                }
                let state = app.state::<RegistryState>();
                super::super::definition_material_read::list_project_plans(&state, &session)
            }),
        });
    }
}
