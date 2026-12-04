use crate::agents;
use sdable_core::error::ErrorInput;
use serde_json::Value;
use std::{collections::BTreeMap, ffi::OsString};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AcpSessionRestoreMethod {
    Load,
    Resume,
}

impl AcpSessionRestoreMethod {
    pub(super) fn wire_method(self) -> &'static str {
        match self {
            Self::Load => "session/load",
            Self::Resume => "session/resume",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct AcpNegotiatedCapabilities {
    pub(super) restore: Option<AcpSessionRestoreMethod>,
    pub(super) resume_session: bool,
    pub(super) close_session: bool,
    pub(super) prompt_image: bool,
}

impl AcpNegotiatedCapabilities {
    pub(super) fn from_initialize(result: &Value) -> Self {
        let enabled = |value: Option<&Value>| {
            value.is_some_and(|value| !value.is_null() && value.as_bool() != Some(false))
        };
        let resume_session =
            enabled(result.pointer("/agentCapabilities/sessionCapabilities/resume"));
        let restore = if enabled(result.pointer("/agentCapabilities/loadSession"))
            || enabled(result.get("loadSession"))
        {
            Some(AcpSessionRestoreMethod::Load)
        } else if resume_session {
            Some(AcpSessionRestoreMethod::Resume)
        } else {
            None
        };
        Self {
            restore,
            resume_session,
            close_session: enabled(result.pointer("/agentCapabilities/sessionCapabilities/close")),
            prompt_image: enabled(result.pointer("/agentCapabilities/promptCapabilities/image")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AcpAuthMethod {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) kind: Option<String>,
}

impl AcpAuthMethod {
    pub(super) fn from_initialize(result: &Value) -> Vec<Self> {
        result
            .get("authMethods")
            .and_then(Value::as_array)
            .map(|methods| {
                methods
                    .iter()
                    .filter_map(|method| {
                        let id = method
                            .get("id")
                            .or_else(|| method.get("methodId"))
                            .and_then(Value::as_str)?
                            .to_string();
                        let name = method
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or(id.as_str())
                            .to_string();
                        Some(Self {
                            id,
                            name,
                            kind: method
                                .get("type")
                                .and_then(Value::as_str)
                                .map(str::to_string),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(super) fn requires_terminal(&self) -> bool {
        self.kind.as_deref() == Some("terminal")
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum ProviderModelSelection {
    #[default]
    None,
    SessionConfig(&'static str),
}

pub(super) trait ProviderPermissionMapping: Sync {
    fn supports(&self, mode: agents::AgentPermissionMode) -> bool;

    fn uses_session_mode(&self) -> bool {
        false
    }

    fn session_mode_config_id(&self) -> &'static str;

    fn session_mode(&self, permission_mode: agents::AgentPermissionMode) -> Option<&'static str>;

    fn launch_environment(
        &self,

        permission_mode: agents::AgentPermissionMode,
    ) -> BTreeMap<String, OsString>;
}

pub(super) struct SharedProviderExtensions {
    pub(super) model_selection: ProviderModelSelection,
    pub(super) reasoning_config_id: Option<&'static str>,
    pub(super) service_tier_config_id: Option<&'static str>,
    pub(super) model_parameters_from_session: bool,
    pub(super) session_title_meta_key: Option<&'static str>,
    pub(super) permission_mapping: Option<&'static dyn ProviderPermissionMapping>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AcpSessionConfigCategory {
    Mode,
    Model,
    ThoughtLevel,
    ModelConfig,
}

impl AcpSessionConfigCategory {
    fn wire_value(self) -> &'static str {
        match self {
            Self::Mode => "mode",
            Self::Model => "model",
            Self::ThoughtLevel => "thought_level",
            Self::ModelConfig => "model_config",
        }
    }
}

pub(super) fn acp_config_option<'a>(
    open_result: &'a Value,
    category: AcpSessionConfigCategory,
    provider_config_id: &str,
) -> Option<&'a Value> {
    if let Some(option) = acp_config_option_by_id(open_result, provider_config_id) {
        return Some(option);
    }
    let options = open_result.get("configOptions").and_then(Value::as_array)?;
    let mut category_matches = options.iter().filter(|option| {
        option.get("category").and_then(Value::as_str) == Some(category.wire_value())
    });
    let option = category_matches.next()?;
    category_matches.next().is_none().then_some(option)
}

pub(super) fn acp_config_option_by_id<'a>(
    open_result: &'a Value,
    provider_config_id: &str,
) -> Option<&'a Value> {
    open_result
        .get("configOptions")
        .and_then(Value::as_array)?
        .iter()
        .find(|option| option.get("id").and_then(Value::as_str) == Some(provider_config_id))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AcpModelParameterKind {
    Reasoning,
    Speed,
}

pub(super) fn acp_model_parameter_option<'a>(
    shared: &SharedProviderExtensions,
    current: &'a Value,
    kind: AcpModelParameterKind,
) -> Option<&'a Value> {
    if !shared.model_parameters_from_session {
        let (category, config_id) = match kind {
            AcpModelParameterKind::Reasoning => (
                AcpSessionConfigCategory::ThoughtLevel,
                shared.reasoning_config_id?,
            ),
            AcpModelParameterKind::Speed => (
                AcpSessionConfigCategory::ModelConfig,
                shared.service_tier_config_id?,
            ),
        };
        return acp_config_option(current, category, config_id);
    }
    current
        .get("configOptions")
        .and_then(Value::as_array)?
        .iter()
        .find(|option| match kind {
            AcpModelParameterKind::Reasoning => {
                is_config_category(option, AcpSessionConfigCategory::ThoughtLevel)
                    && option.get("type").and_then(Value::as_str) == Some("select")
                    && !is_boolean_shaped(option)
            }
            AcpModelParameterKind::Speed => {
                is_config_category(option, AcpSessionConfigCategory::ModelConfig)
                    && is_boolean_shaped(option)
            }
        })
}

fn is_config_category(option: &Value, category: AcpSessionConfigCategory) -> bool {
    option.get("category").and_then(Value::as_str) == Some(category.wire_value())
}

fn is_boolean_shaped(option: &Value) -> bool {
    match option.get("type").and_then(Value::as_str) {
        Some("boolean") => true,
        Some("select") => {
            let values = option.get("options").and_then(Value::as_array);
            values.is_some_and(|values| {
                !values.is_empty()
                    && values.iter().all(|candidate| {
                        candidate
                            .get("value")
                            .is_some_and(|value| acp_boolean_value(value).is_some())
                    })
            })
        }
        _ => false,
    }
}

pub(super) fn acp_boolean_value(value: &Value) -> Option<bool> {
    value.as_bool().or_else(|| match value.as_str()? {
        "true" | "on" => Some(true),
        "false" | "off" => Some(false),
        _ => None,
    })
}

pub(super) fn acp_speed_value(option: &Value, fast: bool) -> Result<Value, ErrorInput> {
    let config_id = option
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| "ACP speed config option omitted its id")?;
    match option.get("type").and_then(Value::as_str) {
        Some("boolean") => Ok(Value::Bool(fast)),
        Some("select") => option
            .get("options")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|candidate| candidate.get("value").and_then(acp_boolean_value) == Some(fast))
            .and_then(|candidate| candidate.get("value").cloned())
            .ok_or_else(|| {
                sdable_core::error::ErrorInput::message(format!(
                    "ACP speed config {config_id} does not advertise {}",
                    if fast { "fast" } else { "standard" }
                ))
            }),
        _ => Err(sdable_core::error::ErrorInput::message(format!(
            "ACP speed config {config_id} uses an unsupported type"
        ))),
    }
}

pub(super) fn acp_speed_supported(option: &Value) -> bool {
    match option.get("type").and_then(Value::as_str) {
        Some("boolean") => true,
        Some("select") => option
            .get("options")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .any(|candidate| candidate.get("value").and_then(acp_boolean_value) == Some(true)),
        _ => false,
    }
}

pub(super) fn validate_acp_config_value<'a>(
    option: &'a Value,
    value: &Value,
) -> Result<&'a str, ErrorInput> {
    let config_id = option
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| "ACP session config option omitted its id")?;
    let option_type = option
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("ACP session config option {config_id} omitted its type"))
        .map_err(sdable_core::error::ErrorInput::message)?;
    let supported = match option_type {
        "boolean" => value.is_boolean(),
        "select" => {
            value.is_string()
                && option
                    .get("options")
                    .and_then(Value::as_array)
                    .is_some_and(|options| {
                        options.iter().any(|candidate| {
                            candidate.get("value") == Some(value)
                                || candidate
                                    .get("options")
                                    .and_then(Value::as_array)
                                    .is_some_and(|group| {
                                        group.iter().any(|item| item.get("value") == Some(value))
                                    })
                        })
                    })
        }
        _ => {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "ACP session config option {config_id} uses unsupported type {option_type}"
            )));
        }
    };
    if !supported {
        return Err(sdable_core::error::ErrorInput::message(format!(
            "ACP session config option {config_id} does not advertise value {value}"
        )));
    }
    Ok(config_id)
}

pub(super) fn acp_config_request_params(
    session_id: &str,
    option: &Value,
    value: Value,
) -> Result<Value, ErrorInput> {
    let config_id = validate_acp_config_value(option, &value)?;
    match option.get("type").and_then(Value::as_str) {
        Some("boolean") => Ok(serde_json::json!({
            "sessionId": session_id,
            "configId": config_id,
            "type": "boolean",
            "value": value,
        })),
        Some("select") => Ok(serde_json::json!({
            "sessionId": session_id,
            "configId": config_id,
            "value": value,
        })),
        _ => unreachable!("validate_acp_config_value accepts only known option types"),
    }
}

#[cfg(test)]
mod tests;
