use super::*;

pub(super) async fn fence(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<super::super::definition_projection_fence::ProjectionFence, ErrorInput> {
    let registry = Arc::clone(&state.execution_registry);
    let sessions = Arc::clone(&state.sessions);
    let project = project.clone();
    let change = change.clone();
    control_plane::blocking::run("Workspace recovery write exclusion", move || {
        super::super::definition_projection_fence::acquire_for(
            &registry,
            &sessions,
            &project,
            &change,
            "Workspace recovery",
        )
    })
    .await
}

pub(super) async fn close_users(
    state: &RegistryState,
    approval: &RecoveryApproval,
    command: &str,
    execution: &mut control_plane::managed_execution::ManagedExecution<'_>,
) -> Result<(), ErrorInput> {
    let work_app = state.app_handle.clone();
    let work_project = approval.project_id.clone();
    let work_change = approval.change_id.clone();
    let work_command = command.to_owned();
    let (before, recorded, ids, records) =
        control_plane::blocking::run("Workspace recovery close facts", move || {
            let state = work_app.state::<RegistryState>();
            let runtime = load_change_runtime(&state, &work_project, &work_change)?;
            let previous = runtime
                .action_executions
                .iter()
                .filter(|action| {
                    action.result_summary.as_ref().is_some_and(|summary| {
                        summary["startupRequest"]["recoveryCommandId"].as_str()
                            == Some(work_command.as_str())
                    })
                })
                .filter_map(|action| {
                    action
                        .result_summary
                        .as_ref()
                        .and_then(|summary| summary.get("workspaceUsers"))
                        .map(|value| (action.updated_at_ms, value))
                })
                .max_by_key(|(at, _)| *at)
                .map(|(_, value)| {
                    serde_json::from_value::<sdable_core::acceptance::AcceptClosing>(value.clone())
                })
                .transpose()
                .map_err(ErrorInput::from)?;
            let records = project_sessions(&state, &work_project)?
                .into_iter()
                .filter(|session| session.change_id() == Some(&work_change))
                .collect::<Vec<_>>();
            let ids = records
                .iter()
                .map(|session| session.id.as_str().to_owned())
                .collect::<Vec<_>>();
            let unproven = records
                .iter()
                .filter(|session| {
                    matches!(
                        session.status,
                        sdable_core::session::SessionStatus::Connecting
                            | sdable_core::session::SessionStatus::Connected
                    ) || state.sessions.has_active_turn(session.id.as_str())
                })
                .map(|session| session.id.as_str().to_owned())
                .collect::<Vec<_>>();
            let before =
                state
                    .sessions
                    .prepare_session_closing(&ids, &unproven, previous.as_ref())?;
            let recorded = before.as_ref().clone();
            Ok((before, recorded, ids, records))
        })
        .await?;
    execution.record_workspace_users_async(recorded).await?;
    let controller = Arc::clone(&state.sessions);
    let closed = control_plane::blocking::run("Workspace recovery Session close", move || {
        controller.close_session_runtimes(
            &ids,
            Some(&before),
            std::time::Instant::now() + Duration::from_secs(10),
            None,
        )
    })
    .await?;
    let recorded = closed.clone();
    execution.record_workspace_users_async(recorded).await?;
    if !closed.remaining.is_empty() {
        return Err(ErrorInput::message(format!(
            "Workspace users have not confirmed closure: {}",
            serde_json::to_string(&closed.remaining).map_err(ErrorInput::from)?
        )));
    }
    let settle_app = state.app_handle.clone();
    control_plane::blocking::run("Workspace recovery Session settlement", move || {
        let state = settle_app.state::<RegistryState>();
        for session in records {
            super::super::session_context::settle_closed_session_transport(&state, &session.id)?;
        }
        Ok(())
    })
    .await?;
    let read_app = state.app_handle.clone();
    let project = approval.project_id.clone();
    let change = approval.change_id.clone();
    let attempts =
        control_plane::blocking::run("Workspace recovery Attempt inventory", move || {
            read_app
                .state::<RegistryState>()
                .change
                .authority
                .read_owned(&project, |authority| {
                    authority
                        .attempts_for_change(&change)
                        .map_err(ErrorInput::from)
                })
        })
        .await?;
    for attempt in attempts
        .into_iter()
        .filter(|attempt| attempt.workspace_id.as_ref() == Some(&approval.workspace_id))
    {
        super::super::attempt_runtime_stop::stop_attempt_services_inner(
            state,
            &approval.project_id,
            &attempt.id,
            super::super::attempt_runtime_stop::AttemptStopMode::Explicit,
            None,
        )
        .await?
        .require_settled()?;
    }
    Ok(())
}
