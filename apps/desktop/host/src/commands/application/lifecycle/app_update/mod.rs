use super::*;
use crate::control_plane::exit::{AppExitRequest, ExitCoordinator};

async fn read_exit_snapshot(app: &tauri::AppHandle) -> Result<AppExitRequest, ErrorInput> {
    let snapshot_app = app.clone();
    control_plane::blocking::run("App update exit snapshot", move || {
        crate::control_plane::exit::snapshot(&snapshot_app.state::<RegistryState>())
    })
    .await
}
use crate::response::AppResponse;
use sdable_core::error::{ErrorInput, ErrorScope};
use sdable_core::session_context::OutputLocale;
use std::sync::Arc;
use tauri_plugin_updater::Update;

mod close_delivery;
mod discovery;

#[derive(Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateStatus {
    phase: String,
    disabled_reason: Option<String>,
    version: Option<String>,
    downloaded: u64,
    total: Option<u64>,
    error: Option<AppResponse>,
    confirmation: Option<InstallConfirmation>,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateSnapshot {
    #[serde(flatten)]
    update: UpdateStatus,
    check: discovery::CheckStatus,
}

#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InstallConfirmation {
    operation_id: String,
    revision: u64,
    scope_digest: String,
    agent_turn_count: usize,
    process_count: usize,
    preview_count: usize,
    project_count: usize,
}

pub(crate) struct AppUpdate {
    environment: crate::application_configuration::Environment,
    configuration: crate::application_configuration::UpdaterConfiguration,
    operation: Arc<tokio::sync::Mutex<()>>,
    discovery: discovery::UpdateDiscovery,
    status: Mutex<UpdateStatus>,
    package: Mutex<Option<(Update, Vec<u8>)>>,
    confirmation_revision: std::sync::atomic::AtomicU64,
}

impl AppUpdate {
    pub(crate) fn new(
        environment: crate::application_configuration::Environment,
        configuration: crate::application_configuration::UpdaterConfiguration,
    ) -> Self {
        let disabled_reason = configuration.disabled_reason();
        let status = UpdateStatus {
            phase: if configuration.enabled {
                "idle"
            } else {
                "disabled"
            }
            .into(),
            disabled_reason,
            ..Default::default()
        };
        Self {
            environment,
            configuration,
            operation: Default::default(),
            discovery: Default::default(),
            status: Mutex::new(status),
            package: Default::default(),
            confirmation_revision: Default::default(),
        }
    }
    fn updater_builder(
        &self,
        builder: tauri_plugin_updater::UpdaterBuilder,
    ) -> Result<tauri_plugin_updater::UpdaterBuilder, ErrorInput> {
        let endpoint = self
            .configuration
            .endpoint
            .as_deref()
            .expect("enabled configuration was decoded");
        if !self.environment.permits_network_url(endpoint) {
            return Err("App update endpoint does not match the application environment".into());
        }
        let environment = self.environment;
        let timeout =
            Duration::from_secs(u64::from(self.configuration.request_timeout_seconds.get()));
        Ok(builder
            .pubkey(
                self.configuration
                    .public_key
                    .as_ref()
                    .expect("enabled public key was decoded"),
            )
            .endpoints(vec![
                tauri::Url::parse(endpoint).map_err(ErrorInput::source)?,
            ])
            .map_err(ErrorInput::source)?
            .timeout(timeout)
            .configure_client(move |builder| {
                crate::application_http::configure_client(environment, builder).timeout(timeout)
            }))
    }
    #[cfg(test)]
    pub(crate) fn read_status_for_test(&self) -> UpdateStatus {
        self.status.lock().unwrap().clone()
    }
    fn require_enabled(&self, scope: ErrorScope) -> Result<(), ErrorInput> {
        if self.configuration.enabled {
            Ok(())
        } else {
            Err(scope
                .message(
                    self.configuration
                        .disabled_reason()
                        .expect("disabled reason"),
                )
                .into())
        }
    }
    fn begin_install_operation(&self) -> Result<Arc<tokio::sync::OwnedMutexGuard<()>>, ErrorInput> {
        Arc::clone(&self.operation)
            .try_lock_owned()
            .map(Arc::new)
            .map_err(|_| "update already in progress".into())
    }

