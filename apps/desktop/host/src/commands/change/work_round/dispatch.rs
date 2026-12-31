use super::*;

fn same_worker_choice(
    session: &AgentSession,
    selection: &agents::intents::IntentSelection,
) -> bool {
    session.adapter == selection.agent
        && session.model.as_deref() == Some(selection.model.as_str())
        && session.reasoning_effort == selection.reasoning_effort
        && session.service_tier == selection.service_tier
}

pub(super) fn resume_permission(
    worker: &SessionId,
    turn: &sdable_core::session::TurnId,
    input: Option<&sdable_core::session::SessionAnchor>,
    mode: Option<&str>,
) -> Result<agents::AgentPermissionMode, ErrorInput> {
    use sdable_core::session::{SessionAnchorKind, SessionMessageSource};
    if !input.is_some_and(|anchor| {
        anchor.active
            && &anchor.session_id == worker
            && anchor.turn_id.as_ref() == Some(turn)
            && anchor.kind == SessionAnchorKind::HumanCommand
            && anchor.source == Some(SessionMessageSource::Sdable)
    }) {
        return Err("Cannot resume without the original Worker command".into());
    }
    let mode = mode.ok_or("Original Worker permission is missing")?;
    serde_json::from_value(serde_json::json!(mode)).map_err(ErrorInput::source)
}

pub(super) fn execute_permission(
    state: &RegistryState,
    session: &AgentSession,
    released: &sdable_core::session::AgentTurn,
) -> Result<agents::AgentPermissionMode, ErrorInput> {
    // A recovery continues an admitted Turn. A new Execute preference is not authorization.
    let store = state.sessions.read_turn(&released.id)?;
    let input = store.anchor(
        &released.session_id,
        &format!("user:{}", released.id.as_str()),
    );
    let permission = resume_permission(
        &session.id,
        &released.id,
        input.as_ref(),
        released.permission_mode.as_deref(),
    )?;
    crate::commands::implement_change_execution::validate_managed_execution_permission(
        state,
        &session.adapter,
        permission,
    )?;
    Ok(permission)
}

pub(super) async fn open_new_worker_round(
    app: &tauri::AppHandle,
    change: ChangeRecord,
    previous: &WorkRound,
    reason: &str,
) -> Result<(), ErrorInput> {
    let state = app.state::<RegistryState>();
    let lock = match observation::start_lock(&state, &change.project_id) {
        Ok(lock) => lock,
        Err(error) => return Err(record_start_failure(app.clone(), change, error).await),
    };
    let _start = lock.lock().await;
    let since = now();
    match try_open_new_worker_round(app, change.clone(), previous, reason).await {
        Ok(()) => {
            executor_wait::clear_after_dispatch(app, &change.project_id, &change.id);
            Ok(())
        }
        Err(error) if admission::is_paused(&error) => Err(error),
        Err(error) => {
            if executor_wait::record_worker_wait(&state, &change, since)? {
                return Ok(());
            }
            Err(record_start_failure(app.clone(), change, error).await)
        }
    }
}

async fn try_open_new_worker_round(
    app: &tauri::AppHandle,
    change: ChangeRecord,
    previous: &WorkRound,
    reason: &str,
) -> Result<(), ErrorInput> {
    let read_app = app.clone();
    let read_change = change.clone();
    let previous_id = previous.round_id.clone();
    let already_started = control_plane::blocking::run("WorkRound start recheck", move || {
        let state = read_app.state::<RegistryState>();
        Ok(
            current_worker(&state, &read_change.project_id, &read_change.id)?.is_some_and(
                |active| {
                    active.round_id != previous_id
                        || state
                            .sessions
                            .has_active_turn(active.worker_session_id.as_str())
                },
            ),
        )
    })
    .await?;
    if already_started {
        return Ok(());
    }
    prepare_worker_round(app, change, previous, reason).await
}

