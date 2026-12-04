use super::connection_capabilities::{CapabilityFact, CapabilityStatus, ConnectionCapability};
use super::*;
use sdable_core::error::ErrorInput;

impl AcpServer {
    pub(super) fn discover_model_catalog(
        &self,
        cwd: &Path,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        {
            let matrix = self
                .connection_capabilities
                .lock()
                .map_err(|_| "Connection capability lock poisoned")?;
            if let Some(fact) = matrix.facts.get(&ConnectionCapability::ModelDiscovery)
                && fact.status == CapabilityStatus::Unsupported
            {
                return Err(ErrorInput::message(format!(
                    "{} ACP model discovery is unsupported: {}",
                    self.display_name,
                    fact.reason.as_deref().unwrap_or(&fact.source)
                )));
            }
        }
        let result = self.with_catalog_session(cwd, |session_id, open_result| {
            if self.provider == AcpProviderId::Cursor {
                self.discover_cursor_models(session_id, open_result)
            } else {
                self.discover_models_from_session(session_id, open_result)
            }
        });
        let source = "ACP session/new model config catalog and negotiated session/close";
        let fact = match &result {
            Ok(_) => CapabilityFact::supported(source),
            Err(error) => CapabilityFact::failed(error.as_error().to_string(), source),
        };
        match self.connection_capabilities.lock() {
            Ok(mut matrix) => {
                matrix.record_probe(ConnectionCapability::ModelDiscovery, fact);
            }
            Err(_) => {
                let error = ErrorInput::message("Connection capability lock poisoned");
                return match result {
                    Ok(_) => Err(error),
                    Err(primary) => {
                        let mut primary =
                            sdable_core::error::ErrorScope::named("refresh_agent_models")
                                .capture(primary);
                        primary.handling_failed(
                            sdable_core::error::ErrorScope::named("agentTransportFailed")
                                .capture(error),
                        );
                        Err(primary.into())
                    }
                };
            }
        }
        result
    }

    pub(super) fn verify_catalog_access(&self, cwd: &Path) -> Result<(), ErrorInput> {
        self.with_catalog_session(cwd, |_, _| Ok(()))
    }

    pub(super) fn read_model_parameters(
        &self,
        cwd: &Path,
        model: &str,
        id: &str,
        name: String,
        description: Option<String>,
        is_default: bool,
    ) -> Result<agents::AgentModelOption, ErrorInput> {
        let provider = provider_definition(self.provider);
        let model_config_id = match provider.shared.model_selection {
            ProviderModelSelection::SessionConfig(config_id) => config_id,
            _ => {
                return Err(ErrorInput::message(format!(
                    "{} ACP provider does not expose session model selection",
                    self.display_name
                )));
            }
        };
        self.with_catalog_session(cwd, |session_id, open_result| {
            let mut current = open_result.clone();
            if acp_config_option(&current, AcpSessionConfigCategory::Model, model_config_id)
                .and_then(|option| option.get("currentValue"))
                .and_then(Value::as_str)
                != Some(model)
            {
                self.set_session_config_option(
                    session_id,
                    &mut current,
                    AcpSessionConfigCategory::Model,
                    model_config_id,
                    json!(model),
                )?;
            }
            let configuration = self.session_configuration(session_id)?;
            Ok(self.model_option_from_session_configuration(
                id,
                name,
                description,
                is_default,
                &configuration,
            ))
        })
    }

    pub(super) fn model_option_from_session_configuration(
        &self,
        id: &str,
        name: String,
        description: Option<String>,
        is_default: bool,
        configuration: &Value,
    ) -> agents::AgentModelOption {
        model_option_from_config(
            &provider_definition(self.provider).shared,
            id,
            name,
            description,
            is_default,
            configuration,
        )
    }