    fn install_status(
        &self,
        confirmation: Option<&InstallConfirmation>,
    ) -> Result<UpdateStatus, ErrorInput> {
        let status = self
            .status
            .lock()
            .map_err(|_| "update state lock poisoned")?
            .clone();
        if status.phase == "installationUncertain" {
            return Err("Previous installation result is unknown; restart Sdable and check its version before another update".into());
        }
        if confirmation.is_some() && status.confirmation.as_ref() != confirmation {
            return Err(
                "update confirmation is stale; review the current work before installing".into(),
            );
        }
        if self
            .package
            .lock()
            .map_err(|_| "update package lock poisoned")?
            .is_none()
        {
            return Err("no verified update has been downloaded".into());
        }
        Ok(status)
    }
    fn snapshot(&self) -> Result<UpdateSnapshot, ErrorInput> {
        Ok(UpdateSnapshot {
            update: self
                .status
                .lock()
                .map_err(|_| "update state lock poisoned")?
                .clone(),
            check: self.discovery.status()?,
        })
    }
}

fn record_failure(
    target: &mut Option<AppResponse>,
    scope: ErrorScope,
    error: ErrorInput,
) -> ErrorInput {
    let error = scope.capture(error);
    *target = Some(AppResponse::failure(OutputLocale::EnUs, error.clone()));
    error.into()
}

fn require_stopped_for_update(
    stopped: &app_exit::AppExitResult,
    scope: ErrorScope,
) -> Result<(), ErrorInput> {
    if !stopped.failures.is_empty() {
        return Err(stopped.failure(scope));
    }
    if !stopped.notices.is_empty() {
        return Err(scope
            .message(format!(
                "managed work is still closing: {}",
                stopped.notices.join("; ")
            ))
            .into());
    }
    Ok(())
}

async fn close_app_for_update(
    app: &tauri::AppHandle,
    request_id: &str,
    retry: bool,
) -> Result<app_exit::AppExitResult, ErrorInput> {
    match app_exit::stop_app_work_for_request(app, false, request_id, retry).await {
        Ok(result) => {
            if !result.failures.is_empty() || !result.notices.is_empty() {
                app.state::<Arc<ExitCoordinator>>()
                    .fail_with_report_if_current(
                        request_id,
                        &result.failures,
                        &result.diagnostics,
                        &result.notices,
                    )?;
            }
            Ok(result)
        }
        Err(error) => {
            let _ = record_update_close_error(app, request_id, error.clone())?;
            Err(error)
        }
    }
}

fn record_update_close_error(
    app: &tauri::AppHandle,
    request_id: &str,
    error: ErrorInput,
) -> Result<AppResponse, ErrorInput> {
    let scope = ErrorScope::named("install_app_update");
    let diagnostic = AppResponse::failure(
        OutputLocale::EnUs,
        crate::response::transport_error(scope, error.clone()),
    );
    app.state::<Arc<ExitCoordinator>>()
        .fail_with_report_if_current(
            request_id,
            &[error.as_error().to_string()],
            &[diagnostic.clone()],
            &[],
        )?;
    Ok(diagnostic)
}

fn close_live_remaining(
    app: &tauri::AppHandle,
    request_id: &str,
    state: &RegistryState,
) -> Result<Vec<String>, ErrorInput> {
    match app_exit::post_close_live_notices(state) {
        Ok(remaining) => {
            retain_update_unsettled(app, request_id, &remaining)?;
            Ok(remaining)
        }
        Err(error) => {
            let _ = record_update_close_error(app, request_id, error.clone())?;
            Err(error)
        }
    }
}

fn retain_update_unsettled(
    app: &tauri::AppHandle,
    request_id: &str,
    notices: &[String],
) -> Result<(), ErrorInput> {
    if notices.is_empty() {
        return Ok(());
    }
    app.state::<Arc<ExitCoordinator>>()
        .fail_with_report_if_current(request_id, &[], &[], notices)
        .map(|_| ())
}

