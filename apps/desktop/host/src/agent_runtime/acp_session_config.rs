use super::acp_contract::validate_acp_config_value;
use super::*;
use sdable_core::error::{ErrorInput, ErrorScope};

#[derive(Default)]
pub(super) struct AcpSessionConfigurations {
    requests: BTreeMap<i64, Option<String>>,
    observed: BTreeMap<String, Value>,
    confirmed: BTreeMap<String, Vec<(String, Value)>>,
    selections: BTreeMap<String, (String, Option<String>, Option<String>)>,
}

impl AcpSessionConfigurations {
    pub(super) fn sent(&mut self, frame: &Value) {
        let Some(id) = frame.get("id").and_then(Value::as_i64) else {
            return;
        };
        let method = frame.get("method").and_then(Value::as_str);
        if matches!(
            method,
            Some("session/new" | "session/load" | "session/resume" | "session/set_config_option")
        ) {
            let session = frame
                .pointer("/params/sessionId")
                .and_then(Value::as_str)
                .map(str::to_owned);
            if let Some(session) = &session {
                if matches!(method, Some("session/load" | "session/resume")) {
                    self.closed(session);
                } else {
                    self.confirmed.remove(session);
                }
            }
            self.requests.insert(id, session);
        }
    }

    pub(super) fn response(&mut self, id: i64, frame: &Value) {
        let Some(request_session) = self.requests.remove(&id) else {
            return;
        };
        let Some(result) = frame.get("result") else {
            return;
        };
        let Some(session) = request_session.or_else(|| {
            result
                .get("sessionId")
                .and_then(Value::as_str)
                .map(str::to_owned)
        }) else {
            return;
        };
        if result
            .get("sessionId")
            .and_then(Value::as_str)
            .is_some_and(|returned| returned != session)
        {
            self.observed.remove(&session);
            self.confirmed.remove(&session);
            return;
        }
        let current = self.observed.entry(session).or_insert_with(|| json!({}));
        if let Some(fields) = result.as_object() {
            for (key, value) in fields {
                current[key] = value.clone();
            }
        }
    }

    pub(super) fn notification(&mut self, frame: &Value) {
        if frame
            .pointer("/params/update/sessionUpdate")
            .and_then(Value::as_str)
            == Some("current_mode_update")
        {
            if let Some(session) = frame.pointer("/params/sessionId").and_then(Value::as_str) {
                self.confirmed.remove(session);
            }
            return;
        }
        if frame
            .pointer("/params/update/sessionUpdate")
            .and_then(Value::as_str)
            != Some("config_option_update")
        {
            return;
        }
        if let Some(session) = frame.pointer("/params/sessionId").and_then(Value::as_str) {
            let current = self
                .observed
                .entry(session.to_owned())
                .or_insert_with(|| json!({}));
            current["configOptions"] = frame
                .pointer("/params/update/configOptions")
                .cloned()
                .unwrap_or(Value::Null);
        }
    }

    pub(super) fn current(&self, session: &str) -> Result<Value, ErrorInput> {
        self.observed
            .get(session)
            .cloned()
            .ok_or_else(|| config_error("ACP session has no configuration observation"))
    }

    pub(super) fn closed(&mut self, session: &str) {
        self.requests
            .retain(|_, pending| pending.as_deref() != Some(session));
        self.observed.remove(session);
        self.confirmed.remove(session);
        self.selections.remove(session);
    }

    fn verify(&self, session: &str, expected: &[(String, Value)]) -> Result<(), ErrorInput> {
        let current = self.current(session)?;
        for (id, value) in expected {
            let actual = current
                .get("configOptions")
                .and_then(Value::as_array)
                .and_then(|options| {
                    options
                        .iter()
                        .find(|option| option.get("id").and_then(Value::as_str) == Some(id))
                })
                .and_then(|option| option.get("currentValue"));
            if actual != Some(value) {
                return Err(config_error(format!(
                    "ACP config {id} did not confirm {value}; observed {actual:?}"
                )));
            }
        }
        Ok(())
    }

    pub(super) fn verify_prompt(&self, session: &str) -> Result<(), ErrorInput> {
        let expected = self
            .confirmed
            .get(session)
            .ok_or_else(|| config_error("ACP Turn configuration is not confirmed"))?;
        self.verify(session, expected)
    }
}

const CONFIG_SCOPE: ErrorScope = ErrorScope::named("agentSessionConfigFailed");

