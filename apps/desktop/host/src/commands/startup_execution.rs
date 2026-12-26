use super::*;
use sdable_core::action::ActionKey;
use sdable_core::error::ErrorInput;
mod recovery;
pub(in crate::commands) mod target;

#[cfg(feature = "definition-command-test-support")]
pub(super) use recovery::settle_for_probe;
pub(super) use recovery::{observe_original_startup, settle_admitted as recover_original_startup};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct StartupInput {
    pub selection: sdable_core::runtime::ChangeRuntimeSelection,
    pub services: Vec<sdable_core::runtime::ProjectServiceDefinition>,
    pub node_basis: Option<String>,
    pub node: Option<sdable_core::node_runtime::NodeExecutionBasis>,
    pub node_status: Option<sdable_core::node_runtime::NodeRuntimeStatus>,
    pub workspace_command: Option<String>,
    pub reuse_runtime: bool,
}

pub(super) async fn preview_component_guard(
    state: &RegistryState,
) -> Result<Option<Arc<crate::preview_bundle::ServiceUseGuard>>, ErrorInput> {
    if !state.application_configuration.preview_enabled() {
        return Ok(None);
    }
    let app = state.app_handle.clone();
    control_plane::blocking::run("Startup Preview component guard", move || {
        app.state::<RegistryState>()
            .preview_providers
            .bundles()
            .service_guard(false)
            .map(|guard| Some(Arc::new(guard)))
    })
    .await
}

pub(super) async fn capture(
    state: &RegistryState,
    project: &ProjectId,
    change: &str,
) -> Result<StartupOutcome<StartupInput>, StartupFailure> {
    let change = sdable_core::authority::ChangeId::from(change.to_string());
    let runtime_app = state.app_handle.clone();
    let runtime_project = project.clone();
    let store = control_plane::blocking::run("Startup runtime observation", move || {
        runtime_app
            .state::<RegistryState>()
            .runtime
            .snapshot(&runtime_project)
    })
    .await?;
    if !state.application_configuration.preview_enabled() {
        let selection = store.selection(&change).unwrap_or_else(|| {
            sdable_core::runtime::ChangeRuntimeSelection {
                project_id: project.clone(),
                change_id: change.clone(),
                inherit_project_defaults: false,
                selected_service_ids: Vec::new(),
                revision: 0,
                updated_at_ms: 0,
            }
        });
        if selection.project_id != *project {
            return Err("Change service selection belongs to another Project".into());
        }
        return Ok(StartupOutcome::Started(StartupInput {
            selection: sdable_core::runtime::ChangeRuntimeSelection {
                inherit_project_defaults: false,
                selected_service_ids: Vec::new(),
                ..selection
            },
            services: Vec::new(),
            node_basis: None,
            node: None,
            node_status: None,
            workspace_command: None,
            reuse_runtime: false,
        }));
    }
    let node = if store
        .configured_change_services(project, &change)
        .map_err(ErrorInput::source)?
        .is_empty()
    {
        None
    } else {
        Some(super::execution_readiness::read_runtime_for_state_async(state).await?)
    };
    let node_basis = node
        .as_ref()
        .and_then(|node| node.execution_basis.as_ref())
        .map(|basis| basis.digest.clone());
    let selection = store
        .effective_selection(project, &change, node_basis.as_deref())
        .map_err(ErrorInput::source)?;
    let services = store
        .resolve_selection(&selection)
        .map_err(ErrorInput::source)?;
    let mut input = StartupInput {
        selection,
        services,
        node_basis,
        node: node.as_ref().and_then(|node| node.execution_basis.clone()),
        node_status: node.map(|node| node.node),
        workspace_command: None,
        reuse_runtime: false,
    };
    let bundles = state.preview_providers.bundles();
    let mut material_available = true;
    for service in &input.services {
        let id = crate::preview_bundle::PreviewBundleId::parse(&service.bundle.id)?;
        material_available &= bundles.configuration_material_available(id, None)?;
    }
    if !input.services.is_empty() && (!material_available || input.node.is_none()) {
        if let Some(unready) = required_input_components(state, &input).await? {
            return Ok(StartupOutcome::Unready { unready });
        }
        return Err("Host Node or Bundle execution material is unavailable".into());
    }
    let mut validated = Vec::new();
    for service in &input.services {
        let node = input.node.as_ref().ok_or("Host Node is unavailable")?;
        validated.push(
            service_material::resolve_current_service_with_node(bundles, service, &node.command)
                .await?,
        );
    }
    input.services = validated;
    if let Some(unready) = required_input_components(state, &input).await? {
        return Ok(StartupOutcome::Unready { unready });
    }
    Ok(StartupOutcome::Started(input))
}