async fn supervised_update_close(
    app: &tauri::AppHandle,
    request_id: &str,
    retry: bool,
    operation: Arc<tokio::sync::OwnedMutexGuard<()>>,
) -> Result<app_exit::AppExitResult, ErrorInput> {
    let supervisor = crate::control_plane::task_supervisor::supervisor(app)?;
    let (tx, rx) = tokio::sync::oneshot::channel();
    let sender = Arc::new(Mutex::new(Some(tx)));
    let delivery = Arc::clone(&sender);
    let work_app = app.clone();
    let work_id = request_id.to_owned();
    let settle_app = app.clone();
    let settle_id = request_id.to_owned();
    let submitted = supervisor.submit(
        "appUpdateClose",
        crate::control_plane::task_supervisor::TaskLifetime::Shutdown,
        async move {
            let result = close_app_for_update(&work_app, &work_id, retry)
                .await
                .map_err(|error| ErrorScope::named("install_app_update").capture(error));
            crate::control_plane::task_supervisor::TaskOutcome::from_scoped_result(result)
        },
        move |outcome| async move {
            let coordinator = settle_app.state::<Arc<ExitCoordinator>>();
            let observer = delivery.lock().ok().and_then(|mut sender| sender.take());
            let result = match outcome {
                Ok(result) => result,
                Err(error) => Err(error),
            };
            match result {
                Ok(result) => {
                    let settled = result.failures.is_empty() && result.notices.is_empty();
                    let diagnostic = (!settled).then(|| {
                        let scope = ErrorScope::named("install_app_update");
                        AppResponse::failure(
                            OutputLocale::EnUs,
                            crate::response::transport_error(scope, result.failure(scope)),
                        )
                    });
                    if settled {
                        let _ = coordinator.mark_close_complete(&settle_id);
                    }
                    let observed = close_delivery::send(observer, Ok(result)).await;
                    if !observed {
                        if settled {
                            release_abandoned_update_close(&settle_app, &settle_id).await;
                        } else {
                            settle_abandoned_update_status(&settle_app, diagnostic);
                        }
                    }
                }
                Err(error) => {
                    let input = ErrorInput::from(error);
                    let diagnostic =
                        record_update_close_error(&settle_app, &settle_id, input.clone()).map_err(
                            |error| ErrorScope::named("install_app_update").capture(error),
                        )?;
                    let observed = close_delivery::send(observer, Err(input)).await;
                    if !observed {
                        settle_abandoned_update_status(&settle_app, Some(diagnostic));
                    }
                }
            }
            drop(operation);
            Ok(())
        },
    );
    if let Err(error) = submitted {
        let input = ErrorInput::from(error);
        let _ = record_update_close_error(app, request_id, input.clone());
        return Err(input);
    }
    match close_delivery::receive(rx).await {
        Ok(result) => result,
        Err(_) => {
            let input = ErrorInput::message("app update close result unavailable");
            let _ = record_update_close_error(app, request_id, input.clone());
            Err(input)
        }
    }
}

async fn release_abandoned_update_close(app: &tauri::AppHandle, request_id: &str) {
    let coordinator = app.state::<Arc<ExitCoordinator>>();
    let released = coordinator
        .release_completed_update_close(request_id)
        .unwrap_or(false);
    if released {
        crate::control_plane::process::resume_admission();
        {
            let state = app.state::<RegistryState>();
            state.sessions.resume_connection_admission();
            state.preview_providers.resume_after_exit();
        }
        if let Err(error) = crate::startup_preparation::resume_after_cancelled_exit(app).await {
            crate::control_plane::task_supervisor::report(
                app,
                ErrorScope::named("appUpdateMaintenanceRecovery").capture(error),
            );
        }
        super::agent_model_discovery::resume_pending(app);
    }
    settle_abandoned_update_status(app, None);
}

fn settle_abandoned_update_status(app: &tauri::AppHandle, error: Option<AppResponse>) {
    let owner = app.state::<AppUpdate>();
    if let Ok(mut status) = owner.status.lock()
        && status.phase == "stopping"
    {
        status.phase = "ready".into();
        status.confirmation = None;
        status.error = error;
    }
    publish_snapshot(app);
}

