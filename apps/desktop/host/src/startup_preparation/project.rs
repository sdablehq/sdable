use super::*;
use crate::commands::project_semantics_registry::project_registration::removal;
use crate::control_plane::task_supervisor::TaskOutcome;
use crate::control_plane::task_supervisor::{TaskLifetime, supervisor};
use sdable_core::project_storage::{RemovalPhase, RemovalReceipt};

const PROJECT_RECOVERY_SCOPE: sdable_core::error::ErrorScope =
    sdable_core::error::ErrorScope::named("startupOperationFailed");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProjectStartAction {
    None,
    Preparation,
    Recovery,
}

enum ProjectLaunchMode {
    Preparation { cleanup_primary: Option<AppError> },
    Recovery,
}

enum ProjectLaunchOutcome {
    Preparation(Option<project_data::PostActivationRecoveryOutcome>),
    Recovery(project_data::PostActivationRecoveryOutcome),
}

impl StartupPreparation {
    pub(crate) fn removal_activation_lifecycle(
        app: &tauri::AppHandle,
        id: &ProjectId,
        request_id: &str,
    ) -> Result<Arc<crate::control_plane::project_handle::ProjectLifecycle>, ErrorInput> {
        let owner = app.state::<StartupPreparation>();
        let mut projects = owner
            .projects
            .lock()
            .map_err(|_| "project preparation state lock poisoned")?;
        let snapshot = projects
            .get_mut(id)
            .ok_or("Project removal operation is unavailable")?;
        if snapshot.request_id != request_id || snapshot.status != "preparing" {
            return Err("Project removal identity is no longer current".into());
        }
        if snapshot.lifecycle_phase != "Quiescing" {
            snapshot.lifecycle("Activating");
        }
        let lifecycle = snapshot
            .project_lifecycle
            .clone()
            .ok_or_else(|| ErrorInput::message("Project lifecycle is unavailable"))?;
        let snapshot = snapshot.clone();
        drop(projects);
        let _ = app.emit(EVENT, snapshot);
        Ok(lifecycle)
    }
    fn admit_removal(
        &self,
        registry: &Mutex<crate::ExecutionRegistry>,
        project: &Project,
        receipt: &RemovalReceipt,
        retry: bool,
    ) -> Result<bool, AppError> {
        let mut registry = registry
            .lock()
            .map_err(|_| PROJECT_SCOPE.message("execution registry lock poisoned"))?;
        let mut projects = self
            .projects
            .lock()
            .map_err(|_| PROJECT_SCOPE.message("project preparation state lock poisoned"))?;
        if let Some(current) = projects.get_mut(&project.id) {
            if current.post_activation_recovery_inflight {
                return Err(
                    PROJECT_SCOPE.message("Project post-activation recovery is still running")
                );
            }
            if let Some((pending, _)) = &current.pending_removal {
                if pending != &receipt.request_id {
                    return Err(PROJECT_SCOPE.message("A different Project removal is pending"));
                }
                return Ok(false);
            }
            if current.status == "preparing" && current.phase != "Remove" {
                let settled =
                    current.project_activation == project_activation::ActivationResult::Completed;
                current.pending_removal = Some((receipt.request_id.clone(), settled));
                registry.mark_removing(&project.id);
                registry.closing_projects.insert(project.id.clone());
                current.lifecycle("Quiescing");
                return Ok(true);
            }
            if current.request_id == receipt.request_id
                && current
                    .project_close
                    .as_ref()
                    .is_some_and(|close| close.is_handoff_for(&receipt.request_id))
                && current.status != "preparing"
            {
                current.status = "preparing";
                current.revision += 1;
                return Ok(true);
            }
            if current.request_id == receipt.request_id
                && (current.status == "preparing" || (current.status == "blocked" && !retry))
            {
                return Ok(false);
            }
            if current.status == "preparing" {
                return Err(PROJECT_SCOPE.message("Previous Project preparation has not settled"));
            }
            if retry && current.request_id == receipt.request_id && current.status == "blocked" {
                current.status = "preparing";
                current.error = None;
                current.finished_at_ms = None;
                current.revision += 1;
                return Ok(true);
            }
        }
        let previous_lifecycle = projects
            .get(&project.id)
            .and_then(|current| current.project_lifecycle.clone());
        let mut snapshot = new_project_snapshot(&projects, &project.id);
        if let Some(lifecycle) = previous_lifecycle {
            snapshot.project_lifecycle = Some(lifecycle);
        }
        snapshot.request_id = receipt.request_id.clone();
        snapshot.phase = "Remove".into();
        snapshot.project_source_path = Some(project.source_path.to_string_lossy().into_owned());
        snapshot.project_management_path =
            Some(project.management_path.to_string_lossy().into_owned());
        projects.insert(project.id.clone(), snapshot);
        Ok(true)
    }

