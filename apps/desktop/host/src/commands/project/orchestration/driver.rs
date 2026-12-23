pub(super) mod admission;
pub(super) mod boundary;
mod human_work;
pub(super) mod observation;
mod worker;
use super::*;
use admission::reconcile_preparation;
pub(super) use boundary::settle_owner;
use boundary::{TaskRead, read_task};
pub(crate) use boundary::{command_owner, observe};
#[cfg(test)]
pub(super) use observation::has_pending_explicit_input;
#[cfg(test)]
use observation::has_queued_session_work;
use observation::{observed_waiting_reason, read_operation_result};
pub(super) use worker::start_manual_worker;
use worker::{
    OperationRecovery, dispatch_accept, operation_for_recovery, start_worker, worker_in_flight,
};

fn command_failure(error: crate::response::CommandError) -> ErrorInput {
    match error {
        crate::response::CommandError::Failure(e) => ErrorInput::source(e),
        crate::response::CommandError::NotAdmitted(e) => ErrorInput::source(e),
        crate::response::CommandError::GitMaterialChanged(_, original) => original,
    }
}

pub(super) async fn drive(
    app: tauri::AppHandle,
    project: ProjectId,
    activation: u64,
) -> Result<(), ErrorInput> {
    let mut queue_changed = false;
    loop {
        let state = app.state::<RegistryState>();
        if !state
            .project_data
            .lock()
            .map_err(|_| "Project data lock poisoned")?
            .get(&project)
            .is_some_and(|data| data.is_active())
        {
            break;
        }

        let (observe_queue, candidates_dirty, changed, cached, mut ready) = {
            let mut slots = state
                .orchestration_drivers
                .lock()
                .map_err(|_| "Orchestration driver lock poisoned")?;
            let Some(slot) = activation_slot(&mut slots, &project, activation) else {
                return Ok(());
            };
            (
                std::mem::take(&mut slot.dirty) || queue_changed,
                std::mem::take(&mut slot.candidates_dirty),
                std::mem::take(&mut slot.changed),
                slot.queue.clone(),
                std::mem::take(&mut slot.ready),
            )
        };
        let observe_queue = observe_queue || cached.is_none();
        let s = if !observe_queue {
            cached.expect("initialized queue")
        } else {
            let read_project = project.clone();
            let snapshot = observe(&app, "Orchestration snapshot", move |state| {
                Ok(state
                    .change
                    .authority
                    .read_owned(&read_project, |repository| {
                        Ok(repository
                            .orchestration_read()
                            .orchestration_snapshot(&read_project)?)
                    })?)
            })
            .await?;
            let snapshot = std::sync::Arc::new(snapshot);
            let revision_changed = cached.as_ref().is_none_or(|previous| {
                previous.configuration.revision != snapshot.configuration.revision
            });
            {
                let mut slots = state
                    .orchestration_drivers
                    .lock()
                    .map_err(|_| "Orchestration driver lock poisoned")?;
                let Some(slot) = activation_slot(&mut slots, &project, activation) else {
                    return Ok(());
                };
                slot.observed.retain(|task_id, _| {
                    snapshot
                        .subscriptions
                        .iter()
                        .any(|task| &task.id == task_id)
                });
                slot.queue = Some(snapshot.clone());
            }
            if revision_changed {
                publish(&state, &project);
            }
            snapshot
        };
        let automatic_allowed = {
            let mut slots = state
                .orchestration_drivers
                .lock()
                .map_err(|_| "Orchestration driver lock poisoned")?;
            let Some(slot) = activation_slot(&mut slots, &project, activation) else {
                return Ok(());
            };
            observation::invalidate_changed_observations(&s, &changed, &mut slot.observed);
            !slot.paused
        };
        let admission_allowed =
            automatic_allowed && s.configuration.valid_authorization().is_some();
        let mut progressed = false;
        let mut relevant = observe_queue;
        let mut observing = false;
        if observe_queue {
            ready.clear();
        } else {
            for change in &changed {
                ready.remove(change);
            }
        }
        for task in &s.subscriptions {
            if !observe_queue && !changed.contains(&task.change_id) {
                continue;
            }
            relevant = true;
            let read_project = project.clone();
            let read_change = task.change_id.clone();
            let active_operation = task.active_operation_id.is_some();
            let observation = observe(&app, "Orchestration task observation", move |state| {
                read_task(state, &read_project, &read_change, active_operation)
            })
            .await?;
            let TaskRead::Observed {
                round_live,
                workflow,
                human,
                accept_execution,
                lifecycle,
            } = observation
            else {
                let task_id = task.id.clone();
                let write_project = project.clone();
                command_owner(&app, "Orchestration task retirement", move |state| {
                    state.change.authority.write_owned(
                        &write_project,
                        |repository| -> Result<(), ErrorInput> {
                            repository
                                .orchestration()
                                .update_orchestration_subscription(
                                    &write_project,
                                    &task_id,
                                    None,
                                    Some("deleted".into()),
                                    false,
                                )
                                .map_err(ErrorInput::from)?;
                            Ok(())
                        },
                    )
                })
                .await?;
                progressed = true;
                continue;
            };
            let live = round_live || accept_execution.is_some();
            if let Some(operation) = s
                .active_human_start(&task.change_id)
                .filter(|operation| operation.subscription_id == task.id)
            {
                let write_project = project.clone();
                let operation = operation.clone();
                let change = lifecycle.clone();
                progressed |= command_owner(&app, "Human work reconciliation", move |state| {
                    human_work::reconcile(
                        &state.change.authority,
                        &state.orchestration_drivers,
                        &write_project,
                        &operation,
                        &change,
                        workflow.as_ref(),
                        round_live,
                    )
                })
                .await?;
                observing = true;
                continue;
            }
            observing |= live
                || task.active_operation_id.is_some()
                || task.acceptance_wait.as_ref().is_some_and(|facts| {
                    facts.blockers.iter().any(|blocker| {
                        matches!(
                            blocker,
                            sdable_core::acceptance::AcceptPreflightBlocker::WriterBusy
                                | sdable_core::acceptance::AcceptPreflightBlocker::AcceptInProgress
                        )
                    })
                });
            if let Some(id) = task.active_operation_id.clone() {
                let link = s
                    .operations
                    .iter()
                    .find(|r| &r.id == &id)
                    .ok_or("Original operation missing")?
                    .clone();
                let read_project = project.clone();
                let recovery = observe(&app, "Managed operation ownership", move |state| {
                    operation_for_recovery(
                        &state.orchestration_drivers,
                        &state.change.authority,
                        &read_project,
                        link,
                    )
                })
                .await?;
                let link = match recovery {
                    OperationRecovery::WorkerOwned => continue,
                    OperationRecovery::Settled => {
                        progressed = true;
                        continue;
                    }
                    OperationRecovery::Unsettled(link) => link,
                };
                let read_project = project.clone();
                let read_change = task.change_id.clone();
                let original = link.id.clone();
                if link.kind == OperationKind::PrepareAccept {
                    let accepted = observe(&app, "Managed preparation observation", move |state| {
                        Ok(super::super::acceptance_execution::active(
                            state,
                            &read_project,
                            &read_change,
                        )?
                        .is_some_and(|execution| execution.command_id == original))
                    })
                    .await?;
                    let write_project = project.clone();
                    let write_task = task.clone();
                    let write_link = link.clone();
                    let reconciled =
                        command_owner(&app, "Managed preparation reconciliation", move |state| {
                            reconcile_preparation(
                                state,
                                &write_project,
                                activation,
                                &write_task,
                                &write_link,
                                accepted,
                                None,
                            )
                        })
                        .await;
                    if let Err(error) = reconciled {
                        return Err(error);
                    }
                    let read_project = project.clone();
                    let read_id = id.clone();
                    progressed |=
                        observe(&app, "Managed operation settlement read", move |state| {
                            Ok(state
                                .change
                                .authority
                                .read_owned(&read_project, |repository| {
                                    Ok(repository
                                        .orchestration_read()
                                        .orchestration_operation(&read_id)?
                                        .is_some_and(|r| !r.state.unsettled()))
                                })?)
                        })
                        .await?;
                    continue;
                }
                let kind = link.kind;
                let (accept_progress, action, unadmitted) =
                    observe(&app, "Managed operation observation", move |state| {
                        read_operation_result(state, &read_project, &read_change, &original, kind)
                    })
                    .await?;
                if link.kind == OperationKind::Accept
                    && accept_progress
                        .as_ref()
                        .is_some_and(|progress| progress.done)
                {
                    settle_owner(
                        &app,
                        &project,
                        &id,
                        OperationState::Succeeded,
                        serde_json::to_value(&accept_progress)?,
                    )
                    .await?;
                    progressed = true;
                } else if let Some(action) = &action {
                    match action.status {
                        sdable_core::action::ActionStatus::Active
                            if link.state != OperationState::Accepted =>
                        {
                            settle_owner(
                                &app,
                                &project,
                                &id,
                                OperationState::Accepted,
                                serde_json::to_value(action)?,
                            )
                            .await?;
                            progressed = true;
                        }
                        sdable_core::action::ActionStatus::Completed => {
                            settle_owner(
                                &app,
                                &project,
                                &id,
                                OperationState::Succeeded,
                                serde_json::to_value(action)?,
                            )
                            .await?;
                            progressed = true;
                        }
                        sdable_core::action::ActionStatus::Failed
                        | sdable_core::action::ActionStatus::Cancelled
                            if !live =>
                        {
                            settle_owner(
                                &app,
                                &project,
                                &id,
                                OperationState::Failed,
                                serde_json::to_value(action)?,
                            )
                            .await?;
                            progressed = true;
                        }
                        _ => {}
                    }
                }
                if unadmitted && !live {
                    if link.kind == OperationKind::Start {
                        let human = matches!(link.source, OperationSource::Human { .. });
                        let dispatch = (automatic_allowed || human)
                            && !worker_in_flight(
                                &state.orchestration_drivers,
                                &project,
                                |key| matches!(key, WorkerKey::Start(id) if id == &link.id),
                            )?;
                        if dispatch {
                            let restored = AdmittedOperation::restore(
                                project.clone(),
                                task.change_id.clone(),
                                link.clone(),
                            );
                            let worker_app = app.clone();
                            let worker_project = project.clone();
                            let worker_id = link.id.clone();
                            start_worker(
                                &app,
                                &project,
                                activation,
                                WorkerKey::Start(worker_id.clone()),
                                async move {
                                    approve_prepared_draft(
                                        worker_app,
                                        worker_project,
                                        activation,
                                        worker_id,
                                        restored,
                                        human,
                                    )
                                    .await
                                },
                            )?;
                            progressed = true;
                        }
                        continue;
                    }
                    settle_owner(
                        &app,
                        &project,
                        &id,
                        OperationState::Failed,
                        serde_json::json!({"originalCommandId":id,"ownerResult":"notAdmitted","effectsReplayed":false}),
                    )
                    .await?;
                    progressed = true;
                }
                continue;
            }
            let stage = lifecycle.stage;
            let revision = lifecycle.revision;
            let terminal: Option<String> = match stage {
                sdable_core::authority::Stage::Done => Some("done".into()),
                sdable_core::authority::Stage::Cancelled => Some("cancelled".into()),
                _ => None,
            };
            let last_operation = s
                .operations
                .iter()
                .find(|operation| task.last_operation_id.as_deref() == Some(operation.id.as_str()));
            let human = human
                || (s.configuration.wait_for_human
                    && stage == sdable_core::authority::Stage::Ready);
            let waiting = observed_waiting_reason(
                task,
                stage,
                workflow.as_ref(),
                live,
                human,
                revision,
                last_operation,
            );
            if terminal.is_some() || task.handed_over || waiting != task.waiting_reason {
                let write_project = project.clone();
                let write_task = task.clone();
                progressed |=
                    command_owner(&app, "Orchestration subscription update", move |state| {
                        state
                            .change
                            .authority
                            .write_owned(&write_project, |repository| {
                                boundary::reconcile_current_task(
                                    state,
                                    repository,
                                    &write_project,
                                    &write_task.id,
                                )
                            })
                    })
                    .await?;
            }
            if !automatic_allowed || task.handed_over || live {
                continue;
            }
            if stage == sdable_core::authority::Stage::Ready && !human {
                ready.insert(
                    task.change_id.clone(),
                    (lifecycle.stage_entered_at_ms, revision),
                );
            }
        }

        {
            let mut slots = state
                .orchestration_drivers
                .lock()
                .map_err(|_| "Orchestration driver lock poisoned")?;
            let Some(slot) = activation_slot(&mut slots, &project, activation) else {
                return Ok(());
            };
            slot.ready = ready.clone();
        }
        if admission_allowed
            && relevant
            && !ready.is_empty()
            && !worker_in_flight(&state.orchestration_drivers, &project, |running| {
                matches!(running, WorkerKey::Accept(_))
            })?
        {
            let read_project = project.clone();
            let (lease, accepts) = observe(&app, "Accept qualification", move |state| {
                let lease = state
                    .change
                    .authority
                    .read_owned(&read_project, |repository| {
                        Ok(repository.current_writer_lease(&read_project)?)
                    })?;
                let accepts =
                    super::super::acceptance_execution::project_active(state, &read_project)?;
                Ok((lease, accepts))
            })
            .await?;
            let holders = accepts.iter().map(|a| &a.execution_id).collect::<Vec<_>>();
            let shared = serde_json::to_string(&(&lease, holders))?;
            let task = {
                let mut slots = state
                    .orchestration_drivers
                    .lock()
                    .map_err(|_| "Orchestration driver lock poisoned")?;
                let Some(slot) = activation_slot(&mut slots, &project, activation) else {
                    return Ok(());
                };
                observation::next_ready_observation(&s, &ready, &mut slot.observed, &shared)?
            };
            if let Some(task) = task {
                let key = WorkerKey::Accept(task.id.clone());
                let worker_app = app.clone();
                let worker_project = project.clone();
                let worker_task = task.clone();
                let worker_operations = s.operations.clone();
                start_worker(&app, &project, activation, key, async move {
                    dispatch_accept(
                        worker_app,
                        worker_project,
                        activation,
                        worker_task,
                        worker_operations,
                    )
                    .await
                })?;
                progressed = true;
            }
        }
        if (observe_queue || candidates_dirty)
            && admission_allowed
            && s.can_observe_prepared_draft()
            && crate::commands::work_round::executor_wait::observe_startup(&state).is_none()
        {
            if !worker_in_flight(&state.orchestration_drivers, &project, |key| {
                matches!(key, WorkerKey::Start(_))
            })? {
                let observed = admission::observe_prepared_draft(&app, project.clone()).await?;
                if let Some(prepared) = observed {
                    let worker_app = app.clone();
                    let worker_project = project.clone();
                    let id = command(&state);
                    let key = WorkerKey::Start(id.clone());
                    start_worker(&app, &project, activation, key, async move {
                        let admitted = admission::admit_prepared_draft(
                            &worker_app,
                            worker_project.clone(),
                            activation,
                            id.clone(),
                            prepared,
                        )
                        .await?;
                        if let Some(op) = admitted {
                            publish(&worker_app.state::<RegistryState>(), &worker_project);
                            approve_prepared_draft(
                                worker_app,
                                worker_project,
                                activation,
                                id,
                                op,
                                false,
                            )
                            .await?;
                        }
                        Ok(())
                    })?;
                    progressed = true;
                }
            }
        }
        let dirty = state
            .orchestration_drivers
            .lock()
            .map_err(|_| "Orchestration driver lock poisoned")?
            .get(&project)
            .filter(|slot| slot.activation == activation)
            .is_some_and(|s| s.dirty || s.candidates_dirty || !s.changed.is_empty());
        queue_changed = progressed;
        if !dirty && !progressed {
            if !observing {
                break;
            }
            let wake = state
                .orchestration_drivers
                .lock()
                .map_err(|_| "Orchestration driver lock poisoned")?
                .get(&project)
                .filter(|slot| slot.activation == activation)
                .map(|slot| std::sync::Arc::clone(&slot.wake));
            if let Some(wake) = wake {
                wake.notified().await;
            } else {
                break;
            }
        }
    }
    Ok(())
}

