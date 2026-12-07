use crate::control_plane::project_handle::ProjectHandle;
use crate::response::AppError;
use crate::*;
use sdable_core::error::{ErrorInput, ErrorScope};
use sdable_core::managed_storage::WriterLease;
use sdable_core::project_storage::{
    PreparedProjectData, ProjectDataPaths, ProjectStorageError, project_lease_path,
};
use std::collections::BTreeMap;
use std::collections::BTreeSet;

const PREPARATION_SCOPE: ErrorScope = ErrorScope::named("projectPreparation");

mod post_activation_recovery;
mod upgrade;
#[cfg(test)]
pub(crate) use upgrade::copy_tests::open_source_copy;
pub(crate) use post_activation_recovery::{
    PostActivationRecoveryOutcome, run as run_post_activation_recovery,
};

pub(crate) struct ProjectJournals(
    Mutex<BTreeMap<ProjectId, ProjectHandle<sdable_core::action::ActionJournal>>>,
);
pub(crate) struct ActiveProjectData {
    pub(crate) paths: ProjectDataPaths,
    _lease: Arc<WriterLease>,
    lifecycle: Arc<crate::control_plane::project_handle::ProjectLifecycle>,
}
#[cfg(test)]
pub(crate) fn test_active_owner(
    project: &Project,
    lifecycle: Arc<crate::control_plane::project_handle::ProjectLifecycle>,
) -> ActiveProjectData {
    ActiveProjectData {
        paths: ProjectDataPaths::for_project(project).unwrap(),
        _lease: Arc::new(WriterLease::try_acquire(&project_lease_path(project).unwrap()).unwrap()),
        lifecycle,
    }
}
impl ActiveProjectData {
    pub(crate) fn is_active(&self) -> bool {
        self.lifecycle.is_active()
    }
    pub(crate) fn removal_recovery(
        &self,
    ) -> Option<Arc<crate::control_plane::project_handle::ProjectLifecycle>> {
        matches!(
            self.lifecycle.phase(),
            "Activating" | "Quiescing" | "Closing"
        )
        .then(|| Arc::clone(&self.lifecycle))
    }
}
impl ProjectJournals {
    pub(crate) fn new() -> Self {
        Self(Mutex::new(BTreeMap::new()))
    }
    #[cfg(test)]
    pub(crate) fn register(&self, project: &ProjectId, path: PathBuf) -> Result<(), ErrorInput> {
        self.register_with_lifecycle(
            project,
            path,
            crate::control_plane::project_handle::ProjectLifecycle::active_for_test(),
        )
    }
    pub(crate) fn register_with_lifecycle(
        &self,
        project: &ProjectId,
        path: PathBuf,
        lifecycle: Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Result<(), ErrorInput> {
        let mut journals = self.0.lock().map_err(|_| "Action journal lock poisoned")?;
        if journals.contains_key(project) {
            return Err("Project journal is already activated".into());
        }
        let journal = sdable_core::action::ActionJournal::new(path);
        let handle = ProjectHandle::with_lifecycle(project, journal, lifecycle);
        journals.insert(project.clone(), handle);
        Ok(())
    }
    fn handle(
        &self,
        project: &ProjectId,
    ) -> Result<ProjectHandle<sdable_core::action::ActionJournal>, ErrorInput> {
        self.0
            .lock()
            .map_err(|_| "Action journal lock poisoned")?
            .get(project)
            .cloned()
            .ok_or("Project journal is not activated".into())
    }
    pub(crate) fn remove(&self, project: &ProjectId) -> Result<(), ErrorInput> {
        let handle = self
            .0
            .lock()
            .map_err(|_| "Action journal lock poisoned")?
            .get(project)
            .cloned();
        if let Some(handle) = handle {
            handle.close();
            let mut journals = self.0.lock().map_err(|_| "Action journal lock poisoned")?;
            if journals
                .get(project)
                .is_some_and(|current| current.same(&handle))
            {
                journals.remove(project);
            }
        }
        Ok(())
    }
    pub(crate) fn append(
        &self,
        execution: &sdable_core::action::ActionExecution,
    ) -> Result<(), ErrorInput> {
        if execution.status == sdable_core::action::ActionStatus::Active {
            return Ok(());
        }
        Ok(self
            .handle(&execution.project_id)?
            .lock()?
            .append(execution)?)
    }
    pub(crate) fn append_recovery(
        &self,
        execution: &sdable_core::action::ActionExecution,
        lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Result<(), ErrorInput> {
        if execution.status == sdable_core::action::ActionStatus::Active {
            return Ok(());
        }
        Ok(self
            .handle(&execution.project_id)?
            .lock_recovery(lifecycle)?
            .append(execution)?)
    }
    pub(crate) fn append_continuation(
        &self,
        project: &ProjectId,
        execution: &sdable_core::action::ActionExecution,
        permit: &crate::control_plane::project_handle::ProjectContinuation,
    ) -> Result<(), ErrorInput> {
        if &execution.project_id != project {
            return Err("Action execution belongs to another Project".into());
        }
        if execution.status == sdable_core::action::ActionStatus::Active {
            return Ok(());
        }
        Ok(self
            .handle(project)?
            .lock_continuation(permit)?
            .append(execution)?)
    }
    pub(crate) fn prune_change(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
        sessions: &BTreeSet<sdable_core::session::SessionId>,
    ) -> Result<(), ErrorInput> {
        Ok(self
            .handle(project)?
            .lock()?
            .prune_change(change, sessions)?)
    }
}
fn failed(error: impl std::error::Error + Send + Sync + 'static) -> ProjectStorageError {
    ProjectStorageError::Callback(PREPARATION_SCOPE.source(error))
}

pub(crate) struct OpenedProject {
    paths: ProjectDataPaths,
}

#[cfg(test)]
impl OpenedProject {
    fn paths(&self) -> &ProjectDataPaths {
        &self.paths
    }
}

pub(crate) fn open(project: &sdable_core::Project) -> Result<OpenedProject, AppError> {
    open_with_phase(project, &mut |_| Ok(()), &mut |_| Ok(()))
}

pub(crate) fn open_with_phase(
    project: &sdable_core::Project,
    on_phase: &mut dyn FnMut(
        sdable_core::storage_compatibility::PreparationPhase,
    ) -> Result<(), AppError>,
    on_update: &mut dyn FnMut(
        crate::storage_upgrade::StorageUpgradeObjectSnapshot,
    ) -> Result<(), AppError>,
) -> Result<OpenedProject, AppError> {
    let paths = ProjectDataPaths::for_project(project).map_err(|e| PREPARATION_SCOPE.source(e))?;
    upgrade::prepare(project, &paths, on_phase, on_update)?;
    paths
        .validate_active()
        .map_err(|e| PREPARATION_SCOPE.source(e))?;
    Ok(OpenedProject { paths })
}

pub(crate) fn prepare_new(project: &sdable_core::Project) -> Result<(), AppError> {
    let _project_owner = WriterLease::try_acquire(
        &project_lease_path(project).map_err(|e| PREPARATION_SCOPE.source(e))?,
    )
    .map_err(|e| PREPARATION_SCOPE.source(e))?;
    let publication = format!("new:{}", project.id.as_str());
    let prepared = PreparedProjectData::create_or_resume(project, &publication)
        .map_err(|error| PREPARATION_SCOPE.source(error))?;
    if prepared
        .is_published()
        .map_err(|error| PREPARATION_SCOPE.source(error))?
    {
        return Ok(());
    }
    let paths = prepared
        .prepare_new_paths()
        .map_err(|e| PREPARATION_SCOPE.source(e))?;
    if paths
        .database
        .try_exists()
        .map_err(|error| PREPARATION_SCOPE.source(error))?
    {
        sdable_core::project_storage::ProjectDatabase::verify_empty_new_project(
            &paths.database,
            &project.id,
        )
        .map_err(|error| PREPARATION_SCOPE.source(error))?;
    } else {
        sdable_core::project_storage::ProjectDatabase::create(&paths.database, &project.id)
            .map_err(|error| PREPARATION_SCOPE.source(error))?;
    }
    prepared
        .seal_and_publish(|paths| {
            drop(
                sdable_core::project_storage::ProjectDatabase::open(&paths.database, &project.id)
                    .map_err(failed)?,
            );
            sdable_core::authority_storage::AuthorityRepository::open_project(
                &paths.database,
                &project.id,
            )
            .map_err(failed)?;
            crate::agent_runtime::SessionController::verify_project_snapshot(
                &paths.database,
                &project.id,
            )
            .map_err(failed)?;
            Ok(())
        })
        .map_err(|e| PREPARATION_SCOPE.source(e))?;
    Ok(())
}
#[cfg(feature = "definition-command-test-support")]
pub(crate) fn activate(
    state: &RegistryState,
    project: &sdable_core::Project,
) -> Result<(), AppError> {
    if state
        .project_removals
        .lock()
        .map_err(|_| PREPARATION_SCOPE.message("Project removal lock poisoned"))?
        .pending(&project.id)
        .map_err(|e| PREPARATION_SCOPE.source(e))?
        .is_some()
    {
        return Err(PREPARATION_SCOPE.message(
            "Project removal is pending; resume the original removal before opening its data",
        ));
    }
    let opened = open(project)?;
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::preparing();
    lifecycle.set("Activating");
    activate_candidate(state, project, &lifecycle, opened)?;
    lifecycle.set("Active");
    Ok(())
}
fn activate_candidate(
    state: &RegistryState,
    project: &sdable_core::Project,
    lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    opened: OpenedProject,
) -> Result<(), AppError> {
    activate_verified(state, project, lifecycle, opened)
}
pub(crate) fn activate_after_preparation(
    state: &RegistryState,
    project: &sdable_core::Project,
    lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    opened: OpenedProject,
) -> Result<PostActivationRecoveryOutcome, AppError> {
    if state
        .project_removals
        .lock()
        .map_err(|_| PREPARATION_SCOPE.message("Project removal lock poisoned"))?
        .pending(&project.id)
        .map_err(|e| PREPARATION_SCOPE.source(e))?
        .is_some()
    {
        return Err(PREPARATION_SCOPE.message("Project removal is pending"));
    }
    activate_candidate(state, project, lifecycle, opened)?;
    Ok(run_post_activation_recovery(state, &project.id, lifecycle))
}
pub(crate) fn activate_for_removal(
    state: &RegistryState,
    project: &sdable_core::Project,
) -> Result<(), AppError> {
    if !state
        .execution_registry
        .lock()
        .map_err(|_| PREPARATION_SCOPE.message("execution registry lock poisoned"))?
        .is_removing(&project.id)
    {
        return Err(PREPARATION_SCOPE.message("Project removal admission fence is absent"));
    }
    let receipt = state
        .project_removals
        .lock()
        .map_err(|_| PREPARATION_SCOPE.message("Project removal lock poisoned"))?
        .pending(&project.id)
        .map_err(|e| PREPARATION_SCOPE.source(e))?
        .ok_or_else(|| PREPARATION_SCOPE.message("Project removal receipt is absent"))?;
    if !matches!(
        receipt.phase,
        sdable_core::project_storage::RemovalPhase::Requested
            | sdable_core::project_storage::RemovalPhase::Quiesced
    ) {
        return Err(
            PREPARATION_SCOPE.message("Project removal has passed the storage close boundary")
        );
    }
    let git = state.git.maintenance_session();
    git.discover_project(project)
        .map_err(|error| PREPARATION_SCOPE.capture(error))?;
    let opened = open(project)?;
    let lifecycle = crate::startup_preparation::StartupPreparation::removal_activation_lifecycle(
        &state.app_handle,
        &project.id,
        &receipt.request_id,
    )
    .map_err(|error| PREPARATION_SCOPE.capture(error))?;
    activate_verified(state, project, &lifecycle, opened)?;
    if let Err(error) = state
        .change
        .behavior
        .recover_transfers_for_activation(&project.id, &lifecycle)
    {
        let mut primary = PREPARATION_SCOPE.capture(error);
        if let Err(cleanup) = close_after_startup_failure(state, &project.id) {
            primary.handling_failed(cleanup);
        }
        return Err(primary);
    }
    Ok(())
}
fn activate_verified(
    state: &RegistryState,
    project: &sdable_core::Project,
    lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    opened: OpenedProject,
) -> Result<(), AppError> {
    let lease = WriterLease::try_acquire(
        &project_lease_path(project).map_err(|e| PREPARATION_SCOPE.source(e))?,
    )
    .map_err(|e| PREPARATION_SCOPE.source(e))?;
    let lease = Arc::new(lease);
    if state
        .project_data
        .lock()
        .map_err(|_| PREPARATION_SCOPE.message("Project data lock poisoned"))?
        .contains_key(&project.id)
    {
        return Err(PREPARATION_SCOPE.message("Project data is already activated"));
    }
    let OpenedProject { paths } = opened;
    state
        .project_data
        .lock()
        .map_err(|_| PREPARATION_SCOPE.message("Project data lock poisoned"))?
        .insert(
            project.id.clone(),
            ActiveProjectData {
                paths: paths.clone(),
                _lease: Arc::clone(&lease),
                lifecycle: Arc::clone(lifecycle),
            },
        );
    let result = (|| -> Result<(), AppError> {
        sdable_core::project_storage::activate_project_storage(&paths.database)
            .map_err(|e| PREPARATION_SCOPE.source(e))?;
        let material_recovery = crate::commands::recover_project_materials(
            &state.git.maintenance_session(),
            &project.source_path,
            &project.id,
            &paths.database,
        )
        .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        for error in material_recovery {
            let _ = crate::control_plane::task_supervisor::report_component(
                &state.app_handle,
                "definitionMaterialRecovery",
                PREPARATION_SCOPE.capture(error),
            );
        }
        let mut authority = sdable_core::authority_storage::AuthorityRepository::open_project(
            &paths.database,
            &project.id,
        )
        .map_err(|e| PREPARATION_SCOPE.source(e))?;
        if let Err(error) = authority.orchestration().prepare_after_restart(&project.id) {
            crate::commands::orchestration::retain_failure(
                state,
                &project.id,
                ErrorInput::from(error),
            );
        }
        authority
            .recover_after_restart()
            .map_err(|e| PREPARATION_SCOPE.capture(e))?;
        let closing_accepts = authority
            .closing_accept_changes(&project.id)
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        let pending_cleanups = authority
            .pending_change_cleanups(&project.id)
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        let approved_definitions = authority
            .approved_definition_projections(&project.id)
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        {
            let mut execution = state
                .execution_registry
                .lock()
                .map_err(|_| PREPARATION_SCOPE.message("Execution registry lock poisoned"))?;
            execution
                .closing_accepts
                .retain(|(id, _)| id != &project.id);
            execution.closing_accepts.extend(
                closing_accepts
                    .into_iter()
                    .map(|id| (project.id.clone(), id)),
            );
            execution
                .cleaning_changes
                .retain(|(id, _)| id != &project.id);
            execution.cleaning_changes.extend(
                pending_cleanups
                    .into_iter()
                    .map(|id| (project.id.clone(), id)),
            );
            execution
                .approved_definitions
                .retain(|(id, _)| id != &project.id);
            execution.approved_definitions.extend(
                approved_definitions
                    .into_iter()
                    .map(|id| (project.id.clone(), id)),
            );
        }
        state
            .change
            .register_with_lifecycle(
                project.id.clone(),
                authority,
                paths.resources.clone(),
                Arc::clone(lifecycle),
            )
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        state
            .sessions
            .register_project_with_lifecycle(project, &lease, Arc::clone(lifecycle))
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        state
            .git
            .discover_project(project)
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        state
            .runtime
            .register_with_lifecycle(&project.id, paths.database.clone(), Arc::clone(lifecycle))
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        let runtime = state
            .runtime
            .recovery_snapshot(&project.id, lifecycle)
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        state
            .runtime
            .restore_workspace_preparations(&project.id, &runtime)
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        crate::attempt_runtime_removal::prepare_project(&paths.resources.join("runtime"), &project.id)?;
        crate::preview_capture_files::recover_before_activation(
            &paths.resources.join("runtime"),
            &runtime,
            &project.id,
        )
        .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        state
            .guide
            .register_with_lifecycle(&project.id, paths.database.clone(), Arc::clone(lifecycle))
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        state
            .change
            .behavior
            .register_with_lifecycle(
                &project.id,
                paths.database.clone(),
                paths.principles.with_extension("transfer.json"),
                Arc::clone(lifecycle),
            )
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        state
            .action_journal
            .register_with_lifecycle(
                &project.id,
                paths.action_journal.join("actions.jsonl"),
                Arc::clone(lifecycle),
            )
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        state
            .runtime
            .recovery_update(&project.id, lifecycle, |runtime| {
                runtime.reconcile_interrupted_operations();
                Ok(())
            })
            .map_err(|error| PREPARATION_SCOPE.capture(error))?;
        Ok(())
    })();
    match result {
        Ok(()) => Ok(()),
        Err(mut error) => {
            if lifecycle.phase() != "Quiescing"
                && let Err(close_error) = close_after_startup_failure(state, &project.id)
            {
                error.handling_failed(PREPARATION_SCOPE.capture(close_error));
            }
            Err(error)
        }
    }
}

pub(crate) fn admit_activated(
    state: &RegistryState,
    project: &ProjectId,
    lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
) -> Result<(), ErrorInput> {
    let projects = state
        .project_data
        .lock()
        .map_err(|_| "Project data lock poisoned")?;
    let active = projects
        .get(project)
        .ok_or("Project owner disappeared during activation")?;
    if !Arc::ptr_eq(&active.lifecycle, lifecycle) || lifecycle.phase() != "Activating" {
        return Err("Project activation identity changed before admission".into());
    }
    Ok(())
}
pub(crate) fn owns_activation(
    state: &RegistryState,
    project: &ProjectId,
    lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
) -> Result<bool, ErrorInput> {
    Ok(state
        .project_data
        .lock()
        .map_err(|_| "Project data lock poisoned")?
        .get(project)
        .is_some_and(|active| Arc::ptr_eq(&active.lifecycle, lifecycle)))
}
#[cfg(feature = "definition-command-test-support")]
pub(crate) fn retire_fixture_data(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<Option<ActiveProjectData>, AppError> {
    close_owned(state, project, None)
}

pub(crate) fn retire_for_project_close(
    state: &RegistryState,
    project: &ProjectId,
    lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
) -> Result<Option<ActiveProjectData>, AppError> {
    close_owned(state, project, Some(lifecycle))
}

fn close_owned(
    state: &RegistryState,
    project: &ProjectId,
    expected: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
) -> Result<Option<ActiveProjectData>, AppError> {
    if let Err(error) = state.change.authority.write_owned(project, |repo| {
        repo.orchestration()
            .pause_orchestration(project, "projectClosed")
            .map_err(ErrorInput::from)
    }) {
        crate::commands::orchestration::retain_failure(state, project, error);
    }
    close_storage(&state.project_data, project, expected)?;
    state.git.forget_all_display();
    settle_close_failures([
        state
            .change
            .remove(project)
            .map_err(|error| PREPARATION_SCOPE.capture(error)),
        match expected {
            Some(lifecycle) => state
                .sessions
                .retire_stopped_project_store(project, lifecycle),
            None => state.sessions.remove(project),
        }
        .map_err(|error| PREPARATION_SCOPE.capture(error)),
        state
            .runtime
            .remove(project)
            .map_err(|error| PREPARATION_SCOPE.capture(error)),
        state
            .guide
            .remove(project)
            .map_err(|error| PREPARATION_SCOPE.capture(error)),
        state
            .change
            .behavior
            .remove(project)
            .map_err(|error| PREPARATION_SCOPE.capture(error)),
        state
            .action_journal
            .remove(project)
            .map_err(|error| PREPARATION_SCOPE.capture(error)),
    ])?;
    let active = state
        .project_data
        .lock()
        .map_err(|_| PREPARATION_SCOPE.message("Project data lock poisoned"))?
        .remove(project);
    crate::commands::orchestration::project_closed(state, project);
    Ok(active)
}

fn close_storage(
    projects: &Mutex<BTreeMap<ProjectId, ActiveProjectData>>,
    project: &ProjectId,
    expected: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
) -> Result<(), AppError> {
    let path = {
        let mut projects = projects
            .lock()
            .map_err(|_| PREPARATION_SCOPE.message("Project data lock poisoned"))?;
        fence_closing_owner(&mut projects, project, expected)?;
        projects
            .get(project)
            .map(|active| active.paths.database.clone())
    };
    if let Some(path) = path {
        sdable_core::project_storage::close_project_storage(&path)
            .map_err(|error| PREPARATION_SCOPE.source(error))?;
    }
    Ok(())
}

fn fence_closing_owner(
    projects: &mut BTreeMap<ProjectId, ActiveProjectData>,
    project: &ProjectId,
    expected: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
) -> Result<(), AppError> {
    let active = projects.get_mut(project);
    if let Some(expected) = expected
        && !active
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(&active.lifecycle, expected))
    {
        return Err(PREPARATION_SCOPE.message("Project activation identity changed before close"));
    }
    if let Some(active) = active {
        active.lifecycle.set("Closing");
    }
    Ok(())
}
pub(crate) fn close_after_startup_failure(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<(), AppError> {
    let storage_closed = close_storage(&state.project_data, project, None);
    let settled = settle_close_failures([
        storage_closed,
        state
            .action_journal
            .remove(project)
            .map_err(|error| PREPARATION_SCOPE.capture(error)),
        state
            .change
            .behavior
            .close_after_startup_failure(project)
            .map_err(|error| PREPARATION_SCOPE.capture(error)),
        state
            .guide
            .remove(project)
            .map_err(|error| PREPARATION_SCOPE.capture(error)),
        state
            .runtime
            .remove(project)
            .map_err(|error| PREPARATION_SCOPE.capture(error)),
        state
            .sessions
            .remove(project)
            .map_err(|error| PREPARATION_SCOPE.capture(error)),
        state
            .change
            .remove(project)
            .map_err(|error| PREPARATION_SCOPE.capture(error)),
    ]);
    if settled.is_ok() {
        let retired = state
            .project_data
            .lock()
            .map_err(|_| PREPARATION_SCOPE.message("Project data lock poisoned"))?
            .remove(project);
        if let Some(retired) = retired {
            let lifecycle = Arc::clone(&retired.lifecycle);
            drop(retired);
            lifecycle.set("Inactive");
        }
        Ok(())
    } else {
        settled
    }
}

fn settle_close_failures<const N: usize>(
    results: [Result<(), AppError>; N],
) -> Result<(), AppError> {
    let mut primary: Option<AppError> = None;
    for result in results {
        if let Err(error) = result {
            if let Some(first) = primary.as_mut() {
                first.handling_failed(error);
            } else {
                primary = Some(error);
            }
        }
    }
    primary.map_or(Ok(()), Err)
}
impl RegistryState {
    pub(crate) fn project_preview_runtime_for_recovery(
        &self,
        project: &ProjectId,
        lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Result<PathBuf, ErrorInput> {
        self.project_data
            .lock()
            .map_err(|_| ErrorInput::from(PREPARATION_SCOPE.message("Project data lock poisoned")))?
            .get(project)
            .filter(|active| {
                Arc::ptr_eq(&active.lifecycle, lifecycle)
                    && matches!(
                        lifecycle.phase(),
                        "Activating" | "Active" | "Quiescing" | "Closing"
                    )
            })
            .map(|active| active.paths.resources.join("runtime"))
            .ok_or_else(|| {
                ErrorInput::from(
                    PREPARATION_SCOPE
                        .message("Project recovery capability does not own this activation"),
                )
            })
    }
    pub(crate) fn project_preview_runtime(&self, project: &ProjectId) -> Result<PathBuf, String> {
        self.project_data
            .lock()
            .map_err(|_| "Project data lock poisoned")?
            .get(project)
            .filter(|active| active.is_active())
            .map(|active| active.paths.resources.join("runtime"))
            .ok_or_else(|| "Project data is not activated".into())
    }
    pub(crate) fn project_preview_providers(
        &self,
        project: &ProjectId,
    ) -> Result<preview_provider::PreviewProviderRegistry, String> {
        Ok(self
            .preview_providers
            .with_runtime_root(self.project_preview_runtime(project)?))
    }
}

#[cfg(test)]
mod tests;