pub(super) fn qualify(state: &RegistryState, input: &StartupInput) -> Result<(), StartupFailure> {
    let store = state.runtime.snapshot(&input.selection.project_id)?;
    for service in &input.services {
        if !service.has_valid_qualification(
            store
                .setup_qualification(&input.selection.project_id, &service.id)
                .as_ref(),
            input.node_basis.as_deref(),
        ) {
            return Err(StartupFailure::message(format!(
                "Service {} configuration has not passed qualification; test it in Settings",
                service.id
            )));
        }
    }
    Ok(())
}

pub(super) async fn begin<'a>(
    state: &'a RegistryState,
    project: &ProjectId,
    change: &str,
    kind: ActionKey,
    input: &StartupInput,
    command: &str,
    request: serde_json::Value,
) -> Result<control_plane::managed_execution::ManagedExecution<'a>, StartupFailure> {
    let change_key = sdable_core::authority::ChangeId::from(change.to_string());
    let actions_app = state.app_handle.clone();
    let actions_project = project.clone();
    let actions_change = change_key.clone();
    let actions = control_plane::blocking::run("Startup admission observation", move || {
        actions_app
            .state::<RegistryState>()
            .change
            .authority
            .read_owned(&actions_project, |repo| {
                repo.startup_recovery_actions(&actions_project, &actions_change)
            })
    })
    .await?;
    require_no_unfinished(&actions, project, &change_key)?;
    let plan =
        sdable_core::action::startup::plan(&input.services).map_err(StartupFailure::message)?;
    let (project, change, command) = (project.clone(), change.to_owned(), command.to_owned());
    control_plane::managed_execution::ManagedExecution::begin_startup(
        state, kind, project, change, command, request, plan,
    )
    .await
    .map_err(Into::into)
}