    fn start_removal(
        app: tauri::AppHandle,
        project: Option<Project>,
        receipt: RemovalReceipt,
        retry: bool,
    ) -> Result<PreparationSnapshot, ErrorInput> {
        let state = app.state::<RegistryState>();
        let owner = app.state::<StartupPreparation>();
        let id = &receipt.project_id;
        state.exit_coordinator.admit(|| {
            Self::require_project_start_available(&state.execution_registry, id)?;
            let admitted = if let Some(project) = &project {
                owner.admit_removal(&state.execution_registry, project, &receipt, retry)?
            } else {
                let mut projects = owner
                    .projects
                    .lock()
                    .map_err(|_| "project preparation state lock poisoned")?;
                let snapshot = projects
                    .get_mut(id)
                    .filter(|snapshot| {
                        snapshot.request_id == receipt.request_id && snapshot.phase == "Remove"
                    })
                    .ok_or("Original removal preparation is unavailable")?;
                if snapshot.status == "blocked" {
                    snapshot.status = "preparing";
                    snapshot.error = None;
                    snapshot.finished_at_ms = None;
                    snapshot.revision += 1;
                    true
                } else {
                    false
                }
            };
            if admitted {
                owner.active.fetch_add(1, Ordering::AcqRel);
                if let Err(error) = Self::launch_removal(&app, project.clone(), receipt.clone()) {
                    owner.active.fetch_sub(1, Ordering::AcqRel);
                    let failure = PROJECT_SCOPE.capture(error);
                    if let Some(snapshot) =
                        owner.finish_removal(id, &receipt.request_id, Some(failure.clone()))?
                    {
                        let _ = app.emit(EVENT, snapshot);
                    }
                    return Err(failure.into());
                }
            }
            let snapshot = owner
                .project(id)
                .map_err(ErrorInput::message)?
                .ok_or("project removal preparation disappeared")?;
            let _ = app.emit(EVENT, snapshot.clone());
            Ok(snapshot)
        })
    }

    pub(super) fn retry_unregistered_removal(
        app: tauri::AppHandle,
        id: &ProjectId,
    ) -> Result<PreparationSnapshot, ErrorInput> {
        let state = app.state::<RegistryState>();
        let snapshot = app
            .state::<StartupPreparation>()
            .project(id)
            .map_err(ErrorInput::message)?
            .filter(|snapshot| matches!(snapshot.phase.as_str(), "Remove" | "Removed"))
            .ok_or("Project is not registered")?;
        let receipt = state
            .project_removals
            .lock()
            .map_err(|_| "Project removal lock poisoned")?
            .receipt(id, &snapshot.request_id)
            .map_err(ErrorInput::source)?
            .filter(|receipt| {
                matches!(
                    receipt.phase,
                    RemovalPhase::DataRemoved | RemovalPhase::Completed
                )
            })
            .ok_or("Original removal receipt is unavailable")?;
        if snapshot.status == "removed" {
            return Ok(snapshot);
        }
        Self::start_removal(app.clone(), None, receipt, true)
    }

    fn launch_removal(
        app: &tauri::AppHandle,
        project: Option<Project>,
        receipt: RemovalReceipt,
    ) -> Result<(), ErrorInput> {
        let receiver = supervisor(app)?;
        let state = app.state::<RegistryState>();
        let guard = crate::commands::command_support::begin_project_execution_stop(
            &state,
            &receipt.project_id,
        )?;
        let work_app = app.clone();
        let settle_app = app.clone();
        let id = receipt.project_id.clone();
        let work_receipt = receipt.clone();
        receiver
            .submit(
                "projectRemovalRecovery",
                TaskLifetime::Work,
                async move {
                    let _guard = guard;
                    let state = work_app.state::<RegistryState>();
                    TaskOutcome::from_scoped_result(
                        removal::resume_under_fence(
                            &work_app,
                            &state,
                            project.as_ref(),
                            &work_receipt,
                        )
                        .await,
                    )
                },
                move |outcome| async move {
                    let owner = settle_app.state::<StartupPreparation>();
                    let _active = ActivePreparation(&owner.active);
                    Self::settle_removal(
                        &settle_app,
                        &id,
                        &receipt.request_id,
                        outcome.and_then(std::convert::identity),
                    )
                },
            )
            .map_err(ErrorInput::from)
    }