    fn with_catalog_session<T>(
        &self,
        cwd: &Path,
        work: impl FnOnce(&str, &Value) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let open_result = self.request(
            "session/new",
            json!({
                "cwd": cwd,
                "additionalDirectories": [],
                "mcpServers": [],
                "_meta": self.new_session_meta(None)?,
            }),
        )?;
        let session_id = open_result
            .get("sessionId")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                format!(
                    "{} ACP catalog session omitted its sessionId",
                    self.display_name
                )
            })
            .map_err(sdable_core::error::ErrorInput::message)?
            .to_string();
        self.process.activate_provider_session(&session_id)?;
        let discovered = work(&session_id, &open_result);
        let closed = self.close_session(&session_id);
        match (discovered, closed) {
            (Ok(value), Ok(())) => Ok(value),
            (Err(primary), Ok(())) => Err(primary),
            (Ok(_), Err(error)) => Err(error.context(format!(
                "{} ACP catalog session could not be closed",
                self.display_name
            ))),
            (Err(primary), Err(close_error)) => {
                let mut primary =
                    sdable_core::error::ErrorScope::named("refresh_agent_models").capture(primary);
                primary.handling_failed(
                    sdable_core::error::ErrorScope::named("agentTransportFailed")
                        .capture(close_error),
                );
                Err(primary.into())
            }
        }
    }

    fn discover_models_from_session(
        &self,
        session_id: &str,
        open_result: &Value,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        let provider = provider_definition(self.provider);
        let model_config_id = match provider.shared.model_selection {
            ProviderModelSelection::SessionConfig(config_id) => config_id,
            _ => {
                return Err(sdable_core::error::ErrorInput::message(format!(
                    "{} ACP provider does not expose session model selection",
                    self.display_name
                )));
            }
        };
        let (initial_model, advertised) =
            advertised_session_models(open_result, model_config_id, &self.display_name)?;
        let mut current = open_result.clone();
        let mut models = Vec::with_capacity(advertised.len());
        for (id, name, description) in advertised {
            if acp_config_option(&current, AcpSessionConfigCategory::Model, model_config_id)
                .and_then(|option| option.get("currentValue"))
                .and_then(Value::as_str)
                != Some(id.as_str())
            {
                self.set_session_config_option(
                    session_id,
                    &mut current,
                    AcpSessionConfigCategory::Model,
                    model_config_id,
                    Value::String(id.clone()),
                )?;
            }
            models.push(model_option_from_config(
                &provider.shared,
                &id,
                name,
                description,
                initial_model.as_deref() == Some(id.as_str()),
                &current,
            ));
        }
        Ok(models)
    }

    fn discover_cursor_models(
        &self,
        _session_id: &str,
        open_result: &Value,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        let shared = &provider_definition(self.provider).shared;
        let initial_model = cursor_initial_model(open_result);
        if let Ok(result) = self.request("cursor/list_available_models", json!({}))
            && let Some(entries) = result.get("models").and_then(Value::as_array)
        {
            let models = entries
                .iter()
                .filter_map(|entry| {
                    let id = entry.get("value").and_then(Value::as_str)?;
                    let name = entry
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or(id)
                        .to_string();
                    Some(model_option_from_config(
                        shared,
                        id,
                        name,
                        None,
                        initial_model == Some(id),
                        &json!({}),
                    ))
                })
                .collect::<Vec<_>>();
            if !models.is_empty() {
                return Ok(models);
            }
        }
        let (_, advertised) = advertised_session_models(open_result, "model", &self.display_name)?;
        Ok(advertised
            .into_iter()
            .map(|(id, name, description)| {
                model_option_from_config(
                    shared,
                    &id,
                    name,
                    description,
                    initial_model == Some(id.as_str()),
                    &json!({}),
                )
            })
            .collect())
    }
}

fn cursor_initial_model(open_result: &Value) -> Option<&str> {
    open_result
        .pointer("/models/currentModelId")
        .and_then(Value::as_str)
        .or_else(|| {
            acp_config_option(open_result, AcpSessionConfigCategory::Model, "model")
                .and_then(|option| option.get("currentValue"))
                .and_then(Value::as_str)
        })
}

fn advertised_session_models(
    open_result: &Value,
    model_config_id: &str,
    display_name: &str,
) -> Result<(Option<String>, Vec<(String, String, Option<String>)>), ErrorInput> {
    let model_config = acp_config_option(
        open_result,
        AcpSessionConfigCategory::Model,
        model_config_id,
    )
    .ok_or_else(|| format!("{display_name} ACP catalog omitted model options"))
    .map_err(ErrorInput::message)?;
    if model_config.get("type").and_then(Value::as_str) != Some("select") {
        return Err(ErrorInput::message(format!(
            "{display_name} ACP model config was not a select"
        )));
    }
    let initial_model = model_config
        .get("currentValue")
        .and_then(Value::as_str)
        .map(str::to_string);
    let advertised = model_config
        .get("options")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{display_name} ACP model config was not a select"))
        .map_err(ErrorInput::message)?
        .iter()
        .flat_map(|option| {
            option
                .get("options")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or_else(|| std::slice::from_ref(option))
        })
        .filter_map(|option| {
            let id = option.get("value")?.as_str()?.to_string();
            Some((
                id.clone(),
                option
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(&id)
                    .to_string(),
                option
                    .get("description")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            ))
        })
        .collect::<Vec<_>>();
    if advertised.is_empty() {
        return Err(ErrorInput::message(format!(
            "{display_name} ACP catalog returned no models"
        )));
    }
    Ok((initial_model, advertised))
}

pub(super) fn model_option_from_config(
    shared: &SharedProviderExtensions,
    id: &str,
    name: String,
    description: Option<String>,
    is_default: bool,
    config: &Value,
) -> agents::AgentModelOption {
    let reasoning = acp_model_parameter_option(shared, config, AcpModelParameterKind::Reasoning)
        .filter(|option| option.get("type").and_then(Value::as_str) == Some("select"));
    let supported_reasoning_efforts = reasoning
        .and_then(|option| option.get("options"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|option| option.get("value").and_then(Value::as_str))
        .map(str::to_string)
        .collect::<Vec<_>>();
    let default_reasoning_effort = reasoning
        .and_then(|option| option.get("currentValue"))
        .and_then(Value::as_str)
        .filter(|value| supported_reasoning_efforts.iter().any(|item| item == value))
        .map(str::to_string);
    let fast =
        acp_model_parameter_option(shared, config, AcpModelParameterKind::Speed).filter(|option| {
            option
                .get("currentValue")
                .and_then(acp_boolean_value)
                .is_some()
        });
    agents::AgentModelOption {
        provider_id: None,
        id: id.to_string(),
        name,
        description,
        is_default,
        input_modalities: Vec::new(),
        image_input: Default::default(),
        default_reasoning_effort,
        supported_reasoning_efforts,
        default_service_tier: fast
            .and_then(|option| option.get("currentValue"))
            .and_then(acp_boolean_value)
            .unwrap_or(false)
            .then(|| "fast".to_string()),
        supported_service_tiers: fast
            .filter(|option| acp_speed_supported(option))
            .map(|_| vec!["fast".to_string()])
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests;
