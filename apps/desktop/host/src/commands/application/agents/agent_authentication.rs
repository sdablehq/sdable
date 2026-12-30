use super::agent_preparation::PreparationInput;
use super::*;
use agents::AgentAuthenticationPreparationState as AuthState;
use sdable_core::error::ErrorInput;

#[tauri::command(root = "crate")]
pub fn get_agent_authentication_inventory(
    state: State<'_, RegistryState>,
    adapter: String,
) -> Result<Vec<agents::AgentAuthenticationOptionStatus>, crate::response::CommandError> {
    crate::command_error_scope!("get_agent_authentication_inventory", {
        let configuration = state.agent_configuration.verified()?.clone();
        let mut metadata = state
            .agent_metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?
            .clone();
        metadata.definitions = agents::integration_definitions_for(&configuration);
        metadata.authentication_inventory(&adapter)
    })
}

#[tauri::command(root = "crate")]
pub async fn refresh_agent_account_authentication(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
    adapter: String,
) -> Result<agents::AgentAuthenticationOptionStatus, crate::response::CommandError> {
    crate::command_error_scope!("refresh_agent_account_authentication", async {
        let (input, configuration) = PreparationInput::read(&state, &adapter)?;
        let definition = agents::integration_definition(&adapter)
            .ok_or_else(|| format!("unknown Agent adapter {adapter}"))
            .map_err(sdable_core::error::ErrorInput::message)?;
        let selected_authentication = configuration
            .authentication_selection(&adapter)
            .ok_or_else(|| format!("{adapter} has no authentication option"))
            .map_err(sdable_core::error::ErrorInput::message)?;
        let selected_option = definition
            .authentication_options
            .iter()
            .find(|option| option.id == selected_authentication)
            .ok_or_else(|| {
                format!("{adapter} authentication option {selected_authentication} is unavailable")
            })
            .map_err(sdable_core::error::ErrorInput::message)?;
        if selected_option.credential_kind != agents::AgentCredentialKind::Account {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "{adapter} authentication option {selected_authentication} is not account authentication"
            )));
        }
        let node = node_runtime_configuration(&state)?
            .execution_status()
            .ok()
            .and_then(|status| status.command.map(PathBuf::from));
        let observed_adapter = adapter.clone();
        let executable =
            super::agent_availability::configured_runtime(&state, &adapter, &configuration)?
                .executable_path;
        let executable = state.sessions.cli_launchers().command(
            &adapter,
            &configuration.selected_cli(&adapter),
            &executable,
            false,
        )?;
        let status_result = settle_probe_result(
            &state,
            &adapter,
            &input,
            agents::account_authentication_status(&adapter, &executable, node.as_deref()).await,
        )
        .await;
        let _ = app.emit(super::agent_model_discovery::CHANGED, ());
        let status = status_result?;
        let recorded = record_authentication(&state, &observed_adapter, &status, &input).await?;
        if recorded && status.state == agents::AgentAuthenticationPreparationState::Ready {
            recover_authentication(&app, &state, &observed_adapter, &input).await?;
        }
        let _ = app.emit(super::agent_model_discovery::CHANGED, ());
        Ok(status)
    })
}

pub mod selected {
    use super::*;

    #[tauri::command(root = "crate")]
    pub async fn open_agent_auth_configuration(
        state: State<'_, RegistryState>,
        adapter: String,
    ) -> Result<(), crate::response::CommandError> {
        if adapter == "opencode" {
            let settings = crate::command_error_scope!("open_agent_auth_configuration", {
                state
                    .agent_configuration
                    .verified()
                    .map(|config| config.selected_cli(&adapter))
            })?;
            if let Some(home) = settings.home() {
                return crate::command_error_scope!("open_agent_auth_configuration", async {
                    reveal_path(&home.join("opencode/auth.json")).await
                });
            }
        }
        super::open_agent_auth_configuration(adapter).await
    }
}

pub async fn open_agent_auth_configuration(
    adapter: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("open_agent_auth_configuration", async {
        if adapter != "opencode" {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "{adapter} does not expose a credentials file through Sdable"
            )));
        }
        reveal_path(&agents::opencode_auth_configuration_path()?).await
    })
}

