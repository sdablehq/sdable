use super::*;
use sdable_core::ProjectId;

struct ParameterSelection {
    selected: agents::AgentModelOption,
    generation: DiscoveryGeneration,
    preparation: u64,
}

fn selection(
    state: &RegistryState,
    adapter: &str,
    model: &str,
) -> Result<ParameterSelection, ErrorInput> {
    let preparation = state.sessions.preparation_generation(adapter)?;
    let metadata = state
        .agent_metadata
        .lock()
        .map_err(|_| "Agent metadata lock poisoned")?;
    Ok(ParameterSelection {
        selected: selected_model(&metadata, adapter, model)?,
        generation: DiscoveryGeneration {
            models: metadata.model_generation(adapter),
            node: state.agent_availability_generation.load(Ordering::SeqCst),
        },
        preparation,
    })
}

async fn provider_parameters(
    app: &tauri::AppHandle,
    adapter: &str,
    model: String,
) -> Result<agents::AgentModelParameters, ErrorInput> {
    let state = app.state::<RegistryState>();
    let (entry, custom, node, selection, uses_api_key) = {
        let configuration = state.agent_configuration.verified()?;
        let node = state
            .node_runtime_configuration
            .verified()?
            .execution_command()
            .ok()
            .map(std::path::Path::to_owned);
        let selection = selection(&state, adapter, &model)?;
        let mut entry = state
            .agent_metadata
            .lock()
            .map_err(|_| "Agent metadata lock poisoned")?
            .configured_entry(adapter)?
            .clone();
        entry.executable_path = state.sessions.cli_launchers().command(
            adapter,
            &configuration.selected_cli(adapter),
            &entry.executable_path,
            configuration.uses_api_key(adapter),
        )?;
        let custom = configuration
            .custom_agents
            .iter()
            .find(|agent| agent.id == adapter)
            .cloned();
        (
            entry,
            custom,
            node,
            selection,
            configuration.uses_api_key(adapter),
        )
    };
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
    let sessions = std::sync::Arc::clone(&state.sessions);
    let selected = selection.selected.clone();
    let result = crate::control_plane::blocking::run("Agent model parameters", move || {
        let cwd = entry
            .executable_path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."));
        sessions.discover_provider_model_parameters_with_budget(
            &entry,
            custom.as_ref(),
            node.as_deref(),
            connector.as_deref(),
            api_key.as_deref(),
            cwd,
            &model,
            selected.name,
            selected.description,
            selected.is_default,
            agents::ModelDiscoveryBudget::default(),
        )
    })
    .await
    .map_err(|error| ErrorInput::from(SCOPE.capture(error)));
    apply_parameters(app, adapter, &selection, result)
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
    selection: &ParameterSelection,
    result: Result<(agents::AgentModelOption, bool), ErrorInput>,
) -> Result<agents::AgentModelParameters, ErrorInput> {
    if let Err(error) = &result {
        if error.has_handling_failure() {
            return Err(error.clone());
        }
    }
    let state = app.state::<RegistryState>();
    let _configuration = state.agent_configuration.verified()?;
    let (applied, parameters) =
        state
            .sessions
            .with_preparation_generation(adapter, selection.preparation, || {
                let mut metadata = state
                    .agent_metadata
                    .lock()
                    .map_err(|_| "Agent metadata lock poisoned")?;
                if selection.generation.node_changed(&state)
                    || metadata.model_generation(adapter) != selection.generation.models
                {
                    return Err(crate::agent_runtime::stale_preparation());
                }
                let (discovery, read_only) = result?;
                let applied = metadata.record_model_parameters(adapter, &discovery);
                if !applied && !read_only {
                    return Err(crate::agent_runtime::stale_preparation());
                }
                Ok((
                    applied,
                    agents::AgentModelParameters {
                        model: discovery.id,
                        read_only,
                    },
                ))
            })?;
    if applied {
        let _ = app.emit(CHANGED, ());
    }
    Ok(parameters)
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
        provider_parameters(&app, &adapter, model).await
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
        if official_sdk {
            return provider_parameters(&app, &adapter, model).await;
        }
        let selection = {
            let _configuration = state.agent_configuration.verified()?;
            selection(&state, &adapter, &model)?
        };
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
            let selected = &selection.selected;
            let result = state.sessions.prepare_draft_model(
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
            );
            apply_parameters(&app, &adapter, &selection, result)
        })
        .await
    })
}
