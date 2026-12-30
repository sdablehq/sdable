use sdable_core::session::{
    SessionMessagePart, SessionMessagePartKind, SessionMessagePartStatus, SessionToolContent,
};
use serde_json::Value;

pub const TOOL_ARGUMENT_BYTES: usize = 16 * 1024;
pub const TOOL_RESULT_BYTES: usize = 64 * 1024;
pub const TURN_TOOL_BYTES: usize = 256 * 1024;
const TOOL_CONTENT_ITEMS: usize = 128;

const REDACTED: &str = "[redacted by Sdable]";
const IMAGE_ATTACHMENT: &str = "[image attachment omitted from transcript text]";

fn sensitive_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase().replace('-', "_");
    if [
        "_api_key",
        "_apikey",
        "_access_token",
        "_refresh_token",
        "_client_secret",
        "_private_key",
        "_password",
    ]
    .iter()
    .any(|suffix| lower.ends_with(suffix))
    {
        return true;
    }
    matches!(
        lower.replace('_', "").as_str(),
        "authorization"
            | "apikey"
            | "accesstoken"
            | "refreshtoken"
            | "token"
            | "password"
            | "cookie"
            | "setcookie"
            | "privatekey"
            | "clientsecret"
    )
}

pub fn redact(value: &Value) -> Value {
    match value {
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(key, value)| {
                    (
                        key.clone(),
                        if sensitive_key(key) {
                            Value::String(REDACTED.to_string())
                        } else if key == "data"
                            && object
                                .get("mimeType")
                                .and_then(Value::as_str)
                                .is_some_and(|mime| mime.starts_with("image/"))
                        {
                            Value::String(IMAGE_ATTACHMENT.to_string())
                        } else {
                            redact(value)
                        },
                    )
                })
                .collect(),
        ),
        Value::Array(values) => Value::Array(values.iter().map(redact).collect()),
        Value::String(value) if value.starts_with("data:image/") && value.contains(";base64,") => {
            Value::String(IMAGE_ATTACHMENT.to_string())
        }
        _ => value.clone(),
    }
}

fn truncate_utf8(value: &str, limit: usize) -> (String, bool) {
    if value.len() <= limit {
        return (value.to_string(), false);
    }
    let mut end = limit;
    while end > 0 && !value.is_char_boundary(end) {
        end -= 1;
    }
    (value[..end].to_string(), true)
}

fn truncate_recent_utf8(value: &str, limit: usize) -> (String, bool) {
    if value.len() <= limit {
        return (value.to_string(), false);
    }
    const MARKER: &str = "\n[earlier output omitted]\n";
    if limit <= MARKER.len() {
        return truncate_utf8(value, limit);
    }
    let available = limit - MARKER.len();
    let (head, _) = truncate_utf8(value, available / 3);
    let mut start = value.len().saturating_sub(available - head.len());
    while start < value.len() && !value.is_char_boundary(start) {
        start += 1;
    }
    (format!("{head}{MARKER}{}", &value[start..]), true)
}

pub fn project_tool_value(value: &Value, limit: usize) -> (String, bool) {
    truncate_utf8(&redact(value).to_string(), limit)
}

pub fn project_structured_tool_text(text: &str) -> String {
    if let Value::String(safe) = redact(&Value::String(text.to_owned()))
        && safe != text
    {
        return safe;
    }
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return text.to_owned();
    };
    let safe = redact(&value);
    if safe == value {
        text.to_owned()
    } else {
        safe.to_string()
    }
}

pub fn project_tool_text(value: &str, limit: usize) -> (String, bool) {
    truncate_recent_utf8(value, limit)
}

fn content_bytes(content: &[SessionToolContent]) -> usize {
    let text_only = content
        .iter()
        .map(|item| match item {
            SessionToolContent::Image { .. } => SessionToolContent::Image {
                source: String::new(),
            },
            SessionToolContent::Resource {
                uri,
                mime_type,
                text,
                image: Some(_),
            } => SessionToolContent::Resource {
                uri: uri.clone(),
                mime_type: mime_type.clone(),
                text: text.clone(),
                image: Some(String::new()),
            },
            _ => item.clone(),
        })
        .collect::<Vec<_>>();
    serde_json::to_vec(&text_only).map_or(usize::MAX, |json| json.len())
}

fn keeps_bytes_outside_text_budget(item: &SessionToolContent) -> bool {
    match item {
        SessionToolContent::Image { .. }
        | SessionToolContent::Audio
        | SessionToolContent::ResourceLink { .. } => true,
        SessionToolContent::Resource { text, .. } => text.is_none(),
        _ => false,
    }
}

