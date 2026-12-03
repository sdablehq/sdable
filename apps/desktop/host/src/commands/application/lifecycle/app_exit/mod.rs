mod failures;
pub(crate) mod owners;
mod progress;
mod shutdown;
use owners::stop_app_work_with_mode;

use super::*;
use crate::control_plane::exit::{
    AppCloseIntent, AppExitPhase, AppExitRequest, ExitCoordinator, ExitDecision,
};
use failures::{ExitFailures, ExitResource};
use sdable_core::error::{ErrorInput, ErrorScope};
use sdable_core::session_context::OutputLocale;
use shutdown::{OwnerCloseResult, ShutdownBatch, spawn_supervised_exit};
use tauri::Emitter;

pub(super) fn preview_close_report(
    project: ProjectId,
    attempt: sdable_core::authority::AttemptId,
    result: Result<super::attempt_runtime_stop::AttemptStopOutcome, ErrorInput>,
) -> crate::control_plane::shutdown::CloseReport {
    OwnerCloseResult::Preview(project, attempt, result).report()
}

pub(crate) fn post_close_live_notices(state: &RegistryState) -> Result<Vec<String>, ErrorInput> {
    let mut notices = Vec::new();
    let registry = state
        .execution_registry
        .lock()
        .map_err(|_| "execution registry lock poisoned")?;
    if !registry.starting_projects.is_empty()
        || !registry.stopping_projects.is_empty()
        || !registry.closing_projects.is_empty()
        || !registry.removing_projects.is_empty()
        || !registry.revising_changes.is_empty()
        || !registry.definition_save_owners.is_empty()
    {
        notices.push("Project admission or maintenance remains unsettled".into());
    }
    drop(registry);
    if !state.change.authority.projects()?.is_empty() {
        notices.push("Project owners remain active or unconfirmed".into());
    }
    if !state.sessions.active_turn_sessions()?.is_empty() {
        notices.push("Agent Turns remain active".into());
    }
    if state.sessions.connection_work_count()? != 0 {
        notices.push("Agent connection work remains unsettled".into());
    }
    if !state.runtime.native_release_instances()?.is_empty() {
        notices.push("Native Preview ownership remains unsettled".into());
    }
    if crate::control_plane::process::active_process_count() != 0 {
        notices.push("Managed processes remain active".into());
    }
    Ok(notices)
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppExitResult {
    pub stopped_project_count: usize,
    pub failures: Vec<String>,
    pub notices: Vec<String>,
    pub diagnostics: Vec<crate::response::AppResponse>,
    pub connection_recovery: Vec<String>,
}

impl AppExitResult {
    pub(super) fn failure(&self, scope: ErrorScope) -> ErrorInput {
        let summary = self.failures.join("; ");
        let Some(crate::response::AppResponse::Completed(first)) = self.diagnostics.first() else {
            return scope.message(summary).into();
        };
        let mut primary = sdable_core::error::ScopedError::from_diagnostics(
            sdable_core::action::ErrorCode::new(first.code),
            first.data.clone(),
            self.failures
                .first()
                .cloned()
                .unwrap_or_else(|| first.message.clone()),
        );
        primary.context = serde_json::json!({
            "sourceContext": primary.context,
            "exitFailures": self.failures,
            "exitDiagnostics": self.diagnostics,
        });
        scope.propagate(primary).into()
    }
}

#[tauri::command(root = "crate")]
pub fn get_app_exit_request(
    state: tauri::State<'_, Arc<ExitCoordinator>>,
) -> Result<Option<AppExitRequest>, crate::response::CommandError> {
    crate::command_error_scope!("get_app_exit_request", { state.request() })
}

#[tauri::command(root = "crate")]
pub async fn force_quit_app(
    app: tauri::AppHandle,
    request_id: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("force_quit_app", async {
        app.state::<Arc<ExitCoordinator>>()
            .authorize_force_quit(&request_id)?;
        let _ = publish_exit_request(&app);
        let force_app = app.clone();
        let force_id = request_id.clone();
        let force_round = spawn_supervised_exit::<()>(&app, &request_id, async move {
            if force_app.try_state::<RegistryState>().is_some() {
                let _ =
                    stop_app_work_with_mode(&force_app, true, true, Some(&force_id), false).await;
            }
            if let Ok(observation) = crate::control_plane::process::request_stop(
                crate::control_plane::shutdown::StopMode::Force,
            ) {
                let _ = observation
                    .wait_settled(std::time::Instant::now() + Duration::from_secs(10))
                    .await;
            }
            std::process::exit(1);
        });
        force_round
            .await
            .map_err(|error| report_exit_failure_for_request(&app, &request_id, &[error]))??;
        Ok(())
    })
}

pub(crate) fn handle_exit_requested(app: &tauri::AppHandle) -> bool {
    let coordinator = app.state::<Arc<ExitCoordinator>>();
    if coordinator.take_exit_permission() {
        return false;
    }
    let review = coordinator.begin_exit_review();
    match review {
        Ok((_, ExitDecision::Allow)) => return false,
        Ok((_, ExitDecision::Pending)) => {
            let _ = publish_exit_request(app);
        }
        Ok((Some(request), ExitDecision::Cleanup)) => {
            let app = app.clone();
            let observer = app.clone();
            let id = request.request_id;
            let observer_id = id.clone();
            let _observation = spawn_supervised_exit(&observer, &observer_id, async move {
                review_and_start_exit(&app, &id).await
            });
        }
        Ok((None, ExitDecision::Cleanup)) => {
            let _ = report_exit_failure(
                app,
                &[ErrorInput::from("app exit request identity is missing")],
            );
        }
        Err(error) => {
            let _ = report_exit_failure(app, &[error]);
        }
    }
    true
}

async fn review_and_start_exit(app: &tauri::AppHandle, id: &str) -> Result<(), ErrorInput> {
    let coordinator = app.state::<Arc<ExitCoordinator>>();
    let mut first = true;
    loop {
        if !first && coordinator.phase_for_request(id)? != Some(AppExitPhase::AwaitingConfirmation)
        {
            return Ok(());
        }
        let reader = app.clone();
        let activity = crate::control_plane::blocking::run("App exit activity review", move || {
            match reader.try_state::<RegistryState>() {
                Some(state) => crate::control_plane::exit::exit_activity(&state),
                None => Ok(AppExitRequest::empty(AppExitPhase::StoppingWork)),
            }
        })
        .await;
        let activity = match activity {
            Ok(activity) => activity,
            Err(error) => {
                if let Some(request) = coordinator.fail_review(
                    id,
                    &error.as_error().to_string(),
                    exit_diagnostic(error.clone()),
                )? {
                    app.emit("sdable-app-exit-requested", request)
                        .map_err(ErrorInput::source)?;
                }
                return Err(error);
            }
        };
        let Some(decision) = coordinator.update_review(id, activity)? else {
            if coordinator.phase_for_request(id)? != Some(AppExitPhase::AwaitingConfirmation) {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
            continue;
        };
        if first && decision == ExitDecision::Pending {
            crate::restore_main_window(app);
        }
        first = false;
        publish_exit_request(app)?;
        if decision == ExitDecision::Cleanup {
            start_authorized_exit(app, id, false).await?;
            return Ok(());
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

async fn start_authorized_exit(
    app: &tauri::AppHandle,
    id: &str,
    retry: bool,
) -> Result<Option<AppExitResult>, ErrorInput> {
    begin_owner_exit(app).map_err(|error| report_exit_failure_for_request(app, id, &[error]))?;
    if crate::startup_preparation::StartupPreparation::request_stop(app) {
        return Ok(None);
    }
    if app.try_state::<RegistryState>().is_none() {
        complete_pre_business_exit(app, id).await?;
        return Ok(None);
    }
    complete_app_exit_with_retry(app, id, retry).await.map(Some)
}

fn begin_owner_exit(app: &tauri::AppHandle) -> Result<(), ErrorInput> {
    crate::control_plane::task_supervisor::supervisor(app)?.stop_maintenance();
    let mut failures = Vec::new();
    if let Err(error) = crate::control_plane::process::begin_exit() {
        failures.push(error);
    }
    if let Some(state) = app.try_state::<RegistryState>() {
        if let Err(error) = state.sessions.begin_exit() {
            failures.push(error);
        }
        state.preview_providers.begin_exit();
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(ErrorInput::combined(
            "Could not establish every resource owner's normal exit mode",
            failures,
        ))
    }
}

#[tauri::command(root = "crate")]
pub async fn resolve_app_exit(
    app: tauri::AppHandle,
    request_id: String,
    confirmed: bool,
) -> Result<Option<AppExitResult>, crate::response::CommandError> {
    crate::command_error_scope!("resolve_app_exit", async {
        let coordinator = app.state::<Arc<ExitCoordinator>>();
        if !confirmed {
            if !coordinator.cancel(&request_id) {
                return Err("app exit is not awaiting a decision".into());
            }
            restore_after_cancelled_close(&app).await?;
            return Ok(None);
        }
        let reviewing = coordinator.retry_review(&request_id)?;
        let retry = !reviewing && !coordinator.confirm_interrupt(&request_id)?;
        if retry {
            coordinator.retry(&request_id)?;
        }
        let _ = publish_exit_request(&app);
        let round_app = app.clone();
        let round_id = request_id.clone();
        let round = spawn_supervised_exit(&app, &request_id, async move {
            if reviewing {
                review_and_start_exit(&round_app, &round_id).await?;
                Ok(None)
            } else {
                start_authorized_exit(&round_app, &round_id, retry).await
            }
        });
        match tokio::time::timeout(Duration::from_secs(10), round).await {
            Ok(result) => Ok(result??),
            Err(_) => Ok(None),
        }
    })
}

async fn restore_after_cancelled_close(app: &tauri::AppHandle) -> Result<(), ErrorInput> {
    if let Some(state) = app.try_state::<RegistryState>() {
        state.sessions.resume_connection_admission();
        state.preview_providers.resume_after_exit();
    }
    crate::control_plane::process::resume_admission();
    app.state::<crate::startup_preparation::StartupPreparation>()
        .resume_preparation_admission();
    crate::startup_preparation::StartupPreparation::resume_completed_activation(app)?;
    crate::startup_preparation::StartupPreparation::resume_completed_projects(app)?;
    crate::startup_preparation::resume_after_cancelled_exit(app).await?;
    if app.try_state::<RegistryState>().is_some() {
        super::agent_model_discovery::resume_pending(app);
    }
    Ok(())
}

#[tauri::command(root = "crate")]
pub async fn return_from_app_update(
    app: tauri::AppHandle,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("return_from_app_update", async {
        let coordinator = app.state::<Arc<ExitCoordinator>>();
        let Some(request) = coordinator.request()? else {
            return Ok(());
        };
        if request.close_intent != AppCloseIntent::Update {
            return Err("no update-owned application close is pending".into());
        }
        if !coordinator.cancel(&request.request_id) {
            return Err("update close is not awaiting a return".into());
        }
        restore_after_cancelled_close(&app).await?;
        Ok(())
    })
}

pub(crate) fn publish_exit_request(app: &tauri::AppHandle) -> Result<(), ErrorInput> {
    if let Some(request) = app.state::<Arc<ExitCoordinator>>().request()? {
        app.emit("sdable-app-exit-requested", request)
            .map_err(ErrorInput::source)?;
    }
    Ok(())
}

fn exit_failure(error: ErrorInput) -> crate::response::AppError {
    crate::response::transport_error(ErrorScope::named("resolve_app_exit"), error)
}

fn exit_diagnostic(error: ErrorInput) -> crate::response::AppResponse {
    crate::response::AppResponse::failure(OutputLocale::EnUs, exit_failure(error))
}

pub(crate) fn report_exit_failure<E>(
    app: &tauri::AppHandle,
    failures: &[E],
) -> crate::response::AppError
where
    E: Clone + Into<ErrorInput>,
{
    report_exit_failure_inner(app, None, failures)
}

pub(crate) fn report_exit_failure_for_request<E>(
    app: &tauri::AppHandle,
    request_id: &str,
    failures: &[E],
) -> crate::response::AppError
where
    E: Clone + Into<ErrorInput>,
{
    report_exit_failure_inner(app, Some(request_id), failures)
}

fn report_exit_failure_inner<E>(
    app: &tauri::AppHandle,
    request_id: Option<&str>,
    failures: &[E],
) -> crate::response::AppError
where
    E: Clone + Into<ErrorInput>,
{
    let failures: Vec<ErrorInput> = failures.iter().cloned().map(Into::into).collect();
    let result = AppExitResult {
        stopped_project_count: 0,
        failures: failures
            .iter()
            .map(|error| error.as_error().to_string())
            .collect(),
        notices: Vec::new(),
        diagnostics: failures
            .iter()
            .cloned()
            .map(Into::into)
            .map(exit_diagnostic)
            .collect(),
        connection_recovery: Vec::new(),
    };
    match publish_failure_result(&result, |failures, diagnostics| {
        if let Some(request_id) = request_id {
            publish_exit_failure_for_request(
                app,
                request_id,
                failures,
                diagnostics,
                &result.notices,
            )
        } else {
            publish_exit_failure(app, failures, diagnostics, &result.notices)
        }
    }) {
        Ok(()) => exit_failure(result.failure(ErrorScope::named("resolve_app_exit"))),
        Err(error) => {
            eprintln!("Could not publish app exit failure: {error}");
            error
        }
    }
}

fn publish_failure_result(
    result: &AppExitResult,
    publish: impl FnOnce(&[String], &[crate::response::AppResponse]) -> Result<(), ErrorInput>,
) -> Result<(), crate::response::AppError> {
    publish(&result.failures, &result.diagnostics).map_err(|handling| {
        let mut primary = exit_failure(result.failure(ErrorScope::named("resolve_app_exit")));
        primary.handling_failed(ErrorScope::named("errorHandlingFailed").capture(handling));
        primary
    })
}

fn publish_exit_failure(
    app: &tauri::AppHandle,
    failures: &[String],
    diagnostics: &[crate::response::AppResponse],
    notices: &[String],
) -> Result<(), ErrorInput> {
    let request =
        app.state::<Arc<ExitCoordinator>>()
            .fail_with_report(failures, diagnostics, notices)?;
    app.emit("sdable-app-exit-requested", request)
        .map_err(ErrorInput::source)
}

fn publish_exit_failure_for_request(
    app: &tauri::AppHandle,
    request_id: &str,
    failures: &[String],
    diagnostics: &[crate::response::AppResponse],
    notices: &[String],
) -> Result<(), ErrorInput> {
    if let Some(request) = app
        .state::<Arc<ExitCoordinator>>()
        .fail_with_report_if_current(request_id, failures, diagnostics, notices)?
    {
        app.emit("sdable-app-exit-requested", request)
            .map_err(ErrorInput::source)?;
    }
    Ok(())
}

pub(crate) async fn complete_app_exit(
    app: &tauri::AppHandle,
    request_id: &str,
) -> Result<AppExitResult, ErrorInput> {
    complete_app_exit_with_retry(app, request_id, false).await
}

async fn complete_app_exit_with_retry(
    app: &tauri::AppHandle,
    request_id: &str,
    retry: bool,
) -> Result<AppExitResult, ErrorInput> {
    let (result, round) = stop_app_work_with_mode(app, true, false, Some(request_id), retry)
        .await
        .map_err(|error| report_exit_failure_for_request(app, request_id, &[error]))?;
    let Some(round) = round else {
        return Err(ErrorInput::message(
            "Exit owner observation identity is unavailable",
        ));
    };
    let mut request = if result.notices.is_empty() {
        AppExitRequest::empty(AppExitPhase::Finishing)
    } else {
        AppExitRequest::empty(AppExitPhase::AwaitingDecision)
    };
    request.failures = result.failures.clone();
    request.diagnostics = result.diagnostics.clone();
    request.notices = result.notices.clone();
    match app
        .state::<Arc<ExitCoordinator>>()
        .settle_owner_round(request_id, round, request)?
    {
        ExitDecision::Allow => {
            let _ = publish_exit_request(app);
            app.exit(0);
        }
        ExitDecision::Pending => {
            publish_exit_request(app)?;
        }
        ExitDecision::Cleanup => unreachable!("settlement cannot start another cleanup"),
    }
    Ok(result)
}

fn publish_owner_close_failure(
    app: &tauri::AppHandle,
    request_id: &str,
    report: crate::control_plane::shutdown::CloseReport,
) -> Result<(), ErrorInput> {
    let mut failures = ExitFailures::default();
    for failure in report.failures {
        failures.record(failure.resource, failure.summary, failure.error);
    }
    let mut result = failures.into_result(0, report.recovery);
    result.notices = report.pending;
    publish_exit_failure_for_request(
        app,
        request_id,
        &result.failures,
        &result.diagnostics,
        &result.notices,
    )
}

async fn complete_pre_business_exit(
    app: &tauri::AppHandle,
    request_id: &str,
) -> Result<(), ErrorInput> {
    if app.try_state::<RegistryState>().is_some() {
        complete_app_exit(app, request_id).await?;
        return Ok(());
    }
    if !app
        .state::<Arc<ExitCoordinator>>()
        .enter_closing(request_id)?
    {
        return Err("app close request is no longer current".into());
    }
    let report = crate::control_plane::process::request_stop(
        crate::control_plane::shutdown::StopMode::Normal,
    )
    .map_err(|error| report_exit_failure_for_request(app, request_id, &[error]))?
    .wait_settled(std::time::Instant::now() + Duration::from_secs(10))
    .await;
    if !report.failures.is_empty() {
        return publish_owner_close_failure(app, request_id, report);
    }
    let remaining = report.pending;
    if app.try_state::<RegistryState>().is_some() {
        complete_app_exit(app, request_id).await?;
        return Ok(());
    }
    let mut remaining = remaining;
    if remaining.is_empty() {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        for report in [
            crate::control_plane::process::wait_tasks_settled(deadline).await,
            crate::control_plane::task_supervisor::supervisor(app)?
                .close_report(deadline)
                .await,
        ] {
            if !report.failures.is_empty() {
                let mut report = report;
                report.pending.extend(remaining);
                return publish_owner_close_failure(app, request_id, report);
            }
            remaining.extend(report.pending);
        }
    }
    if remaining.is_empty() {
        if app.state::<Arc<ExitCoordinator>>().allow_once(request_id) {
            let _ = publish_exit_request(app);
            app.exit(0);
        }
    } else {
        let notices = remaining;
        app.state::<Arc<ExitCoordinator>>()
            .await_decision(
                request_id,
                AppExitRequest::empty(AppExitPhase::AwaitingDecision),
                notices,
            )
            .map_err(|error| report_exit_failure_for_request(app, request_id, &[error]))?;
        publish_exit_request(app)
            .map_err(|error| report_exit_failure_for_request(app, request_id, &[error]))?;
    }
    Ok(())
}

pub(crate) async fn resume_preparation_exit(app: &tauri::AppHandle, request_id: &str) {
    let coordinator = app.state::<Arc<ExitCoordinator>>();
    match coordinator.resume_after_preparation(request_id) {
        Ok(true) => match coordinator.review_exit() {
            Ok((_, ExitDecision::Cleanup)) => {
                let _ = publish_exit_request(app);
                if app.try_state::<RegistryState>().is_some() {
                    let _ = complete_app_exit(app, request_id).await;
                } else {
                    let _ = complete_pre_business_exit(app, request_id).await;
                }
            }
            Ok(_) => {}
            Err(error) => {
                let _ = report_exit_failure_for_request(app, request_id, &[error]);
            }
        },
        Ok(false) => {}
        Err(error) => {
            let _ = report_exit_failure_for_request(app, request_id, &[error]);
        }
    }
}

pub(crate) async fn stop_app_work_for_request(
    app: &tauri::AppHandle,
    terminate_finite: bool,
    request_id: &str,
    retry: bool,
) -> Result<AppExitResult, ErrorInput> {
    stop_app_work_with_mode(app, terminate_finite, false, Some(request_id), retry)
        .await
        .map(|(result, _)| result)
}

#[cfg(feature = "definition-command-test-support")]
pub use progress::native_probe as native_release_observation_probe;