pub(super) async fn approve_prepared_draft(
    app: tauri::AppHandle,
    project: ProjectId,
    activation: u64,
    id: String,
    op: AdmittedOperation,
    human: bool,
) -> Result<(), ErrorInput> {
    let revision = op.link().basis["revision"]
        .as_u64()
        .ok_or("Execution revision missing")?;
    let commit = op.link().basis["commit"]
        .as_str()
        .ok_or("Execution commit missing")?
        .to_owned();
    let change = op.change().as_str().to_owned();
    let state = app.state::<RegistryState>();
    let notify = crate::commands::work_round::executor_wait::orchestration_wait(
        &state,
        &project,
        op.change(),
    );
    let mut last_unready: Option<super::startup_execution::ComponentsUnready> = None;
    loop {
        let project_playing = {
            let mut slots = state
                .orchestration_drivers
                .lock()
                .map_err(|_| "Orchestration driver lock poisoned")?;
            let Some(slot) = activation_slot(&mut slots, &project, activation) else {
                return Ok(());
            };
            !slot.paused
        };
        let (stage, unsettled) = state.change.authority.read_owned(&project, |repository| {
            let current = repository.change(&project, op.change())?;
            let snapshot = repository
                .orchestration_read()
                .orchestration_snapshot(&project)?;
            let unsettled = snapshot
                .operations
                .iter()
                .find(|operation| operation.id == id)
                .is_some_and(|operation| operation.state.unsettled());
            Ok((current.stage, unsettled))
        })?;
        if !unsettled {
            crate::commands::work_round::executor_wait::forget_orchestration_wait(
                &state,
                &project,
                op.change(),
            );
            return Ok(());
        }
        if stage != sdable_core::authority::Stage::Draft {
            crate::commands::work_round::executor_wait::forget_orchestration_wait(
                &state,
                &project,
                op.change(),
            );
            let result = match last_unready {
                Some(unready) => serde_json::to_value(unready)?,
                None => {
                    serde_json::json!({"originalCommandId":id,"ownerResult":"notAdmitted","effectsReplayed":false})
                }
            };
            settle_owner(&app, &project, &id, OperationState::Failed, result).await?;
            return Ok(());
        }
        let allowed = human
            || (project_playing
                && crate::commands::work_round::automatic_advance_allowed(
                    &state,
                    &project,
                    op.change(),
                )?);
        if !allowed {
            notify.notified().await;
            continue;
        }
        match super::change_execution::approve_and_run_change_from(
            app.clone(),
            project.as_str().into(),
            change.clone(),
            revision,
            commit.clone(),
            sdable_core::session_context::OutputLocale::ZhCn,
            id.clone(),
            if human { None } else { Some(op.clone()) },
        )
        .await
        {
            Ok(super::startup_execution::StartupOutcome::Started(value)) => {
                crate::commands::work_round::executor_wait::forget_orchestration_wait(
                    &state,
                    &project,
                    op.change(),
                );
                settle_owner(
                    &app,
                    &project,
                    &id,
                    OperationState::Succeeded,
                    serde_json::to_value(value)?,
                )
                .await?;
                return Ok(());
            }
            Ok(super::startup_execution::StartupOutcome::Unready { unready })
                if unready.executor_wait() =>
            {
                last_unready = Some(unready);
                notify.notified().await;
                continue;
            }
            Ok(super::startup_execution::StartupOutcome::Unready { unready }) => {
                crate::commands::work_round::executor_wait::forget_orchestration_wait(
                    &state,
                    &project,
                    op.change(),
                );
                settle_owner(
                    &app,
                    &project,
                    &id,
                    OperationState::Failed,
                    serde_json::to_value(unready)?,
                )
                .await?;
                return Ok(());
            }
            Err(error) => {
                crate::commands::work_round::executor_wait::forget_orchestration_wait(
                    &state,
                    &project,
                    op.change(),
                );
                settle_owner(
                    &app,
                    &project,
                    &id,
                    OperationState::Unknown,
                    error_value(ErrorScope::named("projectOrchestration").capture(error.0))?,
                )
                .await?;
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
#[path = "driver_admission_tests.rs"]
mod admission_tests;
#[cfg(test)]
#[path = "driver_read_tests.rs"]
mod read_tests;
#[cfg(test)]
#[path = "driver_waiting_tests.rs"]
mod waiting_tests;
