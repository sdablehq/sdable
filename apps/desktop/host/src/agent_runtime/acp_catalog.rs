use super::connection_capabilities::{CapabilityFact, CapabilityStatus, ConnectionCapability};
use super::*;
use sdable_core::error::ErrorInput;

pub(super) struct CatalogSession {
    request_id: i64,
    configuration: Value,
    models: Option<AdvertisedModels>,
}

struct AdvertisedModels {
    current: Option<String>,
    options: Vec<(String, String, Option<String>)>,
}

fn required_models(
    models: Option<AdvertisedModels>,
    display_name: &str,
) -> Result<AdvertisedModels, ErrorInput> {
    match models {
        None => Err(ErrorInput::message(format!(
            "{display_name} ACP catalog omitted model options"
        ))),
        Some(models) if models.options.is_empty() => Err(ErrorInput::message(format!(
            "{display_name} ACP catalog returned no models"
        ))),
        Some(models) => Ok(models),
    }
}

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
        let result = self.with_catalog_session(cwd, |session_id, session| {
            provider_definition(self.provider)
                .local
                .catalog_models(self, session_id, session)
        });
        let source = if self.initialized_capabilities.protocol.close_session {
            "ACP session/new model config catalog and negotiated session/close"
        } else {
            "ACP session/new model config catalog on a dedicated discovery connection"
        };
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

    pub(super) fn with_catalog_session<T>(
        &self,
        cwd: &Path,
        work: impl FnOnce(&str, CatalogSession) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let (request_id, open_result) = self.correlated_request(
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
                self.request_failure(
                    ErrorInput::message(format!(
                        "{} ACP catalog session omitted its sessionId",
                        self.display_name
                    )),
                    "session/new",
                    Some(request_id),
                    "response",
                    None,
                )
            })?
            .to_string();
        self.process.activate_provider_session(&session_id)?;
        let discovered = advertised_session_models(
            &open_result,
            provider_definition(self.provider).shared.model_selection,
            &self.display_name,
        )
        .map_err(|error| {
            self.request_failure(
                error,
                "session/new",
                Some(request_id),
                "response",
                Some(&session_id),
            )
        })
        .and_then(|models| {
            work(
                &session_id,
                CatalogSession {
                    request_id,
                    configuration: open_result,
                    models,
                },
            )
        });
        // A disposable discovery connection can yield a catalog without an independent
        // Session close. Its process owner still tracks EOF and actual termination.
        if self.discovery_budget.is_some() && !self.initialized_capabilities.protocol.close_session
        {
            return discovered;
        }
        let closed = self.close_session(&session_id).map_err(|error| {
            self.request_failure(error, "session/close", None, "cleanup", Some(&session_id))
        });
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

    pub(super) fn discover_models_from_session(
        &self,
        session_id: &str,
        session: CatalogSession,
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
        let advertised = required_models(session.models, &self.display_name).map_err(|error| {
            self.request_failure(
                error,
                "session/new",
                Some(session.request_id),
                "response",
                Some(session_id),
            )
        })?;
        let mut current = session.configuration;
        let mut models = Vec::with_capacity(advertised.options.len());
        for (id, name, description) in advertised.options {
            if acp_config_option(&current, AcpSessionConfigCategory::Model, model_config_id)
                .and_then(|option| option.get("currentValue"))
                .and_then(Value::as_str)
                != Some(id.as_str())
            {
                let (request_id, response) = self.set_session_config_option(
                    session_id,
                    &mut current,
                    AcpSessionConfigCategory::Model,
                    model_config_id,
                    Value::String(id.clone()),
                )?;
                advertised_session_models(
                    &response,
                    provider.shared.model_selection,
                    &self.display_name,
                )
                .and_then(|models| required_models(models, &self.display_name))
                .map_err(|error| {
                    self.request_failure(
                        error,
                        "session/set_config_option",
                        Some(request_id),
                        "response",
                        Some(session_id),
                    )
                })?;
            }
            models.push(model_option_from_config(
                &provider.shared,
                &id,
                name,
                description,
                advertised.current.as_deref() == Some(id.as_str()),
                &current,
            ));
        }
        Ok(models)
    }
}

fn advertised_session_models(
    open_result: &Value,
    selection: ProviderModelSelection,
    display_name: &str,
) -> Result<Option<AdvertisedModels>, ErrorInput> {
    let ProviderModelSelection::SessionConfig(model_config_id) = selection else {
        return Ok(None);
    };
    let Some(configs) = open_result.get("configOptions") else {
        return Ok(None);
    };
    let malformed = |detail: &str| ErrorInput::message(format!("{display_name} ACP {detail}"));
    let configs = configs
        .as_array()
        .ok_or_else(|| malformed("configOptions must be an array"))?;
    if configs
        .iter()
        .any(|option| option.get("id").and_then(Value::as_str).is_none())
    {
        return Err(malformed("configOptions entry omitted its string id"));
    }
    let Some(model_config) = acp_config_option(
        open_result,
        AcpSessionConfigCategory::Model,
        model_config_id,
    ) else {
        return Ok(None);
    };
    if model_config.get("type").and_then(Value::as_str) != Some("select") {
        return Err(malformed("model config was not a select"));
    }
    let text = |item: &Value, key: &str| -> Result<Option<String>, ErrorInput> {
        match item.get(key) {
            None => Ok(None),
            Some(Value::Null) if key == "description" => Ok(None),
            Some(Value::String(value)) => Ok(Some(value.clone())),
            Some(_) => Err(malformed(&format!("model select.{key} must be a string"))),
        }
    };
    let current = text(model_config, "currentValue")?;
    let options = model_config
        .get("options")
        .and_then(Value::as_array)
        .ok_or_else(|| malformed("model select.options must be an array"))?;
    let mut advertised = Vec::new();
    for option in options {
        let entries = match option.get("options") {
            Some(group) => {
                text(option, "group")?;
                text(option, "name")?;
                group
                    .as_array()
                    .ok_or_else(|| malformed("model select group options must be an array"))?
                    .as_slice()
            }
            None => std::slice::from_ref(option),
        };
        for entry in entries {
            if entry.get("options").is_some() {
                return Err(malformed("model select groups cannot be nested"));
            }
            let id = text(entry, "value")?
                .ok_or_else(|| malformed("model select option omitted its string value"))?;
            let name = text(entry, "name")?.unwrap_or_else(|| id.clone());
            advertised.push((id, name, text(entry, "description")?));
        }
    }
    Ok(Some(AdvertisedModels {
        current,
        options: advertised,
    }))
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
