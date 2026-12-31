use super::*;
use sdable_core::error::ErrorInput;

#[tauri::command(root = "crate")]
#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
)]
pub async fn capture_attempt_preview(
    app: tauri::AppHandle,
    project_id: String,
    attempt_id: String,
    service_id: Option<String>,
) -> Result<sdable_core::runtime::PreviewCapture, crate::response::CommandError> {
    crate::command_error_scope!("capture_attempt_preview", async {
        tauri::async_runtime::spawn_blocking(move || {
            let state = app.state::<RegistryState>();
            let project_id = ProjectId::from(project_id);
            let attempt_id = sdable_core::authority::AttemptId::from(attempt_id);
            runtime_attempt(&state, &project_id, &attempt_id)?;
            let runtime = state.runtime.snapshot(&project_id)?;
            let binding = resolve_preview_binding(&runtime, &attempt_id, service_id.as_deref())?;
            let service = basis_service(&runtime, &binding)?;
            let instance = sdable_core::runtime::ServiceRuntimeRef::new(
                attempt_id.clone(),
                binding.service_id.clone(),
            );
            state.runtime.with_instance_operation(&instance, || {
                let lease =
                    begin_preview_capture(&app, &project_id, &attempt_id, &binding.service_id)?;
                let _execution_start = begin_project_execution_start(&state, &project_id)?;
                if binding.state != sdable_core::runtime::ServiceRuntimeState::Ready {
                    return Err("preview must be ready before capture".into());
                }
                let target = lease.bind_target(binding.clone())?;
                let providers = state
                    .project_preview_providers(&project_id)
                    .map_err(sdable_core::error::ErrorInput::message)?;
                let node = preview_provider_node(&state)?;
                let capture = super::capture_files::create_registered(
                    &state,
                    &target,
                    &binding,
                    Default::default(),
                    |output| providers.capture_to_blocking(&binding, &service, &node, output),
                )?;
                emit_preview_projection_invalidation(&state, &project_id);
                Ok(capture)
            })
        })
        .await
        .map_err(|error| {
            ErrorInput::from(crate::response::unwind::tauri_join_failure(
                "capture_attempt_preview",
                error,
            ))
        })?
    })
}

#[tauri::command(async, root = "crate")]
pub async fn get_preview_activity(
    app: tauri::AppHandle,
    project_id: String,
    attempt_id: String,
    service_id: Option<String>,
) -> Result<control_plane::preview::PreviewActivitySnapshot, crate::response::CommandError> {
    crate::command_error_scope!("get_preview_activity", async {
        crate::control_plane::blocking::run("get_preview_activity", move || {
            let state = app.state::<RegistryState>();
            let project_id = ProjectId::from(project_id);
            let attempt_id = sdable_core::authority::AttemptId::from(attempt_id);
            runtime_attempt(&state, &project_id, &attempt_id)?;
            let binding = resolve_preview_binding(
                &state.runtime.snapshot(&project_id)?,
                &attempt_id,
                service_id.as_deref(),
            )?;
            let instance = sdable_core::runtime::ServiceRuntimeRef::new(
                attempt_id,
                binding.service_id,
            );
            Ok::<_, ErrorInput>(state.runtime.activity(&instance))
        })
        .await
    })
}