pub(in crate::commands) async fn record_start_failure(
    app: tauri::AppHandle,
    change: ChangeRecord,
    error: ErrorInput,
) -> ErrorInput {
    record_dispatch_failure(app, change, error, "workerUnavailable").await
}

pub(in crate::commands) async fn record_dispatch_failure(
    app: tauri::AppHandle,
    change: ChangeRecord,
    error: ErrorInput,
    reason: &'static str,
) -> ErrorInput {
    let original = error.clone();
    let saved = control_plane::blocking::run("WorkRound start failure", move || {
        Ok(save_start_failure(
            &app.state::<RegistryState>(),
            &change,
            error,
            reason,
        ))
    })
    .await;
    saved.unwrap_or_else(|handling| {
        let mut primary =
            sdable_core::error::ErrorScope::named("agentToolFailed").capture(original);
        primary.handling_failed(
            sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
        );
        primary.into()
    })
}

fn save_start_failure(
    state: &RegistryState,
    change: &ChangeRecord,
    error: ErrorInput,
    reason: &str,
) -> ErrorInput {
    let mut primary = sdable_core::error::ErrorScope::named("agentToolFailed").capture(error);
    let handling = (|| {
        let _registry = state
            .execution_registry
            .lock()
            .map_err(|_| ErrorInput::message("execution registry lock poisoned"))?;
        state
            .change
            .authority
            .write_owned(&change.project_id, |repository| {
                if repository
                    .read_workflow_control(&change.project_id, &change.id)?
                    .is_some_and(|control| !control.playing)
                {
                    return Ok(None);
                }
                let control = WorkflowControl::paused(change.id.clone(), reason, now());
                repository.save_workflow_control(&change.project_id, &control)?;
                Ok(Some(control))
            })
    })();
    match handling {
        Ok(Some(control)) => {
            executor_wait::clear_registration(state, &change.project_id, &change.id);
            executor_wait::complete_startup_resume(state, &change.project_id, &change.id);
            control_plane::projection_events::emit_work_round_control(
                state,
                &change.project_id,
                &control,
            );
        }
        Ok(None) => {}
        Err(error) => primary.handling_failed(
            sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(error),
        ),
    }
    state.publish_change_summaries(&change.project_id, std::slice::from_ref(&change.id));
    super::observation::wake_work_round_summary(state, &change.project_id, &change.id);
    primary.into()
}

async fn prepare_worker_round(
    app: &tauri::AppHandle,
    change: ChangeRecord,
    previous: &WorkRound,
    reason: &str,
) -> Result<(), ErrorInput> {
    let state = app.state::<RegistryState>();
    let attempt = change
        .attempt_id
        .clone()
        .ok_or("Running Change has no Attempt")?;
    if let Some((session, permission)) = reusable_worker(&state, &change, previous, reason)? {
        let changed = state
            .change
            .authority
            .write_owned(&change.project_id, |repository| {
                repository.continue_work_round_worker(
                    &change.project_id,
                    &session,
                    super::worker_binding_time(),
                )
            })?;
        if !changed.is_empty() {
            super::publish_round_change(
                &state,
                &change.project_id,
                &change.id,
                &changed,
                Some(&session.id),
            );
        }
        let round = current_worker(&state, &change.project_id, &change.id)?
            .ok_or("Continued worker has no current WorkRound")?;
        let command = format!(
            "work-round:{}:{}:{}",
            change.id.as_str(),
            attempt.as_str(),
            round.ordinal
        );
        worker_admission(
            app.clone(),
            change,
            session,
            format!("{command}:turn"),
            permission,
        )
        .await?;
        return Ok(());
    }
    let ordinal = state
        .change
        .authority
        .read_owned(&change.project_id, |repository| {
            Ok(repository
                .latest_work_round(&change.project_id, &change.id, &attempt)?
                .map_or(0, |round| round.ordinal.saturating_add(1)))
        })?;
    let command = format!(
        "work-round:{}:{}:{}",
        change.id.as_str(),
        attempt.as_str(),
        ordinal
    );
    let admitted = crate::commands::intent_agent_session::ensure_work_round_worker_session(
        app.state::<RegistryState>(),
        &change,
        sdable_core::session::AgentTrigger::Run,
        format!("{command}:open-session"),
        true,
    )
    .await?;
    let session = admitted.session;
    let permission = admitted
        .selection
        .and_then(|selection| selection.managed_execution_permission)
        .ok_or("Execution Session has no resolved managed execution permission")?;
    let _ = reason;
    worker_admission(
        app.clone(),
        change,
        session,
        format!("{command}:turn"),
        permission,
    )
    .await?;
    Ok(())
}

