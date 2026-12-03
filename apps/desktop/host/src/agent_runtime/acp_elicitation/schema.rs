use super::*;
use crate::agent_runtime::capabilities::FormSchema;

pub(super) fn form(mut schema: Value) -> Result<FormSchema, ErrorInput> {
    let root = schema
        .as_object_mut()
        .ok_or_else(|| invalid("Form schema must be an object"))?;
    root.remove("_meta");
    let properties = root
        .get_mut("properties")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| invalid("Form schema properties are missing"))?;
    for (key, field) in properties {
        let field = field
            .as_object_mut()
            .ok_or_else(|| invalid("Form field must be an object"))?;
        if field
            .get("_meta")
            .and_then(|meta| meta.pointer("/codex/isSecret"))
            == Some(&Value::Bool(true))
        {
            return Err(invalid("Sensitive native input requires URL mode"));
        }
        field.remove("_meta");
        field.entry("title").or_insert_with(|| json!(key));
        if let Some(options) = field.remove("oneOf") {
            if field.get("type").and_then(Value::as_str) != Some("string")
                || field.contains_key("enum")
            {
                return Err(invalid(
                    "Titled choices require one string selection schema",
                ));
            }
            let options = options
                .as_array()
                .ok_or_else(|| invalid("Titled choices must be an array"))?;
            let mut choices = Vec::new();
            let mut descriptions = Vec::new();
            for option in options {
                let option = option
                    .as_object()
                    .ok_or_else(|| invalid("Titled choice must be an object"))?;
                if option
                    .keys()
                    .any(|key| !matches!(key.as_str(), "const" | "title" | "description" | "_meta"))
                {
                    return Err(invalid("Unsupported titled choice constraint"));
                }
                let value = option
                    .get("const")
                    .and_then(Value::as_str)
                    .ok_or_else(|| invalid("Titled choice requires its string value"))?;
                let title = option
                    .get("title")
                    .and_then(Value::as_str)
                    .ok_or_else(|| invalid("Titled choice requires its display title"))?;
                let description = match option.get("description") {
                    None => None,
                    Some(Value::String(value)) => Some(value.as_str()),
                    _ => return Err(invalid("Titled choice description must be text")),
                };
                if title != value || description.is_some() {
                    descriptions.push(format!(
                        "{title} ({value}){}",
                        description
                            .map(|text| format!(": {text}"))
                            .unwrap_or_default()
                    ));
                }
                choices.push(json!(value));
            }
            if !descriptions.is_empty() {
                let original = match field.get("description") {
                    None | Some(Value::Null) => "",
                    Some(Value::String(value)) => value.as_str(),
                    _ => return Err(invalid("Form description must be text")),
                };
                let guidance = descriptions.join("\n");
                field.insert(
                    "description".into(),
                    json!(if original.is_empty() {
                        guidance
                    } else {
                        format!("{original}\n{guidance}")
                    }),
                );
            }
            field.insert("enum".into(), Value::Array(choices));
        }
    }
    serde_json::from_value(schema).map_err(|error| invalid(error.to_string()))
}
