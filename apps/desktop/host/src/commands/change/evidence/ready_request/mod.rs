use super::*;
use crate::control_plane::task_supervisor::TaskOutcome;
use sdable_core::action::{ActionExecutionId, ready_request::ReadyRequest};
use sdable_core::error::{ErrorInput, ErrorScope};
use sdable_core::session::{AgentTurnStatus, SessionStatus, TurnId};
use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex},
};

#[derive(Default)]
pub(crate) struct ReadyOperations(Arc<Mutex<BTreeSet<String>>>);

struct ReadyOperation {
    active: Arc<Mutex<BTreeSet<String>>>,
    key: String,
}

impl ReadyOperations {
    fn claim(&self, key: String) -> Result<Option<ReadyOperation>, ErrorInput> {
        let mut active = self
            .0
            .lock()
            .map_err(|_| "Ready operation ownership is unavailable")?;
        Ok(active.insert(key.clone()).then(|| ReadyOperation {
            active: self.0.clone(),
            key,
        }))
    }
}

impl Drop for ReadyOperation {
    fn drop(&mut self) {
        if let Ok(mut active) = self.active.lock() {
            active.remove(&self.key);
        }
    }
}

fn require_operation(
    session: &sdable_core::session::AgentSession,
    operation: &str,
) -> Result<(), ErrorInput> {
    use super::session_capabilities::RoleGrant;
    let capability = match operation {
        "submit" => RoleGrant::SubmitReady,
        "status" => RoleGrant::QueryReady,
        _ => {
            return Err(ErrorScope::named("changeAuthorityRejected")
                .rejection("Ready operation must be submit or status")
                .into());
        }
    };
    super::session_capabilities::for_session(session).require(capability)
}

fn response(request: ReadyRequest) -> Result<serde_json::Value, ErrorInput> {
    let mut value = serde_json::to_value(request).map_err(ErrorInput::from)?;
    value["pollIntervalMs"] = serde_json::json!(2000);
    Ok(value)
}

fn message_for_operation(
    operation: &str,
    arguments: &serde_json::Value,
) -> Result<Option<String>, ErrorInput> {
    match operation {
        "status" if arguments.get("commitMessage").is_some() => Err(agents::tool_rejection(
            "Ready status does not accept commitMessage",
        )),
        "submit" => {
            let message = arguments
                .get("commitMessage")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| agents::tool_rejection("Ready submit requires commitMessage"))?;
            sdable_core::action::ready_request::normalize_commit_message(message)
                .map(Some)
                .map_err(agents::tool_rejection)
        }
        _ => Ok(None),
    }
}

fn work_report_for_operation(
    operation: &str,
    arguments: &serde_json::Value,
) -> Result<Option<sdable_core::work_round::WorkReport>, ErrorInput> {
    match operation {
        "status" if arguments.get("workReport").is_some() => Err(agents::tool_rejection(
            "Ready status does not accept workReport",
        )),
        "submit" => {
            let value = arguments
                .get("workReport")
                .ok_or_else(|| agents::tool_rejection("Ready submit requires workReport"))?;
            let report: sdable_core::work_round::WorkReport = serde_json::from_value(value.clone())
                .map_err(|error| {
                    agents::tool_rejection(format!("Ready workReport is invalid: {error}"))
                })?;
            report.validate().map_err(agents::tool_rejection)?;
            Ok(Some(report))
        }
        _ => Ok(None),
    }
}

fn existing_request_for_round(
    snapshot: &sdable_core::action::ActionStore,
    round: &sdable_core::work_round::WorkRound,
    session: &sdable_core::session::SessionId,
    key: &str,
    message: &str,
    work_report: &sdable_core::work_round::WorkReport,
) -> Result<Option<ReadyRequest>, ErrorInput> {
    let Some(request_id) = round.submission_id.as_ref() else {
        return Ok(None);
    };
    let request = snapshot
        .submission_by_id(request_id)
        .ok_or_else(|| agents::tool_rejection("The WorkRound Ready submission is unavailable"))?;
    if request.requester_session_id.as_ref() != Some(session) {
        return Err(agents::tool_rejection(
            "The WorkRound Ready submission belongs to another worker",
        ));
    }
    if request.request_key != key {
        return Err(agents::tool_rejection(
            "The active WorkRound already accepted a Ready submission; query its original request key",
        ));
    }
    request
        .ensure_same_commit_message(message)
        .map_err(agents::tool_rejection)?;
    request
        .ensure_same_work_report(work_report)
        .map_err(agents::tool_rejection)?;
    Ok(Some(request))
}

