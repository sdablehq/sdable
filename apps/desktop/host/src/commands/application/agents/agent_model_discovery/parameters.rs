use super::*;
use sdable_core::ProjectId;

struct ParameterInputs {
    entry: agents::AgentMetadataEntry,
    custom: Option<agents::CustomAgentDefinition>,
    node: Option<std::path::PathBuf>,
    connector: Option<std::path::PathBuf>,
    api_key: Option<String>,
}

async fn parameter_inputs(
    app: &tauri::AppHandle,
    adapter: &str,
) -> Result<ParameterInputs, ErrorInput> {
    let state = app.state::<RegistryState>();
    let (uses_api_key, custom) = {
        let configuration = state.agent_configuration.verified()?;
        (
            configuration.uses_api_key(adapter),
            configuration
                .custom_agents
                .iter()
                .find(|agent| agent.id == adapter)
                .cloned(),
        )
    };
    let entry = state
        .agent_metadata
        .lock()
        .map_err(|_| "Agent metadata lock poisoned".to_string())
        .map_err(ErrorInput::message)?
        .configured_entry(adapter)?
        .clone();
    let node = state
        .node_runtime_configuration
        .verified()
        .map_err(|error| SCOPE.capture(error))?
        .execution_status()
        .ok()
        .and_then(|status| status.command)
        .map(std::path::PathBuf::from);
    let connector = if agents::integration_definitions()
        .iter()
        .any(|definition| definition.adapter == adapter && definition.requires_managed_connector())
    {
        crate::agent_connectors::entry_path(&state.agent_connector_root, adapter)
            .map_err(|error| SCOPE.capture(error))?
    } else {
        None
    };
    let api_key = if uses_api_key {
        Some(
            super::super::agent_preparation::selected_api_key(
                adapter,
                agents::load_stored_api_key(adapter)
                    .await
                    .map_err(|error| SCOPE.capture(error))?,
            )
            .map_err(|error| SCOPE.capture(error))?,
        )
    } else {
        None
    };
    Ok(ParameterInputs {
        entry,
        custom,
        node,
        connector,
        api_key,
    })
}

fn draft_workspace(
    state: &RegistryState,
    project: &ProjectId,
    change_id: Option<&str>,
) -> Result<(std::path::PathBuf, Vec<std::path::PathBuf>), ErrorInput> {
    let source = crate::commands::workspace_resolution::registered_project_source(state, project)?;
    let cwd = if let Some(change_id) = change_id {
        let change_id = sdable_core::authority::ChangeId::from(change_id.to_string());
        let change = state.change.authority.read_owned(project, |repository| {
            let authority = repository.change_snapshot(project, &change_id)?;
            Ok(authority
                .changes()
                .find(|change| change.id == change_id)
                .cloned()
                .ok_or_else(|| {
                    sdable_core::authority::AuthorityError::ChangeNotFound(change_id.clone())
                })?)
        })?;
        state.git.execute_sync(|git| {
            crate::commands::workspace_resolution::change_execution_directory(git, &source, &change)
        })?
    } else {
        source
    };
    let roots = state.git.execute_sync(|git| {
        git.provider_workspace_resources(&cwd)
            .map(|resources| {
                resources.map_or_else(Vec::new, |resources| resources.writable_roots())
            })
            .map_err(ErrorInput::source)
    })?;
    Ok((cwd, roots))
}

fn selected_model(
    metadata: &agents::AgentMetadataCache,
    adapter: &str,
    model: &str,
) -> Result<agents::AgentModelOption, ErrorInput> {
    metadata
        .entries
        .get(adapter)
        .and_then(|entry| entry.models.iter().find(|option| option.id == model))
        .cloned()
        .ok_or_else(|| {
            ErrorInput::message(format!(
                "{adapter} model {model} is not part of the current catalog"
            ))
        })
}

fn apply_parameters(
    app: &tauri::AppHandle,
    adapter: &str,
    discovery: &agents::AgentModelOption,
) -> Result<bool, ErrorInput> {
    let state = app.state::<RegistryState>();
    let mut metadata = state
        .agent_metadata
        .lock()
        .map_err(|_| "Agent metadata lock poisoned".to_string())
        .map_err(ErrorInput::message)?;
    let applied = metadata.record_model_parameters(adapter, discovery);
    if applied {
        let _ = app.emit(CHANGED, ());
    }
    Ok(applied)
}

#[tauri::command(root = "crate")]
pub async fn load_agent_intent_model_parameters(
    app: tauri::AppHandle,
    _state: State<'_, RegistryState>,
    adapter: String,
    model: String,
) -> Result<agents::AgentModelParameters, crate::response::CommandError> {
    crate::command_error_scope!("load_agent_intent_model_parameters", ErrorInput, async {
        let state = app.state::<RegistryState>();
        super::super::agent_connection::prepare_agent_runtime(&state, adapter.clone()).await?;
        let selected = {
            let metadata = state
                .agent_metadata
                .lock()
                .map_err(|_| "Agent metadata lock poisoned".to_string())
                .map_err(ErrorInput::message)?;
            selected_model(&metadata, &adapter, &model)?
        };
        let inputs = parameter_inputs(&app, &adapter).await?;
        let cwd = inputs
            .entry
            .executable_path
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let sessions = std::sync::Arc::clone(&state.sessions);
        let task_adapter = adapter.clone();
        let (discovery, read_only) =
            crate::control_plane::blocking::run("Agent model parameters", move || {
                sessions.discover_provider_model_parameters_with_budget(
                    &inputs.entry,
                    inputs.custom.as_ref(),
                    inputs.node.as_deref(),
                    inputs.connector.as_deref(),
                    inputs.api_key.as_deref(),
                    &cwd,
                    &model,
                    selected.name.clone(),
                    selected.description.clone(),
                    selected.is_default,
                    agents::ModelDiscoveryBudget::default(),
                )
            })
            .await
            .map_err(|error| SCOPE.capture(error))?;
        let parameters_model = discovery.id.clone();
        let applied = apply_parameters(&app, &task_adapter, &discovery)?;
        if !applied && !read_only {
            return Err(ErrorInput::message(format!(
                "{task_adapter} catalog no longer contains the selected model"
            )));
        }
        Ok(agents::AgentModelParameters {
            model: parameters_model,
            read_only,
        })
    })
}