fn config_error(message: impl Into<String>) -> ErrorInput {
    CONFIG_SCOPE.message(message).into()
}

impl AcpServer {
    pub(super) fn session_configuration(&self, session: &str) -> Result<Value, ErrorInput> {
        self.configurations
            .lock()
            .map_err(|_| config_error("ACP configuration lock poisoned"))?
            .current(session)
    }

    pub(super) fn set_session_config_option(
        &self,
        session_id: &str,
        current: &mut Value,
        category: AcpSessionConfigCategory,
        provider_config_id: &str,
        value: Value,
    ) -> Result<(i64, Value), ErrorInput> {
        let prepare = |error| {
            self.request_failure(
                error,
                "session/set_config_option",
                None,
                "prepare",
                Some(session_id),
            )
        };
        let option = acp_config_option(current, category, provider_config_id).ok_or_else(|| {
            prepare(config_error(format!(
                "{} ACP session did not expose the requested {category:?} config option",
                self.display_name
            )))
        })?;
        let params =
            acp_config_request_params(session_id, option, value.clone()).map_err(prepare)?;
        let id = params["configId"]
            .as_str()
            .ok_or_else(|| prepare("ACP config id is missing".into()))?
            .to_owned();
        let (request_id, result) = self.correlated_request("session/set_config_option", params)?;
        let invalid = |error| {
            self.request_failure(
                error,
                "session/set_config_option",
                Some(request_id),
                "response",
                Some(session_id),
            )
        };
        let options = result
            .get("configOptions")
            .and_then(Value::as_array)
            .ok_or_else(|| {
                invalid(config_error(format!(
                    "{} ACP session/set_config_option did not return configOptions",
                    self.display_name
                )))
            })?;
        let replied = options
            .iter()
            .find(|o| o["id"] == id)
            .and_then(|o| o.get("currentValue"));
        if replied != Some(&value) {
            return Err(invalid(config_error(format!(
                "{} ACP config {id} returned {replied:?}, expected {value}",
                self.display_name
            ))));
        }
        let observed = self
            .configurations
            .lock()
            .map_err(|_| config_error("ACP configuration lock poisoned"))?;
        observed
            .verify(session_id, &[(id, value)])
            .map_err(invalid)?;
        *current = observed.current(session_id).map_err(invalid)?;
        Ok((request_id, result))
    }

    pub(super) fn configure_session(
        &self,
        session_id: &str,
        model: &str,
        reasoning_effort: Option<&str>,
        service_tier: Option<&str>,
    ) -> Result<(), ErrorInput> {
        self.configure_session_inner(session_id, model, reasoning_effort, service_tier)
            .map_err(|error| self.request_failure(error, "", None, "configure", Some(session_id)))
    }

