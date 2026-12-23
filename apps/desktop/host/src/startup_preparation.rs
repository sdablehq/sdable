use crate::{
    RegistryState, app_initialization, project_data,
    response::{AppError, CommandError},
    startup,
    storage_upgrade::{StorageUpgradeObjectSnapshot, UpgradeStatus},
};
use sdable_core::error::{ErrorInput, ErrorScope};
use sdable_core::managed_storage::Revision;
use sdable_core::{Project, ProjectId, storage_compatibility::PreparationPhase};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{Emitter, Manager};

mod application;
mod exit;
mod maintenance;
pub(crate) use maintenance::resume_after_cancelled_exit;
#[cfg(test)]
pub(crate) use maintenance::start_session_sweep;
mod project;
mod project_activation;
mod project_close_worker;
mod project_closing;
mod recovery;
#[cfg(feature = "native-acceptance-test-support")]
pub(crate) use recovery::probe::{
    check_health, healthy_project, register as register_probe_projects, run_activation_probe,
    run_recovery_probe,
};

const EVENT: &str = "sdable-storage-preparation";
const PROJECT_SCOPE: ErrorScope = ErrorScope::named("projectPreparation");
const APP_SCOPE: ErrorScope = ErrorScope::named("startupPreparation");

struct ActivePreparation<'a>(&'a AtomicUsize);
impl Drop for ActivePreparation<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