#[allow(clippy::too_many_arguments)]
#[tauri::command(root = "crate")]
pub async fn load_agent_draft_model_parameters(
    app: tauri::AppHandle,
    _state: State<'_, RegistryState>,
    project_id: String,
    adapter: String,
    draft_id: String,
    permission: agents::AgentPermissionMode,
    model: String,
    change_id: Option<String>,
    context_change_ids: Option<Vec<String>>,
) -> Result<agents::AgentModelParameters, crate::response::CommandError> {
    crate::command_error_scope!("load_agent_draft_model_parameters", ErrorInput, async {
        let official_sdk = crate::agent_runtime::adapter_uses_official_sdk(&adapter);
        if permission == agents::AgentPermissionMode::FullAccess && !official_sdk {
            return Err(ErrorInput::message(
                "Full-access transport requires a submitted Turn",
            ));
        }
        let draft = uuid::Uuid::parse_str(&draft_id).map_err(ErrorInput::source)?;
        let project = ProjectId::from(project_id);
        let state = app.state::<RegistryState>();
        super::super::agent_connection::prepare_agent_runtime(&state, adapter.clone()).await?;
        let selected = {
            let metadata = state
                .agent_metadata
                .lock()
                .map_err(|_| "Agent metadata lock poisoned".to_string())
                .map_err(ErrorInput::message)?;
            selected_model(&metadata, &adapter, &model)?
        };
        if official_sdk {
            let inputs = parameter_inputs(&app, &adapter).await?;
            let inputs_entry = inputs.entry.clone();
            let cwd = inputs
                .entry
                .executable_path
                .parent()
                .map(std::path::Path::to_path_buf)
                .unwrap_or_else(|| std::path::PathBuf::from("."));
            let sessions = std::sync::Arc::clone(&state.sessions);
            let task_adapter = adapter.clone();
            let (discovery, read_only) =
                crate::control_plane::blocking::run("Agent draft model parameters", move || {
                    sessions.discover_provider_model_parameters_with_budget(
                        &inputs_entry,
                        inputs.custom.as_ref(),
                        inputs.node.as_deref(),
                        inputs.connector.as_deref(),
                        inputs.api_key.as_deref(),
                        &cwd,
                        &model,
                        selected.name.clone(),
                        selected.description.clone(),
                        selected.is_default,
                        agents::ModelDiscoveryBudget::default(),
                    )
                })
                .await
                .map_err(|error| SCOPE.capture(error))?;
            let parameters_model = discovery.id.clone();
            let applied = apply_parameters(&app, &task_adapter, &discovery)?;
            if !applied && !read_only {
                return Err(ErrorInput::message(format!(
                    "{task_adapter} catalog no longer contains the selected model"
                )));
            }
            return Ok(agents::AgentModelParameters {
                model: parameters_model,
                read_only,
            });
        }
        crate::control_plane::blocking::run("Agent draft model parameters", move || {
            use sdable_core::session::{SessionSpace, SessionSubject};
            let state = app.state::<RegistryState>();
            crate::commands::ensure_registered_project(&state, &project)?;
            let (cwd, writable_roots) = draft_workspace(&state, &project, change_id.as_deref())?;
            let _start =
                super::super::command_support::begin_project_execution_start(&state, &project)?;
            let subject = change_id.map(|change_id| SessionSubject::Change {
                change_id: change_id.into(),
            });
            let mut target = crate::commands::intent_agent_session::read_session_target(
                &state,
                project.clone(),
                SessionSpace::Changes,
                subject,
                context_change_ids,
            )?;
            target.adapter = adapter.clone();
            let session = target.open_id(&format!("turn:{draft}:open"));
            let (discovery, read_only) = state.sessions.prepare_draft_model(
                &project,
                &adapter,
                &draft.to_string(),
                session.as_str(),
                permission,
                &cwd,
                &writable_roots,
                &model,
                selected.name.clone(),
                selected.description.clone(),
                selected.is_default,
            )?;
            let parameters_model = discovery.id.clone();
            let applied = apply_parameters(&app, &adapter, &discovery)?;
            if !applied && !read_only {
                return Err(ErrorInput::message(format!(
                    "{adapter} catalog no longer contains the selected model"
                )));
            }
            Ok::<agents::AgentModelParameters, ErrorInput>(agents::AgentModelParameters {
                model: parameters_model,
                read_only,
            })
        })
        .await
    })
}
