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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn claude_names_and_parent_are_normalized_without_titles_or_other_servers() {
        let update = json!({"sessionUpdate":"tool_call","toolCallId":"call","title":"Misleading",
            "_meta":{"claudeCode":{"toolName":"mcp__sdable__sdable_read_context","parentToolUseId":"parent"}}});
        assert_eq!(
            tool_identity(&update),
            Some(("call", "sdable_read_context"))
        );
        let (name, parent) = metadata(&update);
        assert_eq!(
            name.and_then(Value::as_str),
            Some("mcp__sdable__sdable_read_context")
        );
        assert_eq!(parent.and_then(Value::as_str), Some("parent"));
        let mut other = update.clone();
        other["_meta"]["claudeCode"]["toolName"] = json!("mcp__another__sdable_read_context");
        assert_eq!(tool_identity(&other), None);
        let request = serde_json::from_value(json!({"toolCall":update,"options":[]})).unwrap();
        assert_eq!(permission_identity(&request), Some("sdable_read_context"));
    }
}
