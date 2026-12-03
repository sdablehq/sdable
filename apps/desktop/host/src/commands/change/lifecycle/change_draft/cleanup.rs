use super::*;

pub(crate) fn schedule_retained_workspace_cleanup(state: &RegistryState, project: &ProjectId) {
    let app = state.app_handle.clone();
    let work_app = app.clone();
    let project = project.clone();
    let scope = sdable_core::error::ErrorScope::named("delete_change");
    use crate::control_plane::task_supervisor::{TaskLifetime, report, supervisor};
    let scheduled = supervisor(&app).and_then(|owner| {
        owner.submit_reported(
            "Resume retained Change cleanup",
            TaskLifetime::Work,
            async move {
                let lookup_app = work_app.clone();
                let lookup_project = project.clone();
                let requests =
                    control_plane::blocking::run("Read retained Change cleanup", move || {
                        lookup_app
                            .state::<RegistryState>()
                            .change
                            .authority
                            .read_owned(&lookup_project, |repo| {
                                repo.retained_workspace_deletions(&lookup_project)
                            })
                    })
                    .await
                    .map_err(|error| scope.capture(error))?;
                for (change, revision) in requests {
                    match delete_change_result(
                        work_app.clone(),
                        project.as_str().into(),
                        change.as_str().into(),
                        revision,
                        false,
                    )
                    .await
                    {
                        Err(error) => report(&work_app, scope.capture(error)),
                        Ok(outcome) => {
                            if let Some(failure) = outcome.remaining_workspace_failure {
                                report(&work_app, sdable_core::error::ScopedError::from_diagnostics(
                                    sdable_core::action::ErrorCode::new(failure.code), failure.data, failure.message,
                                ));
                            }
                        }
                    }
                }
                Ok(())
            },
        )
    });
    if let Err(error) = scheduled {
        report(&app, scope.capture(error));
    }
}

pub(crate) async fn delete_change_result(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    remove: bool,
) -> Result<crate::control_plane::change::cleanup::CleanupOutcome, ErrorInput> {
    let (project_id, change_id, cleanup_guard) = {
        let state = app.state::<RegistryState>();
        let project_id = ProjectId::from(project_id);
        let change_id = sdable_core::authority::ChangeId::from(change_id);
        ensure_registered_project(&state, &project_id)?;
        let cleanup_guard = Arc::new(begin_change_cleanup_execution_stop(
            &state,
            &project_id,
            &change_id,
        )?);
        (project_id, change_id, cleanup_guard)
    };
    let operation_guard = Arc::clone(&cleanup_guard);
    run_change_execution_owned(
        "Change cleanup",
        cleanup_guard,
        delete_change_result_owned(
            app,
            project_id,
            change_id,
            expected_revision,
            remove,
            operation_guard,
        ),
    )
    .await
}

async fn delete_change_result_owned(
    app: tauri::AppHandle,
    project_id: ProjectId,
    change_id: sdable_core::authority::ChangeId,
    expected_revision: u64,
    remove: bool,
    cleanup_guard: Arc<ChangeExecutionStopGuard>,
) -> Result<crate::control_plane::change::cleanup::CleanupOutcome, ErrorInput> {
    let admission_app = app.clone();
    let admission_project = project_id.clone();
    let admission_change = change_id.clone();
    let progress = control_plane::blocking::run("Change cleanup admission", move || {
        let state = admission_app.state::<RegistryState>();
        let progress =
            state
                .change
                .update_authority(&admission_project, &admission_change, &[], &[], |next| {
                    next.begin_cleanup(
                        &admission_project,
                        &admission_change,
                        expected_revision,
                        if remove {
                            sdable_core::authority::cleanup::CleanupKind::Remove
                        } else {
                            sdable_core::authority::cleanup::CleanupKind::Delete
                        },
                    )
                    .map_err(ErrorInput::from)
                })?;
        if progress.result.is_none() {
            state
                .execution_registry
                .lock()
                .map_err(|_| "execution registry lock poisoned")?
                .cleaning_changes
                .insert((admission_project.clone(), admission_change.clone()));
            emit_change_projection_invalidation(&state, &admission_project);
            state.publish_change_summaries(
                &admission_project,
                std::slice::from_ref(&admission_change),
            );
        }
        Ok(progress)
    })
    .await?;
    if let Some(result) = progress.result.clone()
        && progress.remaining_workspace_failure().is_none()
    {
        return Ok(
            crate::control_plane::change::cleanup::CleanupOutcome::from_progress(result, &progress),
        );
    }
    let state = app.state::<RegistryState>();
    super::acceptance_execution::drain_for_deletion(&state, &project_id, &change_id).await?;
    wait_for_change_execution_starts(&state, &project_id, &change_id).await?;
    super::acceptance_execution::drain_for_deletion(&state, &project_id, &change_id).await?;
    let source_app = app.clone();
    let source_project = project_id.clone();
    let source_path = control_plane::blocking::run("Change cleanup source lookup", move || {
        let state = source_app.state::<RegistryState>();
        state
            .registry
            .lock()?
            .projects()
            .iter()
            .find(|project| project.id == source_project)
            .map(|project| project.source_path.clone())
            .ok_or_else(|| "project is not registered".into())
    })
    .await?;
    let worker_guard = Arc::clone(&cleanup_guard);
    let worker_app = app.clone();
    let worker_project = project_id.clone();
    let worker_change = change_id.clone();
    let result = control_plane::blocking::run("change_cleanup", move || {
        let _cleanup_guard = worker_guard;
        super::change_cleanup::execute(
            &worker_app.state::<RegistryState>(),
            &worker_project,
            &worker_change,
            &source_path,
            expected_revision,
            remove,
        )
    })
    .await;
    result
}