pub(super) fn handle(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    turn: &TurnId,
    execution_id: Option<&str>,
    _locale: sdable_core::session_context::OutputLocale,
    operation: &str,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    require_operation(session, operation)?;
    let message = message_for_operation(operation, &arguments)?;
    let work_report = work_report_for_operation(operation, &arguments)?;
    let key = arguments
        .get("requestKey")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| agents::tool_rejection("Ready requestKey is required"))?;
    let scope = session
        .change_id()
        .ok_or_else(|| agents::tool_rejection("Ready requires a Change session"))?;
    let state = app.state::<RegistryState>();
    match operation {
        "status" => {
            let snapshot = state
                .change
                .action_snapshot(&session.project_id, &ActionReadScope::Change(scope.clone()))?;
            let requested = arguments
                .get("objectiveExecutionId")
                .and_then(serde_json::Value::as_str)
                .or(execution_id)
                .map(|value| ActionExecutionId::from(value.to_string()))
                .ok_or_else(|| {
                    agents::tool_rejection(
                        "objectiveExecutionId is required without an active objective",
                    )
                })?;
            let target = snapshot
                .execution(&requested)
                .ok_or_else(|| agents::tool_rejection("Ready objective is unavailable"))?;
            if session.project_id != target.project_id || Some(scope) != target.change_id.as_ref() {
                return Err(agents::tool_rejection(
                    "Ready receipt belongs to another Change",
                ));
            }
            let request = snapshot.submission(&requested, key).ok_or_else(|| {
                agents::tool_rejection("Ready request does not exist for this objective")
            })?;
            response(request)
        }
        "submit" => {
            let message = message.expect("submit message validated");
            let work_report = work_report.expect("submit work report validated");
            super::command_support::require_bound_tool_turn(
                &state,
                session,
                turn,
                "Ready submission",
            )?;
            let runtime = load_change_runtime(&state, &session.project_id, scope)?;
            let _preflight = app
                .state::<ReadyOperations>()
                .claim(format!("prepare:{}", session.id.as_str()))?
                .ok_or_else(|| agents::tool_rejection("This worker is already preparing Ready"))?;
            let snapshot = state
                .change
                .action_snapshot(&session.project_id, &ActionReadScope::Change(scope.clone()))?;
            let mut rounds = state
                .change
                .authority
                .read_owned(&session.project_id, |repository| {
                    Ok(repository.rounds_for_change(&session.project_id, &scope)?)
                })?;
            let round = rounds
                .current_for_session(&session.id, runtime.change.attempt_id.as_ref())
                .cloned()
                .ok_or_else(|| {
                    agents::tool_rejection(
                        "This Session is not the current WorkRound worker; its ready command is intercepted",
                    )
                })?;
            if let Some(request) = existing_request_for_round(
                &snapshot,
                &round,
                &session.id,
                key,
                &message,
                &work_report,
            )? {
                return response(request);
            }
            let id = super::implement_change_execution::ensure_implementation_receipt(
                app,
                session,
                "Human Session requested Ready verification",
            )?
            .id;
            let snapshot = state
                .change
                .action_snapshot(&session.project_id, &ActionReadScope::Change(scope.clone()))?;
            let execution = snapshot.execution(&id).ok_or_else(|| {
                agents::tool_rejection("ImplementChange execution is unavailable")
            })?;
            if execution.project_id != session.project_id
                || execution.change_id.as_ref() != Some(scope)
                || execution.kind != sdable_core::action::ActionKey::ImplementChange
            {
                return Err(agents::tool_rejection(
                    "Ready submission belongs to another Change",
                ));
            }
            let (prospective, _) = snapshot
                .clone()
                .submit_work_round_submission(
                    &mut rounds,
                    &id,
                    key,
                    &session.id,
                    turn,
                    &message,
                    &work_report,
                    now_ms(),
                )
                .map_err(agents::tool_rejection)?;
            if let Some(result) = super::implement_change_execution::preflight_ready_request(
                app,
                &session.project_id,
                scope,
                &prospective,
            )? {
                return Ok(result);
            }
            let registry = state
                .execution_registry
                .lock()
                .map_err(|_| "Execution registry is unavailable")?;
            if registry.blocks_project_starts(&session.project_id)
                || registry.is_change_stopping(&session.project_id, scope)
            {
                return Err(agents::tool_rejection("Workspace execution is stopping"));
            }
            let expected_round = prospective
                .round_id
                .as_deref()
                .ok_or("Ready requires its WorkRound")?;
            let (request, submitted) =
                state.sessions.with_session_owned(&session.id, |sessions| {
                    let current = sessions.session(&session.id).ok_or_else(|| {
                        agents::tool_rejection("Ready requester Session is unavailable")
                    })?;
                    if current.status == SessionStatus::Archived
                        || !sessions
                            .active_turn_for_session(&session.id)
                            .is_some_and(|active| {
                                active.id == *turn
                                    && active.session_id == session.id
                                    && active.status == AgentTurnStatus::Running
                            })
                    {
                        return Err(ErrorScope::named("changeAuthorityRejected")
                            .rejection("Ready requester Turn is no longer active")
                            .into());
                    }
                    state.change.submit_ready_request(
                        &session.project_id,
                        &id,
                        expected_round,
                        key,
                        &session.id,
                        turn,
                        &message,
                        &work_report,
                        now_ms(),
                    )
                })?;
            drop(registry);
            if submitted && let Some(round_id) = request.round_id.as_ref() {
                super::work_round::publish_round_change(
                    &state,
                    &session.project_id,
                    scope,
                    std::slice::from_ref(round_id),
                    None,
                );
            }
            response(request)
        }
        _ => Err(agents::tool_rejection(
            "Ready operation must be submit or status",
        )),
    }
}

