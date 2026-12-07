use super::*;
use crate::response::AppError;
use sdable_core::project_storage::{ProjectRemovalStore, RemovalPhase, RemovalReceipt};
use std::future::Future;

pub(crate) async fn resume(
    app: &tauri::AppHandle,
    project: Option<&Project>,
    receipt: &RemovalReceipt,
) -> Result<(), AppError> {
    let state = app.state::<RegistryState>();
    let _guard = begin_project_execution_stop(&state, &receipt.project_id)
        .map_err(|error| REMOVAL_SCOPE.capture(error))?;
    resume_under_fence(app, &state, project, receipt).await
}

pub(crate) async fn resume_under_fence(
    app: &tauri::AppHandle,
    state: &RegistryState,
    project: Option<&Project>,
    receipt: &RemovalReceipt,
) -> Result<(), AppError> {
    state
        .execution_registry
        .lock()
        .map_err(|_| REMOVAL_SCOPE.message("execution registry lock poisoned"))?
        .mark_removing(&receipt.project_id);
    advance_existing(
        &state.git,
        &state.registry,
        &state.project_removals,
        &state.management_root,
        project,
        receipt,
        || async {
            loop {
                let owner = app.state::<crate::startup_preparation::StartupPreparation>();
                let ready = owner
                    .handoff_pending_removal(&receipt.project_id, &receipt.request_id)
                    .map_err(|error| REMOVAL_SCOPE.capture(error))?;
                drop(owner);
                if ready {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
            if app
                .state::<crate::startup_preparation::StartupPreparation>()
                .project_close_view(&state.execution_registry, &receipt.project_id)
                .map_err(|error| REMOVAL_SCOPE.capture(error))?
                .is_some()
            {
                return Ok(());
            }
            let project = project
                .cloned()
                .ok_or_else(|| REMOVAL_SCOPE.message("Removal registry identity is absent"))?;
            let app = app.clone();
            crate::control_plane::blocking::run("Project removal preparation", move || {
                let state = app.state::<RegistryState>();
                let (active, cleanup_pending) = state
                    .project_data
                    .lock()
                    .map_err(|_| REMOVAL_SCOPE.message("Project data lock poisoned"))?
                    .get(&project.id)
                    .map_or((false, false), |data| {
                        (true, !data.is_active() && data.removal_recovery().is_none())
                    });
                if cleanup_pending {
                    crate::project_data::close_after_startup_failure(&state, &project.id)?;
                }
                if !active || cleanup_pending {
                    crate::project_data::activate_for_removal(&state, &project)?;
                }
                Ok(())
            })
            .await
            .map_err(|error| REMOVAL_SCOPE.capture(error))
        },
        || async {
            state
                .change
                .behavior
                .ensure_removable(&receipt.project_id)
                .map_err(|error| REMOVAL_SCOPE.capture(error))?;
            let observation =
                crate::startup_preparation::StartupPreparation::request_project_close(
                    app,
                    &receipt.project_id,
                    &receipt.request_id,
                    false,
                    true,
                    true,
                )
                .map_err(|error| REMOVAL_SCOPE.capture(error))?;
            let report = observation
                .wait_settled(std::time::Instant::now() + std::time::Duration::from_secs(35))
                .await;
            if let Some(failure) = report.failures.first() {
                let mut error = REMOVAL_SCOPE.capture(failure.error.clone());
                for failure in report.failures.iter().skip(1) {
                    error.handling_failed(REMOVAL_SCOPE.capture(failure.error.clone()));
                }
                if !report.pending.is_empty() {
                    error.context["pending"] = serde_json::json!(report.pending);
                }
                return Err(error);
            }
            if !report.pending.is_empty() {
                let mut error = REMOVAL_SCOPE.message("Original Project close remains in progress");
                error.context["pending"] = serde_json::json!(report.pending);
                return Err(error);
            }
            app.state::<crate::startup_preparation::StartupPreparation>()
                .removal_stop_result(&receipt.project_id, &receipt.request_id)
                .map_err(|error| REMOVAL_SCOPE.capture(error))
        },
        |phase| {
            let owner = app.state::<crate::startup_preparation::StartupPreparation>();
            let view = owner
                .project_close_view(&state.execution_registry, &receipt.project_id)
                .map_err(|error| REMOVAL_SCOPE.capture(error))?;
            if view.is_none() && phase == RemovalPhase::Quiesced {
                return Ok(None);
            }
            let (_, retired) = owner
                .take_removal_close(
                    &state.execution_registry,
                    &receipt.project_id,
                    &receipt.request_id,
                )
                .map_err(|error| REMOVAL_SCOPE.capture(error))?;
            Ok(retired)
        },
        || {
            app.state::<crate::startup_preparation::StartupPreparation>()
                .release_removal_lease(&receipt.project_id, &receipt.request_id)
                .map_err(|error| REMOVAL_SCOPE.capture(error))?;
            state
                .execution_registry
                .lock()
                .map_err(|_| REMOVAL_SCOPE.message("execution registry lock poisoned"))?
                .finish_removing(&receipt.project_id);
            Ok(())
        },
    )
    .await
}

fn read_original(
    removals: &Mutex<ProjectRemovalStore>,
    receipt: &RemovalReceipt,
) -> Result<RemovalReceipt, AppError> {
    removals
        .lock()
        .map_err(|_| REMOVAL_SCOPE.message("Project removal lock poisoned"))?
        .receipt(&receipt.project_id, &receipt.request_id)
        .map_err(|error| REMOVAL_SCOPE.source(error))?
        .ok_or_else(|| REMOVAL_SCOPE.message("Original removal request is absent"))
}

pub(crate) fn completed_and_unregistered(
    registry: &crate::config_store::ConfigurationStore<ProjectRegistry>,
    removals: &Mutex<ProjectRemovalStore>,
    id: &ProjectId,
    request_id: &str,
) -> Result<bool, AppError> {
    let registry = registry
        .lock()
        .map_err(|_| REMOVAL_SCOPE.message("Project registry lock poisoned"))?;
    if registry.projects().iter().any(|project| project.id == *id) {
        return Ok(false);
    }
    Ok(removals
        .lock()
        .map_err(|_| REMOVAL_SCOPE.message("Project removal lock poisoned"))?
        .receipt(id, request_id)
        .map_err(|error| REMOVAL_SCOPE.source(error))?
        .is_some_and(|receipt| receipt.phase == RemovalPhase::Completed))
}

fn require_quiescence(stopped: StopProjectExecutionResult) -> Result<(), AppError> {
    let mut failures = stopped.failures.into_iter();
    if let Some(first) = failures.next() {
        let mut primary = crate::response::error_from_response(&first.diagnostic)
            .unwrap_or_else(|| REMOVAL_SCOPE.message(first.error));
        if !stopped.pending.is_empty() {
            primary.context["pending"] = serde_json::json!(stopped.pending);
        }
        for failure in failures {
            primary.handling_failed(
                crate::response::error_from_response(&failure.diagnostic)
                    .unwrap_or_else(|| REMOVAL_SCOPE.message(failure.error)),
            );
        }
        return Err(primary);
    }
    if !stopped.pending.is_empty() {
        let mut error = REMOVAL_SCOPE
            .message("Project execution is still settling; retry the original removal");
        error.context["pending"] = serde_json::json!(stopped.pending);
        return Err(error);
    }
    Ok(())
}

async fn advance_existing<
    Owner,
    Prepare: Future<Output = Result<(), AppError>>,
    Stop: Future<Output = Result<StopProjectExecutionResult, AppError>>,
>(
    git: &Arc<crate::git::Git>,
    registry_owner: &crate::config_store::ConfigurationStore<ProjectRegistry>,
    removals: &Mutex<ProjectRemovalStore>,
    management_root: &Path,
    project: Option<&Project>,
    original: &RemovalReceipt,
    prepare: impl FnOnce() -> Prepare,
    stop: impl FnOnce() -> Stop,
    close: impl FnOnce(RemovalPhase) -> Result<Option<Owner>, AppError>,
    finish: impl FnOnce() -> Result<(), AppError>,
) -> Result<(), AppError> {
    let mut receipt = read_original(removals, original)?;
    if receipt.phase == RemovalPhase::Completed {
        // The original request already committed the terminal receipt. A retry
        // owns only the remaining closeout: release the handed-off lease and
        // clear the removing marker. Data deletion and unregistration stay
        // once-only.
        return finish();
    }
    let id = receipt.project_id.clone();
    let registered = registry_owner
        .lock()
        .map_err(|_| REMOVAL_SCOPE.message("Project registry lock poisoned"))?
        .projects()
        .iter()
        .find(|entry| entry.id == id)
        .cloned();
    if registered.as_ref() != project {
        return Err(
            REMOVAL_SCOPE.message("Removal registry identity changed; reload the original request")
        );
    }
    if let Some(project) = project {
        if project.id != id {
            return Err(
                REMOVAL_SCOPE.message("Removal target differs from its admitted registry identity")
            );
        }
    } else if receipt.phase != RemovalPhase::DataRemoved {
        return Err(
            REMOVAL_SCOPE.message("Removal cannot resume without its original registry identity")
        );
    }
    let closed_owner = match receipt.phase {
        RemovalPhase::Requested => {
            prepare().await?;
            require_quiescence(stop().await?)?;
            let owner = close(RemovalPhase::Requested)?;
            receipt = removals
                .lock()
                .map_err(|_| REMOVAL_SCOPE.message("Project removal lock poisoned"))?
                .confirm_quiesced(&id, &receipt.request_id)
                .map_err(|error| REMOVAL_SCOPE.source(error))?;
            owner
        }
        RemovalPhase::Quiesced => close(RemovalPhase::Quiesced)?,
        _ => None,
    };
    let _closed_owner = closed_owner;
    let _lease = if _closed_owner.is_none() && project.is_some() {
        Some(
            sdable_core::managed_storage::WriterLease::try_acquire(
                &sdable_core::project_storage::project_lease_path(project.unwrap())
                    .map_err(|error| REMOVAL_SCOPE.source(error))?,
            )
            .map_err(|error| REMOVAL_SCOPE.source(error))?,
        )
    } else {
        None
    };
    if receipt.phase != RemovalPhase::DataRemoved {
        receipt = removals
            .lock()
            .map_err(|_| REMOVAL_SCOPE.message("Project removal lock poisoned"))?
            .remove_data(&receipt.project_id, &receipt.request_id)
            .map_err(|error| REMOVAL_SCOPE.source(error))?;
    }
    if let Some(project) = project {
        git.discover_registered_project(project, Some(&receipt))
            .map_err(|error| REMOVAL_SCOPE.capture(error))?;
    }
    let mut registry = registry_owner
        .lock()
        .map_err(|_| REMOVAL_SCOPE.message("Project registry lock poisoned"))?;
    if let Some(project) = project {
        if sdable_core::inspect_project_control(&project.source_path, &project.id)
            .map_err(|error| REMOVAL_SCOPE.capture(error))?
            .is_some()
        {
            sdable_core::remove_project_management(project, management_root)
                .map_err(|error| REMOVAL_SCOPE.capture(error))?;
        }
        let mut next = registry.clone();
        next.unregister(&receipt.project_id)
            .map_err(|error| REMOVAL_SCOPE.capture(error))?;
        registry
            .commit(next)
            .map_err(|error| REMOVAL_SCOPE.capture(error))?;
    }
    removals
        .lock()
        .map_err(|_| REMOVAL_SCOPE.message("Project removal lock poisoned"))?
        .complete(&receipt.project_id, &receipt.request_id)
        .map_err(|error| REMOVAL_SCOPE.source(error))?;
    finish()
}

#[cfg(test)]
mod tests;