#[tauri::command(root = "crate")]
pub async fn run_agent_login(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
    adapter: String,
) -> Result<agents::AgentAuthenticationOptionStatus, crate::response::CommandError> {
    crate::command_error_scope!("run_agent_login", async {
        let (input, configuration) = PreparationInput::read(&state, &adapter)?;
        let node = node_runtime_configuration(&state)?
            .execution_status()
            .ok()
            .and_then(|status| status.command.map(PathBuf::from));
        if configuration.uses_api_key(&adapter) || !configuration.enabled(&adapter) {
            return Err(ErrorInput::message(
                "Choose an enabled account connection before signing in",
            ));
        }
        let login_adapter = adapter.clone();
        let executable =
            super::agent_availability::configured_runtime(&state, &adapter, &configuration)?
                .executable_path;
        let _target_login = state.sessions.begin_interactive_login(
            &adapter,
            executable.starts_with(&state.agent_connector_root),
        )?;
        let executable = state.sessions.cli_launchers().command(
            &adapter,
            &configuration.selected_cli(&adapter),
            &executable,
            false,
        )?;
        let input = state
            .sessions
            .with_idle_adapter(&adapter, || {
                begin_authentication(&state, &login_adapter, &input)
            })?
            .ok_or_else(crate::agent_runtime::stale_preparation)?;
        if let Err(error) = agents::launch_login(&adapter, &executable, node.as_deref()).await {
            let result = settle_probe_result(&state, &adapter, &input, Err(error)).await;
            let _ = app.emit(super::agent_model_discovery::CHANGED, ());
            return result;
        }
        let probe_node = node;
        let observed_adapter = login_adapter.clone();
        let result = (async {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(300);
            loop {
                let status = agents::account_authentication_status(
                    &login_adapter,
                    &executable,
                    probe_node.as_deref(),
                )
                .await?;
                match status.state {
                    agents::AgentAuthenticationPreparationState::Ready => {
                        return Ok::<_, ErrorInput>(status);
                    }
                    agents::AgentAuthenticationPreparationState::Error => {
                        return Err(status.diagnostic.unwrap_or_else(|| {
                            ErrorInput::message(status.detail.unwrap_or_else(|| {
                                "authentication status could not be checked".to_string()
                            }))
                        }));
                    }
                    agents::AgentAuthenticationPreparationState::Unchecked => return Ok(status),
                    agents::AgentAuthenticationPreparationState::Missing => {}
                }
                if std::time::Instant::now() >= deadline {
                    return Ok(status);
                }
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            }
        })
        .await;
        let status_result = settle_probe_result(&state, &observed_adapter, &input, result).await;
        let _ = app.emit(super::agent_model_discovery::CHANGED, ());
        let status = status_result?;
        let recorded = record_authentication(&state, &observed_adapter, &status, &input).await?;
        if recorded && status.state == agents::AgentAuthenticationPreparationState::Ready {
            recover_authentication(&app, &state, &observed_adapter, &input).await?;
        }
        let _ = app.emit(super::agent_model_discovery::CHANGED, ());
        Ok(status)
    })
}

fn begin_authentication(
    state: &RegistryState,
    adapter: &str,
    input: &PreparationInput,
) -> Result<Option<PreparationInput>, ErrorInput> {
    input.invalidate(state, adapter, || {
        let mut metadata = state
            .agent_metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?;
        metadata.invalidate_runtime_account(adapter);
        metadata.invalidate_models(adapter);
        metadata.persist(&state.agent_metadata_path)?;
        Ok(())
    })
}

async fn settle_probe_result(
    state: &RegistryState,
    adapter: &str,
    input: &PreparationInput,
    result: Result<agents::AgentAuthenticationOptionStatus, ErrorInput>,
) -> Result<agents::AgentAuthenticationOptionStatus, ErrorInput> {
    let error = match &result {
        Err(error) => Some(error.clone()),
        Ok(status) if status.state == agents::AgentAuthenticationPreparationState::Error => {
            Some(status.diagnostic.clone().unwrap_or_else(|| {
                ErrorInput::message(
                    status
                        .detail
                        .clone()
                        .unwrap_or_else(|| "authentication status could not be checked".into()),
                )
            }))
        }
        _ => None,
    };
    if let Some(error) = error {
        let error = ErrorInput::from(input.authentication_error(adapter, error));
        let authentication_id = input.authentication().unwrap_or_default();
        let status = agents::AgentAuthenticationOptionStatus {
            authentication_id,
            state: agents::AgentAuthenticationPreparationState::Error,
            account: None,
            detail: Some(error.as_error().to_string()),
            diagnostic: Some(error.clone()),
        };
        if let Err(handling) = record_authentication(state, adapter, &status, input).await {
            let mut primary =
                sdable_core::error::ErrorScope::named("prepare_agent_target").capture(error);
            primary.handling_failed(
                sdable_core::error::ErrorScope::named("prepare_agent_target").capture(handling),
            );
            return Err(primary.into());
        }
        return Err(error);
    }
    result
}