fn publish_snapshot<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if let Ok(snapshot) = app.state::<AppUpdate>().snapshot() {
        let _ = app.emit("sdable-app-update", snapshot);
    }
}

fn publish<R: tauri::Runtime>(app: &tauri::AppHandle<R>, status: UpdateStatus) {
    if let Ok(mut current) = app.state::<AppUpdate>().status.lock() {
        *current = status;
    }
    publish_snapshot(app);
}

#[tauri::command(root = "crate")]
pub(crate) fn get_app_update(
    app: tauri::AppHandle,
) -> Result<UpdateSnapshot, crate::response::CommandError> {
    crate::command_error_scope!("get_app_update", { app.state::<AppUpdate>().snapshot() })
}

#[tauri::command(root = "crate")]
pub(crate) async fn check_app_update(
    app: tauri::AppHandle,
) -> Result<UpdateSnapshot, crate::response::CommandError> {
    crate::command_error_scope!("check_app_update", async { discovery::check(&app).await })
}

#[tauri::command(root = "crate")]
pub(crate) async fn download_app_update(
    app: tauri::AppHandle,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("download_app_update", async { download(&app).await })
}

async fn download<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<(), ErrorInput> {
    let owner = app.state::<AppUpdate>();
    owner.require_enabled(ErrorScope::named("download_app_update"))?;
    let _operation = owner
        .operation
        .try_lock()
        .map_err(|_| "update already in progress")?;
    if owner
        .status
        .lock()
        .map_err(|_| "update state lock poisoned")?
        .phase
        == "installationUncertain"
    {
        return Err("Previous installation result is unknown; restart Sdable and check its version before another update".into());
    }
    let update = owner.discovery.candidate()?;
    *owner
        .package
        .lock()
        .map_err(|_| "update package lock poisoned")? = None;
    let mut status = UpdateStatus {
        phase: "downloading".into(),
        version: Some(update.version.clone()),
        ..Default::default()
    };
    publish(app, status.clone());
    let result: Result<(), ErrorInput> = async {
        let bytes = update
            .download(
                |chunk, total| {
                    status.downloaded += chunk as u64;
                    status.total = total;
                    publish(app, status.clone());
                },
                || {},
            )
            .await
            .map_err(ErrorInput::source)?;
        *owner
            .package
            .lock()
            .map_err(|_| "update package lock poisoned")? = Some((update, bytes));
        status.phase = "ready".into();
        Ok(())
    }
    .await;
    let result = result.map_err(|error| {
        record_failure(
            &mut status.error,
            ErrorScope::named("download_app_update"),
            error,
        )
    });
    if result.is_err() {
        status.phase = "failed".into();
    }
    publish(app, status);
    result
}

#[tauri::command(root = "crate")]
pub(crate) async fn install_app_update(
    app: tauri::AppHandle,
    confirmation: Option<InstallConfirmation>,
) -> Result<UpdateSnapshot, crate::response::CommandError> {
    crate::command_error_scope!("install_app_update", async {
        let owner = app.state::<AppUpdate>();
        owner.require_enabled(ErrorScope::named("install_app_update"))?;
        let operation = owner.begin_install_operation()?;
        let mut status = owner.install_status(confirmation.as_ref())?;
        status.error = None;
        let result = install_if_allowed(&app, confirmation, &mut status, &operation)
            .await
            .map_err(|error| {
                record_failure(
                    &mut status.error,
                    ErrorScope::named("install_app_update"),
                    error,
                )
            });
        if result.is_err() {
            if status.phase != "installationUncertain" {
                status.phase = "ready".into();
            }
            status.confirmation = None;
        }
        publish(&app, status.clone());
        result?;
        owner.snapshot()
    })
}