    fn configure_session_inner(
        &self,
        session_id: &str,
        model: &str,
        reasoning_effort: Option<&str>,
        service_tier: Option<&str>,
    ) -> Result<(), ErrorInput> {
        let provider = provider_definition(self.provider);
        let selection = (
            model.to_owned(),
            reasoning_effort.map(str::to_owned),
            service_tier.map(str::to_owned),
        );
        let (mut current, default_is_confirmed) = {
            let mut state = self
                .configurations
                .lock()
                .map_err(|_| config_error("ACP configuration lock poisoned"))?;
            if state.selections.get(session_id) == Some(&selection)
                && state.verify_prompt(session_id).is_ok()
            {
                return Ok(());
            }
            let default_is_confirmed = state.selections.get(session_id).is_some_and(|previous| {
                previous.0 == model
                    && previous.1.is_none()
                    && state.verify_prompt(session_id).is_ok()
            });
            state.confirmed.remove(session_id);
            (state.current(session_id)?, default_is_confirmed)
        };
        let model_reset_needed = !default_is_confirmed
            && reasoning_effort.filter(|value| !value.is_empty()).is_none()
            && acp_model_parameter_option(
                &provider.shared,
                &current,
                AcpModelParameterKind::Reasoning,
            )
            .is_some_and(|option| {
                provider
                    .local
                    .default_reasoning_effort(option, false)
                    .is_err()
                    && provider
                        .local
                        .default_reasoning_effort(option, true)
                        .is_ok()
            });
        let mut expected = Vec::new();
        let mut apply = |category: AcpSessionConfigCategory,
                         config_id: &str,
                         value: Value,
                         force: bool,
                         current: &mut Value|
         -> Result<Option<Value>, ErrorInput> {
            let option = acp_config_option(current, category, config_id).ok_or_else(|| {
                config_error(format!(
                    "{} ACP did not advertise config {config_id}",
                    self.display_name
                ))
            })?;
            let unchanged = option.get("currentValue") == Some(&value) && !force;
            let native_id = option
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| config_error("ACP config option omitted its id"))?
                .to_owned();
            let response = if unchanged {
                if option.get("type").and_then(Value::as_str) != Some("select") {
                    None
                } else {
                    validate_acp_config_value(option, &value)
                        .map_err(|error| ErrorInput::from(CONFIG_SCOPE.capture(error)))?;
                    None
                }
            } else {
                let (_, response) = self.set_session_config_option(
                    session_id,
                    current,
                    category,
                    &native_id,
                    value.clone(),
                )?;
                Some(response)
            };
            expected.push((native_id, value));
            Ok(response)
        };
        let model_response = if let ProviderModelSelection::SessionConfig(id) =
            provider.shared.model_selection
            && !model.is_empty()
        {
            apply(
                AcpSessionConfigCategory::Model,
                id,
                json!(model),
                model_reset_needed,
                &mut current,
            )?
        } else {
            None
        };
        let reasoning_update = {
            let basis = model_response.as_ref().unwrap_or(&current);
            match acp_model_parameter_option(
                &provider.shared,
                basis,
                AcpModelParameterKind::Reasoning,
            ) {
                Some(option) => {
                    let config_id = option
                        .get("id")
                        .and_then(Value::as_str)
                        .ok_or_else(|| config_error("ACP reasoning config option omitted its id"))?
                        .to_owned();
                    let value =
                        if let Some(value) = reasoning_effort.filter(|value| !value.is_empty()) {
                            json!(value)
                        } else if model_response.is_none() && default_is_confirmed {
                            option.get("currentValue").cloned().ok_or_else(|| {
                                config_error("Confirmed effort observation is missing")
                            })?
                        } else {
                            provider
                                .local
                                .default_reasoning_effort(option, model_response.is_some())
                                .map_err(|error| ErrorInput::from(CONFIG_SCOPE.capture(error)))?
                        };
                    Some((config_id, value))
                }
                None => None,
            }
        };
        if let Some((config_id, value)) = reasoning_update {
            apply(
                AcpSessionConfigCategory::ThoughtLevel,
                &config_id,
                value,
                false,
                &mut current,
            )?;
        } else if reasoning_effort.is_some() {
            return Err(config_error(
                "Provider does not implement reasoning effort configuration",
            ));
        }
        if service_tier.is_some_and(|value| value != "fast") {
            return Err(config_error(
                "Provider does not implement the requested service tier",
            ));
        }
        let speed_update = {
            let basis = model_response.as_ref().unwrap_or(&current);
            match acp_model_parameter_option(&provider.shared, basis, AcpModelParameterKind::Speed)
            {
                Some(option) => {
                    let config_id = option
                        .get("id")
                        .and_then(Value::as_str)
                        .ok_or_else(|| config_error("ACP speed config option omitted its id"))?
                        .to_owned();
                    let value = acp_speed_value(option, service_tier == Some("fast"))
                        .map_err(|error| ErrorInput::from(CONFIG_SCOPE.capture(error)))?;
                    Some((config_id, value))
                }
                None => None,
            }
        };
        if let Some((config_id, value)) = speed_update {
            apply(
                AcpSessionConfigCategory::ModelConfig,
                &config_id,
                value,
                false,
                &mut current,
            )?;
        } else if service_tier.is_some() {
            return Err(config_error(
                "Provider does not implement service tier configuration",
            ));
        }
        self.configure_permission(session_id, &mut current)?;
        if let Some(mapping) = provider.shared.permission_mapping
            && !mapping.uses_session_mode()
            && let Some(mode) = mapping.session_mode(self.permission_mode)
            && let Some(option) = acp_config_option(
                &current,
                AcpSessionConfigCategory::Mode,
                mapping.session_mode_config_id(),
            )
            && let Some(id) = option.get("id").and_then(Value::as_str)
        {
            expected.push((id.to_owned(), json!(mode)));
        }
        let mut state = self
            .configurations
            .lock()
            .map_err(|_| config_error("ACP configuration lock poisoned"))?;
        state.verify(session_id, &expected)?;
        state.confirmed.insert(session_id.to_owned(), expected);
        state.selections.insert(session_id.to_owned(), selection);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
