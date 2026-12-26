use super::*;

const INIT_SCOPE: sdable_core::error::ErrorScope =
    sdable_core::error::ErrorScope::named("startupInitializationFailed");

pub(super) fn initialize(
    app: &tauri::AppHandle,
    startup_diagnostics: &mut Vec<startup::StartupDiagnostic>,
    opened: application_storage::OpenedApplication,
) -> Result<RegistryState, crate::response::AppError> {
    initialize_with_locations(
        app,
        startup_diagnostics,
        opened,
        None,
        Arc::clone(&app.state::<Arc<crate::git::Git>>()),
    )
}

#[cfg(any(
    feature = "native-acceptance-test-support",
    feature = "definition-command-test-support"
))]
pub(super) fn initialize_at(
    app: &tauri::AppHandle,
    startup_diagnostics: &mut Vec<startup::StartupDiagnostic>,
    opened: application_storage::OpenedApplication,
    resource_dir: PathBuf,
    git: Arc<crate::git::Git>,
) -> Result<RegistryState, crate::response::AppError> {
    initialize_with_locations(app, startup_diagnostics, opened, Some(resource_dir), git)
}

fn initialize_with_locations(
    app: &tauri::AppHandle,
    startup_diagnostics: &mut Vec<startup::StartupDiagnostic>,
    opened: application_storage::OpenedApplication,
    resource_dir: Option<PathBuf>,
    git: Arc<crate::git::Git>,
) -> Result<RegistryState, crate::response::AppError> {
    let application_configuration = application_configuration::ApplicationConfiguration::embedded()
        .map_err(|error| INIT_SCOPE.capture(error))?;
    let application_storage::OpenedApplication {
        root: app_data,
        database,
        lease: application_lease,
    } = opened;
    std::fs::create_dir_all(&app_data).map_err(|error| INIT_SCOPE.source(error))?;
    let registry_path = database.clone();
    let management_root = app_data.join("projects");
    let resource_dir = resource_dir.unwrap_or_else(|| {
        app.path().resource_dir().unwrap_or_else(|error| {
            startup::push_diagnostic(
                startup_diagnostics,
                "resources",
                "Sdable could not resolve its packaged resources",
                INIT_SCOPE.source(error),
                sdable_core::error::ErrorScope::named("startupOperationFailed"),
            );
            PathBuf::new()
        })
    });
    let agent_connector_root = app_data.join("agent-connectors");
    if let Err(error) = crate::agent_connectors::recover_installed_material(&agent_connector_root) {
        eprintln!(
            "Agent Connector recovery: {error}",
            error = error.as_error()
        );
    }
    let node_runtime_path = database.clone();

    let agent_configuration_path = database.clone();
    let agent_intents_path = database.clone();
    let agent_metadata_path = app_data.join("agent-metadata.json");
    let agent_connection_first_discovery_path =
        app_data.join("agent-connection-first-discovery.json");
    let preferences_path = database.clone();
    let preview_shared_root = app_data.join("preview-runtime");
    let principles_path = app_data.join("global-principles.json");
    let registry = ConfigurationStore::open(
        &registry_path,
        ProjectRegistry::storage_identity(),
        ProjectRegistry::validate_storage,
    )
    .map_err(|error| INIT_SCOPE.capture(error))?;
    let project_removals = sdable_core::project_storage::ProjectRemovalStore::open(&database)
        .map_err(|error| INIT_SCOPE.source(error))?;
    let agent_configuration = load_settings(
        startup_diagnostics,
        "agents",
        &agent_configuration_path,
        agents::AgentConfiguration::storage_identity(),
        agents::AgentConfiguration::validate_storage,
        agents::AgentConfiguration::RETIRED_STORAGE_FIELDS,
    );
    let agent_metadata = startup::load_or_default(startup_diagnostics, "agentMetadata", || {
        agents::AgentMetadataCache::load(&agent_metadata_path)
    });
    let agent_intents = load_settings(
        startup_diagnostics,
        "agentIntents",
        &agent_intents_path,
        agents::intents::AgentIntentConfiguration::storage_identity(),
        agents::intents::AgentIntentConfiguration::validate_storage,
        &[],
    );
    let node_runtime_configuration = load_settings(
        startup_diagnostics,
        "nodeRuntime",
        &node_runtime_path,
        sdable_core::configuration_storage::node_runtime_identity(),
        |_| Ok(()),
        &[],
    );
    let agent_availability_confirmations = load_settings(
        startup_diagnostics,
        "agentAvailability",
        &database,
        commands::agent_availability::RuntimeEntries::storage_identity(),
        |_| Ok(()),
        &[],
    );
    let agent_connection_first_discovery =
        startup::load_or_default(startup_diagnostics, "agentConnectionFirstDiscovery", || {
            commands::agent_availability::FirstDiscoveryRecord::load(
                &agent_connection_first_discovery_path,
            )
            .map(Some)
        });
    let preferences = load_settings(
        startup_diagnostics,
        "preferences",
        &preferences_path,
        sdable_core::preferences::PreferenceStore::storage_identity(),
        sdable_core::preferences::PreferenceStore::validate_storage,
        &[],
    );
    let principles = ConfigurationStore::open(
        &database,
        PrincipleStore::global_storage_identity(),
        PrincipleStore::validate_application_storage,
    )
    .map_err(|error| INIT_SCOPE.capture(error))?;
    let internal_prompt_path = resource_dir.join("prompts/manifest.json");
    let internal_prompts = startup::load_or_default(startup_diagnostics, "internalPrompts", || {
        sdable_core::session_context::InternalPromptConfiguration::load(&internal_prompt_path)
            .or_else(|_| {
                sdable_core::session_context::InternalPromptConfiguration::load(
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("../resources/prompts/manifest.json")
                        .as_path(),
                )
            })
            .map(Some)
            .map_err(sdable_core::error::ErrorInput::message)
    });
    let session_controller = Arc::new(agent_runtime::SessionController::new());
    app.manage(crate::commands::session_message_queue::QueueDispatcher::default());
    app.manage(crate::commands::ReadyOperations::default());
    app.manage(crate::commands::WorkRoundAdvances::default());
    let turn_app = app.clone();
    session_controller.observe_turns(move |turn| {
        let _ = turn_app.emit("sdable-agent-turn-updated", turn);
        if turn.status.is_terminal() && turn_app.try_state::<RegistryState>().is_some() {
            crate::commands::session_message_queue::kick(turn_app.clone(), turn.session_id.clone());
        }
    });
    let activity_app = app.clone();
    session_controller.observe_turn_activity(move |project, session, subject, _active| {
        let Some(change) = subject.and_then(sdable_core::session::SessionSubject::change_id) else {
            return;
        };
        if let Some(state) = activity_app.try_state::<RegistryState>() {
            crate::commands::work_round::observation::wake_turn_activity(
                &state, project, change, session,
            );
        }
    });
    let release_app = app.clone();
    session_controller.observe_turn_releases(move |session, turn| {
        let _ = release_app.emit("sdable-agent-catalog-activity-changed", ());
        crate::commands::observe_work_round_release(
            release_app.clone(),
            session.clone(),
            turn.clone(),
        );
        crate::commands::session_message_queue::kick(release_app.clone(), session.clone());
    });
    let gate_app = app.clone();
    session_controller.observe_human_gates(move |project, change| {
        if let Some(state) = gate_app.try_state::<RegistryState>() {
            crate::commands::work_round::observe_human_gate(&state, project, change);
        }
    });
    let state_change_app = app.clone();
    session_controller.observe_state_changes(move |change| {
        if let Some(state) = state_change_app.try_state::<crate::RegistryState>() {
            crate::control_plane::session_realtime::publish_state_change(
                state.inner(),
                change.clone(),
            );
        }
    });
    let preview_providers = preview_provider::PreviewProviderRegistry::new(
        preview_shared_root,
        application_configuration
            .delivery
            .preview(application_configuration.environment),
    )
    .with_components(
        &management_root,
        application_configuration
            .delivery
            .cua(application_configuration.environment),
    );
    let state = RegistryState {
        git,
        app_handle: app.clone(),
        application_configuration,
        _application_lease: application_lease,
        registry,
        registry_path,
        management_root,
        resource_dir,
        agent_connector_root,
        connector_updates: Mutex::new(
            crate::agent_connectors::updates::ConnectorUpdateOwner::default(),
        ),
        connector_update_checking: std::sync::atomic::AtomicBool::new(false),
        node_runtime_configuration,
        node_runtime_path,
        node_runtime_operation_revision: Mutex::new(0),
        change: ChangeController::new(BehaviorController::new(
            principles,
            principles_path,
            internal_prompts,
        )),
        accept_executions: commands::acceptance_execution::AcceptanceExecutions::default(),
        accept_preparations: Mutex::new(
            commands::acceptance_preparation::AcceptPreparationOwner::default(),
        ),
        sessions: session_controller,
        agent_configuration,
        agent_intents,
        agent_intents_path,
        agent_configuration_path,
        agent_metadata: Mutex::new(agent_metadata),
        workspace_agent_discovery_started: Default::default(),
        agent_metadata_path,
        agent_preparations: Mutex::default(),
        agent_availability_confirmations: commands::agent_availability::RuntimeEntryStore::new(
            agent_availability_confirmations,
        ),
        agent_availability_observation: Mutex::default(),
        agent_connection_first_discovery: Mutex::new(agent_connection_first_discovery),
        agent_connection_first_discovery_path,
        agent_availability_refreshing: std::sync::atomic::AtomicBool::new(false),
        agent_availability_generation: std::sync::atomic::AtomicU64::new(0),
        preferences,
        preferences_path,
        runtime: Arc::new(PreviewController::new()),
        guide: GuideController::new(),
        preview_providers,
        execution_registry: Arc::new(Mutex::new(ExecutionRegistry::default())),
        exit_coordinator: app
            .state::<Arc<control_plane::exit::ExitCoordinator>>()
            .inner()
            .clone(),
        projection_revision: AtomicU64::new(0),
        projection_invalidation_revision: AtomicU64::new(0),
        board_summaries: control_plane::board_summaries::BoardSummaryPublisher::default(),
        session_realtime: control_plane::session_realtime::SessionRealtime::default(),
        action_sequence: AtomicU64::new(0),
        orchestration_drivers: Mutex::new(BTreeMap::new()),
        work_round_observers: Mutex::new(BTreeMap::new()),
        work_round_executor_waits: Mutex::new(BTreeMap::new()),
        startup_executor_resumes: Mutex::new(BTreeMap::new()),
        startup_resume_in_flight: Mutex::new(BTreeSet::new()),
        orchestration_executor_waiters: Mutex::new(BTreeMap::new()),
        action_journal: project_data::ProjectJournals::new(),
        project_data: Mutex::new(BTreeMap::new()),
        project_removals: Mutex::new(project_removals),
    };
    if state.agent_configuration.is_available()
        && state.agent_availability_confirmations.is_available()
    {
        startup::capture_result(
            startup_diagnostics,
            "agentRuntimeValidation",
            "reconcile",
            || commands::agent_availability::reconcile(&state),
        );
    }
    let mut removals = Vec::new();
    let mut after = None;
    loop {
        let page = state
            .project_removals
            .lock()
            .map_err(|_| INIT_SCOPE.message("Project removal lock poisoned"))?
            .pending_page(after.as_ref(), 100)
            .map_err(|error| INIT_SCOPE.source(error))?;
        if page.is_empty() {
            break;
        }
        after = page.last().map(|receipt| receipt.project_id.clone());
        removals.extend(page);
    }
    for receipt in &removals {
        state
            .execution_registry
            .lock()
            .map_err(|_| INIT_SCOPE.message("execution registry lock poisoned"))?
            .mark_removing(&receipt.project_id);
    }
    Ok(state)
}

fn load_settings<T>(
    diagnostics: &mut Vec<startup::StartupDiagnostic>,
    component: &str,
    path: &std::path::Path,
    identity: sdable_core::configuration_storage::ConfigurationIdentity,
    validate: impl Fn(&T) -> Result<(), String> + Send + Sync + 'static,
    retired_fields: &'static [&'static str],
) -> ConfigurationStore<T>
where
    T: Default + Clone + serde::Serialize + serde::de::DeserializeOwned,
{
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        ConfigurationStore::open_with_retired(path, identity, validate, retired_fields)
    }));
    match result {
        Ok(Ok(owner)) => owner,
        failed => {
            let reason = match failed {
                Ok(Err(error)) => error,
                Err(_) => "Storage validation panicked; original bytes were preserved".into(),
                Ok(Ok(_)) => unreachable!(),
            };
            startup::push_diagnostic(
                diagnostics,
                component,
                format!("{component} is unavailable until storage maintenance completes"),
                reason.clone(),
                sdable_core::error::ErrorScope::named("startupLoadFailed"),
            );
            ConfigurationStore::unavailable(T::default(), reason)
        }
    }
}
