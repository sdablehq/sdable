use serde_json::Value;

pub(super) fn permission_presentation(
    request: &crate::agents::AgentPermissionRequest,
) -> Option<Value> {
    use serde_json::json;
    let call = &request.tool_call;
    let raw = call.get("rawInput").unwrap_or(&Value::Null);
    let permission = request.additional.get("_meta").and_then(|meta| {
        meta.get("permission")
            .or_else(|| meta.pointer("/jetbrains/air/permission"))
    });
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

pub(super) fn text(value: Option<&Value>) -> Option<&str> {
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