pub(super) fn dispatch_review(
    app: &tauri::AppHandle,
    change: sdable_core::authority::ChangeRecord,
    request: ReadyRequest,
) -> Result<(), ErrorInput> {
    let Some(lease) = app
        .state::<ReadyOperations>()
        .claim(format!("review:{}", request.request_id))?
    else {
        return Ok(());
    };
    let owner = crate::control_plane::task_supervisor::supervisor(app)?;
    let work_app = app.clone();
    let work_request = request.clone();
    let work_change = change.clone();
    let settle_app = app.clone();
    owner
        .submit(
            "ready_request",
            crate::control_plane::task_supervisor::TaskLifetime::Work,
            Box::pin(async move {
                let result = execute_review(&work_app, &work_change, &work_request, true).await;
                let primary = result
                    .as_ref()
                    .err()
                    .filter(|error| !ErrorInput::from((*error).clone()).is_rejection())
                    .cloned();
                TaskOutcome::with_primary(result, primary)
            }),
            move |outcome| {
                Box::pin(async move {
                    let _lease = lease;
                    finish_review(
                        &settle_app,
                        change,
                        request,
                        outcome.and_then(std::convert::identity),
                    )
                    .await
                    .map_err(|error| ErrorScope::named("agentToolFailed").capture(error))
                })
            },
        )
        .map_err(ErrorInput::from)
}

async fn execute_review(
    app: &tauri::AppHandle,
    change: &sdable_core::authority::ChangeRecord,
    request: &ReadyRequest,
    allow_dispatch: bool,
) -> Result<serde_json::Value, sdable_core::error::ScopedError> {
    let locale = sdable_core::session_context::OutputLocale::ZhCn;
    let worker_app = app.clone();
    let worker_request = request.clone();
    let worker_change = change.clone();
    let prepared = crate::control_plane::blocking::run("Ready preparation", move || {
        super::implement_change_execution::prepare_ready_request(
            &worker_app,
            &worker_change.project_id,
            &worker_change.id,
            &worker_request,
            locale,
        )
    })
    .await
    .map_err(|error| ErrorScope::named("agentToolFailed").capture(error))?;
    super::implement_change_execution::request_implement_change_ready(
        app,
        request,
        locale,
        prepared,
        allow_dispatch,
    )
    .await
    .map_err(|error| ErrorScope::named("agentToolFailed").capture(error))
}

