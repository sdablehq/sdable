use super::permission_presentation::text;
use serde_json::Value;

pub(in crate::agent_runtime) fn observed_call(update: &Value) -> Option<(&str, &str, &str)> {
    if update.get("sessionUpdate").and_then(Value::as_str) != Some("tool_call")
        || update
            .pointer("/_meta/is_mcp_tool_call")
            .and_then(Value::as_bool)
            != Some(true)
    {
        return None;
    }
    let call_id = update
        .get("toolCallId")?
        .as_str()
        .filter(|id| !id.is_empty())?;
    let server = update.pointer("/rawInput/server")?.as_str()?;
    let tool = update.pointer("/rawInput/tool")?.as_str()?;
    (!server.is_empty() && !tool.is_empty()).then_some((call_id, server, tool))
}

pub(super) fn tool_identity(update: &Value) -> Option<(&str, &str)> {
    let (id, server, tool) = observed_call(update)?;
    (server == "sdable").then_some((id, tool))
}

pub(super) fn approval(request: &Value) -> bool {
    request
        .pointer("/params/_meta/is_mcp_tool_approval")
        .and_then(Value::as_bool)
        == Some(true)
}

pub(super) fn permission_options(request: &crate::agents::AgentPermissionRequest) -> Option<Value> {
    if request
        .additional
        .get("_meta")?
        .get("is_mcp_tool_approval")?
        .as_bool()
        != Some(true)
    {
        return None;
    }
    let ids: std::collections::BTreeSet<_> = request
        .options
        .iter()
        .map(|option| option.option_id.as_str())
        .collect();
    let labels = [
        ("allow_always", "始终允许", "Always allow", "persistent"),
        ("allow_once", "仅本次允许", "Allow once", "default"),
        ("cancel", "取消工具调用", "Cancel tool call", "default"),
        (
            "allow_session",
            "允许此对话",
            "Allow for this conversation",
            "session",
        ),
    ];
    if !ids.contains("allow_session")
        || ids.len() != request.options.len()
        || ids
            .iter()
            .any(|id| !labels.iter().any(|(known, _, _, _)| id == known))
    {
        return None;
    }
    Some(Value::Array(labels.iter().filter(|(id,_,_,_)| ids.contains(id)).map(|(id,zh,en,role)|
        serde_json::json!({"optionId":id,"labelZh":zh,"labelEn":en,"role":role,"description":request.options.iter().find(|option| option.option_id == *id).and_then(|option| text(option.additional.get("description")))})).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn codex_options_keep_the_existing_order_and_reject_unknown_contracts() {
        let mut wire = json!({"toolCall":{"toolCallId":"call"}, "_meta":{"is_mcp_tool_approval":true},
            "options":(["allow_once","allow_session","allow_always","cancel"].map(|id|
                json!({"optionId":id,"kind":"allow_once","name":id})))});
        let parse = |wire: &Value| serde_json::from_value(wire.clone()).unwrap();
        let display = permission_options(&parse(&wire)).unwrap();
        assert_eq!(
            display
                .as_array()
                .unwrap()
                .iter()
                .map(|value| value["optionId"].as_str().unwrap())
                .collect::<Vec<_>>(),
            vec!["allow_always", "allow_once", "cancel", "allow_session"]
        );
        assert_eq!(display[0]["labelZh"], "始终允许");
        wire["options"][0]["optionId"] = json!("future-option");
        assert!(permission_options(&parse(&wire)).is_none());
    }
}

pub(super) fn normalize_options(options: &mut [crate::agents::AgentPermissionOption]) {
    for option in options {
        let description = text(
            option
                .additional
                .get("_meta")
                .and_then(|meta| meta.pointer("/permission/description")),
        )
        .or_else(|| text(option.additional.get("description")))
        .map(str::to_owned);
        if let Some(description) = description {
            option
                .additional
                .insert("description".into(), Value::String(description));
        }
    }
}