fn reusable_worker(
    state: &RegistryState,
    change: &ChangeRecord,
    previous: &WorkRound,
    reason: &str,
) -> Result<Option<(AgentSession, agents::AgentPermissionMode)>, ErrorInput> {
    if !state
        .agent_intents
        .verified()?
        .view()
        .execute_reuses_worker()
        || matches!(
            reason,
            "workerUnavailable" | "workerInterrupted" | "workerUnknown"
        )
    {
        return Ok(None);
    }
    let Some(attempt) = change.attempt_id.as_ref() else {
        return Ok(None);
    };
    if &previous.attempt_id != attempt {
        return Ok(None);
    }
    let resolution =
        crate::commands::agent_intents::resolve(state, agents::intents::AgentIntent::Execute)?;
    let Some(selection) = resolution.selection else {
        return Ok(None);
    };
    let Some(permission) = selection.managed_execution_permission else {
        return Ok(None);
    };
    let Some(store) = state
        .sessions
        .read_optional_session(&previous.worker_session_id)?
    else {
        return Ok(None);
    };
    let Some(session) = store.session(&previous.worker_session_id) else {
        return Ok(None);
    };
    if session.status == sdable_core::session::SessionStatus::Archived
        || session.project_id != change.project_id
        || session.change_id() != Some(&change.id)
        || session.attempt_id.as_ref() != Some(attempt)
        || !matches!(
            session.trigger,
            Some(
                sdable_core::session::AgentTrigger::ApproveAndRun
                    | sdable_core::session::AgentTrigger::Run
                    | sdable_core::session::AgentTrigger::Rerun
            )
        )
        || !same_worker_choice(&session, &selection)
        || state.sessions.has_active_turn(session.id.as_str())
    {
        return Ok(None);
    }
    crate::commands::implement_change_execution::validate_managed_execution_permission(
        state,
        &session.adapter,
        permission,
    )?;
    Ok(Some((session, permission)))
}

pub(in crate::commands) fn admit_worker<'a>(
    app: &'a tauri::AppHandle,
    change: &'a ChangeRecord,
    session: &'a AgentSession,
    output_locale: sdable_core::session_context::OutputLocale,
    command: &'a str,
    trigger: &'a str,
    permission: agents::AgentPermissionMode,
    startup: Option<&'a Arc<super::super::command_support::ProjectExecutionStartGuard>>,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<bool, ErrorInput>> + Send + 'a>> {
    Box::pin(
        crate::commands::implement_change_execution::run_implement_change_goal(
            app,
            change,
            session,
            output_locale,
            command,
            trigger,
            permission,
            startup,
        ),
    )
}

pub(super) fn worker_admission(
    app: tauri::AppHandle,
    change: ChangeRecord,
    session: AgentSession,
    command: String,
    permission: agents::AgentPermissionMode,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<bool, ErrorInput>> + Send>> {
    Box::pin(async move {
        admit_worker(
            &app,
            &change,
            &session,
            sdable_core::session_context::OutputLocale::ZhCn,
            &command,
            WORK_ROUND_TRIGGER,
            permission,
            None,
        )
        .await
    })
}
