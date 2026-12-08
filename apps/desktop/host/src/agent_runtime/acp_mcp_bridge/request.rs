use super::*;
use sdable_core::error::ScopedError;

#[cfg(any(test, feature = "definition-command-test-support"))]
pub(crate) fn bridge_response(session_id: &str, request: &Value) -> Value {
    let (tools, _, report) = mcp_registry::delivery_surface(session_id);
    match bridge_response_for_surface(session_id, request, tools, report).reply {
        BridgeReply::Result(result) => result,
        reply => reply.frame(Value::Null),
    }
}

pub(super) enum BridgeReply {
    Result(Value),
    UnknownTool(String),
}

impl BridgeReply {
    pub(super) fn frame(&self, id: Value) -> Value {
        match self {
            Self::Result(result) => json!({"id": id, "result": result}),
            Self::UnknownTool(name) => json!({"id": id, "error": {
                "code": -32602, "message": format!("Unknown Sdable MCP tool: {name}")
            }}),
        }
    }
}

pub(super) struct BridgeResponse {
    pub reply: BridgeReply,
    pub primary: Option<ScopedError>,
}
impl BridgeResponse {
    fn completed(value: Value) -> Self {
        Self {
            reply: BridgeReply::Result(value),
            primary: None,
        }
    }
}

pub(super) fn bridge_response_for_surface(
    session_id: &str,
    request: &Value,
    tools: Option<mcp_registry::ToolSet>,
    report: Option<mcp_registry::FailureReporter>,
) -> BridgeResponse {
    let outcome = crate::response::unwind::sync(
        "mcpRequest",
        std::panic::AssertUnwindSafe(|| bridge_outcome(session_id, request, tools)),
    );
    match outcome {
        Ok(Ok(reply)) => BridgeResponse {
            reply,
            primary: None,
        },
        Ok(Err(input)) => {
            if let Some(refusal) = agents::ToolOutcome::from_rejection(&input) {
                return BridgeResponse::completed(json!(refusal));
            }
            if let Some(result) = crate::response::NotAdmitted::in_input(&input)
                && !input.has_handling_failure()
            {
                return BridgeResponse::completed(json!(agents::ToolOutcome::failed(
                    result.to_string(),
                    Some(json!(result))
                )));
            }
            let mut error = crate::response::transport_error(
                sdable_core::error::ErrorScope::named("agentToolFailed"),
                input,
            );
            if let Some(context) = error.context.as_object_mut() {
                context.insert(
                    "toolName".into(),
                    request.get("name").cloned().unwrap_or(Value::Null),
                );
            }
            project_failure(error, report.as_ref(), failure_outcome)
        }
        Err(mut error) => {
            error.context["sessionId"] = session_id.into();
            if let Some(context) = error.context.as_object_mut() {
                context.insert(
                    "toolName".into(),
                    request.get("name").cloned().unwrap_or(Value::Null),
                );
            }
            crate::runtime_log::host_diagnostics::record(&mut error);
            project_failure(error, report.as_ref(), failure_outcome)
        }
    }
}

fn bridge_outcome(
    session_id: &str,
    request: &Value,
    tools: Option<mcp_registry::ToolSet>,
) -> Result<BridgeReply, ErrorInput> {
    if let Some(request) = agents::current_tool_request() {
        request.check()?;
    }
    if request
        .get("list")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return Ok(BridgeReply::Result(tools.as_ref().map_or_else(
            || json!([]),
            |tools| json!(tools.iter().map(bridge_tool_definition).collect::<Vec<_>>()),
        )));
    }
    let name = request
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let Some(tool) = tools
        .as_ref()
        .and_then(|tools| tools.iter().find(|tool| tool.name.as_str() == name))
    else {
        return Ok(BridgeReply::UnknownTool(name.to_owned()));
    };
    if mcp_registry::history_read_active(session_id) {
        return Err(sdable_core::error::ErrorScope::named("agentToolUnknown")
            .rejection("Sdable MCP tools are unavailable during history replay")
            .into());
    }
    let invocation = agents::ToolInvocation::from_bridge(session_id, request)
        .map_err(|error| sdable_core::error::ErrorScope::named("agentToolFailed").capture(error))?;
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        agents::with_tool_invocation(invocation, || {
            (tool.handler)(
                request
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({})),
            )
        })
    }))
    .map_err(|payload| {
        let mut error = crate::response::unwind::panic_failure_in(
            sdable_core::error::ErrorScope::named("agentToolPanicked"),
            "mcpToolInvocation",
            payload,
        );
        error.context["sessionId"] = session_id.into();
        error.context["toolName"] = request.get("name").cloned().unwrap_or(Value::Null);
        crate::runtime_log::host_diagnostics::record(&mut error);
        error
    })??;
    Ok(BridgeReply::Result(serde_json::to_value(outcome)?))
}

fn bridge_tool_definition(tool: &agents::DynamicTool) -> Value {
    json!({
        "name": tool.name.as_str(),
        "description": tool.description,
        "inputSchema": provider_tool_schema(&tool.input_schema),
        "outputSchema": agents::tool_output_schema(),
        "annotations": tool.effects.annotations(),
    })
}

fn provider_tool_schema(schema: &Value) -> Value {
    let mut schema = schema.clone();
    if let Some(object) = schema.as_object_mut() {
        for key in ["oneOf", "anyOf", "allOf", "if", "then", "else"] {
            object.remove(key);
        }
    }
    schema
}

fn project_failure(
    mut primary: ScopedError,
    report: Option<&mcp_registry::FailureReporter>,
    projector: impl FnOnce(ScopedError) -> Value + std::panic::UnwindSafe,
) -> BridgeResponse {
    let input = primary.clone();
    match crate::response::unwind::sync(
        "mcpResponseProjection",
        std::panic::AssertUnwindSafe(move || projector(input)),
    ) {
        Ok(response) => {
            let primary = report_failure(report, primary);
            BridgeResponse {
                reply: BridgeReply::Result(response),
                primary: Some(primary),
            }
        }
        Err(projection_failure) => {
            primary.handling_failed(projection_failure);
            crate::runtime_log::host_diagnostics::record(&mut primary);
            let fallback = json!(crate::response::native::minimal_failure(&primary));
            let mut data = fallback["data"].clone();
            data["code"] = fallback["code"].clone();
            let primary = report_failure(report, primary);
            BridgeResponse {
                reply: BridgeReply::Result(json!(agents::ToolOutcome::failed(
                    "Tool result projection failed; execution outcome remains unconfirmed",
                    Some(data)
                ))),
                primary: Some(primary),
            }
        }
    }
}

#[cfg(test)]
mod tests;

fn failure_outcome(error: ScopedError) -> Value {
    let message = if error.technical_detail.trim().is_empty() {
        crate::i18n::response_message(
            sdable_core::session_context::OutputLocale::EnUs,
            error.code.get(),
        )
    } else {
        &error.technical_detail
    };
    let mut data = error.diagnostic_data();
    data["code"] = json!(error.code.get());
    json!(agents::ToolOutcome::failed(message, Some(data)))
}

fn report_failure(
    report: Option<&mcp_registry::FailureReporter>,
    mut error: ScopedError,
) -> ScopedError {
    if let Some(report) = report {
        report(error)
    } else {
        crate::runtime_log::host_diagnostics::record(&mut error);
        error
    }
}