async fn recover_authentication(
    app: &tauri::AppHandle,
    state: &RegistryState,
    adapter: &str,
    input: &PreparationInput,
) -> Result<(), ErrorInput> {
    let next = input.invalidate(state, adapter, || {
        state
            .agent_metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?
            .invalidate_models(adapter);
        Ok(())
    })?;
    if next.is_none() {
        return Ok(());
    }
    super::agent_connection::connect_agent_target(app, state, adapter.to_owned()).await?;
    Ok(())
}

async fn record_authentication(
    state: &RegistryState,
    adapter: &str,
    status: &agents::AgentAuthenticationOptionStatus,
    input: &PreparationInput,
) -> Result<bool, ErrorInput> {
    let result = input.publish(state, adapter, || {
        let mut metadata = state
            .agent_metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?;
        metadata.settle_authentication(adapter, status.clone());
        metadata.persist(&state.agent_metadata_path)?;
        Ok(true)
    });
    match result {
        Err(error) if error.is_rejection() => Ok(false),
        result => result,
    }
}

pub(super) fn record_api_key_presence(
    metadata: &mut agents::AgentMetadataCache,
    adapter: &str,
    state: AuthState,
) {
    metadata.record_authentication(
        adapter,
        agents::AgentAuthenticationOptionStatus {
            diagnostic: None,
            authentication_id: "api-key".into(),
            state,
            account: None,
            detail: None,
        },
    );
    if let Some(entry) = metadata.entries.get_mut(adapter) {
        entry.probe.api_key_stored = state == AuthState::Ready;
    }
}

async fn refresh_key_presence(
    state: &RegistryState,
    adapter: &str,
) -> Result<Option<String>, ErrorInput> {
    let stored = agents::load_stored_api_key(adapter).await?;
    let mut metadata = state
        .agent_metadata
        .lock()
        .map_err(|_| "Agent metadata cache lock poisoned")?;
    record_api_key_presence(
        &mut metadata,
        adapter,
        if stored.is_some() {
            AuthState::Ready
        } else {
            AuthState::Missing
        },
    );
    metadata.persist(&state.agent_metadata_path)?;
    Ok(stored)
}

fn verify_key_change(expected: Option<&str>, stored: Option<&str>) -> Result<(), ErrorInput> {
    if expected != stored {
        return Err("System Keychain did not retain the requested API key change".into());
    }
    Ok(())
}

pub(super) async fn recover_key_presence(state: &RegistryState) -> Result<(), ErrorInput> {
    let pending = state
        .agent_metadata
        .lock()
        .map_err(|_| "Agent metadata cache lock poisoned")?
        .authentication_observations
        .iter()
        .filter(|(_, options)| {
            options
                .get("api-key")
                .is_some_and(|status| status.state == AuthState::Unchecked)
        })
        .map(|(adapter, _)| adapter.clone())
        .collect::<Vec<_>>();
    for adapter in pending {
        let guard = state
            .agent_preparations
            .lock()
            .map_err(|_| "Agent preparation lock poisoned")?
            .begin_key_change(&adapter);
        if let Some(_guard) = guard {
            if let Err(error) = refresh_key_presence(state, &adapter).await {
                let diagnostic =
                    sdable_core::error::ErrorScope::named("get_agent_authentication_inventory")
                        .capture(error);
                let mut metadata = state
                    .agent_metadata
                    .lock()
                    .map_err(|_| "Agent metadata cache lock poisoned")?;
                if let Some(status) = metadata
                    .authentication_observations
                    .get_mut(&adapter)
                    .and_then(|options| options.get_mut("api-key"))
                    .filter(|status| status.state == AuthState::Unchecked)
                {
                    status.state = AuthState::Error;
                    status.detail = Some(diagnostic.technical_detail.clone());
                    status.diagnostic = Some(diagnostic.into());
                } else {
                    drop(metadata);
                    crate::control_plane::task_supervisor::report(&state.app_handle, diagnostic);
                }
            }
        }
    }
    Ok(())
}