fn fit_field(
    item: &mut SessionToolContent,
    previous: &[SessionToolContent],
    original: &str,
    limit: usize,
    set: impl Fn(&mut SessionToolContent, String),
) {
    let mut boundaries: Vec<usize> = original.char_indices().map(|(index, _)| index).collect();
    boundaries.push(original.len());
    let mut low = 0;
    let mut high = boundaries.len();
    while low + 1 < high {
        let mid = (low + high) / 2;
        set(item, original[..boundaries[mid]].to_owned());
        let mut trial = previous.to_vec();
        trial.push(item.clone());
        if content_bytes(&trial) <= limit {
            low = mid;
        } else {
            high = mid;
        }
    }
    set(item, original[..boundaries[low]].to_owned());
}

fn bound_content(content: &mut Vec<SessionToolContent>, limit: usize) -> (usize, bool) {
    let original_bytes = content_bytes(content);
    if original_bytes <= limit {
        return (original_bytes, false);
    }
    let mut kept = Vec::new();
    for original in content.iter() {
        if keeps_bytes_outside_text_budget(original) {
            kept.push(original.clone());
            continue;
        }
        let mut trial = kept.clone();
        trial.push(original.clone());
        if content_bytes(&trial) <= limit {
            kept.push(original.clone());
            continue;
        }
        let mut item = original.clone();
        match &mut item {
            SessionToolContent::Text { text } => {
                let value = std::mem::take(text);
                fit_field(&mut item, &kept, &value, limit, |item, value| {
                    if let SessionToolContent::Text { text } = item {
                        *text = value;
                    }
                });
            }
            SessionToolContent::Diff {
                old_text, new_text, ..
            } => {
                let old = old_text.take();
                let new = std::mem::take(new_text);
                if let Some(old) = old {
                    fit_field(&mut item, &kept, &old, limit, |item, value| {
                        if let SessionToolContent::Diff { old_text, .. } = item {
                            *old_text = Some(value);
                        }
                    });
                }
                fit_field(&mut item, &kept, &new, limit, |item, value| {
                    if let SessionToolContent::Diff { new_text, .. } = item {
                        *new_text = value;
                    }
                });
            }
            SessionToolContent::Resource {
                text: Some(text), ..
            } => {
                let value = std::mem::take(text);
                fit_field(&mut item, &kept, &value, limit, |item, value| {
                    if let SessionToolContent::Resource { text, .. } = item {
                        *text = Some(value);
                    }
                });
            }
            _ => {}
        }
        trial = kept.clone();
        trial.push(item);
        if content_bytes(&trial) <= limit {
            kept = trial;
        }
        break;
    }
    let used = if kept.is_empty() && limit < 2 {
        0
    } else {
        content_bytes(&kept)
    };
    *content = kept;
    (used, true)
}

pub fn enforce_turn_tool_budget(parts: &mut [SessionMessagePart]) {
    let mut remaining = TURN_TOOL_BYTES;
    for part in parts.iter_mut().rev().filter(|part| {
        part.kind == SessionMessagePartKind::ToolCall
            && part.status == SessionMessagePartStatus::Complete
    }) {
        if let Some(result) = part.result.take() {
            let limit = remaining.min(TOOL_RESULT_BYTES);
            let (result, truncated) = truncate_recent_utf8(&result, limit);
            remaining = remaining.saturating_sub(result.len());
            part.result = Some(result);
            part.result_truncated |= truncated;
        }
        if let Some(data) = part.tool_data.as_mut() {
            if let Some(content) = data.content.as_mut() {
                if content.len() > TOOL_CONTENT_ITEMS {
                    content.truncate(TOOL_CONTENT_ITEMS);
                    data.content_truncated = true;
                }
                let limit = remaining.min(TOOL_RESULT_BYTES);
                let (used, truncated) = bound_content(content, limit);
                remaining = remaining.saturating_sub(used);
                data.content_truncated |= truncated;
                if used == 0 {
                    data.content = None;
                }
            }
        }
        if let Some(arguments) = part.arguments.take() {
            let limit = remaining.min(TOOL_ARGUMENT_BYTES);
            let (arguments, truncated) = truncate_utf8(&arguments, limit);
            remaining = remaining.saturating_sub(arguments.len());
            part.arguments = Some(arguments);
            part.arguments_truncated |= truncated;
        }
    }
}

#[cfg(test)]
mod tests;