    pub(crate) fn begin_explicit_removal(
        app: &tauri::AppHandle,
        project: &Project,
        receipt: &RemovalReceipt,
    ) -> Result<(), AppError> {
        let owner = app.state::<StartupPreparation>();
        let state = app.state::<RegistryState>();
        if !owner.admit_removal(&state.execution_registry, project, receipt, true)? {
            return Err(PROJECT_SCOPE.message("Original Project removal is already running"));
        }
        let snapshot = owner
            .project(&project.id)
            .map_err(|error| PROJECT_SCOPE.message(error))?
            .ok_or_else(|| PROJECT_SCOPE.message("Project removal snapshot disappeared"))?;
        owner.active.fetch_add(1, Ordering::AcqRel);
        let _ = app.emit(EVENT, snapshot);
        Ok(())
    }

    pub(crate) fn finish_explicit_removal(
        app: &tauri::AppHandle,
        id: &ProjectId,
        request_id: &str,
        result: Result<(), AppError>,
    ) -> Result<(), AppError> {
        let owner = app.state::<StartupPreparation>();
        let _active = ActivePreparation(&owner.active);
        // The command caller drops the project from the list on success.
        // Emitting a blocked snapshot must not acknowledge removal as successful.
        Self::settle_removal(app, id, request_id, result.clone())?;
        result
    }

    fn settle_removal(
        app: &tauri::AppHandle,
        id: &ProjectId,
        request_id: &str,
        result: Result<(), AppError>,
    ) -> Result<(), AppError> {
        let owner = app.state::<StartupPreparation>();
        if owner
            .project(id)
            .map_err(|error| PROJECT_SCOPE.message(error))?
            .is_some_and(|snapshot| snapshot.request_id != request_id)
        {
            return result;
        }
        let state = app.state::<RegistryState>();
        let result = result.and_then(|()| {
            if removal::completed_and_unregistered(
                &state.registry,
                &state.project_removals,
                id,
                request_id,
            )? {
                Ok(())
            } else {
                Err(PROJECT_SCOPE
                    .message("Removal returned before its receipt and registry settled"))
            }
        });
        let failure = result.err();
        if let Some(snapshot) = owner.finish_removal(id, request_id, failure.clone())? {
            Self::emit_terminal(app, snapshot, failure)
        } else {
            failure.map_or(Ok(()), Err)
        }
    }

    fn finish_removal(
        &self,
        id: &ProjectId,
        request_id: &str,
        failure: Option<AppError>,
    ) -> Result<Option<PreparationSnapshot>, AppError> {
        let mut projects = self.projects.lock().map_err(|_| {
            Self::handling(
                failure.clone(),
                PROJECT_SCOPE.message("project preparation state lock poisoned"),
            )
        })?;
        let snapshot = projects.get_mut(id).ok_or_else(|| {
            Self::handling(
                failure.clone(),
                PROJECT_SCOPE.message("Project removal snapshot disappeared"),
            )
        })?;
        if snapshot.request_id != request_id {
            return Ok(None);
        }
        snapshot.finish(failure.clone());
        if failure.is_none() {
            snapshot.status = "removed";
            snapshot.phase = "Removed".into();
            snapshot.lifecycle("Inactive");
        } else {
            snapshot.phase = "Remove".into();
        }
        Ok(Some(snapshot.clone()))
    }

