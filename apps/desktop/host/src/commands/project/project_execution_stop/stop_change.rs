use super::*;
use tauri::Manager;

async fn change_sessions(
    app: &tauri::AppHandle,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<Vec<sdable_core::session::AgentSession>, ErrorInput> {
    let app = app.clone();
    let project = project.clone();
    let change = change.clone();
    crate::control_plane::blocking::run("Change stop session observation", move || {
        let state = app.state::<RegistryState>();
        Ok(project_sessions(&state, &project)?
            .into_iter()
            .filter(|session| session.change_id() == Some(&change))
            .collect())
    })
    .await
}

async fn signal_sessions(
    app: &tauri::AppHandle,
    sessions: Vec<sdable_core::session::SessionId>,
) -> Result<(), ErrorInput> {
    let app = app.clone();
    crate::control_plane::blocking::run("Change stop session signal", move || {
        app.state::<RegistryState>()
            .sessions
            .signal_sessions(&sessions)
    })
    .await
}

pub(super) async fn stop_change_execution_inner(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    command_id: String,
) -> Result<ChangeRecord, crate::response::CommandError> {
    crate::command_error_scope!("stop_change_execution", async {
        let guard = Arc::new({
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id.clone());
            let change = sdable_core::authority::ChangeId::from(change_id.clone());
            ensure_registered_project(&state, &project)?;
            begin_change_execution_stop(&state, &project, &change)?
        });
        run_change_execution_owned(
            "Change stop",
            guard,
            stop_change_execution_owned(
                app.clone(),
                project_id,
                change_id,
                expected_revision,
                command_id,
            ),
        )
        .await
    })
}

async fn stop_change_execution_owned(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    command_id: String,
) -> Result<ChangeRecord, ErrorInput> {
    let state = app.state::<RegistryState>();
    let stop_started_at = now_ms();
    let project = ProjectId::from(project_id.clone());
    let change = sdable_core::authority::ChangeId::from(change_id.clone());
    ensure_registered_project(&state, &project)?;
    let stop_app = app.clone();
    let stop_project = project_id.clone();
    let stop_change_id = change_id.clone();
    let stopped = crate::control_plane::blocking::run("Change stop admission", move || {
        stop_change(
            stop_app.state::<RegistryState>(),
            stop_project,
            stop_change_id,
            expected_revision,
            command_id,
        )
    })
    .await?;
    let mut unsettled: Vec<ErrorInput> = Vec::new();
    let sessions = change_sessions(&app, &project, &change).await?;
    let session_ids: Vec<_> = sessions.iter().map(|session| session.id.clone()).collect();
    if let Err(error) = signal_sessions(&app, session_ids).await {
        unsettled.push(error);
    }
    match wait_for_execution_admission_off_worker(
        Arc::clone(&state.execution_registry),
        project.clone(),
        change.clone(),
    )
    .await
    {
        Ok(true) => {}
        Ok(false) => unsettled
            .push("Execution admission did not settle before the bounded wait ended".into()),
        Err(error) => unsettled.push(error),
    }
    let sessions = change_sessions(&app, &project, &change).await?;
    let session_ids: Vec<_> = sessions.iter().map(|session| session.id.clone()).collect();
    if let Err(error) = signal_sessions(&app, session_ids.clone()).await {
        unsettled.push(error);
    }
    match wait_for_session_quiescence_off_worker(Arc::clone(&state.sessions), session_ids.clone())
        .await
    {
        Ok(true) => {}
        Ok(false) => unsettled
            .push("The Agent was still writing when the bounded wait ended; stop continued".into()),
        Err(error) => unsettled.push(error),
    }
    let reconcile_app = app.clone();
    let reconcile_sessions = session_ids.clone();
    if let Err(error) =
        crate::control_plane::blocking::run("Change stop turn reconciliation", move || {
            reconcile_app
                .state::<RegistryState>()
                .sessions
                .reconcile_stopped_session_turns(&reconcile_sessions)
        })
        .await
    {
        unsettled.push(error);
    }
    let unknown_app = app.clone();
    let unknown_project = project.clone();
    let unknown = sessions.clone();
    let unknown_sessions =
        crate::control_plane::blocking::run("Change stop unknown turn observation", move || {
            let store = unknown_app
                .state::<RegistryState>()
                .sessions
                .read(&unknown_project)?;
            Ok::<_, ErrorInput>(
                unknown
                    .iter()
                    .filter(|session| {
                        store
                            .turns_for_session(&session.id)
                            .iter()
                            .max_by_key(|turn| turn.started_at_ms)
                            .is_some_and(|turn| {
                                turn.outcome
                                    == Some(sdable_core::session::AgentTurnOutcome::Unknown)
                                    && turn.finished_at_ms.is_some_and(|at| at >= stop_started_at)
                            })
                    })
                    .map(|session| session.id.as_str().to_string())
                    .collect(),
            )
        })
        .await;
    let unknown_sessions = match unknown_sessions {
        Ok(sessions) => sessions,
        Err(error) => {
            unsettled.push(error);
            Vec::new()
        }
    };
    let release_app = app.clone();
    let release_sessions = sessions.clone();
    if let Err(error) =
        crate::control_plane::blocking::run("Change stop transport release", move || {
            let state = release_app.state::<RegistryState>();
            release_project_agent_transports(&state, &release_sessions)
        })
        .await
    {
        unsettled.push(error);
    }
    let attempts_app = app.clone();
    let attempts_project = project.clone();
    let attempts_change = change.clone();
    let attempts =
        crate::control_plane::blocking::run("Change stop attempts observation", move || {
            attempts_app
                .state::<RegistryState>()
                .change
                .authority
                .read_owned(&attempts_project, |authority| {
                    authority
                        .attempts_for_change(&attempts_change)
                        .map_err(ErrorInput::from)
                })
        })
        .await?;
    let mut failures = unsettled;
    failures.extend(unknown_sessions.into_iter().map(|session| {
        ErrorInput::message(format!(
            "Session {session} cancellation outcome is unknown; pause is not confirmed"
        ))
    }));
    for attempt in attempts {
        if let Err(error) = stop_attempt_services_inner(
            &state,
            &project,
            &attempt.id,
            AttemptStopMode::Explicit,
            None,
        )
        .await
        .and_then(super::attempt_runtime_stop::AttemptStopOutcome::require_settled)
        {
            failures.push(error.context(format!("Attempt {} stop failed", attempt.id.as_str())));
        }
    }
    emit_change_projection_invalidation(&state, &project);
    let publish_app = app.clone();
    let publish_project = project.clone();
    let publish_change = change.clone();
    crate::control_plane::blocking::run("Change stop summary publication", move || {
        publish_app
            .state::<RegistryState>()
            .publish_change_summaries(&publish_project, std::slice::from_ref(&publish_change));
        Ok(())
    })
    .await?;
    if !failures.is_empty() {
        return Err(ErrorInput::combined(
            "Change is awaiting Run; stop is not fully confirmed",
            failures,
        ));
    }
    Ok(stopped)
}
