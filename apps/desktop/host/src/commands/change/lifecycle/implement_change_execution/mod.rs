use super::*;
use sdable_core::error::{ErrorInput, ErrorScope};
mod worker_execution;
use worker_execution::finish_interrupted_goal;
#[cfg(test)]
use worker_execution::{
    await_turn_admission, implementation_event, record_interrupted_goal,
    require_declared_permission,
};
pub(super) use worker_execution::{
    run_implement_change_goal, validate_managed_execution_permission,
};

pub(super) fn validate_human_blockers(
    blockers: &[sdable_core::work_round::HumanBlockerInput],
) -> Result<(), ErrorInput> {
    ChangeController::validate_implementation_blockers(blockers)
}

pub(super) fn active_implement_change_execution(
    state: &RegistryState,
    change_id: &sdable_core::authority::ChangeId,
    session_id: &sdable_core::session::SessionId,
) -> Result<Option<sdable_core::action::ActionExecution>, ErrorInput> {
    let project_id = state
        .sessions
        .read_session(session_id)?
        .session(session_id)
        .ok_or_else(|| "Agent session disappeared")?
        .project_id;
    let runtime = load_change_runtime(state, &project_id, change_id)?;
    Ok(runtime.active_implementation().cloned())
}

pub(super) fn ensure_implementation_receipt(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    trigger: &str,
) -> Result<sdable_core::action::ActionExecution, ErrorInput> {
    let state = app.state::<RegistryState>();
    let change_id = session
        .change_id()
        .ok_or("Operation requires a Change session")?;
    let runtime = load_change_runtime(&state, &session.project_id, change_id)?;
    if let Some(execution) = runtime.active_implementation() {
        return Ok(execution.clone());
    }
    begin_implement_change_execution(app, &runtime.change, session, trigger)
}

fn publish_execution(
    app: &tauri::AppHandle,
    execution: sdable_core::action::ActionExecution,
) -> Result<sdable_core::action::ActionExecution, ErrorInput> {
    publish_implementation_admission(
        execution,
        |execution| {
            app.emit("sdable-action-execution-progress", execution)
                .map_err(ErrorInput::source)
        },
        |error| crate::control_plane::task_supervisor::report(app, error),
    )
}

fn publish_implementation_admission(
    execution: sdable_core::action::ActionExecution,
    publish: impl FnOnce(&sdable_core::action::ActionExecution) -> Result<(), ErrorInput>,
    report: impl FnOnce(sdable_core::error::ScopedError),
) -> Result<sdable_core::action::ActionExecution, ErrorInput> {
    let projection = crate::response::unwind::sync(
        "implementChangeAdmissionProjection",
        std::panic::AssertUnwindSafe(|| publish(&execution)),
    )
    .and_then(|result| {
        result.map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))
    });
    if let Err(mut primary) = projection {
        primary.context = serde_json::json!({
            "actionExecutionId": execution.id.as_str(),
            "sourceContext": primary.context,
        });
        if let Err(handling) = crate::response::unwind::sync(
            "implementChangeAdmissionDiagnostic",
            std::panic::AssertUnwindSafe(|| report(primary.clone())),
        ) {
            primary.handling_failed(handling);
            crate::runtime_log::host_diagnostics::record(&mut primary);
        }
    }
    Ok(execution)
}

