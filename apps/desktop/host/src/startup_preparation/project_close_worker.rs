use super::*;
use crate::control_plane::shutdown::{CloseObservation, CloseReport};
use crate::control_plane::task_supervisor::{TaskLifetime, TaskOutcome, supervisor};
use crate::startup_preparation::project_closing::{CloseState, CloseTicket};
use std::time::Duration;

impl StartupPreparation {
    pub(crate) fn request_project_close(
        app: &tauri::AppHandle,
        project: &ProjectId,
        request: &str,
        force: bool,
        retry: bool,
        handoff: bool,
        activation_request_id: Option<&str>,
    ) -> Result<CloseObservation, ErrorInput> {
        let receiver = supervisor(app)?;
        let state = app.state::<RegistryState>();
        let owner = app.state::<StartupPreparation>();
        let (mut ticket, mut start) = owner.admit_project_close(
            &state.execution_registry,
            project,
            request,
            handoff,
            activation_request_id,
        )?;
        if !start && retry && activation_request_id.is_some() && ticket.request_id() != request {
            return Err("Original Project close request identity changed".into());
        }
        if !start && retry && (!ticket.is_removal() || handoff) {
            if let Some(next) = owner.retry_project_close(&ticket)? {
                ticket = next;
                start = true;
            }
        }
        emit_close(app, project);
        if start {
            let work_app = app.clone();
            let settle_app = app.clone();
            let work_ticket = ticket.clone();
            let work_handoff = ticket.is_removal();
            let settle_ticket = ticket.clone();
            let submitted = receiver.submit(
                "projectClose",
                TaskLifetime::Shutdown,
                async move {
                    TaskOutcome::from_scoped_result(
                        run_project_close(work_app, work_ticket, force, work_handoff).await,
                    )
                },
                move |outcome| async move {
                    if let Err(error) = outcome.and_then(std::convert::identity) {
                        let owner = settle_app.state::<StartupPreparation>();
                        owner
                            .project_close_failed(&settle_ticket, error.clone())
                            .map_err(|handling| {
                                StartupPreparation::handling(
                                    Some(error),
                                    PROJECT_SCOPE.capture(handling),
                                )
                            })?;
                        emit_close(&settle_app, settle_ticket.project());
                    }
                    Ok(())
                },
            );
            if let Err(error) = submitted {
                let failure = error.clone();
                owner.project_close_failed(&ticket, failure)?;
                emit_close(app, project);
                return Err(error.into());
            }
        }
        let observe_app = app.clone();
        let observe_ticket = ticket.clone();
        drop(owner);
        drop(state);
        CloseObservation::request_stop(
            receiver.as_ref(),
            format!("Project {}", project.as_str()),
            async move {
                loop {
                    let owner = observe_app.state::<StartupPreparation>();
                    let state = observe_app.state::<RegistryState>();
                    match owner
                        .project_close_view_for_ticket(&state.execution_registry, &observe_ticket)
                    {
                        Ok(Some(view)) if view.state == CloseState::Completed => {
                            return CloseReport::default();
                        }
                        Ok(Some(view)) if handoff && view.state == CloseState::Handoff => {
                            return CloseReport::default();
                        }
                        Ok(Some(view)) if view.state == CloseState::Failed => {
                            return CloseReport::failed(
                                view.error.map(ErrorInput::from).unwrap_or_else(|| {
                                    ErrorInput::message("Project close failed without a diagnostic")
                                }),
                            );
                        }
                        Ok(Some(_)) => {}
                        Ok(None) => {
                            return CloseReport::failed(ErrorInput::message(
                                "Original Project close disappeared",
                            ));
                        }
                        Err(error) => return CloseReport::failed(error),
                    }
                    drop(state);
                    drop(owner);
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            },
            |_| {},
        )
    }
}

async fn run_project_close(
    app: tauri::AppHandle,
    ticket: CloseTicket,
    force: bool,
    handoff: bool,
) -> Result<(), AppError> {
    let project = ticket.project().clone();
    let request = ticket.request_id().to_owned();
    loop {
        let owner = app.state::<StartupPreparation>();
        let state = app.state::<RegistryState>();
        let view = owner
            .project_close_view_for_ticket(&state.execution_registry, &ticket)
            .map_err(|error| PROJECT_SCOPE.capture(error))?
            .ok_or_else(|| PROJECT_SCOPE.message("Original Project close disappeared"))?;
        if !view.preparation_pending && !view.other_stop_pending {
            break;
        }
        drop(state);
        drop(owner);
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let phase = app
        .state::<StartupPreparation>()
        .project_close_view_for_ticket(&app.state::<RegistryState>().execution_registry, &ticket)
        .map_err(|error| PROJECT_SCOPE.capture(error))?
        .ok_or_else(|| PROJECT_SCOPE.message("Original Project close disappeared"))?
        .state;
    if phase == CloseState::Quiescing {
        let state = app.state::<RegistryState>();
        let has_data = project_data::owns_activation(&state, &project, ticket.lifecycle())
            .map_err(|error| PROJECT_SCOPE.capture(error))?;
        let has_sessions = state.sessions.project_store_registered(&project);
        let stopped = if has_data && has_sessions {
            crate::commands::project_execution_stop::stop_for_project_close(
                app.clone(),
                project.clone(),
                request,
                Arc::clone(ticket.lifecycle()),
                force,
                handoff,
            )
            .await
            .map_err(|error| PROJECT_SCOPE.capture(error))?
        } else {
            empty_project_stop()
        };
        if let Some(failure) = stopped.failures.first() {
            let mut error = crate::response::error_from_response(&failure.diagnostic)
                .unwrap_or_else(|| PROJECT_SCOPE.message(failure.error.clone()));
            for failure in stopped.failures.iter().skip(1) {
                error.handling_failed(
                    crate::response::error_from_response(&failure.diagnostic)
                        .unwrap_or_else(|| PROJECT_SCOPE.message(failure.error.clone())),
                );
            }
            error.context["pending"] = serde_json::json!(stopped.pending);
            return Err(error);
        }
        if !stopped.pending.is_empty() {
            let mut error =
                PROJECT_SCOPE.message("Project work remains unconfirmed; retry the original close");
            error.context["pending"] = serde_json::json!(stopped.pending);
            return Err(error);
        }
        if !app
            .state::<StartupPreparation>()
            .save_close_stop(&ticket, stopped)
            .map_err(|error| PROJECT_SCOPE.capture(error))?
        {
            return Err(PROJECT_SCOPE.message("Original Project close identity changed"));
        }
        if !app
            .state::<StartupPreparation>()
            .project_close_closing(&state.execution_registry, &ticket)
            .map_err(|error| PROJECT_SCOPE.capture(error))?
        {
            return Err(PROJECT_SCOPE.message("Project admission or preparation is still settling"));
        }
        emit_close(&app, &project);
    }
    let state = app.state::<RegistryState>();
    if !app
        .state::<StartupPreparation>()
        .close_retirement_done(&ticket)
        .map_err(|error| PROJECT_SCOPE.capture(error))?
    {
        if project_data::owns_activation(&state, &project, ticket.lifecycle())
            .map_err(|error| PROJECT_SCOPE.capture(error))?
        {
            let retired =
                project_data::retire_for_project_close(&state, &project, ticket.lifecycle())?;
            if !app
                .state::<StartupPreparation>()
                .retain_close_owner(&ticket, retired)
                .map_err(|error| PROJECT_SCOPE.capture(error))?
            {
                return Err(PROJECT_SCOPE
                    .message("Original Project close identity changed before lease transfer"));
            }
        } else {
            if state.sessions.project_store_registered(&project) {
                return Err(PROJECT_SCOPE
                    .message("Project Session owner exists without its activation data"));
            }
            if !app
                .state::<StartupPreparation>()
                .mark_close_retirement_without_owner(&ticket)
                .map_err(|error| PROJECT_SCOPE.capture(error))?
            {
                return Err(PROJECT_SCOPE.message("Original Project close identity changed"));
            }
        }
    }
    if handoff {
        if !app
            .state::<StartupPreparation>()
            .project_close_handoff(&ticket)
            .map_err(|error| PROJECT_SCOPE.capture(error))?
        {
            return Err(PROJECT_SCOPE.message("Original removal lease handoff is not ready"));
        }
        emit_close(&app, &project);
        return Ok(());
    }
    if !app
        .state::<StartupPreparation>()
        .complete_project_close(&state.execution_registry, &ticket)
        .map_err(|error| PROJECT_SCOPE.capture(error))?
    {
        return Err(PROJECT_SCOPE.message("Original Project close could not commit completion"));
    }
    emit_close(&app, &project);
    Ok(())
}

fn empty_project_stop() -> crate::StopProjectExecutionResult {
    crate::StopProjectExecutionResult {
        stopped_change_count: 0,
        stopped_runtime_count: 0,
        cancelled_turn_count: 0,
        stopped_changes: Vec::new(),
        stopped_runtimes: Vec::new(),
        cancelled_turn_session_ids: Vec::new(),
        released_transport_session_ids: Vec::new(),
        preserved_session_ids: Vec::new(),
        failures: Vec::new(),
        pending: Vec::new(),
    }
}

fn emit_close(app: &tauri::AppHandle, project: &ProjectId) {
    if let Ok(Some(snapshot)) = app.state::<StartupPreparation>().project(project) {
        let _ = app.emit(EVENT, snapshot);
    }
}