#[tauri::command(root = "crate")]
#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
)]
pub async fn present_attempt_preview(
    app: tauri::AppHandle,
    project_id: String,
    attempt_id: String,
    service_id: Option<String>,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("present_attempt_preview", async {
        let project_id = ProjectId::from(project_id);
        let attempt_id = sdable_core::authority::AttemptId::from(attempt_id);
        let read_app = app.clone();
        let read_project = project_id.clone();
        let read_attempt = attempt_id.clone();
        let read_service = service_id.clone();
        let (binding, service, providers) =
            crate::control_plane::blocking::run("present_attempt_preview observation", move || {
                let state = read_app.state::<RegistryState>();
                runtime_attempt(&state, &read_project, &read_attempt)?;
                let runtime = state.runtime.snapshot(&read_project)?;
                let binding =
                    resolve_preview_binding(&runtime, &read_attempt, read_service.as_deref())?;
                if binding.state != sdable_core::runtime::ServiceRuntimeState::Ready {
                    return Err("Preview instance is not available for presentation".into());
                }
                if binding.preview.as_ref().is_none_or(|preview| {
                    preview.presentation
                        != sdable_core::runtime_instance::RuntimePresentationKind::NativeWindow
                }) {
                    return Err("Preview does not use a native window presentation".into());
                }
                let service = basis_service(&runtime, &binding)?;
                let providers = state
                    .project_preview_providers(&read_project)
                    .map_err(sdable_core::error::ErrorInput::message)?;
                Ok::<_, ErrorInput>((binding, service, providers))
            })
            .await?;
        let state = app.state::<RegistryState>();
        let node = super::execution_readiness::node_execution_basis_async(&state)
            .await?
            .command;
        tauri::async_runtime::spawn_blocking(move || {
            providers.present_blocking(&binding, &service, &node)
        })
        .await
        .map_err(|error| {
            ErrorInput::from(crate::response::unwind::tauri_join_failure(
                "present_attempt_preview",
                error,
            ))
        })?
    })
}

pub(super) fn begin_preview_activity(
    state: &RegistryState,
    project_id: ProjectId,
    attempt_id: sdable_core::authority::AttemptId,
    service_id: sdable_core::runtime::ServiceId,
    consumer: control_plane::preview::PreviewConsumerKind,
) -> Result<String, ErrorInput> {
    runtime_attempt(state, &project_id, &attempt_id)?;
    let binding = state
        .runtime
        .snapshot(&project_id)?
        .binding(&attempt_id, &service_id)
        .ok_or_else(|| "Attempt has no Preview instance")?;
    if binding.state != sdable_core::runtime::ServiceRuntimeState::Ready {
        return Err("Preview instance is not available for interaction".into());
    }
    let instance = sdable_core::runtime::ServiceRuntimeRef::new(attempt_id, service_id);
    let runtime_root = state
        .project_preview_runtime(&project_id)
        .map_err(sdable_core::error::ErrorInput::message)?;
    let lease = state
        .runtime
        .acquire_activity(&runtime_root, &project_id, &instance, consumer)?;
    Ok(lease)
}

