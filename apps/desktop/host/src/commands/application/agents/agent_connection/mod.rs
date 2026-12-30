use super::agent_connection_projection::*;
use super::*;
use sdable_core::error::ErrorInput;

use super::agent_preparation::AgentPreparationError;

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentTargetPreparation {
    Connected,
    RuntimeUnavailable,
    AuthenticationRequired,
}

pub(super) async fn prepare_agent_runtime(
    state: &RegistryState,
    adapter: String,
) -> Result<(), ErrorInput> {
    super::agent_preparation::prepare(state, adapter)
        .await
        .map_err(AgentPreparationError::into_error)
}

#[tauri::command(root = "crate")]
pub async fn pick_project_folder(
    app: tauri::AppHandle,
) -> Result<Option<String>, crate::response::CommandError> {
    crate::command_error_scope!("pick_project_folder", async {
        app.dialog()
            .file()
            .set_title("Select a project folder")
            .blocking_pick_folder()
            .map(|selected| {
                selected
                    .into_path()
                    .map(|path| path.to_string_lossy().into_owned())
                    .map_err(|error| {
                        let detail = format!("project-folder-picker: {error}");
                        ErrorInput::source(error).context(detail)
                    })
            })
            .transpose()
    })
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentCatalogProjection {
    #[serde(flatten)]
    metadata: agents::AgentMetadataCache,
    conversation_available: std::collections::BTreeMap<String, bool>,
    initialization_states: std::collections::BTreeMap<String, agents::AgentInitializationState>,
    durable_correction: std::collections::BTreeMap<String, bool>,
    initialized_capabilities: std::collections::BTreeMap<
        String,
        crate::agent_runtime::connection_capabilities::ConnectionCapabilities,
    >,
    connection_capabilities: std::collections::BTreeMap<
        String,
        Vec<crate::agent_runtime::connection_capabilities::ConnectionCapabilitySnapshot>,
    >,
    permission_modes: std::collections::BTreeMap<String, Vec<agents::AgentPermissionMode>>,
    connection_states: std::collections::BTreeMap<String, AgentConnectionState>,
    connection_details: std::collections::BTreeMap<String, Option<String>>,
    model_discovery_diagnostics: std::collections::BTreeMap<String, crate::response::AppResponse>,
    connection_layers: Vec<AgentConnectionLayers>,
    configuration_revision: sdable_core::managed_storage::Revision,
    unlisted_connectors: Vec<crate::agent_connectors::AgentConnectorStatus>,
    custom_agents: Vec<agents::CustomAgentDefinition>,
}

#[tauri::command(root = "crate")]
pub async fn get_agent_catalog(
    state: State<'_, RegistryState>,
) -> Result<AgentCatalogProjection, crate::response::CommandError> {
    crate::command_error_scope!("get_agent_catalog", async {
        super::agent_authentication::recover_key_presence(&state).await?;
        let (configuration, configuration_revision, availability, entries, mut metadata) = {
            let current = state.agent_configuration.verified()?;
            let (availability, entries) = super::agent_availability::observed(&state, &current);
            let metadata = state
                .agent_metadata
                .lock()
                .map_err(|_| "Agent metadata cache lock poisoned")?
                .clone();
            (
                current.clone(),
                current.revision()?.clone(),
                availability,
                entries,
                metadata,
            )
        };
        metadata.definitions = agents::integration_definitions_for(&configuration);
        let model_discovery_diagnostics = metadata
            .model_discovery
            .iter()
            .filter_map(|(adapter, discovery)| {
                discovery.diagnostic.clone().map(|error| {
                    (
                        adapter.clone(),
                        crate::response::AppResponse::failure(
                            sdable_core::session_context::OutputLocale::EnUs,
                            crate::response::transport_error(
                                sdable_core::error::ErrorScope::named("get_agent_catalog"),
                                error,
                            ),
                        ),
                    )
                })
            })
            .collect();
        let statuses = read_agent_connection_statuses(&state, &configuration);
        let adapters = agents::agent_ids_for(&configuration);
        let is_custom = |adapter: &String| {
            configuration
                .custom_agents
                .iter()
                .any(|agent| agent.id == *adapter)
        };
        let mut conversation_available = std::collections::BTreeMap::new();
        let mut initialization_states = std::collections::BTreeMap::new();
        for adapter in &adapters {
            let issue = agents::intents::connection_issue(adapter, &metadata, Some(&configuration));
            let initialization = match issue {
                Some(agents::intents::RejectionReason::Authentication) => {
                    agents::AgentInitializationState::AuthenticationRequired
                }
                Some(_) => agents::AgentInitializationState::Failed,
                None => metadata.initialization_state(adapter),
            };
            conversation_available.insert(
                adapter.clone(),
                issue.is_none() && metadata.usable_entry(adapter).is_ok(),
            );
            initialization_states.insert(adapter.clone(), initialization);
        }
        let mut initialized_capabilities = std::collections::BTreeMap::new();
        for adapter in &adapters {
            if let Some(capabilities) = state.sessions.initialized_agent_capabilities(adapter)? {
                initialized_capabilities.insert(adapter.clone(), capabilities);
            }
        }
        for adapter in &adapters {
            let status = state.sessions.image_input_connection_status(adapter)?;
            if let Some(entry) = metadata.entries.get_mut(adapter) {
                for model in &mut entry.models {
                    model.image_input =
                        crate::agent_runtime::connection_capabilities::image_input_eligibility(
                            status, model,
                        );
                }
            }
        }
        Ok(AgentCatalogProjection {
            initialization_states,
            metadata: metadata.clone(),
            conversation_available,
            durable_correction: adapters
                .iter()
                .map(|adapter| {
                    (
                        adapter.clone(),
                        crate::agent_runtime::supports_durable_correction(
                            adapter,
                            is_custom(adapter),
                        ),
                    )
                })
                .collect(),
            initialized_capabilities,
            connection_capabilities: adapters
                .iter()
                .map(|adapter| {
                    Ok((
                        adapter.clone(),
                        state.sessions.connection_capabilities(adapter)?,
                    ))
                })
                .collect::<Result<_, ErrorInput>>()?,
            permission_modes: adapters
                .iter()
                .map(|adapter| {
                    (
                        adapter.clone(),
                        crate::agent_runtime::supported_permission_modes_for(
                            adapter,
                            is_custom(adapter),
                        ),
                    )
                })
                .collect(),
            connection_states: statuses
                .iter()
                .map(|status| (status.adapter.clone(), status.state))
                .collect(),
            connection_details: statuses
                .into_iter()
                .map(|status| (status.adapter, status.detail))
                .collect(),
            model_discovery_diagnostics,
            connection_layers: read_agent_connection_layers(
                &state,
                &availability,
                &configuration,
                &metadata,
                &entries,
            ),
            configuration_revision,
            unlisted_connectors: crate::agent_connectors::unlisted_installed(
                &state.agent_connector_root,
            ),
            custom_agents: configuration.custom_agents.clone(),
        })
    })
}

#[tauri::command(root = "crate")]
pub fn set_custom_agents(
    state: State<'_, RegistryState>,
    custom_agents: Vec<agents::CustomAgentDefinition>,
    expected_revision: sdable_core::managed_storage::Revision,
) -> Result<
    crate::config_store::ConfigurationView<agents::AgentConfiguration>,
    crate::response::CommandError,
> {
    crate::command_error_scope!("set_custom_agents", {
        agents::validate_custom_agents(&custom_agents).map_err(ErrorInput::message)?;
        let configuration = state.agent_configuration.verified()?;
        configuration.require_revision(&expected_revision)?;
        let mut next = configuration.clone();
        next.custom_agents = custom_agents;
        next.launch_settings.retain(|id, _| {
            agents::integration_definition(id).is_some()
                || next.custom_agents.iter().any(|custom| &custom.id == id)
        });
        let changed = configuration
            .custom_agents
            .iter()
            .chain(&next.custom_agents)
            .map(|agent| agent.id.clone())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .filter(|id| {
                super::agent_availability::custom_launch(&configuration, id)
                    != super::agent_availability::custom_launch(&next, id)
            })
            .collect::<Vec<_>>();
        drop(configuration);
        state.sessions.with_idle_adapters(&changed, || {
            let mut configuration = state.agent_configuration.verified()?;
            configuration.require_revision(&expected_revision)?;
            commit_configuration(&state, &mut configuration, next, &changed)?;
            super::agent_availability::invalidate_custom(&state, &changed);
            Ok(configuration.view())
        })
    })
}

#[tauri::command(root = "crate")]
pub fn set_agent_launch_settings(
    state: State<'_, RegistryState>,
    adapter: String,
    settings: agents::LaunchSettings,
    expected_revision: sdable_core::managed_storage::Revision,
) -> Result<
    crate::config_store::ConfigurationView<agents::AgentConfiguration>,
    crate::response::CommandError,
> {
    crate::command_error_scope!("set_agent_launch_settings", {
        state.sessions.with_idle_adapter(&adapter, || {
            let mut configuration = state.agent_configuration.verified()?;
            configuration.require_revision(&expected_revision)?;
            if configuration.definition_for(&adapter).is_none() {
                return Err("Unknown Agent".into());
            }
            settings.validate(&adapter).map_err(ErrorInput::message)?;
            let previous = configuration
                .launch_settings
                .get(&adapter)
                .cloned()
                .unwrap_or_default();
            if previous == settings {
                return Ok(configuration.view());
            }
            let mut next = configuration.clone();
            if settings == agents::LaunchSettings::default() {
                next.launch_settings.remove(&adapter);
            } else {
                next.launch_settings.insert(adapter.clone(), settings);
            }
            let changed = (configuration.selected_cli(&adapter).effective()
                != next.selected_cli(&adapter).effective())
            .then(|| adapter.clone());
            {
                let mut entries = state.agent_availability_confirmations.verified()?;
                let mut reset = entries.clone();
                let mut dirty = false;
                for (key, entry) in &mut reset.entries {
                    let Some((id, option)) = key.split_once(':') else {
                        continue;
                    };
                    let option = option.strip_suffix(":override").unwrap_or(option);
                    if id == adapter
                        && configuration.cli_settings(id, option).effective()
                            != next.cli_settings(id, option).effective()
                    {
                        dirty |= entry.version.take().is_some();
                    }
                }
                if dirty {
                    entries.commit(reset)?;
                }
            }
            commit_configuration(&state, &mut configuration, next, changed.as_slice())?;
            super::agent_availability::invalidate_custom(&state, std::slice::from_ref(&adapter));
            Ok(configuration.view())
        })
    })
}

pub(super) fn revoke_verification(
    sessions: &crate::agent_runtime::SessionController,
    metadata: &Mutex<agents::AgentMetadataCache>,
    path: &std::path::Path,
    changed: &[String],
) -> Result<(), ErrorInput> {
    if changed.is_empty() {
        return Ok(());
    }
    update_verification(sessions, metadata, path, changed, |_| {})
}

pub(super) fn update_verification(
    sessions: &crate::agent_runtime::SessionController,
    metadata: &Mutex<agents::AgentMetadataCache>,
    path: &std::path::Path,
    changed: &[String],
    update: impl FnOnce(&mut agents::AgentMetadataCache),
) -> Result<(), ErrorInput> {
    {
        let mut current = metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?;
        let mut next = current.clone();
        for adapter in changed {
            next.invalidate_configuration(adapter)?;
        }
        update(&mut next);
        next.persist(path)?;
        *current = next;
    }
    for adapter in changed {
        sessions.invalidate(adapter);
    }
    Ok(())
}

fn commit_configuration(
    state: &RegistryState,
    configuration: &mut crate::config_store::ConfigurationRead<'_, agents::AgentConfiguration>,
    next: agents::AgentConfiguration,
    changed: &[String],
) -> Result<(), ErrorInput> {
    if !changed.is_empty() {
        update_verification(
            &state.sessions,
            &state.agent_metadata,
            &state.agent_metadata_path,
            changed,
            |metadata| {
                for adapter in changed {
                    if configuration.runtime_selection(adapter) != next.runtime_selection(adapter)
                        || configuration.selected_cli(adapter).effective()
                            != next.selected_cli(adapter).effective()
                    {
                        metadata.invalidate_runtime_account(adapter);
                    }
                }
            },
        )?;
    }
    let saved = configuration.commit(next);
    for adapter in changed {
        super::session_realtime::publish_connection(state, adapter);
    }
    let _ = state
        .app_handle
        .emit(super::agent_model_discovery::CHANGED, ());
    saved
}

pub(super) fn change_selection(
    state: &RegistryState,
    adapter: &str,
    update: impl FnOnce(&mut agents::AgentConfiguration) -> Result<(), ErrorInput>,
) -> Result<crate::config_store::ConfigurationView<agents::AgentConfiguration>, ErrorInput> {
    state.sessions.with_idle_adapter(adapter, || {
        let mut configuration = state.agent_configuration.verified()?;
        let mut next = configuration.clone();
        update(&mut next)?;
        if configuration.runtime_selection(adapter) != next.runtime_selection(adapter)
            || configuration.authentication_selection(adapter)
                != next.authentication_selection(adapter)
        {
            commit_configuration(state, &mut configuration, next, &[adapter.to_owned()])?;
        }
        Ok(configuration.view())
    })
}

pub(super) async fn connect_agent_target(
    app: &tauri::AppHandle,
    state: &RegistryState,
    adapter: String,
) -> Result<AgentTargetPreparation, ErrorInput> {
    let _ = app;
    preparation_outcome(super::agent_preparation::prepare(state, adapter).await)
}

fn preparation_outcome(
    prepared: Result<(), AgentPreparationError>,
) -> Result<AgentTargetPreparation, ErrorInput> {
    match prepared {
        Ok(()) => Ok(AgentTargetPreparation::Connected),
        Err(AgentPreparationError::RuntimeUnavailable(_)) => {
            Ok(AgentTargetPreparation::RuntimeUnavailable)
        }
        Err(AgentPreparationError::AuthenticationRequired(_)) => {
            Ok(AgentTargetPreparation::AuthenticationRequired)
        }
        Err(AgentPreparationError::Failed(detail)) => Err(detail),
    }
}

pub(super) fn invalidate_agent_configuration(
    state: &RegistryState,
    adapter: &str,
) -> Result<(), ErrorInput> {
    state.sessions.invalidate(adapter);
    let metadata = (|| -> Result<(), ErrorInput> {
        let mut metadata = state
            .agent_metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?;
        metadata.invalidate_configuration(adapter)?;
        metadata.persist(&state.agent_metadata_path)
    })();
    super::session_realtime::publish_connection(state, adapter);
    metadata
}

#[tauri::command(root = "crate")]
pub async fn prepare_agent_target(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
    adapter: String,
) -> Result<AgentTargetPreparation, crate::response::CommandError> {
    crate::command_error_scope!("prepare_agent_target", async {
        let generation = state.sessions.preparation_generation(&adapter)?;
        let authentication_required = state
            .agent_metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?
            .model_discovery
            .get(&adapter)
            .is_some_and(|value| {
                matches!(
                    value.state,
                    agents::ModelDiscoveryState::AuthenticationRequired
                        | agents::ModelDiscoveryState::Failed
                )
            });
        if authentication_required
            && state
                .sessions
                .invalidate_if_generation(&adapter, generation, || {
                    state
                        .agent_metadata
                        .lock()
                        .map_err(|_| "Agent metadata cache lock poisoned")?
                        .invalidate_models(&adapter);
                    Ok(())
                })?
        {
            super::session_realtime::publish_connection(&state, &adapter);
        }
        let result = connect_agent_target(&app, &state, adapter.clone()).await?;
        if result == AgentTargetPreparation::Connected {
            super::agent_model_discovery::confirm_missing_version(&app, &adapter).await?;
        }
        Ok(result)
    })
}

pub(super) fn validate_agent_session_warm_runtime(
    runtime: &sdable_core::change_runtime::ChangeRuntime,
    session: &sdable_core::session::AgentSession,
) -> Result<(), ErrorInput> {
    let Some(change_id) = session.change_id() else {
        return Ok(());
    };
    let change = &runtime.change;
    if change.id != *change_id {
        return Err("Change-bound Agent session references a different Change".into());
    }
    if change.project_id != session.project_id {
        return Err("Change-bound Agent session belongs to another project".into());
    }
    if runtime
        .cleanup_progress
        .as_ref()
        .is_some_and(|progress| progress.result.is_none())
        || runtime.accept_progress.as_ref().is_some_and(|progress| {
            !progress.done && (!progress.failed || progress.integration_effects_complete())
        })
    {
        return Err(
            "Change finalization is in progress; its sessions cannot start a new Turn".into(),
        );
    }
    Ok(())
}

pub(super) fn require_agent_session_warmable(
    state: &RegistryState,
    session: &sdable_core::session::AgentSession,
) -> Result<(), ErrorInput> {
    let Some(change_id) = session.change_id() else {
        return Ok(());
    };
    let runtime = load_change_runtime(state, &session.project_id, change_id)?;
    validate_agent_session_warm_runtime(&runtime, session)
}

pub(super) async fn prepare_agent_session_runtime(
    state: State<'_, RegistryState>,
    session_id: String,
    _output_locale: sdable_core::session_context::OutputLocale,
) -> Result<(), ErrorInput> {
    let session = ensure_registered_session(
        &state,
        &sdable_core::session::SessionId::from(session_id.clone()),
    )?;
    if session.status == sdable_core::session::SessionStatus::Archived {
        return Err("archived Agent session cannot be prepared".into());
    }
    ensure_registered_project(&state, &session.project_id)?;
    require_agent_session_warmable(&state, &session)?;
    let adapter = session.adapter.clone();
    prepare_agent_runtime(&state, adapter).await?;
    Ok(())
}

pub(super) async fn warm_agent_session_inner(
    state: State<'_, RegistryState>,
    session_id: String,
    output_locale: sdable_core::session_context::OutputLocale,
) -> Result<(), ErrorInput> {
    let session = ensure_registered_session(
        &state,
        &sdable_core::session::SessionId::from(session_id.clone()),
    )?;
    if session.parent_session_id.is_some() {
        return Err("Subagent runtime is prepared only by its parent coordination Turn".into());
    }
    let _execution_start =
        begin_scoped_execution_start(&state, &session.project_id, session.change_id()).await?;
    let controller = Arc::clone(&state.sessions);
    let retry_session = session_id.clone();
    let _use = control_plane::blocking::run("Agent Session reconnect admission", move || {
        controller.wait_for_idle_release(&retry_session, true)?;
        controller.begin_session_use(&retry_session)
    })
    .await?;
    prepare_agent_session_runtime(state, session_id, output_locale).await
}

#[tauri::command(root = "crate")]
pub async fn warm_agent_session(
    state: State<'_, RegistryState>,
    session_id: String,
    output_locale: sdable_core::session_context::OutputLocale,
) -> Result<crate::response::AppResponse, crate::response::CommandError> {
    crate::command_error_scope!("warm_agent_session", async {
        let result = warm_agent_session_inner(state, session_id, output_locale).await;
        Ok(crate::response::AppResponse::from_scoped_result(
            sdable_core::error::ErrorScope::named("warm_agent_session"),
            output_locale,
            result,
        ))
    })
}

#[tauri::command(root = "crate")]
pub fn get_agent_configuration(
    state: State<'_, RegistryState>,
) -> Result<
    crate::config_store::ConfigurationView<agents::AgentConfiguration>,
    crate::response::CommandError,
> {
    crate::command_error_scope!("get_agent_configuration", {
        get_agent_configuration_inner(state)
    })
}

pub(super) fn get_agent_configuration_inner(
    state: State<'_, RegistryState>,
) -> Result<crate::config_store::ConfigurationView<agents::AgentConfiguration>, ErrorInput> {
    state.agent_configuration.view()
}

#[tauri::command(root = "crate")]
pub async fn use_system_agent_executable(
    state: State<'_, RegistryState>,
    adapter: String,
) -> Result<
    crate::config_store::ConfigurationView<agents::AgentConfiguration>,
    crate::response::CommandError,
> {
    crate::command_error_scope!("use_system_agent_executable", async {
        change_selection(&state, &adapter, |next| {
            let runtime = next
                .definition_for(&adapter)
                .and_then(|definition| definition.runtime_options.into_iter().next())
                .ok_or_else(|| {
                    ErrorInput::message(format!("{adapter} has no selectable runtime"))
                })?;
            agents::set_runtime_selection(next, &adapter, &runtime.id)
        })
    })
}

#[tauri::command(root = "crate")]
pub async fn use_codex_app_executable(
    state: State<'_, RegistryState>,
) -> Result<
    crate::config_store::ConfigurationView<agents::AgentConfiguration>,
    crate::response::CommandError,
> {
    crate::command_error_scope!("use_codex_app_executable", async {
        change_selection(&state, "codex", |next| {
            agents::set_runtime_selection(next, "codex", "codex-app")
        })
    })
}

#[tauri::command(root = "crate")]
pub fn get_agent_connector_status(
    state: State<'_, RegistryState>,
    adapter: String,
) -> crate::agent_connectors::AgentConnectorStatus {
    crate::agent_connectors::status(&state.agent_connector_root, &adapter)
}

#[cfg(test)]
mod connection_state_tests;

#[tauri::command(root = "crate")]
pub async fn release_agent_draft_scope(
    app: tauri::AppHandle,
    project_id: String,
    adapter: String,
    draft_id: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("release_agent_draft_scope", async {
        let draft = uuid::Uuid::parse_str(&draft_id).map_err(ErrorInput::source)?;
        let project = ProjectId::from(project_id);
        control_plane::blocking::run("Release Agent draft scope", move || {
            let state = app.state::<RegistryState>();
            state.sessions.discard_draft_transports(
                &project,
                Some(&adapter),
                Some(&draft.to_string()),
            )?;
            Ok::<(), ErrorInput>(())
        })
        .await
    })
}
