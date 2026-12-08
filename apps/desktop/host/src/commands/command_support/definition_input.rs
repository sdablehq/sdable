use crate::commands::definition_validation::rejection_at;
use sdable_core::{authority::DefinitionDocuments, error::ErrorInput};
use serde_json::Value;

pub(in crate::commands) fn validate_shape(
    value: &Value,
    schema: &Value,
    path: &str,
) -> Result<(), ErrorInput> {
    let fail = |message| rejection_at(if path.is_empty() { "definition" } else { path }, message);
    match schema["type"].as_str() {
        Some("object") => {
            let object = value
                .as_object()
                .ok_or_else(|| fail("Expected an object"))?;
            let child_path = |field: &str| {
                if path.is_empty() {
                    field.to_owned()
                } else {
                    format!("{path}.{field}")
                }
            };
            for field in schema["required"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                if !object.contains_key(field) {
                    return Err(rejection_at(
                        &child_path(field),
                        "Required material is missing",
                    ));
                }
            }
            for (field, child) in object {
                let field_path = child_path(field);
                let field_schema = schema["properties"]
                    .get(field)
                    .ok_or_else(|| rejection_at(&field_path, "Unknown input field"))?;
                validate_shape(child, field_schema, &field_path)?;
            }
        }
        Some("array") => {
            let array = value.as_array().ok_or_else(|| fail("Expected an array"))?;
            if schema["minItems"]
                .as_u64()
                .is_some_and(|min| (array.len() as u64) < min)
            {
                return Err(fail("Expected a nonempty array"));
            }
            for (index, child) in array.iter().enumerate() {
                validate_shape(child, &schema["items"], &format!("{path}[{index}]"))?;
            }
        }
        Some("string") => {
            let text = value.as_str().ok_or_else(|| fail("Expected a string"))?;
            if schema["minLength"].as_u64() == Some(1) && text.is_empty() {
                return Err(fail("Expected a nonempty string"));
            }
        }
        Some("integer") if value.as_i64().is_none() && value.as_u64().is_none() => {
            return Err(fail("Expected an integer"));
        }
        Some("boolean") if !value.is_boolean() => return Err(fail("Expected a boolean")),
        _ => {}
    }
    if schema
        .get("const")
        .is_some_and(|expected| expected != value)
        || schema["enum"]
            .as_array()
            .is_some_and(|choices| !choices.contains(value))
    {
        return Err(fail("Value is not permitted by this tool"));
    }
    Ok(())
}

pub(in crate::commands) fn validate_document_paths(
    documents: &DefinitionDocuments,
    path: &str,
) -> Result<(), ErrorInput> {
    for (index, document) in documents.contexts.iter().enumerate() {
        if !sdable_core::openspec::valid_context_id(&document.context) {
            return Err(rejection_at(
                &format!("{path}.contexts[{index}].context"),
                "Expected an exact first-level Context id",
            ));
        }
    }
    for (index, document) in documents.specs.iter().enumerate() {
        if !sdable_core::action::definition_plan::valid_capability_path(&document.capability) {
            return Err(rejection_at(
                &format!("{path}.specs[{index}].capability"),
                "Expected an exact capability key",
            ));
        }
    }
    for (index, document) in documents.files.iter().enumerate() {
        if document.path.trim() != document.path
            || !sdable_core::session::valid_document_file_path(&document.path)
        {
            return Err(rejection_at(
                &format!("{path}.files[{index}].path"),
                "Expected an exact Change-relative POSIX file path",
            ));
        }
    }
    sdable_core::session::validate_document_file_paths(&documents.files).map_err(
        |(index, message)| rejection_at(&format!("{path}.files[{index}].path"), message),
    )?;
    Ok(())
}
