use super::super::*;
use super::*;
use crate::control_plane::change::ProjectAuthorityRegistry;
use std::sync::Mutex;

pub(super) fn worker_in_flight(
    slots: &Mutex<BTreeMap<ProjectId, DriverSlot>>,
    project: &ProjectId,
    matches: impl FnMut(&WorkerKey) -> bool,
) -> Result<bool, ErrorInput> {
    Ok(slots
        .lock()
        .map_err(|_| "Orchestration driver lock poisoned")?
        .get(project)
        .is_some_and(|slot| slot.in_flight.iter().any(matches)))
}

pub(super) enum OperationRecovery {
    WorkerOwned,
    Settled,
    Unsettled(OrchestrationOperation),
}

pub(super) fn operation_for_recovery(
    slots: &Mutex<BTreeMap<ProjectId, DriverSlot>>,
    authority: &ProjectAuthorityRegistry,
    project: &ProjectId,
    observed: OrchestrationOperation,
) -> Result<OperationRecovery, ErrorInput> {
    let key = match observed.kind {
        OperationKind::Start => Some(WorkerKey::Start(observed.id.clone())),
        OperationKind::PrepareAccept | OperationKind::Accept => {
            Some(WorkerKey::Accept(observed.subscription_id.clone()))
        }
        _ => None,
    };
    if let Some(key) = key
        && worker_in_flight(slots, project, |running| running == &key)?
    {
        return Ok(OperationRecovery::WorkerOwned);
    }
    let current = authority.read_owned(project, |repository| {
        Ok(repository
            .orchestration_read()
            .orchestration_operation(&observed.id)?
            .ok_or("Original operation missing")?)
    })?;
    Ok(if current.state.unsettled() {
        OperationRecovery::Unsettled(current)
    } else {
        OperationRecovery::Settled
    })
}

pub(super) fn set_worker_in_flight(
    state: &RegistryState,
    project: &ProjectId,
    key: &WorkerKey,
    active: bool,
) {
    if let Ok(mut slots) = state.orchestration_drivers.lock() {
        let slot = slots.entry(project.clone()).or_default();
        if active {
            slot.in_flight.insert(key.clone());
        } else {
            slot.in_flight.remove(key);
        }
    }
}

pub(super) fn start_worker(
    app: &tauri::AppHandle,
    project: &ProjectId,
    key: WorkerKey,
    work: impl std::future::Future<Output = Result<(), ErrorInput>> + Send + 'static,
) -> Result<(), ErrorInput> {
    set_worker_in_flight(&app.state::<RegistryState>(), project, &key, true);
    let settle_app = app.clone();
    let settle_project = project.clone();
    let settle_key = key.clone();
    let submitted = control_plane::task_supervisor::supervisor(app).and_then(|supervisor| {
        supervisor.submit(
            "Managed orchestration work",
            control_plane::task_supervisor::TaskLifetime::Work,
            async move {
                let result = work
                    .await
                    .map_err(|error| ErrorScope::named("projectOrchestration").capture(error));
                control_plane::task_supervisor::TaskOutcome::from_scoped_result(result)
            },
            move |result| async move {
                let state = settle_app.state::<RegistryState>();
                set_worker_in_flight(&state, &settle_project, &settle_key, false);
                if let Err(error) = &result {
                    let fence_app = settle_app.clone();
                    let fence_project = settle_project.clone();
                    let fence_error = error.clone();
                    let _ = crate::control_plane::blocking::run(
                        "Orchestration failure fence",
                        move || {
                            let state = fence_app.state::<RegistryState>();
                            super::super::retain_failure(
                                &state,
                                &fence_project,
                                fence_error.into(),
                            );
                            Ok(())
                        },
                    )
                    .await;
                }
                wake(&state, &settle_project);
                Ok(())
            },
        )
    });
    if let Err(error) = submitted {
        set_worker_in_flight(&app.state::<RegistryState>(), project, &key, false);
        return Err(ErrorInput::from(error));
    }
    Ok(())
}

