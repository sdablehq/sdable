use super::*;
use sdable_core::error::ErrorInput;

#[tauri::command(root = "crate")]
pub async fn get_startup_recovery_operation(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
) -> Result<Option<sdable_core::action::ActionExecution>, crate::response::CommandError> {
    crate::command_error_scope!("get_startup_recovery_operation", async {
        control_plane::blocking::run("Startup operation progress", move || {
            let state = app.state::<RegistryState>();
            startup_execution::observe_original_startup(
                &state,
                &ProjectId::from(project_id),
                &sdable_core::authority::ChangeId::from(change_id),
            )
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub async fn recover_startup(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    output_locale: sdable_core::session_context::OutputLocale,
    command_id: String,
    play: bool,
) -> crate::response::AppResponse {
    let project = ProjectId::from(project_id);
    let change = sdable_core::authority::ChangeId::from(change_id);
    let result = async {
        let before = if play {
            let state = app.state::<RegistryState>();
            Some(state.change.authority.read_owned(&project, |repository| {
                repository.read_workflow_control(&project, &change)
            })?)
        } else {
            None
        };
        let started = ResumeChangeExecutionResult::from(
            startup_execution::recover_original_startup(&app, &project, &change, Some(&command_id))
                .await?,
        );
        if let Some(before) = before {
            crate::commands::work_round::playback::finish_startup_play(
                &app,
                &project,
                &change,
                before,
                &started,
                &command_id,
            );
        }
        Ok::<_, startup_execution::StartupFailure>(started)
    }
    .await;
    crate::response::AppResponse::from_scoped_result(
        sdable_core::error::ErrorScope::named("changeStartupFailed"),
        output_locale,
        result,
    )
}

pub(super) fn resume_change_inner(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    expected_revision: u64,
    command_id: String,
) -> Result<ChangeRecord, startup_execution::StartupFailure> {
    let runtime = load_change_runtime(state, project_id, change_id)?;
    require_change_capability("Resume", runtime.capabilities.resume)?;
    resume_admitted_change_inner(state, project_id, change_id, expected_revision, command_id)
}

fn resume_admitted_change_inner(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    expected_revision: u64,
    command_id: String,
) -> Result<ChangeRecord, startup_execution::StartupFailure> {
    let preflight = compute_preflight(state, project_id.clone(), change_id.clone())?;
    if !preflight.eligible {
        let blockers = preflight
            .blockers
            .iter()
            .map(|blocker| format!("{blocker:?}"))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(sdable_core::error::ErrorInput::message(format!(
            "execution preflight is blocked: {blockers}"
        ))
        .into());
    }
    let change = state
        .change
        .authority
        .write_owned(project_id, |authority| {
            let mut next = authority.begin_change(
                project_id,
                change_id,
                &[sdable_core::authority::CommandId::from(command_id.clone())],
                &[],
            )?;
            let change = next.resume_change(
                project_id,
                change_id,
                sdable_core::authority::CommandId::from(command_id),
                expected_revision,
            )?;
            next.commit()?;
            Ok(change)
        })?;
    emit_change_projection_invalidation(&state, &project_id);
    state.publish_change_summaries(&project_id, std::slice::from_ref(change_id));
    Ok(change)
}

pub(super) async fn resume_change_execution_result(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    output_locale: sdable_core::session_context::OutputLocale,
    command_id: String,
) -> Result<
    startup_execution::StartupOutcome<ResumeChangeExecutionResult>,
    startup_execution::StartupFailure,
> {
    let state = app.state::<RegistryState>();
    let request =
        serde_json::json!({"expectedRevision": expected_revision, "outputLocale": output_locale});
    if let Some(result) = startup_execution::completed_off_worker(
        app.clone(),
        ProjectId::from(project_id.clone()),
        change_id.clone(),
        sdable_core::action::ActionKey::ResumeChange,
        command_id.clone(),
        request.clone(),
    )
    .await?
    {
        return Ok(result);
    }
    let project_key = ProjectId::from(project_id.clone());
    let change_key = sdable_core::authority::ChangeId::from(change_id.clone());
    let execution_start =
        begin_scoped_execution_start(&state, &project_key, Some(&change_key)).await?;
    let runtime = load_change_runtime(&state, &project_key, &change_key)?;
    require_change_capability("Resume", runtime.capabilities.resume)?;
    let component_use = startup_execution::preview_component_guard(&state).await?;
    let startup =
        match startup_execution::capture(&state, &ProjectId::from(project_id.clone()), &change_id)
            .await?
        {
            startup_execution::StartupOutcome::Started(input) => input,
            startup_execution::StartupOutcome::Unready { unready } => {
                return Ok(startup_execution::StartupOutcome::Unready { unready });
            }
        };
    if let Some((adapter, wait)) =
        crate::commands::work_round::executor_wait::observe_startup(&state)
    {
        let change = state
            .change
            .authority
            .read_owned(&project_key, |repository| {
                repository
                    .change(&project_key, &change_key)
                    .map_err(ErrorInput::from)
            })?;
        if crate::commands::work_round::executor_wait::record_worker_wait(
            &state,
            &change,
            crate::commands::work_round::worker_binding_time(),
        )? {
            crate::commands::work_round::executor_wait::defer_startup_resume(
                &state,
                &project_key,
                &change_key,
                &adapter,
                expected_revision,
            );
            return Ok(startup_execution::StartupOutcome::Unready {
                unready: crate::commands::work_round::executor_wait::startup_unready(wait),
            });
        }
    }
    let execution = startup_execution::begin(
        &state,
        &ProjectId::from(project_id.clone()),
        &change_id,
        sdable_core::action::ActionKey::ResumeChange,
        &startup,
        &command_id,
        request,
    )
    .await?;
    let execution_app = app.clone();
    let outcome = execution
        .execute_async(
            move |execution| {
                Box::pin(async move {
                    resume_change_execution_impl(
                        execution_app,
                        project_id,
                        change_id,
                        expected_revision,
                        output_locale,
                        command_id,
                        execution_start,
                        component_use,
                        execution,
                        &startup,
                    )
                    .await
                    .map_err(|error| error.0)
                })
            },
            |value| {
                (
                    Some(serde_json::json!({"sessionId": value.session_id.as_str()})),
                    Some(value.change.revision),
                )
            },
        )
        .await
        .map(startup_execution::StartupOutcome::Started)
        .map_err(ErrorInput::from)?;
    if matches!(outcome, startup_execution::StartupOutcome::Started(_)) {
        crate::commands::work_round::executor_wait::clear_after_dispatch(
            &app,
            &project_key,
            &change_key,
        );
        crate::commands::work_round::executor_wait::complete_startup_resume(
            &state,
            &project_key,
            &change_key,
        );
    }
    Ok(outcome)
}

async fn resume_change_execution_impl(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    output_locale: sdable_core::session_context::OutputLocale,
    command_id: String,
    execution_start: Arc<super::command_support::ProjectExecutionStartGuard>,
    component_use: Option<Arc<crate::preview_bundle::ServiceUseGuard>>,
    execution: &mut control_plane::managed_execution::ManagedExecution<'_>,
    startup: &startup_execution::StartupInput,
) -> Result<ResumeChangeExecutionResult, startup_execution::StartupFailure> {
    let project_key = ProjectId::from(project_id.clone());
    let change_key = sdable_core::authority::ChangeId::from(change_id.clone());
    let work_app = app.clone();
    let work_startup = startup.clone();
    let work_guard = Arc::clone(&execution_start);
    let work_components = component_use.clone();
    let (mut context, resumed) = execution
        .step_blocking("Resume preparation", "preflight", move || {
            let _execution_start = work_guard;
            let _components = work_components;
            let app = work_app;
            let startup = &work_startup;

            let result: Result<_, startup_execution::StartupFailure> = (|| {
                ensure_registered_project(&app.state::<RegistryState>(), &project_key)?;
                let mut context = load_run_change_context(
                    &app.state::<RegistryState>(),
                    project_key.clone(),
                    change_key.clone(),
                    expected_revision,
                    command_id.clone(),
                    sdable_core::change_context::RunMode::Resume,
                )?;
                startup_execution::qualify(&app.state::<RegistryState>(), startup)?;
                plan_run_session(&app.state::<RegistryState>(), &mut context, "run")?;
                refresh_run_context_facts(&app.state::<RegistryState>(), &mut context)?;
                context
                    .advance(sdable_core::change_context::ChangeContextPhase::Prepared)
                    .map_err(sdable_core::error::ErrorInput::message)?;
                let resumed = resume_admitted_change_inner(
                    &app.state::<RegistryState>(),
                    &project_key,
                    &change_key,
                    expected_revision,
                    format!("{command_id}:resume"),
                )?;
                Ok((context, resumed))
            })();
            result.map_err(|error| error.0)
        })
        .await?;
    let services = execute_run_context(
        &app,
        &mut context,
        &resumed,
        output_locale,
        "run",
        execution,
        startup,
        &execution_start,
    )
    .await?;
    let session_id = context
        .action
        .session_id
        .clone()
        .ok_or_else(|| "Resume completed without an execution Session")?;
    Ok(ResumeChangeExecutionResult {
        change: resumed,
        services,
        session_id,
    })
}

#[tauri::command(root = "crate")]
pub async fn rework_change_execution(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    output_locale: sdable_core::session_context::OutputLocale,
    command_id: String,
) -> crate::response::AppResponse {
    let result: Result<crate::ReworkChangeResult, startup_execution::StartupFailure> = async {
        let project_key = ProjectId::from(project_id.clone());
        let change_key = sdable_core::authority::ChangeId::from(change_id.clone());
        let rework_app = app.clone();
        let rework_project = project_key.clone();
        let rework_change = change_key.clone();
        let rework_command = command_id.clone();
        let reworked = control_plane::blocking::run("Rework Change admission", move || {
            super::change_draft::rework_change_inner(
                &rework_app.state::<RegistryState>(),
                &rework_project,
                &rework_change,
                expected_revision,
                format!("{rework_command}:rework"),
            )
        })
        .await?;
        Ok(crate::ReworkChangeResult { change: reworked })
    }
    .await;
    crate::response::AppResponse::from_scoped_result(
        sdable_core::error::ErrorScope::named("rework_change_execution"),
        output_locale,
        result,
    )
}

pub(super) fn execution_preflight_allows_destination_drift(
    runtime: &sdable_core::change_runtime::ChangeRuntime,
) -> bool {
    runtime.change.stage == sdable_core::authority::Stage::Running && runtime.attempt.is_some()
}

pub(super) fn compute_preflight(
    state: &RegistryState,
    project_id: ProjectId,
    change_id: sdable_core::authority::ChangeId,
) -> Result<sdable_core::authority::ExecutionPreflight, ErrorInput> {
    super::workspace_recovery::require_registered(state, &project_id, &change_id)?;
    let registry = state.registry.lock()?;
    let project = registry
        .projects()
        .iter()
        .find(|project| project.id == project_id)
        .ok_or_else(|| "project is not registered")?;
    let source_path = project.source_path.clone();
    drop(registry);

    let runtime = load_change_runtime(state, &project_id, &change_id)?;
    state
        .git
        .execute_sync(|git| execution_preflight_for_runtime(git, &source_path, &runtime))
}

fn execution_preflight_for_runtime(
    git: &crate::git::GitSession,
    source_path: &std::path::Path,
    runtime: &sdable_core::change_runtime::ChangeRuntime,
) -> Result<sdable_core::authority::ExecutionPreflight, ErrorInput> {
    let change = &runtime.change;
    let frozen = &change.frozen_definition;
    let attempt = &runtime.attempt;

    let mut blockers = Vec::new();
    if frozen.is_none() {
        blockers.push(sdable_core::authority::PreflightBlocker::NotFrozen);
    }
    if attempt.is_none() {
        blockers.push(sdable_core::authority::PreflightBlocker::NoAttempt);
    }
    let availability = change
        .workspace
        .id
        .as_ref()
        .map(|workspace| git.observe_workspace_availability(source_path, workspace.as_str()))
        .transpose()
        .map_err(ErrorInput::source)?;
    let verified_workspace = match availability {
        Some(crate::git::WorkspaceAvailability::Available(workspace))
            if attempt
                .as_ref()
                .is_some_and(|attempt| attempt.workspace_id == change.workspace.id) =>
        {
            Some(workspace)
        }
        _ => None,
    };
    if let (Some(frozen), Some(attempt)) = (&frozen, &attempt) {
        if attempt.state != sdable_core::authority::AttemptState::Bound
            || verified_workspace.is_none()
        {
            blockers.push(sdable_core::authority::PreflightBlocker::WorktreeMissing);
        }
        if !execution_preflight_allows_destination_drift(&runtime) {
            let head = git
                .resolve_ref_or_unborn(source_path, &frozen.destination_ref)
                .map_err(ErrorInput::source)?;
            if head != frozen.destination_head {
                blockers.push(sdable_core::authority::PreflightBlocker::DestinationAdvanced);
            }
        }
    }
    blockers.sort_by_key(|blocker| format!("{blocker:?}"));
    blockers.dedup();
    Ok(sdable_core::authority::ExecutionPreflight {
        project_id: change.project_id.clone(),
        change_id: change.id.clone(),
        revision: change.revision,
        stage: change.stage,
        eligible: blockers.is_empty(),
        blockers,
        attempt_id: change.attempt_id.clone(),
        worktree_path: verified_workspace
            .map(|workspace| workspace.path.to_string_lossy().into_owned()),
    })
}

#[tauri::command(root = "crate")]
pub async fn preflight_change(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
) -> Result<sdable_core::authority::ExecutionPreflight, crate::response::CommandError> {
    crate::command_error_scope!("preflight_change", async {
        let app = state.app_handle.clone();
        control_plane::blocking::run("Execution qualification", move || {
            let state = app.state::<RegistryState>();
            compute_preflight(
                &state,
                ProjectId::from(project_id),
                sdable_core::authority::ChangeId::from(change_id),
            )
        })
        .await
    })
}

#[cfg(test)]
#[path = "preflight_tests.rs"]
mod preflight_tests;