async fn finish_review(
    app: &tauri::AppHandle,
    change: sdable_core::authority::ChangeRecord,
    request: ReadyRequest,
    mut result: Result<serde_json::Value, sdable_core::error::ScopedError>,
) -> Result<(), ErrorInput> {
    let state = app.state::<RegistryState>();
    if result.as_ref().err().is_some_and(|error| {
        error.code
            == ErrorScope::named("evidenceReviewResultMissing")
                .descriptor()
                .code
    }) && super::work_round::change_for_ready_settlement(&state, &change, &request)?.is_some()
        && let Some(reviewer) =
            super::work_round::reviewer_for_change(&state, &change.project_id, &change.id)?
    {
        match super::work_round::after_reviewer_turn_missing(app, change.clone(), reviewer).await {
            Ok(super::work_round::ReviewerRecovery::Recovered(_)) => {
                result = execute_review(app, &change, &request, false).await
            }
            Ok(super::work_round::ReviewerRecovery::Paused) => return Ok(()),
            Ok(super::work_round::ReviewerRecovery::Waiting) => return Ok(()),
            Ok(super::work_round::ReviewerRecovery::Unavailable) => {}
            Err(error) => {
                result = super::ready_synchronization::material_change_or_fault(error)
                    .map_err(|error| ErrorScope::named("agentToolFailed").capture(error));
            }
        }
    }
    let _advance = super::work_round::lock_change(app, &change.project_id, &change.id).await?;
    if let Err(error) = result {
        if let Some(current) =
            super::work_round::change_for_ready_settlement(&state, &change, &request)?
        {
            let input = ErrorInput::from(error.clone());
            if crate::git::GitMaterialError::material_change(&input).is_none()
                && super::work_round::executor_wait::record_review_wait(&state, &current)?
            {
                return Ok(());
            }
            super::work_round::settle_ready_failure(app, &current, &request, Some(error.clone()))?;
        }
        if !ErrorInput::from(error.clone()).is_rejection() {
            crate::control_plane::task_supervisor::report(app, error);
        }
        return Ok(());
    }
    let reason = result
        .as_ref()
        .ok()
        .and_then(|value| value.get("reason"))
        .and_then(serde_json::Value::as_str);
    if matches!(reason, Some("paused") | Some("executorWaiting")) {
        return Ok(());
    }
    let is_ready = result
        .as_ref()
        .ok()
        .and_then(|value| value.get("status"))
        .and_then(serde_json::Value::as_str)
        == Some("ready");
    settle_and_report_ready_result(
        &state.change,
        &change.project_id,
        &request.execution_id,
        &request.request_key,
        result,
        |error| crate::control_plane::task_supervisor::report(app, error),
    )?;
    if is_ready {
        return Ok(());
    }
    if let Some(round_id) = request.round_id.as_ref() {
        super::work_round::publish_round_change(
            &state,
            &change.project_id,
            &change.id,
            std::slice::from_ref(round_id),
            None,
        );
    }
    let Some(change) = super::work_round::change_for_ready_settlement(&state, &change, &request)?
    else {
        return Ok(());
    };
    super::work_round::reconcile_change(app, &change.project_id, &change.id).await
}

fn settle_and_report_ready_result(
    change: &ChangeController,
    project: &ProjectId,
    id: &ActionExecutionId,
    key: &str,
    result: Result<serde_json::Value, sdable_core::error::ScopedError>,
    report: impl FnOnce(sdable_core::error::ScopedError),
) -> Result<(), sdable_core::error::ScopedError> {
    let primary = result
        .as_ref()
        .err()
        .filter(|error| !ErrorInput::from((*error).clone()).is_rejection())
        .cloned();
    settle_ready_result(change, project, id, key, result)?;
    if let Some(error) = primary {
        report(error);
    }
    Ok(())
}

pub(super) fn settle_ready_result(
    change: &ChangeController,
    project: &ProjectId,
    id: &ActionExecutionId,
    key: &str,
    result: Result<serde_json::Value, sdable_core::error::ScopedError>,
) -> Result<(), sdable_core::error::ScopedError> {
    let primary = result.as_ref().err().cloned();
    let saved = crate::response::unwind::sync(
        "ready_request:settlement",
        std::panic::AssertUnwindSafe(|| {
            change.settle_ready_request(
                project,
                id,
                key,
                result.map_err(ErrorInput::from),
                now_ms(),
            )
        }),
    )
    .and_then(|result| {
        result.map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))
    });
    saved.map_err(|handling| {
        if let Some(mut error) = primary {
            error.handling_failed(handling);
            error
        } else {
            handling
        }
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(super) mod test_support;
