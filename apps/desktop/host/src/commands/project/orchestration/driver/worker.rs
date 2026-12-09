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

fn finish_worker(
    slots: &Mutex<BTreeMap<ProjectId, DriverSlot>>,
    project: &ProjectId,
    activation: u64,
    key: &WorkerKey,
    failure: Option<&ScopedError>,
) -> bool {
    if let Ok(mut slots) = slots.lock()
        && let Some(slot) = activation_slot(&mut slots, project, activation)
    {
        if let Some(error) = failure {
            slot.fail(error.clone());
        }
        slot.in_flight.remove(key);
        true
    } else {
        false
    }
}

fn claim_in(
    slots: &Mutex<BTreeMap<ProjectId, DriverSlot>>,
    project: &ProjectId,
    activation: u64,
    key: &WorkerKey,
    allow_paused: bool,
) -> Result<bool, ErrorInput> {
    let mut slots = slots
        .lock()
        .map_err(|_| "Orchestration driver lock poisoned")?;
    Ok(activation_slot(&mut slots, project, activation)
        .is_some_and(|slot| (allow_paused || !slot.paused) && slot.in_flight.insert(key.clone())))
}

pub(super) fn admit_automatic<T>(
    slots: &Mutex<BTreeMap<ProjectId, DriverSlot>>,
    project: &ProjectId,
    activation: u64,
    admit: impl FnOnce() -> Result<Option<T>, ErrorInput>,
) -> Result<Option<T>, ErrorInput> {
    let mut slots = slots
        .lock()
        .map_err(|_| "Orchestration driver lock poisoned")?;
    if activation_slot(&mut slots, project, activation).is_none_or(|slot| slot.paused) {
        return Ok(None);
    }
    admit()
}

pub(super) fn start_worker(
    app: &tauri::AppHandle,
    project: &ProjectId,
    activation: u64,
    key: WorkerKey,
    work: impl std::future::Future<Output = Result<(), ErrorInput>> + Send + 'static,
) -> Result<(), ErrorInput> {
    start_worker_with(app, project, activation, key, false, work)
}

/// A Human-requested advance owns its claim even while the project is paused.
pub(crate) fn start_manual_worker(
    app: &tauri::AppHandle,
    project: &ProjectId,
    activation: u64,
    key: WorkerKey,
    work: impl std::future::Future<Output = Result<(), ErrorInput>> + Send + 'static,
) -> Result<(), ErrorInput> {
    start_worker_with(app, project, activation, key, true, work)
}

fn start_worker_with(
    app: &tauri::AppHandle,
    project: &ProjectId,
    activation: u64,
    key: WorkerKey,
    allow_paused: bool,
    work: impl std::future::Future<Output = Result<(), ErrorInput>> + Send + 'static,
) -> Result<(), ErrorInput> {
    if !claim_in(
        &app.state::<RegistryState>().orchestration_drivers,
        project,
        activation,
        &key,
        allow_paused,
    )? {
        return Ok(());
    }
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
                let failure = match &result {
                    Ok(Ok(())) => None,
                    Ok(Err(error)) | Err(error) => Some(error),
                };
                if finish_worker(
                    &state.orchestration_drivers,
                    &settle_project,
                    activation,
                    &settle_key,
                    failure,
                ) {
                    if failure.is_some() {
                        publish(&state, &settle_project);
                    }
                    wake(&state, &settle_project);
                }
                result?
            },
        )
    });
    if let Err(error) = submitted {
        finish_worker(
            &app.state::<RegistryState>().orchestration_drivers,
            project,
            activation,
            &key,
            Some(&error),
        );
        publish(&app.state::<RegistryState>(), project);
        return Err(ErrorInput::from(error));
    }
    Ok(())
}

