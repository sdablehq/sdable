use sdable_core::error::ErrorInput;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolOutcome<T = Value> {
    pub is_error: bool,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<Vec<Value>>,
    #[serde(rename = "_meta", skip_serializing_if = "Option::is_none")]
    pub meta: Option<Value>,
}
impl<T> ToolOutcome<T> {
    pub fn success(message: impl Into<String>, data: T) -> Self {
        Self {
            is_error: false,
            message: message.into(),
            data: Some(data),
            content: None,
            meta: None,
        }
    }
    pub fn failed(message: impl Into<String>, data: Option<T>) -> Self {
        Self {
            is_error: true,
            message: message.into(),
            data,
            content: None,
            meta: None,
        }
    }
}
pub type ToolHandler = Arc<dyn Fn(Value) -> Result<ToolOutcome, ErrorInput> + Send + Sync>;

pub fn tool_handler<T: Into<ToolOutcome> + 'static>(
    run: impl Fn(Value) -> Result<T, ErrorInput> + Send + Sync + 'static,
) -> ToolHandler {
    Arc::new(move |arguments| match run(arguments) {
        Ok(data) => Ok(data.into()),
        Err(error) => ToolOutcome::from_rejection(&error).ok_or(error),
    })
}

pub(crate) fn continue_on_git_change<T: Into<ToolOutcome>>(
    result: Result<T, ErrorInput>,
    instruction: &'static str,
) -> Result<ToolOutcome, ErrorInput> {
    match result {
        Ok(value) => Ok(value.into()),
        Err(error) => {
            let Some(detail) = crate::git::GitMaterialError::material_change(&error) else {
                return Err(error);
            };
            Ok(ToolOutcome::success(
                instruction,
                json!({
                    "status": "continue", "reason": "basisChanged", "detail": detail,
                    "instruction": instruction,
                }),
            ))
        }
    }
}

pub fn output_schema() -> Value {
    json!({"type":"object","required":["message"],"additionalProperties":false,
        "properties":{"message":{"type":"string","minLength":1},"data":{}}})
}

pub use sdable_core::error::OperationRejection as ToolRejection;
pub fn tool_rejection(message: impl Into<String>) -> ErrorInput {
    ErrorInput::source(ToolRejection {
        message: message.into(),
        data: None,
        source: None,
    })
}
pub(crate) fn decode_tool_arguments<T: serde::de::DeserializeOwned>(
    arguments: Value,
    label: &str,
) -> Result<T, ErrorInput> {
    serde_json::from_value(arguments).map_err(|error| {
        let detail = format!("Invalid {label}: {error}");
        tool_rejection_source(ErrorInput::source(error).context(detail))
    })
}

pub fn tool_rejection_source(error: ErrorInput) -> ErrorInput {
    ErrorInput::source(ToolRejection::from_input(error))
}
pub fn tool_rejection_data(message: impl Into<String>, data: Value) -> ErrorInput {
    ErrorInput::source(ToolRejection {
        message: message.into(),
        data: Some(data),
        source: None,
    })
}

impl From<Value> for ToolOutcome {
    fn from(data: Value) -> Self {
        Self::success("success", data)
    }
}
impl ToolOutcome {
    pub(crate) fn from_rejection(error: &ErrorInput) -> Option<Self> {
        let rejection = error.operation_rejection()?;
        let diagnostic = error
            .find_source::<sdable_core::error::ScopedError>()
            .map(|source| source.diagnostic_data());
        let data = match (rejection.data.clone(), diagnostic) {
            (Some(Value::Object(mut fields)), Some(detail))
                if !fields.contains_key("diagnostic") =>
            {
                fields.insert("diagnostic".into(), detail);
                Some(Value::Object(fields))
            }
            (Some(payload), Some(detail)) => Some(json!({"data": payload, "diagnostic": detail})),
            (payload, detail) => payload.or(detail),
        };
        Some(Self::failed(&rejection.message, data))
    }

    pub fn with_content(mut self, content: Vec<Value>) -> Self {
        self.content = Some(content);
        self
    }
    pub fn from_mcp(result: Value) -> Result<Self, ErrorInput> {
        let content = result
            .get("content")
            .and_then(Value::as_array)
            .ok_or_else(|| ErrorInput::from("Upstream MCP result has no content array"))?
            .clone();
        let is_error = result
            .get("isError")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        Ok(Self {
            is_error,
            message: if is_error {
                "Upstream tool did not fulfil the request; inspect the original content"
            } else {
                "success"
            }
            .into(),
            data: result.get("structuredContent").cloned(),
            content: Some(content),
            meta: result.get("_meta").cloned(),
        })
    }
}
