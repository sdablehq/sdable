use crate::{
    authority::DefinitionDocuments,
    error::{ErrorInput, OperationRejection},
};
use serde::{Deserialize, Deserializer, Serialize, de::Error as _};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionRevisionInput {
    pub version: u8,
    pub locale: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "provided"
    )]
    pub title: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "provided"
    )]
    pub description: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "provided_documents"
    )]
    pub documents: Option<DefinitionDocuments>,
}

fn provided<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

fn provided_documents<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<DefinitionDocuments>, D::Error> {
    let raw = serde_json::Value::deserialize(deserializer)?;
    let required = if raw.get("files").is_some() {
        let structured = DefinitionDocuments::STRUCTURED_REQUIRED_FIELDS
            .iter()
            .copied()
            .chain(["contexts"]);
        if let Some(field) = structured
            .into_iter()
            .find(|field| raw.get(*field).is_some())
        {
            return Err(D::Error::custom(format!(
                "documents.files cannot be combined with {field}"
            )));
        }
        DefinitionDocuments::EXTERNAL_REQUIRED_FIELDS.as_slice()
    } else {
        DefinitionDocuments::STRUCTURED_REQUIRED_FIELDS.as_slice()
    };
    if let Some(field) = required.iter().find(|field| raw.get(**field).is_none()) {
        return Err(D::Error::missing_field(field));
    }
    super::definition_review::strict_documents(raw)
        .map(Some)
        .map_err(D::Error::custom)
}

fn invalid(path: &str, message: &str) -> ErrorInput {
    ErrorInput::source(OperationRejection {
        message: message.into(),
        data: Some(serde_json::json!({"issues":[{"path":path,"message":message}]})),
        source: None,
    })
}

pub(crate) fn validate_fields(
    title: Option<&str>,
    description: Option<&str>,
    documents: Option<&DefinitionDocuments>,
) -> Result<(), ErrorInput> {
    if title.is_none() && description.is_none() && documents.is_none() {
        return Err(invalid(
            "title,description,documents",
            "Supply at least one of title, description or documents",
        ));
    }
    for (path, value) in [("title", title), ("description", description)] {
        if value.is_some_and(|value| value.trim().is_empty()) {
            return Err(invalid(
                path,
                &format!("{path} must be nonempty when supplied"),
            ));
        }
    }
    if let Some(documents) = documents {
        super::definition_review::validate_definition_documents(documents)
            .map_err(|message| invalid("documents", &message))?;
    }
    Ok(())
}

impl DefinitionRevisionInput {
    pub fn validate(&self) -> Result<(), ErrorInput> {
        if self.version != 1 {
            return Err(invalid("version", "Definition revision version must be 1"));
        }
        if !matches!(self.locale.as_str(), "zh-CN" | "en-US") {
            return Err(invalid(
                "locale",
                "Definition revision locale must be zh-CN or en-US",
            ));
        }
        validate_fields(
            self.title.as_deref(),
            self.description.as_deref(),
            self.documents.as_ref(),
        )
    }
}

#[cfg(test)]
mod tests;
