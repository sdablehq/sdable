use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::session::{AgentSession, TurnId};

pub(super) fn append(
    app: &tauri::AppHandle,
    session: &AgentSession,
    turn: &TurnId,
    selected: &[agents::ToolName],
    locale: sdable_core::session_context::OutputLocale,
    tools: &mut Vec<agents::DynamicTool>,
) -> Result<(), ErrorInput> {
    use agents::SdableTool;
    let publishes_plan_tools = selected.iter().any(|name| {
        name.as_str() == SdableTool::CreateDefinitionPlan.as_str()
            || name.as_str() == SdableTool::EditDefinitionPlan.as_str()
    });
    if publishes_plan_tools {
        let state = app.state::<RegistryState>();
        let source = super::super::registered_project_source(&state, &session.project_id)?;
        let node = super::super::selected_node_command(&state)?;
        let published = sdable_core::openspec::resolve_project_schema(
            crate::control_plane::process::command_executor().as_ref(),
            &source,
            &state.resource_dir,
            node.as_deref(),
        )
        .map_err(ErrorInput::source)?;
        let contract = published.workflow().materials();
        let workflow = super::super::command_support::DocumentsWorkflow::from_contract(contract);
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
            let published_workflow = published.workflow().clone();
            tools.push(agents::DynamicTool {
                name: tool.into(),
                effects: agents::ToolEffects::new(false, Some(target_required), None, Some(false)),
                description: if target_required {
                    super::super::project_definition::edit_plan_description(workflow)
                } else {
                    super::super::project_definition::create_plan_description(workflow)
                }
                .into(),
                input_schema: super::super::project_plan_submission::input_schema(
                    target_required,
                    contract,
                ),
                action_execution_id: None,
                handler: agents::tool_handler(move |arguments| {
                    super::super::project_plan_submission::submit(
                        &app,
                        &session,
                        &turn,
                        locale,
                        arguments,
                        target_required,
                        &published_workflow,
                    )
                }),
            });
        }
    }
    if selected
        .iter()
        .any(|name| name.as_str() == SdableTool::ListDefinitionPlans.as_str())
    {
        let include_initiatives = selected
            .iter()
            .any(|name| name.as_str() == SdableTool::CreateInitiativePlan.as_str());
        let app = app.clone();
        let session = session.clone();
        tools.push(agents::DynamicTool {
            name: SdableTool::ListDefinitionPlans.into(),
            effects: agents::ToolEffects::new(true, Some(true), None, Some(false)),
            description: "List this authenticated Project Session's plans in stable creation order. Each item contains one plan's latest version, complete review, validation state and whether that version has been confirmed. With the Initiative feature, initiativeDrafts also contains the Session's current draft versions and their exact members and dependencies. Abandoned plans are excluded from the active collection. This is read-only.".into(),
            input_schema: serde_json::json!({"type":"object","additionalProperties":false,"properties":{}}),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| {
                if arguments.as_object().is_none_or(|object| !object.is_empty()) {
                    return Err(agents::tool_rejection("list accepts an empty object"));
                }
                let state = app.state::<RegistryState>();
                super::super::definition_material_read::list_project_plans(&state, &session, include_initiatives)
            }),
        });
    }
    Ok(())
}
