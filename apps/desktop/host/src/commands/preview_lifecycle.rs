use super::*;
use crate::control_plane::task_supervisor::TaskOutcome;
use sdable_core::authority::{AttemptId, ChangeId};
use sdable_core::error::ErrorInput;
use sdable_core::runtime::{AttemptServiceBinding, ServiceRuntimeState as RuntimeState};

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PreviewRuntimeAction {
    Start,
    Stop,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRuntimeStatus {
    services: Vec<AttemptServiceBinding>,
    preview_context: sdable_core::evidence::review::ReviewPreviewContext,
    operating: bool,
    has_start_targets: bool,
    configuration_changed: bool,
    execution: Option<sdable_core::action::ActionExecution>,
}

fn current_attempt(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<AttemptId, ErrorInput> {
    ensure_registered_project(state, project)?;
    let id = state.change.authority.read_owned(project, |authority| {
        authority
            .change(project, change)
            .map_err(ErrorInput::from)?
            .attempt_id
            .ok_or_else(|| agents::tool_rejection("Change has no bound Attempt"))
    })?;
    runtime_attempt(state, project, &id)?;
    Ok(id)
}

pub(super) fn status(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
    execution_id: Option<&str>,
) -> Result<PreviewRuntimeStatus, ErrorInput> {
    let attempt = current_attempt(state, project, change)?;
    if let Some(_usage) = state.runtime.observe_resources(project, &attempt)? {
        let bindings = state
            .runtime
            .snapshot(project)?
            .bindings_for_attempt(&attempt);
        for binding in bindings {
            if binding.failure_kind == Some(sdable_core::runtime::ServiceFailureKind::CleanupFailed)
                || matches!(binding.state, RuntimeState::Stopped | RuntimeState::Pending)
            {
                continue;
            }
            let observed = crate::workspace_tilt::observe(&binding);
            let next = match observed {
                Ok(Some(next)) => next,
                result => {
                    let mut next = binding.clone();
                    next.state = RuntimeState::Unknown;
                    next.endpoint = None;
                    let failure = match result {
                        Err(error) => error,
                        _ => "Runtime has no live Host observation; start or stop to reconcile it"
                            .into(),
                    };
                    next.last_error = Some(failure.as_error().to_string());
                    next.diagnostic = Some(crate::response::diagnostic(
                        "previewServiceStartupFailed",
                        failure,
                    ));
                    if let Some(preview) = next.preview.as_mut() {
                        preview.state = sdable_core::runtime::AttemptPreviewStatus::Failed;
                        preview.endpoint = None;
                    }
                    next
                }
            };
            let (_, applied) = state.runtime.record_runtime_observation(&binding, &next)?;
            if applied {
                emit_preview_projection_invalidation(state, project);
            }
        }
    }
    use crate::control_plane::change::ActionReadScope;
    let belongs = |execution: &sdable_core::action::ActionExecution| {
        execution.project_id == *project
            && execution.change_id.as_ref() == Some(change)
            && matches!(
                execution.kind,
                sdable_core::action::ActionKey::StartPreview
                    | sdable_core::action::ActionKey::StopPreview
                    | sdable_core::action::ActionKey::ApproveAndRun
                    | sdable_core::action::ActionKey::ResumeChange
            )
    };
    let execution = if let Some(id) = execution_id {
        Some(
            state
                .change
                .authority
                .read_owned(project, |authority| {
                    Ok(authority.action_execution(project, &id.to_string().into())?)
                })?
                .filter(belongs)
                .ok_or_else(|| {
                    agents::tool_rejection("Preview operation does not belong to this Change")
                })?,
        )
    } else {
        state
            .change
            .action_snapshot(project, &ActionReadScope::Change(change.clone()))?
            .executions_for_project(project)
            .into_iter()
            .filter(belongs)
            .max_by_key(|execution| (execution.started_at_ms, execution.id.as_str().to_string()))
    };
    let runtime = state.runtime.snapshot(project)?;
    Ok(PreviewRuntimeStatus {
        services: preview_runtime::project_preview_bindings(
            &runtime,
            runtime.bindings_for_attempt(&attempt),
        ),
        preview_context: crate::control_plane::preview::environment::for_attempt(
            state,
            project,
            change,
            Some(&attempt),
        ),
        operating: state.runtime.lifecycle_active(&attempt),
        configuration_changed: runtime.preview_configuration_changed(&attempt, |reference| {
            let id = crate::preview_bundle::PreviewBundleId::parse(&reference.id).ok()?;
            state.preview_providers.bundles().service_reference(id).ok()
        }),
        has_start_targets: runtime
            .has_preview_start_targets(project, change, &attempt)
            .map_err(ErrorInput::source)?,
        execution,
    })
}

#[tauri::command(async, root = "crate")]
pub async fn get_preview_runtime_status(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    execution_id: Option<String>,
) -> Result<PreviewRuntimeStatus, crate::response::CommandError> {
    crate::command_error_scope!("get_preview_runtime_status", async {
        crate::control_plane::blocking::run("get_preview_runtime_status", move || {
            let state = app.state::<RegistryState>();
            status(
                &state,
                &ProjectId::from(project_id),
                &ChangeId::from(change_id),
                execution_id.as_deref(),
            )
        })
        .await
    })
}

#[derive(serde::Serialize)]
#[serde(untagged)]
pub enum PreviewRuntimeReceipt {
    Started {
        #[serde(rename = "executionId")]
        execution_id: String,
    },
    Unready {
        unready: startup_execution::ComponentsUnready,
    },
}

#[tauri::command(root = "crate")]
pub async fn preview_runtime_action(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    action: PreviewRuntimeAction,
) -> Result<PreviewRuntimeReceipt, crate::response::CommandError> {
    crate::command_error_scope!("preview_runtime_action", async {
        launch(
            app,
            ProjectId::from(project_id),
            ChangeId::from(change_id),
            action,
            None,
        )
        .await
    })
}

pub(super) async fn launch(
    app: tauri::AppHandle,
    project: ProjectId,
    change: ChangeId,
    action: PreviewRuntimeAction,
    caller_session: Option<sdable_core::session::SessionId>,
) -> Result<PreviewRuntimeReceipt, ErrorInput> {
    use crate::control_plane::task_supervisor::supervisor;
    let owner = supervisor(&app)?;
    let agent_requested = caller_session.is_some();
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let admitted_app = app.clone();
    let state = app.state::<RegistryState>();
    owner.submit_top_level(
        &state.exit_coordinator,
        "preview_runtime_action",
        async move {
            let result = async move {
                let state = admitted_app.state::<RegistryState>();
                let mut sender = Some(sender);
                let result: Result<(), sdable_core::error::ScopedError> =
                    crate::response::unwind::future(
                        "preview_runtime_action",
                        std::panic::AssertUnwindSafe(async {
                            let attempt_app = state.app_handle.clone();
                            let attempt_project = project.clone();
                            let attempt_change = change.clone();
                            let attempt = control_plane::blocking::run(
                                "Preview lifecycle Attempt",
                                move || {
                                    current_attempt(
                                        &attempt_app.state::<RegistryState>(),
                                        &attempt_project,
                                        &attempt_change,
                                    )
                                },
                            )
                            .await
                            .map_err(|error| {
                                sdable_core::error::ErrorScope::named("previewServiceStartupFailed")
                                    .capture(error)
                            })?;
                            if matches!(action, PreviewRuntimeAction::Start) {
                                start_services(&state, &project, &change, &attempt)
                                    .await
                                    .map_err(|error| {
                                        sdable_core::error::ErrorScope::named(
                                            "previewServiceStartupFailed",
                                        )
                                        .capture(error)
                                    })?;
                            }
                            let component_app = state.app_handle.clone();
                            let _component_use = control_plane::blocking::run(
                                "Preview lifecycle component guard",
                                move || {
                                    component_app
                                        .state::<RegistryState>()
                                        .preview_providers
                                        .bundles()
                                        .service_guard(false)
                                },
                            )
                            .await
                            .map_err(|error| {
                                sdable_core::error::ErrorScope::named("previewServiceStartupFailed")
                                    .capture(error)
                            })?;
                            if matches!(action, PreviewRuntimeAction::Start)
                                && let Some(unready) = startup_execution::required_components(
                                    &state,
                                    &project,
                                    change.as_str(),
                                )
                                .await
                                .map_err(|error| error.0)?
                            {
                                if let Some(sender) = sender.take() {
                                    let _ =
                                        sender.send(Ok(PreviewRuntimeReceipt::Unready { unready }));
                                }
                                return Ok(());
                            }
                            let kind = match action {
                                PreviewRuntimeAction::Start => {
                                    sdable_core::action::ActionKey::StartPreview
                                }
                                PreviewRuntimeAction::Stop => {
                                    sdable_core::action::ActionKey::StopPreview
                                }
                            };
                            let actor = caller_session
                                .as_ref()
                                .map(|id| sdable_core::action::ActionActor::Agent {
                                    session_id: id.as_str().to_string(),
                                })
                                .unwrap_or(sdable_core::action::ActionActor::Human);
                            let (receipt_project, receipt_change) =
                                (project.clone(), change.as_str().to_owned());
                            let execution =
                                control_plane::managed_execution::ManagedExecution::begin_preview(
                                    &state,
                                    kind,
                                    receipt_project,
                                    receipt_change,
                                    attempt.clone(),
                                    actor,
                                    Duration::from_secs(30 * 60),
                                )
                                .await
                                .map_err(|error| {
                                    sdable_core::error::ErrorScope::named(
                                        "previewServiceStartupFailed",
                                    )
                                    .capture(error)
                                })?;
                            if let Some(sender) = sender.take() {
                                let _ = sender.send(Ok(PreviewRuntimeReceipt::Started {
                                    execution_id: execution.id().as_str().to_string(),
                                }));
                            }
                            let execution_app = admitted_app.clone();
                            execution
                                .execute_async(
                                    move |execution| {
                                        Box::pin(async move {
                                            execute(
                                                &execution_app.state::<RegistryState>(),
                                                &project,
                                                &change,
                                                &attempt,
                                                action,
                                                execution,
                                            )
                                            .await
                                            .map_err(|error| error.0)
                                        })
                                    },
                                    |_| (None, None),
                                )
                                .await
                        }),
                    )
                    .await
                    .and_then(|result| result);
                if let Err(error) = result {
                    if let Some(sender) = sender.take() {
                        let _ = sender.send(Err(error.clone().into()));
                    }
                    if !agent_requested || !ErrorInput::from(error.clone()).is_rejection() {
                        crate::control_plane::task_supervisor::report(&admitted_app, error);
                    }
                }
                Ok(())
            }
            .await;
            TaskOutcome::from_scoped_result(result)
        },
        |outcome| async move { outcome.and_then(|result| result) },
    )?;
    receiver.await.map_err(ErrorInput::source)?
}

async fn execute(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
    original_attempt: &AttemptId,
    action: PreviewRuntimeAction,
    execution: &mut control_plane::managed_execution::ManagedExecution<'_>,
) -> Result<(), startup_execution::StartupFailure> {
    let attempt_app = state.app_handle.clone();
    let attempt_project = project.clone();
    let attempt_change = change.clone();
    let attempt = control_plane::blocking::run("Preview execution Attempt", move || {
        current_attempt(
            &attempt_app.state::<RegistryState>(),
            &attempt_project,
            &attempt_change,
        )
    })
    .await
    .map_err(startup_execution::StartupFailure::from)?;
    if &attempt != original_attempt {
        return Err(startup_execution::StartupFailure::message(
            "Preview request Attempt changed before execution",
        ));
    }
    match action {
        PreviewRuntimeAction::Start => {
            let _execution = begin_scoped_execution_start(state, project, Some(change)).await?;
            let services = start_services(state, project, change, &attempt).await?;
            let mut plan = sdable_core::action::startup::plan(&services)
                .map_err(sdable_core::error::ErrorInput::message)?;
            plan.retain(|step| step.key != "agentStartup");
            let (phase_app, phase_project, phase_attempt) =
                (state.app_handle.clone(), project.clone(), attempt.clone());
            execution
                .prepare_preview(plan, move || {
                    preview_runtime_attempt(
                        &phase_app.state::<RegistryState>(),
                        &phase_project,
                        &phase_attempt,
                    )
                    .and_then(|_| require_preview_services(&services))
                    .map_err(|error| {
                        sdable_core::error::ErrorScope::named("previewServiceStartupFailed")
                            .capture(error)
                    })
                })
                .await?;
            start_attempt_services_inner(state, project, &attempt, execution, None).await?;
        }
        PreviewRuntimeAction::Stop => {
            stop_attempt_services_inner(
                state,
                project,
                &attempt,
                AttemptStopMode::Explicit,
                Some(execution),
            )
            .await?
            .require_settled()?;
        }
    }
    Ok(())
}

async fn start_services(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
    attempt: &AttemptId,
) -> Result<Vec<sdable_core::runtime::ProjectServiceDefinition>, ErrorInput> {
    let app = state.app_handle.clone();
    let read_project = project.clone();
    let snapshot = crate::control_plane::blocking::run("Preview runtime observation", move || {
        app.state::<RegistryState>().runtime.snapshot(&read_project)
    })
    .await?;
    let services = snapshot
        .services_for_runtime_start(
            project,
            change,
            attempt,
            super::execution_readiness::read_runtime_for_state_async(state)
                .await?
                .execution_basis
                .as_ref()
                .map(|basis| basis.digest.as_str()),
        )
        .map_err(ErrorInput::source)?;
    require_preview_services(&services)?;
    Ok(services)
}

fn require_preview_services(
    services: &[sdable_core::runtime::ProjectServiceDefinition],
) -> Result<(), ErrorInput> {
    if services.is_empty() {
        return Err(agents::tool_rejection(
            "No services are available for this Attempt Preview. Select a service for this Change or configure Project default services, and check service qualification in Settings. A frozen Attempt keeps its original service selection.",
        ));
    }
    Ok(())
}

#[cfg(test)]
use super::attempt_runtime_stop::{record_stop_outcome, stop_order, stop_plan};

#[cfg(test)]
mod tests;