    pub(super) fn start_pending_removals(app: &tauri::AppHandle) -> Result<(), ErrorInput> {
        let receiver = supervisor(app)?;
        let coordinator =
            Arc::clone(&app.state::<Arc<crate::control_plane::exit::ExitCoordinator>>());
        let app = app.clone();
        receiver.submit_top_level(
            &coordinator,
            "pendingProjectRemovalRecovery",
            async move {
                let result = async {
                    let state = app.state::<RegistryState>();
                    let mut after = None;
                    let mut primary: Option<AppError> = None;
                    loop {
                        let page = state
                            .project_removals
                            .lock()
                            .map_err(|_| PROJECT_SCOPE.message("Project removal lock poisoned"))?
                            .pending_page(after.as_ref(), 100)
                            .map_err(|error| PROJECT_SCOPE.source(error))?;
                        if page.is_empty() {
                            break;
                        }
                        after = page.last().map(|receipt| receipt.project_id.clone());
                        for receipt in page {
                            let project = state
                                .registry
                                .lock()
                                .map_err(|_| {
                                    PROJECT_SCOPE.message("Project registry lock poisoned")
                                })?
                                .projects()
                                .iter()
                                .find(|project| project.id == receipt.project_id)
                                .cloned();
                            let resumed = if let Some(project) = project {
                                Self::start_removal(app.clone(), Some(project), receipt, false)
                                    .map(|_| ())
                                    .map_err(|error| PROJECT_SCOPE.capture(error))
                            } else {
                                removal::resume(&app, None, &receipt).await
                            };
                            if let Err(error) = resumed {
                                if let Some(primary) = primary.as_mut() {
                                    primary.handling_failed(error);
                                } else {
                                    primary = Some(error);
                                }
                            }
                        }
                    }
                    primary.map_or(Ok(()), Err)
                }
                .await;
                TaskOutcome::from_scoped_result(result)
            },
            |outcome| async move { outcome.and_then(std::convert::identity) },
        )
    }
}

