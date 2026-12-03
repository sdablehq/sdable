use super::agent_connection::invalidate_agent_configuration;
use super::agent_preparation::PreparationInput;
use super::*;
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

#[tauri::command(root = "crate")]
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
        let login_adapter = adapter.clone();
        let executable =
            super::agent_availability::configured_runtime(&state, &adapter, &configuration)?
                .executable_path;
        let _target_login = state.sessions.begin_interactive_login(
            &adapter,
            executable.starts_with(&state.agent_connector_root),
        )?;
        let input = begin_authentication(&state, &login_adapter, &input)?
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
        state
            .agent_metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?
            .invalidate_models(adapter);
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

fn record_api_key_presence(
    state: &RegistryState,
    adapter: &str,
    stored: bool,
) -> Result<(), ErrorInput> {
    let mut metadata = state
        .agent_metadata
        .lock()
        .map_err(|_| "Agent metadata cache lock poisoned")?;
    metadata.record_authentication(
        adapter,
        agents::AgentAuthenticationOptionStatus {
            diagnostic: None,
            authentication_id: "api-key".into(),
            state: if stored {
                agents::AgentAuthenticationPreparationState::Ready
            } else {
                agents::AgentAuthenticationPreparationState::Missing
            },
            account: None,
            detail: None,
        },
    );
    if let Some(entry) = metadata.entries.get_mut(adapter) {
        entry.probe.api_key_stored = stored;
    }
    metadata.persist(&state.agent_metadata_path)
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
        state.agent_configuration.verified()?;
        agents::store_agent_api_key(&adapter, api_key.trim()).await?;
        let configuration = state.agent_configuration.verified()?.clone();
        if configuration.uses_api_key(&adapter) {
            invalidate_agent_configuration(&state, &adapter)?;
        }
        record_api_key_presence(&state, &adapter, true)?;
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
        state.sessions.with_idle_adapter(&adapter, || {
            let mut configuration = state.agent_configuration.verified()?;
            if configuration.authentication_selection(&adapter).as_deref()
                == Some(authentication_id.as_str())
            {
                return Ok(configuration.view());
            }
            let mut next = configuration.clone();
            agents::set_authentication_selection(&mut next, &adapter, &authentication_id)?;
            configuration.commit(next)?;
            let result = configuration.view();
            invalidate_agent_configuration(&state, &adapter)?;
            Ok(result)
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
        state.agent_configuration.verified()?;
        agents::remove_stored_api_key(&adapter).await?;
        let configuration = state.agent_configuration.verified()?.clone();
        if configuration.uses_api_key(&adapter) {
            invalidate_agent_configuration(&state, &adapter)?;
        }
        record_api_key_presence(&state, &adapter, false)?;
        state.agent_configuration.view()
    })
}