fn panic_error(payload: Box<dyn std::any::Any + Send>) -> AppError {
    let detail = payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| {
            payload
                .downcast_ref::<&str>()
                .map(|value| (*value).to_owned())
        })
        .unwrap_or_else(|| "unknown panic payload".into());
    let mut error = ErrorScope::named("startupPanicked")
        .message(format!("Storage preparation panicked: {detail}"));
    if let Some(id) = tokio::task::try_id() {
        error.context["runtimeTaskId"] = id.to_string().into();
    }
    error
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PreparationSnapshot {
    pub request_id: String,
    pub scope: String,
    pub project_id: Option<ProjectId>,
    pub project_source_path: Option<String>,
    pub project_management_path: Option<String>,
    pub revision: u64,
    pub status: &'static str,
    pub phase: String,
    pub lifecycle_phase: &'static str,
    #[serde(skip)]
    pub(crate) project_lifecycle:
        Option<Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
    #[serde(skip)]
    project_activation: project_activation::ActivationResult,
    pub post_activation_recovery: Option<project_data::PostActivationRecoveryOutcome>,
    #[serde(skip)]
    post_activation_recovery_inflight: bool,
    project_close: Option<project_closing::ProjectClose>,
    #[serde(skip)]
    pending_removal: Option<(String, bool)>,
    pub started_at_ms: u64,
    pub finished_at_ms: Option<u64>,
    pub error: Option<CommandError>,
    pub objects: Vec<StorageUpgradeObjectSnapshot>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn phase_name(phase: PreparationPhase) -> String {
    format!("{phase:?}")
}

impl PreparationSnapshot {
    fn new(scope: String, project_id: Option<ProjectId>, revision: u64) -> Self {
        let started_at_ms = now_ms();
        let lifecycle_phase = if project_id.is_some() {
            "Preparing"
        } else {
            "Bootstrapping"
        };
        let project_lifecycle = project_id
            .as_ref()
            .map(|_| crate::control_plane::project_handle::ProjectLifecycle::preparing());
        Self {
            request_id: format!(
                "preparation:{scope}:{}",
                Revision::fresh()
                    .expect("preparation request identity")
                    .as_str()
            ),
            scope,
            project_id,
            project_source_path: None,
            project_management_path: None,
            revision,
            status: "preparing",
            phase: "Inspect".into(),
            lifecycle_phase,
            project_lifecycle,
            project_activation: project_activation::ActivationResult::None,
            post_activation_recovery: None,
            post_activation_recovery_inflight: false,
            project_close: None,
            pending_removal: None,
            started_at_ms,
            finished_at_ms: None,
            error: None,
            objects: Vec::new(),
        }
    }

    fn lifecycle(&mut self, phase: &'static str) {
        if self.project_close.is_some() && matches!(phase, "Preparing" | "Activating" | "Active") {
            return;
        }
        self.revision += 1;
        self.lifecycle_phase = phase;
        if let Some(lifecycle) = &self.project_lifecycle {
            lifecycle.set(phase);
        }
    }

    fn advance(&mut self, phase: String) {
        self.revision += 1;
        self.phase = phase.clone();
        if let Some(object) = self.objects.iter_mut().find(|object| {
            matches!(
                object.status,
                UpgradeStatus::Pending | UpgradeStatus::Active
            )
        }) {
            object.phase(phase);
        }
    }

    fn set_object(&mut self, object: StorageUpgradeObjectSnapshot) {
        self.revision += 1;
        if let Some(previous) = self
            .objects
            .iter_mut()
            .find(|item| item.object_id == object.object_id)
        {
            *previous = object;
        } else {
            self.objects.push(object);
        }
    }

    fn finish(&mut self, error: Option<AppError>) {
        if self.project_close.is_some() && error.is_none() {
            return;
        }
        self.revision += 1;
        self.finished_at_ms = Some(now_ms());
        self.status = if error.is_some() { "blocked" } else { "ready" };
        if error.is_none() {
            self.lifecycle(if self.project_id.is_some() {
                "Active"
            } else {
                "Running"
            });
        }
        if let Some(reason) = error.as_ref() {
            for object in &mut self.objects {
                if matches!(
                    object.status,
                    UpgradeStatus::Pending | UpgradeStatus::Active
                ) {
                    object.fail(reason.clone());
                }
            }
        }
        self.error = error.map(CommandError::Failure);
    }

    fn record_post_activation_recovery(
        &mut self,
        outcome: project_data::PostActivationRecoveryOutcome,
    ) {
        self.post_activation_recovery = Some(outcome);
        self.revision += 1;
    }

    fn clear_post_activation_recovery_inflight(&mut self) -> bool {
        if !self.post_activation_recovery_inflight {
            return false;
        }
        self.post_activation_recovery_inflight = false;
        self.revision += 1;
        true
    }

    fn begin_post_activation_recovery_retry(&mut self) -> Result<(), ErrorInput> {
        if self.status != "ready"
            || self.lifecycle_phase != "Active"
            || self.post_activation_recovery_inflight
            || !self
                .post_activation_recovery
                .as_ref()
                .is_some_and(|outcome| !outcome.is_complete())
        {
            return Err("Project post-activation recovery is not retryable".into());
        }
        self.post_activation_recovery_inflight = true;
        self.revision += 1;
        Ok(())
    }
}

pub(crate) struct StartupPreparation {
    application: Mutex<PreparationSnapshot>,
    projects: Mutex<BTreeMap<ProjectId, PreparationSnapshot>>,
    active: AtomicUsize,
    exit_requested: AtomicBool,
    exit_wait_request: Mutex<Option<String>>,
    pending_application_activation:
        Mutex<Option<(bool, Arc<crate::agent_runtime::SessionController>)>>,
}

impl Default for StartupPreparation {
    fn default() -> Self {
        Self {
            application: Mutex::new(PreparationSnapshot::new("application".into(), None, 0)),
            projects: Mutex::new(BTreeMap::new()),
            active: AtomicUsize::new(0),
            exit_requested: AtomicBool::new(false),
            exit_wait_request: Mutex::new(None),
            pending_application_activation: Mutex::new(None),
        }
    }
}

impl StartupPreparation {
    fn publish_application(
        &self,
        app: &tauri::AppHandle,
        update: impl FnOnce(&mut PreparationSnapshot),
    ) {
        if let Ok(mut current) = self.application.lock() {
            update(&mut current);
            let _ = app.emit(EVENT, current.clone());
        }
    }

    fn publish_project(
        &self,
        app: &tauri::AppHandle,
        id: &ProjectId,
        update: impl FnOnce(&mut PreparationSnapshot),
    ) {
        if let Ok(mut projects) = self.projects.lock()
            && let Some(current) = projects.get_mut(id)
        {
            update(current);
            let _ = app.emit(EVENT, current.clone());
        }
    }

    fn finish_application(
        &self,
        failure: Option<AppError>,
    ) -> Result<PreparationSnapshot, AppError> {
        let mut snapshot = self.application.lock().map_err(|_| {
            Self::handling(
                failure.clone(),
                APP_SCOPE.message("preparation state lock poisoned"),
            )
        })?;
        snapshot.finish(failure);
        Ok(snapshot.clone())
    }

    fn settle_application(
        &self,
        app: &tauri::AppHandle,
        failure: Option<AppError>,
    ) -> Result<(), AppError> {
        let snapshot = self.finish_application(failure.clone())?;
        Self::emit_terminal(app, snapshot, failure)
    }

    fn finish_project(
        &self,
        id: &ProjectId,
        failure: Option<AppError>,
    ) -> Result<PreparationSnapshot, AppError> {
        let mut projects = self.projects.lock().map_err(|_| {
            Self::handling(
                failure.clone(),
                PROJECT_SCOPE.message("project preparation state lock poisoned"),
            )
        })?;
        let snapshot = projects.get_mut(id).ok_or_else(|| {
            Self::handling(
                failure.clone(),
                PROJECT_SCOPE.message("Project preparation disappeared before settlement"),
            )
        })?;
        if failure.is_some() {
            snapshot.project_activation = project_activation::ActivationResult::None;
        }
        snapshot.finish(failure);
        Ok(snapshot.clone())
    }

    fn settle_project(
        &self,
        app: &tauri::AppHandle,
        id: &ProjectId,
        failure: Option<AppError>,
    ) -> Result<(), AppError> {
        let snapshot = self.finish_project(id, failure.clone())?;
        Self::emit_terminal(app, snapshot, failure)
    }

    fn handling(primary: Option<AppError>, handling: AppError) -> AppError {
        match primary {
            Some(mut error) => {
                error.handling_failed(handling);
                error
            }
            None => handling,
        }
    }

    fn emit_terminal(
        app: &tauri::AppHandle,
        snapshot: PreparationSnapshot,
        primary: Option<AppError>,
    ) -> Result<(), AppError> {
        let projected = crate::response::unwind::sync(
            "preparationTerminalProjection",
            std::panic::AssertUnwindSafe(|| app.emit(EVENT, snapshot)),
        )
        .and_then(|result| result.map_err(|error| APP_SCOPE.source(error)));
        projected.map_err(|handling| Self::handling(primary, handling))
    }

    pub(crate) fn application(&self) -> Result<PreparationSnapshot, String> {
        self.application
            .lock()
            .map(|value| value.clone())
            .map_err(|_| "preparation state lock poisoned".into())
    }

    pub(crate) fn application_ready(&self) -> bool {
        self.application
            .lock()
            .is_ok_and(|value| value.status == "ready")
    }

    pub(crate) fn project(&self, id: &ProjectId) -> Result<Option<PreparationSnapshot>, String> {
        self.projects
            .lock()
            .map(|projects| projects.get(id).cloned())
            .map_err(|_| "project preparation state lock poisoned".into())
    }

    pub(crate) fn project_rebind_guard(
        &self,
        execution: &Arc<Mutex<crate::ExecutionRegistry>>,
        id: &ProjectId,
    ) -> Result<crate::commands::command_support::ProjectExecutionStopGuard, ErrorInput> {
        let guard = crate::commands::command_support::ProjectExecutionStopGuard::acquire(
            execution.clone(),
            id,
        )?;
        let registry = execution
            .lock()
            .map_err(|_| "execution registry lock poisoned")?;
        if registry.starting_projects.contains_key(id) || registry.removing_projects.contains(id) {
            return Err("Project execution is still active; close it before rebinding".into());
        }
        let projects = self
            .projects
            .lock()
            .map_err(|_| "project preparation state lock poisoned")?;
        if projects.get(id).is_some_and(|snapshot| {
            snapshot.status == "preparing" || snapshot.post_activation_recovery_inflight
        }) {
            return Err(
                "Project preparation or recovery is still active; close it before rebinding".into(),
            );
        }
        Ok(guard)
    }

    pub(crate) fn require_project_start_available(
        execution: &Mutex<crate::ExecutionRegistry>,
        id: &ProjectId,
    ) -> Result<(), ErrorInput> {
        if execution
            .lock()
            .map_err(|_| "execution registry lock poisoned")?
            .stopping_projects
            .contains(id)
        {
            return Err("Project execution is exclusively owned; retry after it settles".into());
        }
        Ok(())
    }

    pub(crate) fn is_preparing(&self) -> bool {
        self.active.load(Ordering::Acquire) > 0
    }

    pub(crate) fn resume_preparation_admission(&self) {
        if let Ok(mut waiting) = self.exit_wait_request.lock() {
            *waiting = None;
        }
        self.exit_requested.store(false, Ordering::Release);
    }

    fn finish_exit_wait(&self, request_id: &str) {
        if let Ok(mut waiting) = self.exit_wait_request.lock()
            && waiting.as_deref() == Some(request_id)
        {
            *waiting = None;
        }
    }
}

#[tauri::command(root = "crate")]
pub(crate) fn get_startup_preparation(
    state: tauri::State<'_, StartupPreparation>,
) -> Result<PreparationSnapshot, crate::response::CommandError> {
    crate::command_error_scope!("startupPreparation", {
        state.application().map_err(ErrorInput::message)
    })
}

#[tauri::command(root = "crate")]
pub(crate) fn get_project_preparation(
    state: tauri::State<'_, StartupPreparation>,
    project_id: ProjectId,
) -> Result<Option<PreparationSnapshot>, crate::response::CommandError> {
    crate::command_error_scope!("projectPreparation", {
        state.project(&project_id).map_err(ErrorInput::message)
    })
}

#[tauri::command(root = "crate")]
pub(crate) fn prepare_project(
    app: tauri::AppHandle,
    project_id: ProjectId,
) -> Result<PreparationSnapshot, crate::response::CommandError> {
    crate::command_error_scope!("projectPreparation", {
        let state = app.state::<RegistryState>();
        let project = state
            .registry
            .lock()
            .map_err(|_| "project registry lock poisoned")?
            .projects()
            .iter()
            .find(|project| project.id == project_id)
            .cloned();
        let Some(project) = project else {
            let owner = app.state::<StartupPreparation>();
            let snapshot = owner
                .project(&project_id)
                .map_err(ErrorInput::message)?
                .ok_or("Project is not registered")?;
            if snapshot.status == "removed"
                && crate::commands::project_semantics_registry::project_registration::removal::completed_and_unregistered(
                    &state.registry, &state.project_removals, &project_id, &snapshot.request_id,
                )?
            {
                return Ok(snapshot);
            }
            return Err("Project is not registered".into());
        };
        StartupPreparation::start_project(app.clone(), project, false)
    })
}

#[tauri::command(root = "crate")]
pub(crate) fn retry_project_preparation(
    app: tauri::AppHandle,
    project_id: ProjectId,
) -> Result<PreparationSnapshot, crate::response::CommandError> {
    crate::command_error_scope!("projectPreparation", {
        let state = app.state::<RegistryState>();
        let project = state
            .registry
            .lock()
            .map_err(|_| "project registry lock poisoned")?
            .projects()
            .iter()
            .find(|project| project.id == project_id)
            .cloned();
        let Some(project) = project else {
            return StartupPreparation::retry_unregistered_removal(app.clone(), &project_id);
        };
        let owner = app.state::<StartupPreparation>();
        if let Some(close) = owner.project_close_view(&state.execution_registry, &project_id)?
            && close.state == project_closing::CloseState::Failed
        {
            if close.handoff {
                return Err("Original removal requires its own recovery entry".into());
            }
            let observation = StartupPreparation::request_project_close(
                &app,
                &project_id,
                &close.request_id,
                false,
                true,
                false,
                None,
            )?;
            drop(observation);
            return owner
                .project(&project_id)
                .map_err(ErrorInput::message)?
                .ok_or("Project preparation disappeared".into());
        }
        StartupPreparation::start_project(app.clone(), project, true)
    })
}

#[tauri::command(root = "crate")]
pub(crate) fn close_project_activation(
    app: tauri::AppHandle,
    project_id: ProjectId,
    activation_request_id: String,
    request_id: String,
) -> Result<PreparationSnapshot, crate::response::CommandError> {
    crate::command_error_scope!("closeProjectActivation", {
        if request_id.trim().is_empty() {
            return Err("Project close request identity is required".into());
        }
        let owner = app.state::<StartupPreparation>();
        let observation = StartupPreparation::request_project_close(
            &app,
            &project_id,
            &request_id,
            false,
            false,
            false,
            Some(&activation_request_id),
        )?;
        drop(observation);
        owner
            .project(&project_id)
            .map_err(ErrorInput::message)?
            .ok_or_else(|| ErrorInput::from("Project preparation disappeared"))
    })
}

#[tauri::command(root = "crate")]
pub(crate) fn retry_project_activation_close(
    app: tauri::AppHandle,
    project_id: ProjectId,
    activation_request_id: String,
    request_id: String,
) -> Result<PreparationSnapshot, crate::response::CommandError> {
    crate::command_error_scope!("retryProjectActivationClose", {
        let state = app.state::<RegistryState>();
        let owner = app.state::<StartupPreparation>();
        let snapshot = owner
            .project(&project_id)
            .map_err(ErrorInput::message)?
            .ok_or_else(|| ErrorInput::from("Project preparation is unavailable"))?;
        if snapshot.request_id != activation_request_id {
            return Err("Project activation is no longer current".into());
        }
        let close = owner
            .project_close_view(&state.execution_registry, &project_id)?
            .ok_or_else(|| ErrorInput::from("Original Project close is unavailable"))?;
        if close.handoff || close.request_id != request_id {
            return Err("Original Project close request identity changed".into());
        }
        if close.state == project_closing::CloseState::Completed {
            return Ok(snapshot);
        }
        let observation = StartupPreparation::request_project_close(
            &app,
            &project_id,
            &request_id,
            false,
            true,
            false,
            Some(&activation_request_id),
        )?;
        drop(observation);
        owner
            .project(&project_id)
            .map_err(ErrorInput::message)?
            .ok_or_else(|| ErrorInput::from("Project preparation disappeared"))
    })
}

#[tauri::command(root = "crate")]
pub(crate) fn retry_startup_preparation(
    app: tauri::AppHandle,
) -> Result<PreparationSnapshot, crate::response::CommandError> {
    crate::command_error_scope!("startupPreparation", {
        app.state::<Arc<crate::control_plane::exit::ExitCoordinator>>()
            .admit(|| {
                let owner = app.state::<StartupPreparation>();
                if owner.is_preparing() || app.try_state::<RegistryState>().is_some() {
                    return Err("Application preparation cannot be restarted now".into());
                }
                owner.resume_preparation_admission();
                owner.publish_application(&app, |snapshot| {
                    *snapshot = PreparationSnapshot::new(
                        "application".into(),
                        None,
                        snapshot.revision.saturating_add(1),
                    )
                });
                StartupPreparation::launch_application(app.clone())?;
                owner.application().map_err(ErrorInput::message)
            })
    })
}

#[tauri::command(root = "crate")]
pub(crate) fn request_preparation_exit(
    app: tauri::AppHandle,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("startupPreparation", {
        if app.try_state::<RegistryState>().is_some() {
            return Err("Business state is active; use normal application exit".into());
        }
        let owner = app.state::<StartupPreparation>();
        if owner.is_preparing() {
            StartupPreparation::request_stop(&app);
        } else {
            app.exit(0);
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests;