impl StartupPreparation {
    pub(crate) fn start_project(
        app: tauri::AppHandle,
        project: Project,
        retry: bool,
    ) -> Result<PreparationSnapshot, ErrorInput> {
        let owner = app.state::<StartupPreparation>();
        let id = project.id.clone();
        let source_path = project.source_path.to_string_lossy().into_owned();
        let management_path = project.management_path.to_string_lossy().into_owned();
        let state = app.state::<RegistryState>();
        let pending = state
            .project_removals
            .lock()
            .map_err(|_| "Project removal lock poisoned")?
            .pending(&id)
            .map_err(ErrorInput::from)?;
        if let Some(receipt) = pending {
            return Self::start_removal(app.clone(), Some(project), receipt, retry);
        }
        let launch = state.exit_coordinator.admit(|| {
            Self::require_project_start_available(&state.execution_registry, &id)?;
            if state.project_removals.lock().map_err(|_| "Project removal lock poisoned")?
                .pending(&id).map_err(ErrorInput::from)?.is_some()
                || state.execution_registry.lock().map_err(|_| "Project execution lock poisoned")?
                    .is_removing(&id)
            {
                return Err("Project removal is pending; resume its original removal before preparing ordinary Project work".into());
            }
            let mut projects = owner.projects.lock().map_err(|_| "project preparation state lock poisoned")?;
            if let Some(current) = projects.get_mut(&id) {
                if current.pending_removal.is_some() { return Err("Original Project removal is waiting for preparation to settle".into()); }
                if current.project_close.as_ref().is_some_and(|close| !close.is_completed()) {
                    return Err("Project close is pending or failed; observe or retry the original close".into());
                }
                let completed_removal = completed_removal_snapshot(&state.project_removals, &id, current)?;
                if !completed_removal {
                    if retry
                        && current.status == "ready"
                        && current.lifecycle_phase == "Active"
                        && current.project_source_path.as_deref() == Some(source_path.as_str())
                        && current.project_management_path.as_deref() == Some(management_path.as_str())
                        && current
                            .post_activation_recovery
                            .as_ref()
                            .is_some_and(|outcome| !outcome.is_complete())
                    {
                        let lifecycle = current.project_lifecycle.clone().ok_or("Project lifecycle is unavailable")?;
                        let request_id = current.request_id.clone();
                        if !project_data::owns_activation(&state, &id, &lifecycle)? {
                            return Err("Project recovery belongs to a different activation".into());
                        }
                        current.begin_post_activation_recovery_retry()?;
                        owner.active.fetch_add(1, Ordering::AcqRel);
                        drop(projects);
                        if let Err(error) = Self::launch_project(
                            app.clone(),
                            project.clone(),
                            id.clone(),
                            Arc::clone(&lifecycle),
                            ProjectLaunchMode::Recovery,
                        ) {
                            owner.active.fetch_sub(1, Ordering::AcqRel);
                            let failure = PROJECT_RECOVERY_SCOPE.capture(error);
                            return owner
                                .abandon_post_activation_recovery_retry(
                                    &app,
                                    &id,
                                    &request_id,
                                    &lifecycle,
                                    failure,
                                )
                                .map_err(ErrorInput::from)
                                .map(|()| ProjectStartAction::Recovery);
                        }
                        return Ok(ProjectStartAction::Recovery);
                    }
                    if reuse_prepared_project(current, &project, retry) {
                        return Ok(ProjectStartAction::None);
                    }
                    if current.status == "preparing" {
                        return Err("Previous Project preparation has not settled".into());
                    }
                }
                if state.project_data.lock().map_err(|_| "Project data lock poisoned")?.contains_key(&id) {
                    if retry && current.status == "blocked"
                        && current.project_source_path.as_deref() == Some(source_path.as_str())
                        && current.project_management_path.as_deref() == Some(management_path.as_str()) {
                        let lifecycle = current.project_lifecycle.clone().ok_or("Project lifecycle is unavailable")?;
                        if !project_data::owns_activation(&state, &id, &lifecycle)? {
                            return Err("Project cleanup belongs to a different activation".into());
                        }
                        let primary = Some(match current.error.clone() { Some(CommandError::Failure(error)) => error, _ => PROJECT_SCOPE.message("Project activation cleanup remains incomplete") });
                        let preserved_primary = primary.clone();
                        current.status = "preparing";
                        current.finished_at_ms = None;
                        current.revision += 1;
                        owner.active.fetch_add(1, Ordering::AcqRel);
                        drop(projects);
                        if let Err(error) = Self::launch_project(app.clone(), project.clone(), id.clone(), lifecycle, ProjectLaunchMode::Preparation { cleanup_primary: primary }) {
                            owner.active.fetch_sub(1, Ordering::AcqRel);
                            let failure = Self::handling(preserved_primary, PROJECT_SCOPE.capture(error));
                            owner.publish_project(&app, &id, |snapshot| snapshot.finish(Some(failure.clone())));
                            return Err(failure.into());
                        }
                        return Ok(ProjectStartAction::Preparation);
                    }
                    return Err("Project data is still active at its previous path; close it before rebinding".into());
                }
            }
            if state.project_data.lock().map_err(|_| "Project data lock poisoned")?.contains_key(&id) {
                return Err("Project data remains owned without a reusable preparation".into());
            }
            let mut snapshot = new_project_snapshot(&projects, &id);
            snapshot.project_source_path = Some(source_path.clone());
            snapshot.project_management_path = Some(management_path.clone());
            let lifecycle = snapshot.project_lifecycle.clone().ok_or("Project lifecycle is unavailable")?;
            projects.insert(id.clone(), snapshot);
            owner.active.fetch_add(1, Ordering::AcqRel);
            drop(projects);
            if let Err(error) = Self::launch_project(app.clone(), project.clone(), id.clone(), lifecycle, ProjectLaunchMode::Preparation { cleanup_primary: None }) {
                owner.active.fetch_sub(1, Ordering::AcqRel);
                let failure = PROJECT_SCOPE.capture(error);
                owner.publish_project(&app, &id, |snapshot| snapshot.finish(Some(failure.clone())));
                return Err(failure.into());
            }
            Ok(ProjectStartAction::Preparation)
        })?;
        let snapshot = owner
            .project(&id)
            .map_err(sdable_core::error::ErrorInput::message)?
            .ok_or("project preparation disappeared")?;
        if launch == ProjectStartAction::None {
            return Ok(snapshot);
        }
        let _ = app.emit(EVENT, snapshot.clone());
        Ok(snapshot)
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
    )]
    fn launch_project(
        app: tauri::AppHandle,
        project: Project,
        id: ProjectId,
        lifecycle: Arc<crate::control_plane::project_handle::ProjectLifecycle>,
        mode: ProjectLaunchMode,
    ) -> Result<(), ErrorInput> {
        let receiver = supervisor(&app)?;
        let request_id = app
            .state::<StartupPreparation>()
            .project(&id)
            .map_err(ErrorInput::message)?
            .ok_or("Project preparation disappeared")?
            .request_id;
        let work_app = app.clone();
        let settle_app = app.clone();
        let work_id = id.clone();
        let work_request = request_id.clone();
        let work_lifecycle = Arc::clone(&lifecycle);
        let recovery_only = matches!(&mode, ProjectLaunchMode::Recovery);
        receiver.submit("projectPreparation", TaskLifetime::Work, async move {
            let app = work_app;
            let id = work_id;
            let result = tauri::async_runtime::spawn_blocking(move || {
            let owner = app.state::<StartupPreparation>();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<ProjectLaunchOutcome, AppError> {
                let cleanup_primary = match mode {
                    ProjectLaunchMode::Recovery => {
                        let current = owner
                            .project(&id)
                            .map_err(|error| PROJECT_RECOVERY_SCOPE.message(error))?
                            .ok_or_else(|| {
                                PROJECT_RECOVERY_SCOPE
                                    .message("Project preparation disappeared")
                            })?;
                        if current.request_id != work_request
                            || !current.post_activation_recovery_inflight
                            || !current
                                .project_lifecycle
                                .as_ref()
                                .is_some_and(|current| Arc::ptr_eq(current, &work_lifecycle))
                        {
                            return Err(PROJECT_RECOVERY_SCOPE.message(
                                "Project post-activation recovery retry is no longer current",
                            ));
                        }
                        let state = app.state::<RegistryState>();
                        let outcome = project_data::run_post_activation_recovery(
                            &state,
                            &id,
                            &work_lifecycle,
                        );
                        return Ok(ProjectLaunchOutcome::Recovery(outcome));
                    }
                    ProjectLaunchMode::Preparation { cleanup_primary } => cleanup_primary,
                };
                if let Some(mut primary) = cleanup_primary {
                    let state = app.state::<RegistryState>();
                    if let Err(cleanup) = project_data::close_after_startup_failure(&state, &id) {
                        primary.handling_failed(cleanup);
                        return Err(primary);
                    }
                    owner.publish_project(&app, &id, |snapshot| {
                        snapshot.error = None;
                        snapshot.lifecycle("Preparing");
                    });
                }
                app.state::<RegistryState>()
                    .git
                    .maintenance_session()
                    .discover_project(&project)
                    .map_err(|error| PROJECT_SCOPE.capture(error))?;
                let prepared = project_data::open_with_phase(&project, &mut |phase| {
                    if owner.exit_requested.load(Ordering::Acquire) {
                        return Err(PROJECT_SCOPE.message("preparation paused for application exit"));
                    }
                    owner.publish_project(&app, &id, |snapshot| snapshot.advance(phase_name(phase)));
                    Ok(())
                }, &mut |object| {
                    if owner.exit_requested.load(Ordering::Acquire) {
                        return Err(PROJECT_SCOPE.message("preparation paused for application exit"));
                    }
                    owner.publish_project(&app, &id, |snapshot| {
                        if let Some(phase) = &object.phase {
                            snapshot.advance(phase.clone());
                        }
                        snapshot.set_object(object);
                    });
                    Ok(())
                });
                prepared.and_then(|opened| {
                    if !owner.begin_project_activation(&app, &id, &work_request, &work_lifecycle).map_err(|error| PROJECT_SCOPE.capture(error))? {
                        return Ok(ProjectLaunchOutcome::Preparation(None));
                    }
                    let state = app.state::<RegistryState>();
                    project_data::activate_after_preparation(
                        &state,
                        &project,
                        &work_lifecycle,
                        opened,
                    )
                    .map_err(|error| PROJECT_SCOPE.capture(error))
                    .map(|recovery| ProjectLaunchOutcome::Preparation(Some(recovery)))
                })
            }))
            .unwrap_or_else(|payload| Err(panic_error(payload)));
                result
            }).await.map_err(|error| crate::response::unwind::tauri_join_failure("projectPreparationWorker", error))
                .and_then(std::convert::identity);
            TaskOutcome::from_scoped_result(result)
        }, move |outcome| async move {
            let app = settle_app;
            let owner = app.state::<StartupPreparation>();
            let _active = ActivePreparation(&owner.active);
            let result = outcome.and_then(std::convert::identity);
            if recovery_only {
                let recovery = match result {
                    Ok(ProjectLaunchOutcome::Recovery(outcome)) => outcome,
                    Ok(ProjectLaunchOutcome::Preparation(_)) => {
                        return owner.abandon_post_activation_recovery_retry(
                            &app,
                            &id,
                            &request_id,
                            &lifecycle,
                            PROJECT_RECOVERY_SCOPE.message(
                                "Recovery-only Project worker returned preparation outcome",
                            ),
                        );
                    }
                    Err(error) => {
                        return owner.abandon_post_activation_recovery_retry(
                            &app,
                            &id,
                            &request_id,
                            &lifecycle,
                            error,
                        );
                    }
                };
                return owner
                    .settle_post_activation_recovery(
                        &app,
                        &id,
                        &request_id,
                        &lifecycle,
                        recovery,
                    );
            }
            let recovery = match result {
                Ok(ProjectLaunchOutcome::Preparation(recovery)) => recovery,
                Ok(ProjectLaunchOutcome::Recovery(_)) => {
                    return Err(PROJECT_SCOPE
                        .message("Preparation worker returned recovery-only outcome"));
                }
                Err(mut failure) => {
                    if failure.code
                        == sdable_core::error::ErrorScope::named("startupPanicked")
                            .descriptor()
                            .code
                        && !owner
                            .project_close_requested(&id, &request_id, &lifecycle)
                            .map_err(|error| PROJECT_SCOPE.capture(error))?
                    {
                        let state = app.state::<RegistryState>();
                        match project_data::owns_activation(&state, &id, &lifecycle) {
                            Ok(true) => {
                                if let Err(cleanup) =
                                    project_data::close_after_startup_failure(&state, &id)
                                {
                                    failure.handling_failed(cleanup);
                                }
                            }
                            Ok(false) => {}
                            Err(cleanup) => {
                                failure.handling_failed(PROJECT_SCOPE.capture(cleanup))
                            }
                        }
                    }
                    crate::runtime_log::host_diagnostics::record(&mut failure);
                    let settled = owner.settle_project(&app, &id, Some(failure));
                    owner
                        .close_preparation_settled(&id, &request_id, &lifecycle)
                        .map_err(|error| PROJECT_SCOPE.capture(error))?;
                    return settled;
                }
            };
            let Some(recovery) = recovery else {
                owner
                    .close_preparation_settled(&id, &request_id, &lifecycle)
                    .map_err(|error| PROJECT_SCOPE.capture(error))?;
                return Ok(());
            };
            if !owner
                .retain_project_activation(&id, &request_id, &lifecycle, recovery)
                .map_err(|error| PROJECT_SCOPE.capture(error))?
            {
                owner
                    .close_preparation_settled(&id, &request_id, &lifecycle)
                    .map_err(|error| PROJECT_SCOPE.capture(error))?;
                return Ok(());
            }
            let mut failure = None;
            if let Err(error) =
                Self::publish_completed_project(&app, &id, &request_id, &lifecycle)
            {
                let mut primary = PROJECT_SCOPE.capture(error);
                let state = app.state::<RegistryState>();
                if let Err(cleanup) = project_data::close_after_startup_failure(&state, &id) {
                    primary.handling_failed(cleanup);
                }
                crate::runtime_log::host_diagnostics::record(&mut primary);
                failure = Some(primary);
            }
            let settled = owner.settle_project(&app, &id, failure);
            owner
                .close_preparation_settled(&id, &request_id, &lifecycle)
                .map_err(|error| PROJECT_SCOPE.capture(error))?;
            settled
        }).map_err(ErrorInput::from)
    }
}