pub(super) fn begin_implement_change_execution(
    app: &tauri::AppHandle,
    running: &ChangeRecord,
    session: &sdable_core::session::AgentSession,
    trigger: &str,
) -> Result<sdable_core::action::ActionExecution, ErrorInput> {
    let state = app.state::<RegistryState>();
    let runtime = load_change_runtime(&state, &running.project_id, &running.id)?;
    require_change_capability(
        "Begin ImplementChange",
        runtime.capabilities.begin_implementation,
    )?;
    if runtime.change.revision != running.revision
        || runtime.change.attempt_id != running.attempt_id
    {
        return Err("Running Change changed before ImplementChange began".into());
    }
    let previous = state
        .change
        .action_snapshot(
            &running.project_id,
            &ActionReadScope::Change(running.id.clone()),
        )?
        .executions_for_project(&running.project_id)
        .into_iter()
        .rev()
        .find(|execution| {
            execution.kind == sdable_core::action::ActionKey::ImplementChange
                && execution.change_id.as_ref() == Some(&running.id)
        });
    if let Some(previous) = previous
        .as_ref()
        .filter(|execution| execution.status == sdable_core::action::ActionStatus::Active)
    {
        let active = state
            .change
            .authority
            .read_owned(&running.project_id, |repository| {
                super::work_round::has_change_operation_activity_in(repository, running)
            })?;
        if active {
            return Err("A Session is still running in this Change workspace".into());
        }
        finish_interrupted_goal(
            app,
            previous.id.as_str(),
            "Idle execution receipt superseded by the current execution request",
            None,
        )?;
    }
    let execution = state.change.register_implementation_objective(
        running,
        session,
        trigger,
        previous,
        control_plane::now_ms()?,
    )?;
    publish_execution(app, execution)
}

#[cfg(test)]
fn new_implementation_receipt(
    running: &ChangeRecord,
    session: &sdable_core::session::AgentSession,
    trigger: &str,
    previous: Option<sdable_core::action::ActionExecution>,
    now: u64,
) -> Result<sdable_core::action::ActionExecution, ErrorInput> {
    ChangeController::implementation_receipt_fixture(running, session, trigger, previous, now)
}

pub(super) fn report_implement_change_blocker(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    turn: &sdable_core::session::TurnId,
    blockers: &[sdable_core::work_round::HumanBlockerInput],
) -> Result<serde_json::Value, ErrorInput> {
    validate_human_blockers(blockers)?;
    let state = app.state::<RegistryState>();
    super::command_support::require_bound_tool_turn(&state, session, turn, "Blocker report")?;
    let change = session
        .change_id()
        .ok_or("Blocker report requires a Change session")?;
    let registry = state
        .execution_registry
        .lock()
        .map_err(|_| "Execution registry is unavailable")?;
    if registry.blocks_project_starts(&session.project_id)
        || registry.is_change_stopping(&session.project_id, change)
    {
        return Err(agents::tool_rejection("Workspace execution is stopping"));
    }
    let round = crate::commands::work_round::current_worker(&state, &session.project_id, change)?
        .filter(|round| round.worker_session_id == session.id && round.submission_id.is_none())
        .ok_or_else(|| {
            sdable_core::error::ErrorScope::named("changeAuthorityRejected").rejection(
                "This Session is not an implementing worker without a Ready submission; its blocker command is intercepted",
            )
        })?;
    let scope = sdable_core::work_round::WorkRoundBlockerScope::from(&round);
    let invocation = agents::current_tool_invocation()
        .ok_or("Blocker report requires an authenticated invocation")?;
    let items = state
        .change
        .authority
        .write_owned(&session.project_id, |repository| {
            repository.report_round_blockers(
                &session.project_id,
                &scope,
                &session.id,
                turn,
                &invocation.invocation_id,
                blockers,
            )
        })?;
    drop(registry);
    crate::commands::work_round::blocker_decisions::publish(
        &state,
        &session.project_id,
        &scope,
        false,
    );
    Ok(serde_json::json!({
        "status":"submitted",
        "interactionIds":items.into_iter().map(|item| item.id).collect::<Vec<_>>(),
        "instruction":"The blocker is saved to this WorkRound. You may continue independent work or end the Turn. The Coordinator will resume the dependent step after the Human decision."
    }))
}

mod ready;
pub(super) use ready::{
    preflight_ready_request, prepare_ready_request, request_implement_change_ready,
};

#[cfg(test)]
mod admission_tests;
#[cfg(test)]
mod tests;
