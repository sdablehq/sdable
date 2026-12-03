use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::session::{
    SessionToolContent, SessionToolData, SessionToolKind, SessionToolLocation,
};

const IDENTITY_BYTES: usize = 1024;
const MAX_LOCATIONS: usize = 128;

fn bounded(value: &str) -> Result<String, ErrorInput> {
    if value.len() > IDENTITY_BYTES {
        return Err("ACP tool identity or location exceeds limit".into());
    }
    Ok(value.to_owned())
}

fn identity(
    data: &mut Option<String>,
    value: Option<&Value>,
    label: &str,
) -> Result<(), ErrorInput> {
    let Some(value) = value.filter(|value| !value.is_null()) else {
        return Ok(());
    };
    let value = value
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("ACP {label} is invalid"))
        .map_err(sdable_core::error::ErrorInput::message)?;
    let value = bounded(value)?;
    if data.as_ref().is_some_and(|previous| previous != &value) {
        return Err(sdable_core::error::ErrorInput::message(format!(
            "ACP {label} conflicts for the same toolCallId"
        )));
    }
    *data = Some(value);
    Ok(())
}

fn parse_kind(value: &Value) -> Result<SessionToolKind, ErrorInput> {
    let kind = value.as_str().ok_or("ACP tool kind is invalid")?;
    Ok(match kind {
        "read" => SessionToolKind::Read,
        "edit" => SessionToolKind::Edit,
        "delete" => SessionToolKind::Delete,
        "move" => SessionToolKind::Move,
        "search" => SessionToolKind::Search,
        "execute" => SessionToolKind::Execute,
        "think" => SessionToolKind::Think,
        "fetch" => SessionToolKind::Fetch,
        "switch_mode" => SessionToolKind::SwitchMode,
        "other" => SessionToolKind::Other,
        _ => SessionToolKind::Unknown,
    })
}

fn parse_content(value: &Value) -> Result<Vec<SessionToolContent>, ErrorInput> {
    let items = value.as_array().ok_or("ACP tool content is not an array")?;
    let mut parsed = Vec::new();
    for item in items {
        let wrapped = item.get("type").and_then(Value::as_str) == Some("content");
        let item = if wrapped {
            item.get("content").unwrap_or(item)
        } else {
            item
        };
        match (wrapped, item.get("type").and_then(Value::as_str)) {
            (true, Some("text")) => {
                let text = item
                    .get("text")
                    .and_then(Value::as_str)
                    .ok_or("ACP text content omitted text")?;
                parsed.push(SessionToolContent::Text {
                    text: agents::project_structured_tool_text(text),
                });
            }
            (true, Some("image" | "audio" | "resource_link" | "resource")) => {
                parsed.push(super::content_blocks::parse(item)?.into());
            }
            (false, Some("diff")) => {
                let path = bounded(
                    item.get("path")
                        .and_then(Value::as_str)
                        .ok_or("ACP diff content omitted path")?,
                )?;
                let old_text = match item.get("oldText") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(text)) => Some(text.clone()),
                    _ => return Err("ACP diff oldText is invalid".into()),
                };
                let new_text = item
                    .get("newText")
                    .and_then(Value::as_str)
                    .ok_or("ACP diff content omitted newText")?
                    .to_owned();
                parsed.push(SessionToolContent::Diff {
                    path,
                    old_text,
                    new_text,
                });
            }
            _ => {}
        }
    }
    Ok(parsed)
}

fn parse_locations(value: &Value) -> Result<Vec<SessionToolLocation>, ErrorInput> {
    let items = value
        .as_array()
        .ok_or("ACP tool locations is not an array")?;
    if items.len() > MAX_LOCATIONS {
        return Err("ACP tool locations exceeds limit".into());
    }
    items
        .iter()
        .map(|item| {
            let path = bounded(
                item.get("path")
                    .and_then(Value::as_str)
                    .ok_or("ACP tool location omitted path")?,
            )?;
            let line = item
                .get("line")
                .filter(|line| !line.is_null())
                .map(|line| line.as_u64().ok_or("ACP tool location line is invalid"))
                .transpose()?;
            Ok(SessionToolLocation { path, line })
        })
        .collect()
}

pub(super) fn merge_tool_data(
    existing: &mut Option<SessionToolData>,
    update: &Value,
    provider: AcpProviderId,
) -> Result<(), ErrorInput> {
    let (name, parent) = provider_definition(provider).local.tool_metadata(update);
    if name.is_none_or(Value::is_null)
        && parent.is_none_or(Value::is_null)
        && update.get("kind").is_none_or(Value::is_null)
        && update.get("content").is_none_or(Value::is_null)
        && update.get("locations").is_none_or(Value::is_null)
    {
        return Ok(());
    }
    let data = existing.get_or_insert_with(SessionToolData::default);
    identity(&mut data.name, name, "tool name")?;
    identity(&mut data.parent_tool_call_id, parent, "parentToolCallId")?;
    if let Some(kind) = update.get("kind").filter(|value| !value.is_null()) {
        let kind = parse_kind(kind)?;
        data.kind = Some(kind);
    }
    if let Some(content) = update.get("content").filter(|value| !value.is_null()) {
        data.content = Some(parse_content(content)?);
        data.content_truncated = false;
    }
    if let Some(locations) = update.get("locations").filter(|value| !value.is_null()) {
        data.locations = Some(parse_locations(locations)?);
    }
    Ok(())
}
