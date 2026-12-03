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
        let (configuration, configuration_revision) = {
            let current = state.agent_configuration.verified()?;
            (current.clone(), current.revision()?.clone())
        };
        let availability = super::agent_availability::observed(&state).await;
        let mut metadata = state
            .agent_metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?
            .clone();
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
        let statuses = read_agent_connection_statuses(&state);
        let adapters = agents::agent_ids_for(&configuration);
        let is_custom = |adapter: &String| {
            configuration
                .custom_agents
                .iter()
                .any(|agent| agent.id == *adapter)
        };
        let conversation_available = adapters
            .iter()
            .map(|adapter| (adapter.clone(), metadata.usable_entry(adapter).is_ok()))
            .collect();
        let initialization_states = adapters
            .iter()
            .map(|adapter| (adapter.clone(), metadata.initialization_state(adapter)))
            .collect();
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
pub fn set_preferred_agents(
    state: State<'_, RegistryState>,
    adapters: Vec<String>,
    expected_revision: sdable_core::managed_storage::Revision,
) -> Result<
    crate::config_store::ConfigurationView<agents::AgentConfiguration>,
    crate::response::CommandError,
> {
    crate::command_error_scope!("set_preferred_agents", {
        let mut configuration = state.agent_configuration.verified()?;
        configuration.require_revision(&expected_revision)?;
        let mut next = configuration.clone();
        agents::set_preferred_agents(&mut next, adapters)?;
        configuration.commit(next.clone())?;
        Ok(configuration.view())
    })
}

#[tauri::command(root = "crate")]
pub fn set_custom_agents(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
    custom_agents: Vec<agents::CustomAgentDefinition>,
    expected_revision: sdable_core::managed_storage::Revision,
) -> Result<
    crate::config_store::ConfigurationView<agents::AgentConfiguration>,
    crate::response::CommandError,
> {
    crate::command_error_scope!("set_custom_agents", {
        agents::validate_custom_agents(&custom_agents).map_err(ErrorInput::message)?;
        let mut configuration = state.agent_configuration.verified()?;
        configuration.require_revision(&expected_revision)?;
        let mut next = configuration.clone();
        next.custom_agents = custom_agents;
        let changed = configuration
            .custom_agents
            .iter()
            .chain(&next.custom_agents)
            .map(|agent| agent.id.clone())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .filter(|id| {
                configuration
                    .custom_agents
                    .iter()
                    .find(|agent| &agent.id == id)
                    != next.custom_agents.iter().find(|agent| &agent.id == id)
            })
            .collect::<Vec<_>>();
        let machine_changed =
            super::agent_availability::runtime_inputs_changed(&configuration, &next);
        configuration.commit(next.clone())?;
        for adapter in &changed {
            state.sessions.invalidate(adapter);
            super::session_realtime::publish_connection(&state, adapter);
        }
        if !changed.is_empty() {
            let mut metadata = state
                .agent_metadata
                .lock()
                .map_err(|_| "Agent metadata cache lock poisoned")?;
            for adapter in &changed {
                metadata.invalidate_configuration(adapter)?;
            }
            metadata.persist(&state.agent_metadata_path)?;
        }
        if machine_changed {
            super::agent_availability::invalidate(&state);
        }
        let _ = app.emit(super::agent_model_discovery::CHANGED, ());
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
        state.sessions.with_idle_adapter(&adapter, || {
            {
                let mut latest = state.agent_configuration.verified()?;
                let runtime = agents::integration_definition(&adapter)
                    .and_then(|definition| definition.runtime_options.first().cloned())
                    .ok_or_else(|| format!("{adapter} has no selectable runtime"))
                    .map_err(sdable_core::error::ErrorInput::message)?;
                if latest.runtime_selection(&adapter).as_deref() == Some(runtime.id.as_str()) {
                    return Ok(latest.view());
                }
                let mut next = latest.clone();
                agents::set_runtime_selection(&mut next, &adapter, &runtime.id)?;
                latest.commit(next)?;
                invalidate_agent_configuration(&state, &adapter)?;
            }
            get_agent_configuration_inner(state.clone())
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
        state.sessions.with_idle_adapter("codex", || {
            {
                let mut latest = state.agent_configuration.verified()?;
                if latest.runtime_selection("codex").as_deref() == Some("codex-app") {
                    return Ok(latest.view());
                }
                let mut next = latest.clone();
                agents::set_runtime_selection(&mut next, "codex", "codex-app")?;
                latest.commit(next)?;
                invalidate_agent_configuration(&state, "codex")?;
            }
            get_agent_configuration_inner(state.clone())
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
pub async fn prepare_changes_draft_transport(
    app: tauri::AppHandle,
    project_id: String,
    adapter: String,
    draft_id: String,
    permission: agents::AgentPermissionMode,
    enabled: bool,
    change_id: Option<String>,
    context_change_ids: Option<Vec<String>>,
    reservation: Option<String>,
) -> Result<Option<String>, crate::response::CommandError> {
    crate::command_error_scope!("prepare_changes_draft_transport", async {
        if permission == agents::AgentPermissionMode::FullAccess {
            return Err("Full-access transport requires a submitted Turn".into());
        }
        let draft = uuid::Uuid::parse_str(&draft_id).map_err(ErrorInput::source)?;
        let project = ProjectId::from(project_id);
        if enabled {
            let state = app.state::<RegistryState>();
            prepare_agent_runtime(&state, adapter.clone()).await?;
        }
        control_plane::blocking::run("Changes draft transport", move || {
            use sdable_core::session::{SessionSpace, SessionSubject};
            let state = app.state::<RegistryState>();
            if enabled {
                ensure_registered_project(&state, &project)?;
                let _start = super::command_support::begin_project_execution_start(&state, &project)?;
                let subject = change_id.map(|change_id| SessionSubject::Change {
                    change_id: change_id.into(),
                });
                let mut target = super::intent_agent_session::read_session_target(
                    &state, project.clone(), SessionSpace::Changes, subject, context_change_ids,
                )?;
                target.adapter = adapter.clone();
                let session = target.open_id(&format!("turn:{draft}:open"));
                if state.sessions.session_owner(&session).is_err() {
                    state.sessions.prepare_draft_transport(&project, &adapter, session.as_str(), permission)?;
                }
                return Ok(Some(session.as_str().to_owned()));
            }
            if let Some(reservation) = reservation {
                let session = sdable_core::session::SessionId::from(reservation);
                if state.sessions.session_owner(&session).is_err() {
                    state.sessions.discard_draft_transports(&project, Some((session.as_str(), permission)))?;
                }
            }
            Ok(None)
        }).await
    })
}
