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

fn text(value: Option<&Value>) -> Option<&str> {
    value
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
}

fn readable(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(value) if !value.trim().is_empty() => Some(value.clone()),
        Value::Array(values) if !values.is_empty() => values
            .iter()
            .map(|value| readable(Some(value)))
            .collect::<Option<Vec<_>>>()
            .map(|values| values.join("\n")),
        _ => None,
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

pub(super) fn presentation(request: &crate::agents::AgentPermissionRequest) -> Option<Value> {
    use serde_json::json;
    let call = &request.tool_call;
    let raw = call.get("rawInput").unwrap_or(&Value::Null);
    let permission = request
        .additional
        .get("_meta")
        .and_then(|meta| meta.get("permission"));
    let from = |key| readable(call.get(key)).or_else(|| readable(raw.get(key)));
    let mut body = Vec::new();
    if let Some(content) = call.get("content").and_then(Value::as_array) {
        for block in content {
            let value = if block.get("type").and_then(Value::as_str) == Some("text") {
                text(block.get("text"))
            } else if block.pointer("/content/type").and_then(Value::as_str) == Some("text") {
                text(block.pointer("/content/text"))
            } else {
                None
            };
            if let Some(value) = value
                && !body.iter().any(|old| old == value)
            {
                body.push(value.to_owned());
            }
        }
    }
    if body.is_empty()
        && let Some(value) = text(raw.get("description"))
            .or_else(|| text(raw.get("message")))
            .or_else(|| text(call.get("title")))
    {
        body.push(value.to_owned());
    }
    let scope = call
        .get("additionalPermissions")
        .filter(|value| !value.is_null())
        .or_else(|| {
            raw.get("additionalPermissions")
                .filter(|value| !value.is_null())
        })
        .or_else(|| call.get("permissions").filter(|value| !value.is_null()))
        .or_else(|| raw.get("permissions"));
    let filesystem = scope.and_then(|scope| scope.get("fileSystem"));
    let access_paths = |access: &str, legacy: Option<&Value>| {
        let mut paths: Vec<String> = readable(legacy).into_iter().collect();
        for entry in filesystem
            .and_then(|fs| fs.get("entries"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if entry.get("access").and_then(Value::as_str) != Some(access) {
                continue;
            }
            let path = match entry.pointer("/path/type").and_then(Value::as_str) {
                Some("path") => text(entry.pointer("/path/path")),
                Some("glob_pattern") => text(entry.pointer("/path/pattern")),
                _ => None,
            };
            if let Some(path) = path
                && !paths.iter().any(|old| old == path)
            {
                paths.push(path.to_owned());
            }
        }
        (!paths.is_empty()).then(|| paths.join("\n"))
    };
    let locations = call
        .get("locations")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|location| {
            let path = text(location.get("path"))?;
            Some(match location.get("line").filter(|line| line.is_number()) {
                Some(line) => format!("{path}:{line}"),
                None => path.to_owned(),
            })
        })
        .collect::<Vec<_>>()
        .join("\n");
    if let Some(arguments) = raw.get("arguments").filter(|value| !value.is_null()) {
        let (projected, _) =
            crate::agents::project_tool_value(arguments, crate::agents::TOOL_ARGUMENT_BYTES);
        body.push(projected.to_string());
    }
    let sections = [
        (
            "reason",
            text(permission.and_then(|p| p.get("description"))).map(str::to_owned),
        ),
        ("command", from("command")),
        ("cwd", from("cwd")),
        (
            "path",
            from("path").or_else(|| (!locations.is_empty()).then_some(locations)),
        ),
        ("url", from("url")),
        ("environment", from("environmentId")),
        ("permissions", readable(scope)),
        (
            "read",
            access_paths(
                "read",
                filesystem
                    .and_then(|fs| fs.get("read"))
                    .filter(|value| !value.is_null())
                    .or_else(|| scope.and_then(|scope| scope.get("read"))),
            ),
        ),
        (
            "write",
            access_paths(
                "write",
                filesystem
                    .and_then(|fs| fs.get("write"))
                    .filter(|value| !value.is_null())
                    .or_else(|| scope.and_then(|scope| scope.get("write"))),
            ),
        ),
        ("deny", access_paths("deny", None)),
        (
            "network",
            scope
                .and_then(|scope| scope.pointer("/network/enabled"))
                .and_then(Value::as_bool)
                .map(|enabled| if enabled { "enabled" } else { "disabled" }.to_owned()),
        ),
    ]
    .into_iter()
    .filter_map(|(key, value)| {
        value
            .filter(|value| !body.contains(value))
            .map(|value| (key, value))
    })
    .collect::<Vec<_>>();
    Some(
        json!({"source":text(raw.get("serverName")).or_else(|| text(raw.get("server"))).or_else(|| text(call.get("serverName"))),"body":body,"sections":sections}),
    )
}

#[cfg(test)]
mod presentation_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn permission_projection_preserves_reason_paths_scope_and_native_option_description() {
        let mut request: crate::agents::AgentPermissionRequest = serde_json::from_value(json!({
            "toolCall":{"toolCallId":"call","title":"Run command","rawInput":{
                "serverName":"local","command":["cargo","check"],"cwd":"/workspace",
                "additionalPermissions":{"fileSystem":{"entries":[
                    {"access":"write","path":{"type":"path","path":"/workspace"}},
                    {"access":"read","path":{"type":"glob_pattern","pattern":"/tmp/**"}}
                ]},"network":{"enabled":true}}}},
            "_meta":{"permission":{"version":1,"title":"Permission","description":"Needs network"},"is_mcp_tool_approval":true},
            "options":[{"optionId":"allow_session","name":"Allow","kind":"allow_always",
                "_meta":{"permission":{"description":"Until this conversation ends"}}}]
        })).unwrap();
        normalize_options(&mut request.options);
        let display = presentation(&request).unwrap();
        assert_eq!(display["source"], "local");
        assert_eq!(display["body"], json!(["Run command"]));
        assert_eq!(
            display["sections"],
            json!([
                ["reason", "Needs network"],
                ["command", "cargo\ncheck"],
                ["cwd", "/workspace"],
                ["read", "/tmp/**"],
                ["write", "/workspace"],
                ["network", "enabled"]
            ])
        );
        assert_eq!(
            request.options[0].additional["description"],
            "Until this conversation ends"
        );
        assert_eq!(
            permission_options(&request).unwrap()[0]["description"],
            "Until this conversation ends"
        );
        request.options[0].option_id = "future-native-option".into();
        assert!(permission_options(&request).is_none());
        assert_eq!(
            request.options[0].additional["description"],
            "Until this conversation ends"
        );
    }
}