async fn change_api_key(
    state: &RegistryState,
    adapter: &str,
    key: Option<&str>,
) -> Result<(), ErrorInput> {
    agents::api_key_env_name(adapter)?;
    if key.is_some_and(|value| value.trim().is_empty()) {
        return Err("API key cannot be empty".into());
    }
    let guard = state.sessions.with_idle_adapter(adapter, || {
        let configuration = state.agent_configuration.verified()?;
        let guard = state
            .agent_preparations
            .lock()
            .map_err(|_| "Agent preparation lock poisoned")?
            .begin_key_change(adapter)
            .ok_or_else(|| agents::tool_rejection("Agent API key change is already in progress"))?;
        let changed = configuration
            .uses_api_key(adapter)
            .then(|| adapter.to_owned());
        super::agent_connection::update_verification(
            &state.sessions,
            &state.agent_metadata,
            &state.agent_metadata_path,
            changed.as_slice(),
            |metadata| record_api_key_presence(metadata, adapter, AuthState::Unchecked),
        )?;
        Ok(guard)
    })?;
    super::session_realtime::publish_connection(state, adapter);
    let result = match key {
        Some(value) => agents::store_agent_api_key(adapter, value).await,
        None => agents::remove_stored_api_key(adapter).await,
    };
    let presence = refresh_key_presence(state, adapter).await;
    drop(guard);
    let _ = state
        .app_handle
        .emit(super::agent_model_discovery::CHANGED, ());
    match (result, presence) {
        (Err(error), Err(handling)) => {
            let scope = sdable_core::error::ErrorScope::named(if key.is_some() {
                "save_agent_api_key"
            } else {
                "remove_agent_api_key"
            });
            let mut primary = scope.capture(error);
            primary.handling_failed(scope.capture(handling));
            Err(primary.into())
        }
        (Err(error), _) | (_, Err(error)) => Err(error),
        (Ok(()), Ok(stored)) => verify_key_change(key, stored.as_deref()),
    }
}

#[tauri::command(root = "crate")]
pub async fn save_agent_api_key(
    state: State<'_, RegistryState>,
    adapter: String,
    api_key: String,
) -> Result<
    crate::config_store::ConfigurationView<agents::AgentConfiguration>,
    crate::response::CommandError,
> {
    crate::command_error_scope!("save_agent_api_key", async {
        change_api_key(&state, &adapter, Some(&api_key)).await?;
        state.agent_configuration.view()
    })
}

#[tauri::command(root = "crate")]
pub fn set_agent_authentication_selection(
    state: State<'_, RegistryState>,
    adapter: String,
    authentication_id: String,
) -> Result<
    crate::config_store::ConfigurationView<agents::AgentConfiguration>,
    crate::response::CommandError,
> {
    crate::command_error_scope!("set_agent_authentication_selection", {
        super::agent_connection::change_selection(&state, &adapter, |next| {
            agents::set_authentication_selection(next, &adapter, &authentication_id)
        })
    })
}

#[tauri::command(root = "crate")]
pub async fn remove_agent_api_key(
    state: State<'_, RegistryState>,
    adapter: String,
) -> Result<
    crate::config_store::ConfigurationView<agents::AgentConfiguration>,
    crate::response::CommandError,
> {
    crate::command_error_scope!("remove_agent_api_key", async {
        change_api_key(&state, &adapter, None).await?;
        state.agent_configuration.view()
    })
}

#[cfg(test)]
mod key_tests {
    use super::verify_key_change;

    #[test]
    fn api_key_change_requires_exact_readback_without_disclosing_either_value() {
        let original = "private-fixture";
        let replacement = "private-fixture-longer";
        assert!(verify_key_change(None, None).is_ok());
        assert!(verify_key_change(Some(replacement), Some(replacement)).is_ok());
        for (expected, stored) in [
            (Some(replacement), None),
            (Some(replacement), Some(original)),
            (None, Some(original)),
        ] {
            let error = verify_key_change(expected, stored).unwrap_err();
            assert!(!error.as_error().to_string().contains(original));
        }
    }
}
