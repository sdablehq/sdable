use sdable_core::error::ErrorInput;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{collections::BTreeSet, sync::Arc};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentPermissionRequest {
    pub tool_call: Value,
    pub options: Vec<AgentPermissionOption>,
    #[serde(flatten)]
    pub additional: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentPermissionOption {
    pub option_id: String,
    pub name: String,
    pub kind: String,
    #[serde(flatten)]
    pub additional: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum AgentPermissionResponse {
    Selected {
        #[serde(rename = "optionId")]
        option_id: String,
    },
    Cancelled,
}

impl<'de> Deserialize<'de> for AgentPermissionResponse {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let value = Value::deserialize(deserializer)?;
        let object = value
            .as_object()
            .ok_or_else(|| D::Error::custom("permission outcome must be an object"))?;
        match object.get("outcome").and_then(Value::as_str) {
            Some("selected") if object.len() == 2 => {
                let option_id = object
                    .get("optionId")
                    .and_then(Value::as_str)
                    .filter(|id| !id.is_empty())
                    .ok_or_else(|| D::Error::custom("selected permission requires optionId"))?;
                Ok(Self::Selected {
                    option_id: option_id.to_string(),
                })
            }
            Some("cancelled") if object.len() == 1 => Ok(Self::Cancelled),
            _ => Err(D::Error::custom("invalid or extended permission outcome")),
        }
    }
}

pub type AgentPermissionResponder =
    Box<dyn FnOnce(AgentPermissionResponse) -> Result<(), ErrorInput> + Send>;
pub type AgentPermissionCancellation = Box<dyn FnOnce() + Send>;
pub type AgentPermissionHandler = Arc<
    dyn Fn(
            AgentPermissionRequest,
            AgentPermissionResponder,
        ) -> Result<AgentPermissionCancellation, ErrorInput>
        + Send
        + Sync,
>;

impl AgentPermissionRequest {
    pub fn title(&self) -> Option<&str> {
        self.tool_call.get("title").and_then(Value::as_str)
    }

    pub fn validate(&self) -> Result<(), ErrorInput> {
        let tool_call = self
            .tool_call
            .as_object()
            .ok_or("ACP permission toolCall must be an object")?;
        if !tool_call
            .get("toolCallId")
            .and_then(Value::as_str)
            .is_some_and(|id| !id.is_empty())
        {
            return Err("ACP permission toolCall omitted its toolCallId".into());
        }
        for field in ["title", "kind", "status"] {
            if tool_call.get(field).is_some_and(|value| !value.is_string()) {
                return Err(sdable_core::error::ErrorInput::message(format!(
                    "ACP permission toolCall {field} must be a string"
                )));
            }
        }
        for field in ["content", "locations"] {
            if tool_call.get(field).is_some_and(|value| !value.is_array()) {
                return Err(sdable_core::error::ErrorInput::message(format!(
                    "ACP permission toolCall {field} must be an array"
                )));
            }
        }
        if tool_call
            .get("_meta")
            .is_some_and(|value| !value.is_object())
            || self
                .additional
                .get("_meta")
                .is_some_and(|value| !value.is_object())
        {
            return Err("ACP permission metadata must be an object".into());
        }
        if self.options.is_empty() {
            return Err("ACP permission request has no options".into());
        }
        let mut ids = BTreeSet::new();
        for option in &self.options {
            if option.option_id.is_empty() || option.name.is_empty() || option.kind.is_empty() {
                return Err("ACP permission option has an empty required field".into());
            }
            if !ids.insert(&option.option_id) {
                return Err(sdable_core::error::ErrorInput::message(format!(
                    "ACP permission optionId is duplicated: {}",
                    option.option_id
                )));
            }
            if option
                .additional
                .get("_meta")
                .is_some_and(|value| !value.is_object())
            {
                return Err("ACP permission option metadata must be an object".into());
            }
        }
        Ok(())
    }

    pub fn validate_response(&self, response: &AgentPermissionResponse) -> Result<(), ErrorInput> {
        self.validate()?;
        if let AgentPermissionResponse::Selected { option_id } = response
            && !self
                .options
                .iter()
                .any(|option| &option.option_id == option_id)
        {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "ACP permission optionId was not offered: {option_id}"
            )));
        }
        Ok(())
    }
}
