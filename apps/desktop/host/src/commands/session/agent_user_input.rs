use super::*;

pub(super) fn append_tool(
    state: &RegistryState,
    session: &sdable_core::session::AgentSession,
    turn_id: &sdable_core::session::TurnId,
    tools: &mut Vec<agents::DynamicTool>,
) {
    let mut input_tool = tool(
        Arc::clone(&state.sessions),
        session.id.as_str().to_owned(),
        turn_id.as_str().to_owned(),
    );
    let handler = input_tool.handler.clone();
    let app = state.app_handle.clone();
    let source = session.clone();
    let turn = turn_id.clone();
    input_tool.handler = agents::tool_handler(move |arguments| {
        if arguments
            .get("operation")
            .and_then(serde_json::Value::as_str)
            == Some("withdraw")
        {
            let id = arguments
                .get("interactionId")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| agents::tool_rejection("interactionId is required"))?;
            let state = app.state::<RegistryState>();
            let item = state.sessions.read_session(&source.id)?.interaction(id);
            let definition = item.as_ref().is_some_and(|item| item.kind == sdable_core::session::InteractionKind::DefinitionRevision);
            if definition || item.is_none() {
                if let Some(receipt) = super::definition_revision::withdraw_proposal(&state, &source, &turn, id)? {
                    return Ok(receipt.into());
                }
                if definition {
                    return Err(agents::tool_rejection("The original Definition registration is unavailable"));
                }
            }
        }
        handler(arguments)
    });
    tools.push(input_tool);
}

pub(crate) fn tool(
    controller: Arc<agent_runtime::SessionController>,
    session_id: String,
    turn_id: String,
) -> agents::DynamicTool {
    agents::DynamicTool {
        effects: agents::ToolEffects::new(false, Some(true), None, Some(false)),
        name: agents::SdableTool::RequestUserInput.into(),
        description: "Ask the Human 1–3 concise questions with 2–3 options each and immediately submit durable requests. Answers are delivered through Session context or an effective tool boundary. Use whenever choices, preferences or missing information benefit from an option Modal, in any Session space. Give each option a self-explanatory label; add a description only when needed to explain a meaningful difference. The UI adds custom answers. Put a recommended option first when useful. Set deferred=true only for a Change-bound workflow blocker. Otherwise this asynchronous request remains answerable after completion, interruption and reload; sending the answer continues the source Session automatically. Use operation=withdraw with interactionId to withdraw your own unanswered request when you resolve it. The returned interactionId identifies the durable request; eventual answers are keyed by question id. Cancellation is not consent. This does not confer Definition confirmation, Human Accept or execution permission. Do not request secrets.".into(),
        input_schema: serde_json::json!({"type":"object","additionalProperties":false,"oneOf":[{"required":["questions"]},{"required":["operation","interactionId"]}],"properties":{"deferred":{"type":"boolean","description":"True requires a Change-bound workflow Session. Otherwise the asynchronous request remains answerable across Turns."},"operation":{"type":"string","enum":["withdraw"]},"interactionId":{"type":"string","minLength":1},"questions":{"type":"array","minItems":1,"maxItems":3,"items":{"type":"object","additionalProperties":false,"required":["id","header","question","options"],"properties":{
            "id":{"type":"string","pattern":"^[a-z0-9_]+$","minLength":1,"maxLength":64},
            "header":{"type":"string","minLength":1,"maxLength":24},
            "question":{"type":"string","minLength":1,"maxLength":2000},
            "options":{"type":"array","minItems":2,"maxItems":3,"items":{"type":"object","additionalProperties":false,"required":["label"],"properties":{"label":{"type":"string","minLength":1,"maxLength":200},"description":{"type":"string","minLength":1,"maxLength":500}}}}
        }}}}}),
        action_execution_id: None,
        handler: agents::tool_handler(move |mut value| {
            if value.get("operation").and_then(serde_json::Value::as_str) == Some("withdraw") {
                let id = value.get("interactionId").and_then(serde_json::Value::as_str).ok_or_else(|| agents::tool_rejection("interactionId is required"))?;
                if value.get("questions").is_some() { return Err(agents::tool_rejection("Withdrawal cannot submit new questions")); }
                return controller.withdraw_durable_interaction(&session_id, &turn_id, id);
            }
            let deferred = value.as_object_mut().and_then(|object| object.remove("deferred")).map(|value| value.as_bool().ok_or_else(|| agents::tool_rejection("deferred must be boolean"))).transpose()?.unwrap_or(false);
            let args = serde_json::from_value(value).map_err(|error| {
                agents::tool_rejection(format!("Invalid user input arguments: {error}"))
            })?;
            controller.submit_durable_interaction(&session_id, &turn_id, agent_runtime::capabilities::InteractionPayload::Questions(args), deferred, None)
        }),
    }
}