#[tauri::command(root = "crate")]
pub(crate) fn cancel_app_update_confirmation(
    app: tauri::AppHandle,
    confirmation: InstallConfirmation,
) -> Result<UpdateSnapshot, crate::response::CommandError> {
    crate::command_error_scope!("cancel_app_update_confirmation", {
        let owner = app.state::<AppUpdate>();
        let _operation = owner
            .operation
            .try_lock()
            .map_err(|_| "update already in progress")?;
        let mut status = owner
            .status
            .lock()
            .map_err(|_| "update state lock poisoned")?
            .clone();
        if status.confirmation.as_ref() != Some(&confirmation) {
            return Err(
                "update confirmation is stale; review the current work before cancelling".into(),
            );
        }
        status.phase = "ready".into();
        status.confirmation = None;
        publish(&app, status.clone());
        owner.snapshot()
    })
}

#[tauri::command(root = "crate")]
pub(crate) async fn restart_after_uncertain_install(
    app: tauri::AppHandle,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("restart_after_uncertain_install", async {
        let owner = app.state::<AppUpdate>();
        let operation = owner.begin_install_operation()?;
        if owner
            .status
            .lock()
            .map_err(|_| "update state lock poisoned")?
            .phase
            != "installationUncertain"
        {
            return Err("No uncertain installation requires restart".into());
        }
        if app
            .state::<crate::startup_preparation::StartupPreparation>()
            .is_preparing()
        {
            return Err("Storage preparation is still running".into());
        }
        let state = app.state::<RegistryState>();
        if read_exit_snapshot(&app).await?.is_active() {
            return Err("Restart postponed: active work requires normal exit confirmation or an explicit stop before checking the uncertain installation".into());
        }
        let admission = state.exit_coordinator.begin_update()?;
        receive_update_return(
            ErrorScope::named("restart_after_uncertain_install"),
            async {
                let _fence = UpdateFence(app.clone());
                state.sessions.fence_connections()?;
                if read_exit_snapshot(&app).await?.is_active() {
                    return Err("Restart postponed: work became active before the restart fence; stop it and review again".into());
                }
                let stopped = supervised_update_close(
                    &app,
                    &admission.request_id,
                    admission.resumed,
                    Arc::clone(&operation),
                ).await?;
                require_stopped_for_update(
                    &stopped,
                    ErrorScope::named("restart_after_uncertain_install"),
                )?;
                let remaining = close_live_remaining(&app, &admission.request_id, &state)?;
                if !remaining.is_empty() {
                    return Err("Restart postponed: live owners have not settled".into());
                }
                state.exit_coordinator.allow_update_once(&admission.request_id)?;
                let _ = app_exit::publish_exit_request(&app);
                app.restart();
            },
            || async {
                if app.state::<Arc<ExitCoordinator>>().is_accepting()? {
                    crate::startup_preparation::resume_after_cancelled_exit(&app).await?;
                }
                Ok(())
            },
        ).await
    })
}

fn scope_matches(confirmation: &InstallConfirmation, snapshot: &AppExitRequest) -> bool {
    confirmation.scope_digest == snapshot.scope_identity
        && confirmation.agent_turn_count == snapshot.agent_turn_count
        && confirmation.process_count == snapshot.process_count
        && confirmation.preview_count == snapshot.preview_count
        && confirmation.project_count == snapshot.project_count
}

fn review(owner: &AppUpdate, status: &mut UpdateStatus, snapshot: &AppExitRequest) {
    let revision = owner
        .confirmation_revision
        .fetch_add(1, std::sync::atomic::Ordering::AcqRel)
        + 1;
    status.confirmation = Some(InstallConfirmation {
        operation_id: format!(
            "{}:{}",
            status.version.as_deref().unwrap_or("update"),
            status.downloaded
        ),
        revision,
        scope_digest: snapshot.scope_identity.clone(),
        agent_turn_count: snapshot.agent_turn_count,
        process_count: snapshot.process_count,
        preview_count: snapshot.preview_count,
        project_count: snapshot.project_count,
    });
    status.phase = "awaitingConfirmation".into();
}

