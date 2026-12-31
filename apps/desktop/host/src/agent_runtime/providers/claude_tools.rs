use crate::agents::AgentPermissionRequest;
use serde_json::Value;

pub(super) fn metadata(update: &Value) -> (Option<&Value>, Option<&Value>) {
    (
        update
            .get("name")
            .or_else(|| update.pointer("/_meta/claudeCode/toolName")),
        update.pointer("/_meta/claudeCode/parentToolUseId"),
    )
}

pub(super) fn permission_identity(request: &AgentPermissionRequest) -> Option<&str> {
    let name = request
        .tool_call
        .get("name")
        .and_then(Value::as_str)
        .or_else(|| {
            request
                .tool_call
                .pointer("/_meta/claudeCode/toolName")
                .and_then(Value::as_str)
        })
        .or_else(|| {
            request
                .additional
                .get("_meta")?
                .pointer("/claudeCode/toolName")?
                .as_str()
        })?;
    name.strip_prefix("mcp__sdable__")
        .filter(|name| !name.is_empty())
}

pub(super) fn tool_identity(update: &Value) -> Option<(&str, &str)> {
    if update.get("sessionUpdate").and_then(Value::as_str) != Some("tool_call") {
        return None;
    }
    let call = update
        .get("toolCallId")?
        .as_str()
        .filter(|id| !id.is_empty())?;
    let (name, _) = metadata(update);
    let tool = name?
        .as_str()?
        .strip_prefix("mcp__sdable__")
        .filter(|name| !name.is_empty())?;
    Some((call, tool))
}