#[cfg(test)]
mod tests;

pub(super) fn new_project_snapshot(
    projects: &BTreeMap<ProjectId, PreparationSnapshot>,
    id: &ProjectId,
) -> PreparationSnapshot {
    let revision = projects
        .get(id)
        .map_or(0, |current| current.revision.saturating_add(1));
    PreparationSnapshot::new(
        format!("project:{}", id.as_str()),
        Some(id.clone()),
        revision,
    )
}

fn reuse_prepared_project(current: &PreparationSnapshot, project: &Project, retry: bool) -> bool {
    current.project_source_path.as_deref() == Some(project.source_path.to_string_lossy().as_ref())
        && current.project_management_path.as_deref()
            == Some(project.management_path.to_string_lossy().as_ref())
        && current.status != "removed"
        && current.status != "closed"
        && (current.status != "ready"
            || current
                .project_lifecycle
                .as_ref()
                .is_some_and(|lifecycle| lifecycle.is_active()))
        && (!retry || current.status != "blocked")
}

fn completed_removal_snapshot(
    removals: &Mutex<sdable_core::project_storage::ProjectRemovalStore>,
    id: &ProjectId,
    current: &PreparationSnapshot,
) -> Result<bool, ErrorInput> {
    Ok(removals
        .lock()
        .map_err(|_| "Project removal lock poisoned")?
        .receipt(id, &current.request_id)
        .map_err(ErrorInput::from)?
        .is_some_and(|receipt| {
            receipt.phase == sdable_core::project_storage::RemovalPhase::Completed
        }))
}