async fn receive_update_return<T, F, R, RF>(
    scope: ErrorScope,
    work: F,
    resume: R,
) -> Result<T, ErrorInput>
where
    F: std::future::Future<Output = Result<T, ErrorInput>>,
    R: FnOnce() -> RF,
    RF: std::future::Future<Output = Result<(), ErrorInput>>,
{
    let result =
        crate::response::unwind::future("appUpdateAttempt", std::panic::AssertUnwindSafe(work))
            .await
            .map_err(ErrorInput::from)
            .and_then(|result| result);
    let restored = crate::response::unwind::future(
        "appUpdateMaintenanceRecovery",
        std::panic::AssertUnwindSafe(async { resume().await }),
    )
    .await
    .map_err(ErrorInput::from)
    .and_then(|result| result);
    match (result, restored) {
        (Ok(value), Ok(())) => Ok(value),
        (Ok(_), Err(error)) => Err(scope.capture(error).into()),
        (Err(error), recovery) => {
            let mut primary = scope.capture(error);
            if let Err(error) = recovery {
                primary.handling_failed(scope.capture(error));
            }
            Err(primary.into())
        }
    }
}

struct UpdateFence(tauri::AppHandle);
impl Drop for UpdateFence {
    fn drop(&mut self) {
        let state = self.0.state::<RegistryState>();
        if state.exit_coordinator.finish_update() {
            crate::control_plane::process::resume_admission();
            state.sessions.resume_connection_admission();
            state.preview_providers.resume_after_exit();
        }
    }
}

async fn install_if_allowed(
    app: &tauri::AppHandle,
    confirmation: Option<InstallConfirmation>,
    status: &mut UpdateStatus,
    operation: &Arc<tokio::sync::OwnedMutexGuard<()>>,
) -> Result<(), ErrorInput> {
    if app
        .state::<crate::startup_preparation::StartupPreparation>()
        .is_preparing()
    {
        return Err("update postponed: storage preparation is still running".into());
    }
    let state = app.state::<RegistryState>();
    let owner = app.state::<AppUpdate>();
    let initial = read_exit_snapshot(&app).await?;
    if initial.is_active() {
        if let Some(confirmation) = confirmation.as_ref()
            && status.confirmation.as_ref() == Some(confirmation)
            && scope_matches(confirmation, &initial)
        {
        } else {
            review(&owner, status, &initial);
            return Ok(());
        }
    }
    let admission = state.exit_coordinator.begin_update()?;
    receive_update_return(
        ErrorScope::named("install_app_update"),
        async {
    let _fence = UpdateFence(app.clone());
    if app
        .state::<crate::startup_preparation::StartupPreparation>()
        .is_preparing()
    {
        return Err(
            "update postponed: storage preparation began before installation admission".into(),
        );
    }
    state.sessions.fence_connections()?;
    let fenced = read_exit_snapshot(&app).await?;
    if fenced.is_active()
        && confirmation
            .as_ref()
            .is_none_or(|confirmation| !scope_matches(confirmation, &fenced))
    {
        review(&owner, status, &fenced);
        return Ok(());
    }
    status.confirmation = None;
    status.phase = "stopping".into();
    publish(app, status.clone());
    let stopped =
        supervised_update_close(app, &admission.request_id, admission.resumed, Arc::clone(operation)).await?;
    require_stopped_for_update(&stopped, ErrorScope::named("install_app_update"))?;
    let remaining = close_live_remaining(app, &admission.request_id, &state)?;
    if !remaining.is_empty() {
        return Err("update postponed: live owners have not settled".into());
    }
    state.exit_coordinator.allow_update_once(&admission.request_id)?;
    let _ = app_exit::publish_exit_request(app);
    status.phase = "installing".into();
    publish(app, status.clone());
    {
        let owner = app.state::<AppUpdate>();
        let package = owner
            .package
            .lock()
            .map_err(|_| "update package lock poisoned")?;
        let (update, bytes) = package.as_ref().ok_or("verified update is unavailable")?;
        if let Err(error) = update.install(bytes) {
            status.phase = "installationUncertain".into();
            return Err(ErrorInput::source(error).context(format!("Installation returned an error after the app bundle may have changed. Restart Sdable and check its version before another update")));
        }
    }
    app.restart();
        },
        || async {
            if app.state::<Arc<ExitCoordinator>>().is_accepting()? {
                crate::startup_preparation::resume_after_cancelled_exit(app).await?;
                super::agent_model_discovery::resume_pending(app);
            }
            Ok(())
        },
    ).await
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod http_tests;