#[tauri::command(async, root = "crate")]
pub async fn begin_preview_view(
    app: tauri::AppHandle,
    project_id: String,
    attempt_id: String,
    service_id: Option<String>,
) -> Result<String, crate::response::CommandError> {
    crate::command_error_scope!("begin_preview_view", async {
        crate::control_plane::blocking::run("begin_preview_view", move || {
            let project_id = ProjectId::from(project_id);
            let attempt_id = sdable_core::authority::AttemptId::from(attempt_id);
            let state = app.state::<RegistryState>();
            let binding = resolve_preview_binding(
                &state.runtime.snapshot(&project_id)?,
                &attempt_id,
                service_id.as_deref(),
            )?;
            let instance = sdable_core::runtime::ServiceRuntimeRef::new(
                attempt_id.clone(),
                binding.service_id.clone(),
            );
            let lease = begin_preview_activity(
                &state,
                project_id.clone(),
                attempt_id.clone(),
                binding.service_id,
                control_plane::preview::PreviewConsumerKind::Viewer,
            )?;
            state.runtime.emit_activity(&app, &project_id, &instance);
            Ok::<_, ErrorInput>(lease)
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn end_preview_activity(
    app: tauri::AppHandle,
    project_id: String,
    attempt_id: String,
    service_id: Option<String>,
    lease_id: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("end_preview_activity", async {
        crate::control_plane::blocking::run("end_preview_activity", move || {
            let project_id = ProjectId::from(project_id);
            let attempt_id = sdable_core::authority::AttemptId::from(attempt_id);
            let state = app.state::<RegistryState>();
            ensure_registered_project(&state, &project_id)?;
            let record = state
                .change
                .authority
                .read_owned(&project_id, |authority| authority.attempt(&attempt_id))?;
            let Some(record) = record else {
                return Ok(());
            };
            if record.project_id != project_id {
                return Err("attempt belongs to another project".into());
            }
            let requested_service = service_id
                .map(sdable_core::runtime::ServiceId::parse)
                .transpose()
                .map_err(sdable_core::error::ErrorInput::message)?;
            if let Some(instance) = state.runtime.release_activity_by_lease(
                &attempt_id,
                requested_service.as_ref(),
                &lease_id,
            )? {
                state.runtime.emit_activity(&app, &project_id, &instance);
            }
            Ok(())
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn read_preview_capture(
    app: tauri::AppHandle,
    project_id: String,
    attempt_id: String,
    capture_id: String,
) -> Result<String, crate::response::CommandError> {
    crate::command_error_scope!("read_preview_capture", async {
        crate::control_plane::blocking::run("read_preview_capture", move || {
            use base64::Engine;
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let attempt = sdable_core::authority::AttemptId::from(attempt_id);
            let (_, bytes) =
                super::capture_files::read_registered(&state, &project, &attempt, &capture_id)?;
            Ok::<_, ErrorInput>(format!(
                "data:image/png;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(bytes)
            ))
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn delete_preview_capture(
    app: tauri::AppHandle,
    project_id: String,
    attempt_id: String,
    capture_id: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("delete_preview_capture", async {
        crate::control_plane::blocking::run("delete_preview_capture", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let attempt = sdable_core::authority::AttemptId::from(attempt_id);
            let _execution_start = begin_project_execution_start(&state, &project)?;
            super::capture_files::delete_registered(&state, &project, &attempt, &capture_id)?;
            emit_preview_projection_invalidation(&state, &project);
            Ok(())
        })
        .await
    })
}

pub(super) fn ensure_registered_session(
    state: &RegistryState,
    session_id: &sdable_core::session::SessionId,
) -> Result<sdable_core::session::AgentSession, ErrorInput> {
    let sessions = state
        .sessions
        .read_session(session_id)
        .map_err(|error| error.context("Reading registered Session"))?;
    let session = sessions
        .session(session_id)
        .ok_or_else(|| "agent session not found")?;
    drop(sessions);
    ensure_registered_project(state, &session.project_id)
        .map_err(|error| error.context("Checking the Session project registration"))?;
    Ok(session)
}

pub(super) type RunChangeContext =
    sdable_core::change_context::ChangeContext<sdable_core::change_context::RunAction>;

pub(super) fn load_run_change_context(
    state: &RegistryState,
    project_id: ProjectId,
    change_id: sdable_core::authority::ChangeId,
    expected_revision: u64,
    command_id: String,
    mode: sdable_core::change_context::RunMode,
) -> Result<RunChangeContext, startup_execution::StartupFailure> {
    use sdable_core::change_context::{
        ChangeContext, ChangeContextPhase, ChangeFacts, ChangeScope, RunAction, RunInput,
    };

    ensure_registered_project(state, &project_id)?;
    let runtime = load_change_runtime(state, &project_id, &change_id)?;
    if runtime.change.revision != expected_revision {
        return Err(sdable_core::authority::AuthorityError::StaleRevision {
            expected: expected_revision,
            actual: runtime.change.revision,
        }
        .into());
    }
    let mut context = ChangeContext::<RunAction>::new(
        command_id,
        RunInput {
            mode,
            expected_revision,
        },
        ChangeScope {
            project_id,
            change_id,
        },
    );
    context.facts = Some(ChangeFacts {
        runtime,
        preflight: None,
    });
    context
        .advance(ChangeContextPhase::Loaded)
        .map_err(sdable_core::error::ErrorInput::message)?;
    Ok(context)
}

pub(super) fn plan_run_session(
    state: &RegistryState,
    context: &mut RunChangeContext,
    agent_scene: &str,
) -> Result<(), ErrorInput> {
    use sdable_core::change_context::{ChangeContextPhase, ExecutionSessionDisposition};
    let trigger = super::agent_intents::execution_trigger(agent_scene)?;
    context.environment.execution_session = Some(
        match super::agent_intents::resolve(state, trigger.intent()).and_then(|result| {
            (result
                .selection
                .map(|_| ())
                .ok_or_else(|| result.failures.join("; ")))
            .map_err(ErrorInput::message)
        }) {
            Ok(()) => ExecutionSessionDisposition::Create,
            Err(error) => ExecutionSessionDisposition::Blocked(error),
        },
    );
    if let Some(ExecutionSessionDisposition::Blocked(error)) =
        &context.environment.execution_session
    {
        return Err(error.clone().context(format!(
            "Execution intent is blocked: {error}",
            error = error.as_error()
        )));
    }
    context.environment.host_ready = true;
    context.plan_effect("change-authority");
    context.plan_effect("preview-runtime");
    context.plan_effect("session-turn");
    (context.advance(ChangeContextPhase::Planned)).map_err(ErrorInput::message)
}

pub(super) fn refresh_run_context_facts(
    state: &RegistryState,
    context: &mut RunChangeContext,
) -> Result<(), ErrorInput> {
    let runtime = load_change_runtime(state, &context.scope.project_id, &context.scope.change_id)?;
    let preflight = compute_preflight(
        state,
        context.scope.project_id.clone(),
        context.scope.change_id.clone(),
    )?;
    context.facts = Some(sdable_core::change_context::ChangeFacts {
        runtime,
        preflight: Some(preflight),
    });
    Ok(())
}

pub(super) async fn establish_run_session(
    app: &tauri::AppHandle,
    context: &mut RunChangeContext,
    running: &ChangeRecord,
    output_locale: sdable_core::session_context::OutputLocale,
    agent_scene: &str,
    startup_owner: &Arc<super::command_support::ProjectExecutionStartGuard>,
) -> Result<control_plane::managed_execution::StepResult<sdable_core::session::SessionId>, ErrorInput>
{
    use sdable_core::change_context::ExecutionSessionDisposition;

    let disposition = context
        .environment
        .execution_session
        .clone()
        .ok_or_else(|| "Run context has no execution Session plan")?;
    let admitted = match disposition {
        ExecutionSessionDisposition::Create => {
            let trigger = super::agent_intents::execution_trigger(agent_scene)?;
            super::intent_agent_session::ensure_work_round_worker_session(
                app.state(),
                running,
                trigger,
                super::startup_execution::target::open_command(&context.meta.command_id),
                false,
            )
            .await?
        }
        ExecutionSessionDisposition::Blocked(error) => return Err(ErrorInput::from(error)),
    };
    let session = admitted.session;
    context.action.session_id = Some(session.id.clone());
    let managed_execution_permission = admitted
        .selection
        .as_ref()
        .and_then(|selection| selection.managed_execution_permission)
        .ok_or("Execution Session has no resolved managed execution permission")?;
    let reused = super::work_round::admit_worker(
        app,
        running,
        &session,
        output_locale,
        &context.meta.command_id,
        agent_scene,
        managed_execution_permission,
        Some(startup_owner),
    )
    .await?;
    Ok(if reused {
        control_plane::managed_execution::StepResult::Reused {
            value: session.id,
            reason: "Original Agent Turn admission is recorded; its actual outcome remains in that Session and no dispatch was repeated".into(),
        }
    } else {
        control_plane::managed_execution::StepResult::Completed(session.id)
    })
}

pub(super) async fn execute_run_context(
    app: &tauri::AppHandle,
    context: &mut RunChangeContext,
    running: &ChangeRecord,
    output_locale: sdable_core::session_context::OutputLocale,
    agent_scene: &str,
    execution: &mut control_plane::managed_execution::ManagedExecution<'_>,
    startup: &startup_execution::StartupInput,
    startup_owner: &Arc<super::command_support::ProjectExecutionStartGuard>,
) -> Result<Vec<sdable_core::runtime::AttemptServiceBinding>, startup_execution::StartupFailure> {
    use sdable_core::change_context::{ChangeContextPhase, EffectState, RunOutput};

    context
        .settle_effect(
            "change-authority",
            EffectState::Applied,
            Some(format!("revision {}", running.revision)),
        )
        .map_err(sdable_core::error::ErrorInput::message)?;
    context
        .advance(ChangeContextPhase::Executing)
        .map_err(sdable_core::error::ErrorInput::message)?;
    let attempt_id = running
        .attempt_id
        .clone()
        .ok_or_else(|| "Running Change has no Attempt")?;
    context.action.attempt_id = Some(attempt_id.as_str().to_string());

    let (mut result, published_generation) = match start_attempt_services_inner(
        &app.state::<RegistryState>(),
        &context.scope.project_id,
        &attempt_id,
        execution,
        Some(startup),
    )
    .await
    {
        Ok(started) => {
            let generation = started.published_generation;
            let result: Result<_, startup_execution::StartupFailure> = async {
                context
                    .settle_effect("preview-runtime", EffectState::Applied, None)
                    .map_err(sdable_core::error::ErrorInput::message)?;
                let session_id = execution
                    .step_result_async("agentStartup", async {
                        establish_run_session(app, context, running, output_locale, agent_scene, startup_owner)
                            .await
                            .map_err(|error| startup_execution::StartupFailure::from(error).0)
                    })
                    .await?;
                context
                    .settle_effect(
                        "session-turn",
                        EffectState::Applied,
                        Some(session_id.as_str().to_string()),
                    )
                    .map_err(sdable_core::error::ErrorInput::message)?;
                Ok(started.bindings)
            }
            .await;
            (result, generation)
        }
        Err(error) => (Err(error), None),
    };
    if let Err(handling) = context.advance(ChangeContextPhase::Settling) {
        match &mut result {
            Err(primary) => primary.0.handling_failed(
                sdable_core::error::ErrorScope::named("errorHandlingFailed").message(handling),
            ),
            Ok(_) => result = Err(ErrorInput::message(handling).into()),
        }
    }
    if result.is_ok() {
        let settlement_revision = running.revision;
        let completion: Result<(), ErrorInput> = (async {
            let session_id = context
                .action
                .session_id
                .clone()
                .ok_or("Run completed without an execution Session")?;
            context
                .advance(ChangeContextPhase::Completed)
                .map_err(sdable_core::error::ErrorInput::message)?;
            context.outcome = Some(Ok(RunOutput {
                change_revision: running.revision,
                session_id: session_id.clone(),
            }));
            execution
                .settle_startup_off_worker(
                    serde_json::json!({
                        "change": running, "services": result.as_ref().map_err(|error| ErrorInput::from(error.clone()))?, "sessionId": session_id,
                    }),
                    settlement_revision,
                )
                .await?;
            Ok(())
        })
        .await;
        if let Err(error) = completion {
            result = Err(error.into());
        }
    }
    match result {
        Ok(runtime) => Ok(runtime),
        Err(error) => {
            let mut recovery_errors = Vec::new();
            let state = app.state::<RegistryState>();
            let recovery_result: Result<(), ErrorInput> = async {
                let recovery_app = app.clone();
                let recovery_project = context.scope.project_id.clone();
                let recovery_change = context.scope.change_id.clone();
                let recovery_command = context.meta.command_id.clone();
                let recovery =
                    control_plane::blocking::run("Run context startup compensation", move || {
                        let state = recovery_app.state::<RegistryState>();
                        match load_change_runtime(&state, &recovery_project, &recovery_change) {
                            Ok(latest) => {
                                if let Err(recovery) =
                                    super::project_execution_stop::stop_change_owned(
                                        &state,
                                        recovery_project.clone(),
                                        recovery_change.clone(),
                                        latest.change.revision,
                                        format!("{recovery_command}:rollback"),
                                        &recovery_command,
                                    )
                                {
                                    return Ok(Some(recovery));
                                }
                            }
                            Err(recovery) => return Ok(Some(recovery)),
                        }
                        Ok(None)
                    })
                    .await?;
                if let Some(recovery) = recovery {
                    recovery_errors.push(recovery);
                }
                if let Some(expected_generation) = published_generation.as_deref() {
                    match super::attempt_runtime_lifecycle::compensate_started_attempt_inner(
                        &state,
                        &context.scope.project_id,
                        &attempt_id,
                        expected_generation,
                    )
                    .await
                    {
                        Ok(()) => {
                            if let Err(recovery) = context.settle_effect(
                                "preview-runtime",
                                EffectState::Compensated,
                                None,
                            ) {
                                recovery_errors.push(ErrorInput::message(recovery));
                            }
                        }
                        Err(recovery) => recovery_errors.push(recovery),
                    }
                }
                Ok(())
            }
            .await;
            if let Err(recovery) = recovery_result {
                recovery_errors.push(recovery);
            }
            let mut error = error;
            for recovery in recovery_errors {
                error.0.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(recovery),
                );
            }
            if context.meta.phase != ChangeContextPhase::Completed {
                if let Err(handling) = context.advance(ChangeContextPhase::Completed) {
                    error.0.handling_failed(
                        sdable_core::error::ErrorScope::named("errorHandlingFailed")
                            .message(handling),
                    );
                }
            }
            context.outcome = Some(Err(ErrorInput::from(error.clone())));
            Err(error)
        }
    }
}

#[tauri::command(async, root = "crate")]
pub fn get_startup_diagnostics(
    state: State<'_, crate::startup::StartupDiagnostics>,
) -> Vec<crate::startup::StartupDiagnostic> {
    crate::startup::diagnostic_snapshot(&state)
}

#[tauri::command(async, root = "crate")]
pub fn incident_reports(
    dismiss: Option<String>,
    copy: Option<String>,
    notes: Option<String>,
) -> Result<serde_json::Value, crate::response::CommandError> {
    crate::runtime_log::host_diagnostics::crashes::reports(dismiss, copy, notes).map_err(|error| {
        crate::response::CommandError::Failure(
            sdable_core::error::ErrorScope::named("read_host_diagnostics").source(error),
        )
    })
}

#[tauri::command(async, root = "crate")]
pub fn incident_heartbeat(document: String, visible: bool) {
    crate::runtime_log::host_diagnostics::crashes::page(&document, visible);
}

#[tauri::command(async, root = "crate")]
pub fn read_host_diagnostics(
    cursor: Option<crate::runtime_log::LogCursor>,
) -> Result<crate::runtime_log::host_diagnostics::DiagnosticLogBatch, crate::response::CommandError>
{
    crate::runtime_log::host_diagnostics::read_for_display(cursor.as_ref())
}

#[tauri::command(async, root = "crate")]
pub fn list_projects(
    state: State<'_, RegistryState>,
) -> Result<Vec<ProjectView>, crate::response::CommandError> {
    crate::command_error_scope!("list_projects", {
        let registry = state.registry.lock()?;
        Ok(registry.projects().iter().map(ProjectView::from).collect())
    })
}

use crate::runtime_log::operation_trace;

#[tauri::command(root = "crate")]
pub(crate) async fn read_operation_trace(
    history: bool,
    minutes: u32,
) -> Result<operation_trace::Report, crate::response::CommandError> {
    crate::command_error_scope!("read_host_diagnostics", async {
        crate::control_plane::blocking::run("read_operation_trace", move || {
            operation_trace::read(history, minutes).map_err(ErrorInput::from)
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub(crate) fn record_page_trace(events: Vec<operation_trace::PageEvent>) {
    operation_trace::page(events);
}

#[tauri::command(root = "crate")]
pub(crate) async fn reveal_operation_trace() -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("read_host_diagnostics", async {
        let root = operation_trace::directory()?;
        super::project_semantics_registry::reveal_path(&root).await
    })
}