fn require_no_unfinished(
    actions: &[sdable_core::action::ActionExecution],
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<(), StartupFailure> {
    if let Some(original) = sdable_core::action::startup::unfinished_plan(actions, project, change)
        .map_err(StartupFailure::message)?
    {
        let mut failure = StartupFailure::message(
            "An unfinished startup must be reconciled before a new command",
        );
        failure.0.context["actionExecutionId"] = original.id.as_str().into();
        failure.0.context["sourceCommandId"] = original.source_command_id.as_deref().into();
        return Err(failure);
    }
    Ok(())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CompletedStartup {
    change: ChangeRecord,
    services: Vec<sdable_core::runtime::AttemptServiceBinding>,
    session_id: sdable_core::session::SessionId,
}
impl CompletedStartup {
    fn project_services(mut self, runtime: &sdable_core::runtime::RuntimeStore) -> Self {
        self.services = preview_runtime::project_preview_bindings(runtime, self.services);
        self
    }
}
impl From<CompletedStartup> for ApproveAndRunResult {
    fn from(value: CompletedStartup) -> Self {
        Self {
            change: value.change,
            services: value.services,
            session_id: value.session_id,
        }
    }
}
impl From<CompletedStartup> for ResumeChangeExecutionResult {
    fn from(value: CompletedStartup) -> Self {
        Self {
            change: value.change,
            services: value.services,
            session_id: value.session_id,
        }
    }
}

fn replay_outcome<T: serde::de::DeserializeOwned>(
    state: &RegistryState,
    project: &ProjectId,
    change: &str,
    kind: ActionKey,
    command: &str,
    request: &serde_json::Value,
) -> Result<Option<StartupOutcome<T>>, StartupFailure> {
    let change_id = sdable_core::authority::ChangeId::from(change.to_owned());
    let matches = state.change.authority.read_owned(project, |repo| {
        repo.with_read_snapshot(|repo| {
            let matches = repo.actions_for_command(project, command)?;
            if matches.is_empty() {
                let actions = repo.startup_recovery_actions(project, &change_id)?;
                require_no_unfinished(&actions, project, &change_id).map_err(ErrorInput::from)?;
            }
            Ok(matches)
        })
    })?;
    if let [action] = matches.as_slice() {
        if let Some(check) = sdable_core::action::startup::draft_openspec_blocked_check(action) {
            require_replay_identity(action, project, change, kind, request)?;
            return Ok(Some(StartupOutcome::Unready {
                unready: ComponentsUnready::single_check(check),
            }));
        }
    }
    let result = replay_completed::<T>(matches, project, change, kind, request)?;
    Ok(result.map(StartupOutcome::Started))
}

pub(super) fn completed<T: From<CompletedStartup>>(
    state: &RegistryState,
    project: &ProjectId,
    change: &str,
    kind: ActionKey,
    command: &str,
    request: &serde_json::Value,
) -> Result<Option<StartupOutcome<T>>, StartupFailure> {
    let outcome =
        replay_outcome::<CompletedStartup>(state, project, change, kind, command, request)?;
    let Some(outcome) = outcome else {
        return Ok(None);
    };
    Ok(Some(match outcome {
        StartupOutcome::Started(result) => {
            let runtime = state.runtime.snapshot(project)?;
            StartupOutcome::Started(T::from(result.project_services(&runtime)))
        }
        StartupOutcome::Unready { unready } => StartupOutcome::Unready { unready },
    }))
}

pub(super) async fn completed_off_worker<T>(
    app: tauri::AppHandle,
    project: ProjectId,
    change: String,
    kind: ActionKey,
    command: String,
    request: serde_json::Value,
) -> Result<Option<StartupOutcome<T>>, StartupFailure>
where
    T: From<CompletedStartup> + Send + 'static,
{
    let observed = control_plane::blocking::run("Startup replay observation", move || {
        let state = app.state::<RegistryState>();
        Ok(completed::<T>(
            &state, &project, &change, kind, &command, &request,
        ))
    })
    .await?;
    observed
}

pub(super) async fn completed_raw_off_worker<T>(
    app: tauri::AppHandle,
    project: ProjectId,
    change: String,
    kind: ActionKey,
    command: String,
    request: serde_json::Value,
) -> Result<Option<StartupOutcome<T>>, StartupFailure>
where
    T: serde::de::DeserializeOwned + Send + 'static,
{
    control_plane::blocking::run("Startup replay observation", move || {
        let state = app.state::<RegistryState>();
        Ok(replay_outcome::<T>(
            &state, &project, &change, kind, &command, &request,
        ))
    })
    .await?
}

fn replay_completed<T: serde::de::DeserializeOwned>(
    actions: Vec<sdable_core::action::ActionExecution>,
    project: &ProjectId,
    change: &str,
    kind: ActionKey,
    request: &serde_json::Value,
) -> Result<Option<T>, ErrorInput> {
    if actions.is_empty() {
        return Ok(None);
    }
    if actions.len() != 1 {
        return Err("Startup command has ambiguous receipts".into());
    }
    let action = &actions[0];
    let summary = action
        .result_summary
        .as_ref()
        .ok_or("Startup command result is unconfirmed")?;
    require_replay_identity(action, project, change, kind, request)?;
    if action.status != sdable_core::action::ActionStatus::Completed {
        if action.status == sdable_core::action::ActionStatus::Cancelled
            && summary.get("reason").and_then(serde_json::Value::as_str) == Some("basisChanged")
            && let Some(detail) = summary.get("detail").and_then(serde_json::Value::as_str)
        {
            return Err(ErrorInput::source(
                crate::git::GitMaterialError::BasisChanged(detail.into()),
            ));
        }
        if let Some(mut error) = crate::response::error_from_response(summary) {
            if let Some(context) = error.context.as_object_mut() {
                context.insert("actionExecutionId".into(), action.id.as_str().into());
            }
            return Err(error.into());
        }
        return Err(ErrorInput::message(format!(
            "Startup command result is unconfirmed; inspect execution {} before retrying",
            action.id.as_str()
        )));
    }
    let result = summary
        .get("startupResult")
        .ok_or("Startup command result is unconfirmed")?;
    serde_json::from_value(result.clone())
        .map(Some)
        .map_err(ErrorInput::source)
}

fn require_replay_identity(
    action: &sdable_core::action::ActionExecution,
    project: &ProjectId,
    change: &str,
    kind: ActionKey,
    request: &serde_json::Value,
) -> Result<(), ErrorInput> {
    if &action.project_id != project
        || action.change_id.as_ref().map(|id| id.as_str()) != Some(change)
        || action.kind != kind
        || action
            .result_summary
            .as_ref()
            .and_then(|summary| summary.get("startupRequest"))
            != Some(request)
    {
        return Err("Startup command identity was reused with different input or ownership".into());
    }
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(untagged)]
pub(crate) enum StartupOutcome<T> {
    Started(T),
    Unready { unready: ComponentsUnready },
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ComponentsUnready {
    checks: Vec<sdable_core::checks::CheckItem>,
    components: Vec<ComponentRequirement>,
}

impl ComponentsUnready {
    pub(super) fn single_check(check: sdable_core::checks::CheckItem) -> Self {
        Self {
            checks: vec![check],
            components: Vec::new(),
        }
    }

    pub(super) fn executor_wait(&self) -> bool {
        self.checks
            .iter()
            .any(|check| matches!(check.id.as_str(), "executorWaiting" | "executorNeedsAction"))
    }
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ComponentRequirement {
    id: String,
    name: String,
    service_id: Option<String>,
    reason: &'static str,
}

async fn resolved_services(
    state: &RegistryState,
    project: &ProjectId,
    change: &str,
) -> Result<Vec<sdable_core::runtime::ProjectServiceDefinition>, ErrorInput> {
    let change_id = sdable_core::authority::ChangeId::from(change.to_string());
    let app = state.app_handle.clone();
    let read_project = project.clone();
    let read_change_id = change_id.clone();
    let (runtime, store) = control_plane::blocking::run("Startup service observation", move || {
        let state = app.state::<RegistryState>();
        let runtime = load_change_runtime(&state, &read_project, &read_change_id)?;
        let store = state.runtime.snapshot(&read_project)?;
        Ok::<_, ErrorInput>((runtime, store))
    })
    .await?;
    let has_targets = match runtime.change.attempt_id.as_ref() {
        Some(attempt) => store.has_preview_start_targets(project, &change_id, attempt),
        None => store
            .configured_change_services(project, &change_id)
            .map(|services| !services.is_empty()),
    }
    .map_err(ErrorInput::source)?;
    if !has_targets {
        return Ok(Vec::new());
    }
    let node_runtime = super::execution_readiness::read_runtime_for_state_async(state).await?;
    let node_basis = node_runtime
        .execution_basis
        .as_ref()
        .map(|basis| basis.digest.as_str());
    let services = match runtime.change.attempt_id.as_ref() {
        Some(attempt) => store.services_for_runtime_start(project, &change_id, attempt, node_basis),
        None => store.resolve_change_services(project, &change_id, node_basis),
    }
    .map_err(ErrorInput::source)?;
    Ok(services)
}

pub(super) async fn required_components(
    state: &RegistryState,
    project: &ProjectId,
    change: &str,
) -> Result<Option<ComponentsUnready>, StartupFailure> {
    if !state.application_configuration.preview_enabled() {
        return Ok(None);
    }
    let services = resolved_services(state, project, change).await?;
    inspect_components(state.preview_providers.bundles(), services, async {
        tokio::join!(
            async {
                crate::base_component::ManagedComponent::tilt_for_state(state)?
                    .status_observation(false, false)
                    .await
            },
            async {
                let app = state.app_handle.clone();
                crate::control_plane::blocking::run("Startup Node observation", move || {
                    Ok(read_runtime_for_state(&app.state::<RegistryState>())?.node)
                })
                .await
            },
        )
    })
    .await
}

pub(super) async fn required_input_components(
    state: &RegistryState,
    input: &StartupInput,
) -> Result<Option<ComponentsUnready>, StartupFailure> {
    inspect_components(
        state.preview_providers.bundles(),
        input.services.clone(),
        async {
            tokio::join!(
                async {
                    crate::base_component::ManagedComponent::tilt_for_state(state)?
                        .status_observation(false, false)
                        .await
                },
                async {
                    input.node_status.clone().ok_or_else(|| {
                        ErrorInput::from("Runtime Service Node observation is missing")
                    })
                },
            )
        },
    )
    .await
}

async fn inspect_components(
    bundles: &crate::preview_bundle::PreviewBundleRegistry,
    services: Vec<sdable_core::runtime::ProjectServiceDefinition>,
    foundations: impl std::future::Future<
        Output = (
            Result<(crate::base_component::ComponentStatus, Option<ErrorInput>), ErrorInput>,
            Result<sdable_core::node_runtime::NodeRuntimeStatus, ErrorInput>,
        ),
    >,
) -> Result<Option<ComponentsUnready>, StartupFailure> {
    if services.is_empty() {
        return Ok(None);
    }
    let (tilt, node) = foundations.await;
    let mut components = Vec::new();
    let mut checks = Vec::new();
    let mut errors = Vec::new();
    match tilt {
        Ok((tilt, failure)) => {
            checks.extend(tilt.checks);
            errors.extend(failure);
            if !tilt.ready {
                components.push(ComponentRequirement {
                    id: "tilt".into(),
                    name: "Tilt".into(),
                    service_id: None,
                    reason: if tilt.update_available {
                        "updateRequired"
                    } else {
                        "missing"
                    },
                });
            }
        }
        Err(error) => record_probe_failure(&mut checks, &mut errors, "tilt", "Tilt", error),
    }
    let node = match node {
        Ok(node) => {
            checks.push(crate::check_projection::condition(
                "node",
                "Node.js",
                node.executable_ready(),
                "nodeUnavailable",
                if node.command.is_none() {
                    "Node executable is not configured"
                } else {
                    "Node executable is unavailable"
                },
            ));
            Some(node)
        }
        Err(error) => {
            record_probe_failure(&mut checks, &mut errors, "node", "Node.js", error);
            None
        }
    };
    if node.is_none() {
        for service in &services {
            checks.push(crate::check_projection::not_run(
                format!("service:{}", service.id.as_str()),
                service.name.clone(),
                &["node"],
            ));
        }
        return Err(failed_observation(errors, checks));
    }
    let node = node.expect("observed Node");
    let need_web = services.iter().any(|s| s.bundle.id == "web");
    let need_tauri = services.iter().any(|s| s.bundle.id == "tauri");
    let (web, tauri) = tokio::join!(
        async {
            if need_web {
                Some(
                    bundles
                        .status_observation(crate::preview_bundle::PreviewBundleId::Web, &node)
                        .await,
                )
            } else {
                None
            }
        },
        async {
            if need_tauri {
                Some(
                    bundles
                        .status_observation(crate::preview_bundle::PreviewBundleId::Tauri, &node)
                        .await,
                )
            } else {
                None
            }
        },
    );
    for service in services {
        let result = match crate::preview_bundle::PreviewBundleId::parse(&service.bundle.id) {
            Ok(crate::preview_bundle::PreviewBundleId::Web) => {
                web.as_ref().expect("requested web").clone()
            }
            Ok(crate::preview_bundle::PreviewBundleId::Tauri) => {
                tauri.as_ref().expect("requested tauri").clone()
            }
            Err(error) => Err(error),
        };
        match result {
            Ok((status, failure)) => {
                errors.extend(failure);
                checks.extend(status.checks.into_iter().map(|mut check| {
                    check.id = format!("{}:{}", service.id.as_str(), check.id);
                    if let sdable_core::checks::CheckState::NotRun { dependencies, .. } =
                        &mut check.state
                    {
                        for dependency in dependencies {
                            *dependency = format!("{}:{}", service.id.as_str(), dependency);
                        }
                    }
                    check
                }));
                let reason = if !status.installed {
                    Some("missing")
                } else if !status.ready {
                    Some("dependencies")
                } else {
                    None
                };
                if let Some(reason) = reason {
                    components.push(ComponentRequirement {
                        id: service.bundle.id.clone(),
                        name: status.name,
                        service_id: Some(service.id.as_str().into()),
                        reason,
                    });
                }
            }
            Err(error) => record_probe_failure(
                &mut checks,
                &mut errors,
                &format!("service:{}", service.id.as_str()),
                &service.name,
                error,
            ),
        }
    }
    if !errors.is_empty() {
        return Err(failed_observation(errors, checks));
    }
    Ok((!components.is_empty()).then_some(ComponentsUnready { components, checks }))
}

fn record_probe_failure(
    checks: &mut Vec<sdable_core::checks::CheckItem>,
    errors: &mut Vec<ErrorInput>,
    id: &str,
    title: &str,
    error: ErrorInput,
) {
    let failure = StartupFailure::from(error);
    checks.push(crate::check_projection::settled(
        id,
        title,
        sdable_core::checks::CheckConclusion::Failed {
            error: sdable_core::checks::CheckFailure::from(&failure.0),
        },
    ));
    errors.push(failure.0.into());
}
fn failed_observation(
    errors: Vec<ErrorInput>,
    checks: Vec<sdable_core::checks::CheckItem>,
) -> StartupFailure {
    let mut failure = StartupFailure::from(ErrorInput::combined(
        "Startup component observations failed",
        errors,
    ));
    if !failure.0.context.is_object() {
        failure.0.context = serde_json::json!({"upstreamContext": failure.0.context});
    }
    failure.0.context["startupChecks"] = serde_json::json!(checks);
    failure
}

sdable_core::module_failure!(pub(super) StartupFailure, "changeStartupFailed");

#[cfg(test)]
mod tests;

#[cfg(test)]
mod live_agent_tests;