pub(super) async fn dispatch_accept(
    app: tauri::AppHandle,
    project: ProjectId,
    task: OrchestrationSubscription,
    operations: Vec<sdable_core::orchestration::OrchestrationOperation>,
) -> Result<(), ErrorInput> {
    let state = app.state::<RegistryState>();

    let preflight = super::super::acceptance_preflight::preflight_accept(
        state.clone(),
        project.as_str().into(),
        task.change_id.as_str().into(),
    )
    .await
    .map_err(command_failure)?;
    let revision = preflight.revision;
    let last_operation = operations
        .iter()
        .find(|operation| task.last_operation_id.as_deref() == Some(operation.id.as_str()));
    let retry_required = acceptance_retry_required(last_operation, Some(&preflight));
    let write_project = project.clone();
    let write_task = task.clone();
    let write_preflight = preflight.clone();
    let current = command_owner(
        &app,
        "Orchestration qualification observation",
        move |state| {
            state
                .change
                .authority
                .write_owned(&write_project, |repository| {
                    let lifecycle = repository
                        .observe_change_lifecycle(&write_project, &write_task.change_id)?;
                    if lifecycle.stage != sdable_core::authority::Stage::Ready
                        || lifecycle.revision != write_preflight.revision
                    {
                        return Ok(false);
                    }
                    repository.orchestration().record_orchestration_preflight(
                        &write_project,
                        &write_task.id,
                        write_preflight,
                    )?;
                    super::boundary::reconcile_current_task(
                        state,
                        repository,
                        &write_project,
                        &write_task.id,
                    )?;
                    let work = crate::commands::work_round::CoordinatorRead::new(state)
                        .current_work(
                            repository,
                            &write_project,
                            &write_task.change_id,
                            lifecycle.stage,
                        )?;
                    Ok(!work.human_wait && !work.live)
                })
        },
    )
    .await?;
    if !current || retry_required {
        return Ok(());
    }
    if preflight.eligible
        && preflight.operation == sdable_core::acceptance::AcceptPreflightOperation::Accept
    {
        let basis = preflight.acceptance_basis.ok_or("Accept basis missing")?;
        let mut preparation = None;
        if preflight.basis_changes.is_some() {
            if let Some(prior) = operations.iter().find(|r| {
                task.last_operation_id.as_deref() == Some(&r.id)
                    && r.kind == OperationKind::PrepareAccept
                    && r.state == OperationState::Succeeded
            }) {
                let write_project = project.clone();
                let write_task = task.clone();
                let write_prior = prior.clone();
                let reconciled =
                    command_owner(&app, "Managed preparation reconciliation", move |state| {
                        reconcile_preparation(
                            state,
                            &write_project,
                            &write_task,
                            &write_prior,
                            false,
                            None,
                        )
                    })
                    .await?;
                let Some(p) = reconciled else {
                    return Ok(());
                };
                preparation = p.preparation_id;
            } else {
                let id = command(&state);
                let write_project = project.clone();
                let write_task = task.clone();
                let write_id = id.clone();
                let write_basis = basis.clone();
                let admitted = command_owner(&app, "Managed preparation admission", move |state| {
                    let basis =
                        serde_json::json!({"revision":revision,"acceptanceBasis":write_basis});
                    state
                        .change
                        .authority
                        .write_owned(&write_project, |repository| {
                            super::boundary::admit_acceptance_operation(
                                &crate::commands::work_round::CoordinatorRead::new(state),
                                repository,
                                &write_project,
                                &write_task,
                                &write_id,
                                OperationKind::PrepareAccept,
                                basis,
                            )
                        })
                })
                .await?;
                let Some(prepared_operation) = admitted else {
                    return Ok(());
                };
                wake(&state, &project);
                let transport = super::super::acceptance_preparation::prepare_accept_from(
                    state.clone(),
                    project.as_str().into(),
                    task.change_id.as_str().into(),
                    revision,
                    basis.clone(),
                    Some(prepared_operation.clone()),
                )
                .await;
                let failure = transport
                    .err()
                    .map(|e| {
                        error_value(
                            ErrorScope::named("projectOrchestration").capture(command_failure(e)),
                        )
                    })
                    .transpose()?;
                let write_project = project.clone();
                let write_task = task.clone();
                let write_operation = prepared_operation.clone();
                let reconciled =
                    command_owner(&app, "Managed preparation reconciliation", move |state| {
                        reconcile_preparation(
                            state,
                            &write_project,
                            &write_task,
                            write_operation.operation(),
                            false,
                            failure,
                        )
                    })
                    .await?;
                let Some(p) = reconciled else {
                    return Ok(());
                };
                if !p.conflicts.is_empty() {
                    return Ok(());
                }
                preparation = p.preparation_id;
            }
        }
        let id = command(&state);
        let write_project = project.clone();
        let write_task = task.clone();
        let write_id = id.clone();
        let write_basis = basis.clone();
        let write_preparation = preparation.clone();
        let admitted = command_owner(
                            &app,
                            "Managed accept admission",
                            move |state| {
                                let basis_json = serde_json::json!({"revision":revision,"acceptanceBasis":write_basis,"preparationId":write_preparation});
                                state
                                    .change
                                    .authority
                                    .write_owned(&write_project, |repository| {
                                        super::boundary::admit_acceptance_operation(&crate::commands::work_round::CoordinatorRead::new(state), repository, &write_project, &write_task, &write_id, OperationKind::Accept, basis_json)
                                    })
                            },
                        )
                        .await?;
        let Some(op) = admitted else {
            return Ok(());
        };
        wake(&state, &project);
        let result = super::super::acceptance_and_worktree::accept_change_from(
            state.clone(),
            project.as_str().into(),
            task.change_id.as_str().into(),
            revision,
            basis,
            id.clone(),
            preparation,
            Some(op),
        )
        .await;
        match result {
            Ok(v) => {
                let status = if v.progress.done {
                    OperationState::Succeeded
                } else if v.progress.failed {
                    OperationState::Failed
                } else {
                    OperationState::Unknown
                };
                settle_owner(&app, &project, &id, status, serde_json::to_value(v)?).await?;
            }
            Err(e) => {
                settle_owner(
                    &app,
                    &project,
                    &id,
                    OperationState::Unknown,
                    error_value(
                        ErrorScope::named("projectOrchestration").capture(command_failure(e)),
                    )?,
                )
                .await?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "acceptance_tests.rs"]
mod tests;