pub(super) async fn dispatch_accept(
    app: tauri::AppHandle,
    project: ProjectId,
    activation: u64,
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
                            activation,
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
                            admit_automatic(
                                &state.orchestration_drivers,
                                &write_project,
                                activation,
                                || {
                                    super::boundary::admit_acceptance_operation(
                                        &crate::commands::work_round::CoordinatorRead::new(state),
                                        repository,
                                        &write_project,
                                        &write_task,
                                        &write_id,
                                        OperationKind::PrepareAccept,
                                        basis,
                                    )
                                },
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
                            activation,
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
                                        admit_automatic(&state.orchestration_drivers, &write_project, activation, || {
                                            super::boundary::admit_acceptance_operation(&crate::commands::work_round::CoordinatorRead::new(state), repository, &write_project, &write_task, &write_id, OperationKind::Accept, basis_json)
                                        })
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
mod instance_tests {
    use super::*;
    use crate::commands::orchestration::{
        reset_instance, set_slots_paused, slot_activation, slots_paused,
    };

    fn project() -> ProjectId {
        ProjectId::from("instance".to_owned())
    }

    #[test]
    fn activation_defaults_paused_and_close_resets_the_switch() {
        let slots = Mutex::new(BTreeMap::new());
        let project = project();
        assert!(slots_paused(&slots, &project).unwrap());
        set_slots_paused(&slots, &project, false).unwrap();
        assert!(!slots_paused(&slots, &project).unwrap());
        reset_instance(&slots, &project);
        assert!(slots_paused(&slots, &project).unwrap());
    }

    #[test]
    fn pause_and_automatic_claim_share_one_admission_boundary() {
        let slots = Mutex::new(BTreeMap::new());
        let project = project();
        set_slots_paused(&slots, &project, false).unwrap();
        let claimed = WorkerKey::Start("first".into());
        let activation = slot_activation(&slots, &project).unwrap().unwrap();
        assert!(claim_in(&slots, &project, activation, &claimed, false).unwrap());
        assert!(!claim_in(&slots, &project, activation, &claimed, false).unwrap());
        set_slots_paused(&slots, &project, true).unwrap();
        assert!(
            !claim_in(
                &slots,
                &project,
                activation,
                &WorkerKey::Start("second".into()),
                false
            )
            .unwrap(),
            "pause after a claim stops later automatic claims"
        );
        assert!(
            slots
                .lock()
                .unwrap()
                .get(&project)
                .unwrap()
                .in_flight
                .contains(&claimed),
            "an admitted claim continues to settle under its original owner"
        );
    }

    #[test]
    fn pause_after_worker_claim_prevents_new_durable_admission() {
        let slots = Mutex::new(BTreeMap::new());
        let project = project();
        set_slots_paused(&slots, &project, false).unwrap();
        let activation = slot_activation(&slots, &project).unwrap().unwrap();
        let worker = WorkerKey::Start("candidate".into());
        assert!(claim_in(&slots, &project, activation, &worker, false).unwrap());
        set_slots_paused(&slots, &project, true).unwrap();

        assert_eq!(
            admit_automatic(&slots, &project, activation, || Ok(Some("would write"))).unwrap(),
            None
        );
        assert!(finish_worker(&slots, &project, activation, &worker, None));
    }

    #[test]
    fn a_replaced_activation_does_not_receive_late_callbacks() {
        let slots = Mutex::new(BTreeMap::new());
        let project = project();
        let key = WorkerKey::Start("original-operation".into());
        set_slots_paused(&slots, &project, false).unwrap();
        let first = slot_activation(&slots, &project).unwrap().unwrap();
        reset_instance(&slots, &project);
        set_slots_paused(&slots, &project, false).unwrap();
        let second = slot_activation(&slots, &project).unwrap().unwrap();
        assert!(claim_in(&slots, &project, second, &key, false).unwrap());
        let failure = ErrorScope::named("projectOrchestration").message("late failure");
        assert!(!claim_in(&slots, &project, first, &key, false).unwrap());
        assert!(!finish_worker(
            &slots,
            &project,
            first,
            &key,
            Some(&failure)
        ));

        let mut slots = slots.lock().unwrap();
        let slot = activation_slot(&mut slots, &project, second).unwrap();
        assert!(!slot.paused);
        assert!(slot.failure.is_none());
        assert!(slot.in_flight.contains(&key));
    }

    #[test]
    fn worker_failure_pauses_before_releasing_the_claim() {
        let slots = Mutex::new(BTreeMap::new());
        let project = project();
        let key = WorkerKey::Start("original-operation".into());
        set_slots_paused(&slots, &project, false).unwrap();
        let activation = slot_activation(&slots, &project).unwrap().unwrap();
        assert!(claim_in(&slots, &project, activation, &key, false).unwrap());
        let failure = ErrorScope::named("projectOrchestration").message("worker failure");
        assert!(finish_worker(
            &slots,
            &project,
            activation,
            &key,
            Some(&failure)
        ));

        let mut slots = slots.lock().unwrap();
        let slot = activation_slot(&mut slots, &project, activation).unwrap();
        assert!(slot.paused);
        assert!(!slot.in_flight.contains(&key));
        assert_eq!(
            slot.failure.as_ref().unwrap().error_id(),
            failure.error_id()
        );
    }
}

#[cfg(test)]
#[path = "acceptance_tests.rs"]
mod tests;
