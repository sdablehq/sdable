use super::*;
use sdable_core::error::ErrorInput;

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StatusArguments {
    execution_id: Option<String>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LifecycleArguments {}

fn require_bound_change(
    session: &sdable_core::session::AgentSession,
) -> Result<sdable_core::authority::ChangeId, ErrorInput> {
    session
        .change_id()
        .cloned()
        .ok_or_else(|| agents::tool_rejection("Preview runtime requires a bound Change Session"))
}

fn status(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    arguments: serde_json::Value,
) -> Result<agents::ToolOutcome, ErrorInput> {
    let arguments: StatusArguments = serde_json::from_value(arguments).map_err(|error| {
        agents::tool_rejection(format!("Invalid Preview status request: {error}"))
    })?;
    let change = require_bound_change(session)?;
    let state = app.state::<RegistryState>();
    serde_json::to_value(preview_lifecycle::status(
        &state,
        &session.project_id,
        &change,
        arguments.execution_id.as_deref(),
    )?)
    .map(|data| agents::ToolOutcome::success("Preview operation status read", data))
    .map_err(ErrorInput::source)
}

fn launch(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    arguments: serde_json::Value,
    action: preview_lifecycle::PreviewRuntimeAction,
) -> Result<agents::ToolOutcome, ErrorInput> {
    let _: LifecycleArguments = serde_json::from_value(arguments).map_err(|error| {
        agents::tool_rejection(format!("Invalid Preview runtime request: {error}"))
    })?;
    let change = require_bound_change(session)?;
    let result = launch_from_sync_tool_blocking(app, session, &change, action)?;
    let accepted = matches!(
        result,
        preview_lifecycle::PreviewRuntimeReceipt::Started { .. }
    );
    let data = serde_json::to_value(result).map_err(ErrorInput::source)?;
    Ok(if accepted {
        agents::ToolOutcome::success(
            "Preview operation accepted; query its executionId for completion",
            data,
        )
    } else {
        agents::ToolOutcome::failed(
            "Required runtime components are not ready; inspect unready items",
            Some(data),
        )
    })
}

pub(super) fn append_tools(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    tools: &mut Vec<agents::DynamicTool>,
    selected: &[agents::ToolName],
) {
    let has = |tool: agents::SdableTool| selected.iter().any(|name| name.as_str() == tool.as_str());
    if has(agents::SdableTool::ReadPreviewRuntime) {
        let tool_app = app.clone();
        let tool_session = session.clone();
        tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::read_only(Some(false)),
            name: agents::SdableTool::ReadPreviewRuntime.into(),
            description: ("Read the durable execution status of this Change's managed Preview service graph. Supply executionId from a previous start or stop receipt; without it, the active objective is used when available. This never starts, stops or connects any service. An accepted request is not completion; inspect status for durable execution steps and the terminal result.").to_string(),
            input_schema: serde_json::json!({"type":"object","additionalProperties":false,"properties":{"executionId":{"type":"string","minLength":1}}}),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| status(&tool_app, &tool_session, arguments)),
        });
    }
    if has(agents::SdableTool::StartPreviewRuntime) {
        let tool_app = app.clone();
        let tool_session = session.clone();
        tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, Some(false), Some(false), Some(true)),
            name: agents::SdableTool::StartPreviewRuntime.into(),
            description: ("Start this Change's entire managed Preview service graph. Returns executionId immediately; query status with executionId for the durable execution steps and terminal result. An accepted request is not completion. Uses the same managed operation as Approve & Run/Resume; wait for ready before connecting. No Change, Attempt, service, port or process identifiers are accepted. A failure retains recovery state; inspect status before retrying. This does not start an Agent turn or accept a Change.").to_string(),
            input_schema: serde_json::json!({"type":"object","additionalProperties":false,"properties":{}}),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| {
                launch(
                    &tool_app,
                    &tool_session,
                    arguments,
                    preview_lifecycle::PreviewRuntimeAction::Start,
                )
            }),
        });
    }
    if has(agents::SdableTool::StopPreviewRuntime) {
        let tool_app = app.clone();
        let tool_session = session.clone();
        tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, Some(true), Some(false), Some(true)),
            name: agents::SdableTool::StopPreviewRuntime.into(),
            description: ("Stop this Change's entire managed Preview service graph. Returns executionId immediately; query status with executionId for the durable execution steps and terminal result. An accepted request is not completion. Releases services, dependencies and their supervisor while preserving Change state, Workspace and Captures, and revokes existing Preview control connections; an active Agent turn continues independently. No Change, Attempt, service, port or process identifiers are accepted. This does not stop an Agent turn or accept a Change.").to_string(),
            input_schema: serde_json::json!({"type":"object","additionalProperties":false,"properties":{}}),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| {
                launch(
                    &tool_app,
                    &tool_session,
                    arguments,
                    preview_lifecycle::PreviewRuntimeAction::Stop,
                )
            }),
        });
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous ACP ToolGateway thread is the runtime bridge"
)]
fn launch_from_sync_tool_blocking(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    change: &sdable_core::authority::ChangeId,
    action: preview_lifecycle::PreviewRuntimeAction,
) -> Result<preview_lifecycle::PreviewRuntimeReceipt, ErrorInput> {
    tauri::async_runtime::block_on(preview_lifecycle::launch(
        app.clone(),
        session.project_id.clone(),
        change.clone(),
        action,
        Some(session.id.clone()),
    ))
}
