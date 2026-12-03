use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::session::SessionContentBlock;

pub(super) const STANDARD_BLOCK_TYPES: [&str; 4] = ["image", "audio", "resource_link", "resource"];

pub(super) fn is_standard(value: &Value) -> bool {
    value
        .get("type")
        .and_then(Value::as_str)
        .is_some_and(|kind| STANDARD_BLOCK_TYPES.contains(&kind))
}

fn required_string<'a>(value: &'a Value, field: &str, label: &str) -> Result<&'a str, ErrorInput> {
    value
        .get(field)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .ok_or_else(|| ErrorInput::message(format!("ACP {label} omitted {field}")))
}

fn optional_string(value: &Value, field: &str, label: &str) -> Result<Option<String>, ErrorInput> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(ErrorInput::message(format!(
            "ACP {label} {field} is invalid"
        ))),
    }
}

fn image_source(value: &Value) -> Result<String, ErrorInput> {
    let data = value
        .get("data")
        .and_then(Value::as_str)
        .filter(|data| !data.is_empty());
    let mime = value
        .get("mimeType")
        .and_then(Value::as_str)
        .filter(|mime| !mime.is_empty());
    if let (Some(data), Some(mime)) = (data, mime) {
        return Ok(format!("data:{mime};base64,{data}"));
    }
    value
        .get("uri")
        .and_then(Value::as_str)
        .filter(|uri| !uri.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "ACP image content omitted data and uri".into())
}

fn resource_block(value: &Value) -> Result<SessionContentBlock, ErrorInput> {
    let resource = value
        .get("resource")
        .ok_or("ACP resource content omitted resource")?;
    let uri = required_string(resource, "uri", "resource content")?.to_owned();
    let mime_type = optional_string(resource, "mimeType", "resource content")?;
    let text = optional_string(resource, "text", "resource content")?;
    let blob = optional_string(resource, "blob", "resource content")?;
    let image = if text.is_none() {
        blob.zip(
            mime_type
                .as_deref()
                .filter(|mime| mime.starts_with("image/")),
        )
        .map(|(blob, mime)| format!("data:{mime};base64,{blob}"))
    } else {
        None
    };
    Ok(SessionContentBlock::Resource {
        uri,
        mime_type,
        text,
        image,
    })
}

pub(super) fn parse(value: &Value) -> Result<SessionContentBlock, ErrorInput> {
    match value.get("type").and_then(Value::as_str) {
        Some("image") => Ok(SessionContentBlock::Image {
            source: image_source(value)?,
        }),
        Some("audio") => Ok(SessionContentBlock::Audio),
        Some("resource_link") => Ok(SessionContentBlock::ResourceLink {
            name: required_string(value, "name", "resource link")?.to_owned(),
            uri: required_string(value, "uri", "resource link")?.to_owned(),
        }),
        Some("resource") => resource_block(value),
        Some(other) => Err(ErrorInput::message(format!(
            "unsupported ACP content block: {other}"
        ))),
        None => Err("ACP content block omitted type".into()),
    }
}
