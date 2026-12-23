use super::*;

pub(crate) fn settle(
    state: &RegistryState,
    project: &ProjectId,
    id: &str,
    status: OperationState,
    result: serde_json::Value,
) -> Result<(), ErrorInput> {
    state.change.authority.write_owned(project, |repository| {
        repository
            .orchestration()
            .settle_orchestration_operation(project, id, status, Some(result))
            .map_err(ErrorInput::from)?;
        Ok(())
    })
}

pub(crate) async fn observe<T: Send + 'static>(
    app: &tauri::AppHandle,
    label: &'static str,
    read: impl FnOnce(&RegistryState) -> Result<T, ErrorInput> + Send + 'static,
) -> Result<T, ErrorInput> {
    let app = app.clone();
    crate::control_plane::blocking::run(label, move || read(&app.state::<RegistryState>())).await
}

pub(crate) async fn command_owner<T: Send + 'static>(
    app: &tauri::AppHandle,
    label: &'static str,
    write: impl FnOnce(&RegistryState) -> Result<T, ErrorInput> + Send + 'static,
) -> Result<T, ErrorInput> {
    let app = app.clone();
    crate::control_plane::blocking::run(label, move || write(&app.state::<RegistryState>())).await
}

pub(crate) async fn settle_owner(
    app: &tauri::AppHandle,
    project: &ProjectId,
    id: &str,
    status: OperationState,
    result: serde_json::Value,
) -> Result<(), ErrorInput> {
    let project = project.clone();
    let id = id.to_owned();
    command_owner(app, "Orchestration operation settlement", move |state| {
        settle(state, &project, &id, status, result)
    })
    .await
}

pub(in crate::commands) enum TaskRead {
    Deleted,
    Observed {
        round_live: bool,
        workflow: Option<sdable_core::work_round::WorkflowControl>,
        human: bool,
        accept_execution: Option<sdable_core::acceptance::AcceptExecution>,
        lifecycle: sdable_core::authority::ChangeLifecycleObservation,
    },
}

pub(super) fn read_task(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    active_operation: bool,
) -> Result<TaskRead, ErrorInput> {
    state.change.authority.read_owned(project, |repository| {
        repository.with_read_snapshot(|repository| {
            read_task_in(state, repository, project, change, active_operation)
        })
    })
}

pub(in crate::commands) fn read_task_in(
    state: &RegistryState,
    repository: &sdable_core::authority_storage::AuthorityRepository,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    active_operation: bool,
) -> Result<TaskRead, ErrorInput> {
    let lifecycle = match repository.observe_change_lifecycle(project, change) {
        Ok(lifecycle) => lifecycle,
        Err(error)
            if !active_operation
                && matches!(
                    error.find_source::<sdable_core::authority::AuthorityError>(),
                    Some(sdable_core::authority::AuthorityError::ChangeNotFound(_))
                ) =>
        {
            return Ok(TaskRead::Deleted);
        }
        Err(error) => return Err(error),
    };
    let work = crate::commands::work_round::CoordinatorRead::new(state).current_work(
        repository,
        project,
        change,
        lifecycle.stage,
    )?;
    let accept_execution = super::super::acceptance_execution::active(state, project, change)?;
    use sdable_core::action::startup::{PlanActivity, plan_activity};
    let startup = if lifecycle.stage == sdable_core::authority::Stage::Draft {
        plan_activity(
            &repository.startup_recovery_actions(project, change)?,
            project,
            change,
        )
    } else {
        PlanActivity::None
    };
    Ok(TaskRead::Observed {
        round_live: work.live || startup == PlanActivity::Active,
        workflow: work.workflow,
        human: work.human_wait
            || matches!(startup, PlanActivity::Interrupted | PlanActivity::Decision),
        accept_execution,
        lifecycle,
    })
}

pub(super) fn reconcile_current_task(
    state: &RegistryState,
    repository: &mut sdable_core::authority_storage::AuthorityRepository,
    project: &ProjectId,
    task_id: &str,
) -> Result<bool, ErrorInput> {
    let snapshot = repository
        .orchestration_read()
        .orchestration_snapshot(project)?;
    let Some(task) = snapshot
        .subscriptions
        .iter()
        .find(|task| task.id == task_id)
    else {
        return Ok(false);
    };
    let observation = read_task_in(
        state,
        repository,
        project,
        &task.change_id,
        task.active_operation_id.is_some(),
    )?;
    let (waiting, terminal, live) = match observation {
        TaskRead::Deleted => (None, Some("deleted".into()), false),
        TaskRead::Observed {
            lifecycle,
            workflow,
            round_live,
            human,
            accept_execution,
        } => {
            let live = round_live || accept_execution.is_some();
            let operation = snapshot
                .operations
                .iter()
                .find(|operation| task.last_operation_id.as_deref() == Some(operation.id.as_str()));
            let waiting = observed_waiting_reason(
                task,
                lifecycle.stage,
                workflow.as_ref(),
                live,
                human
                    || (snapshot.configuration.wait_for_human
                        && lifecycle.stage == sdable_core::authority::Stage::Ready),
                lifecycle.revision,
                operation,
            );
            let terminal = match lifecycle.stage {
                sdable_core::authority::Stage::Done => Some("done".into()),
                sdable_core::authority::Stage::Cancelled => Some("cancelled".into()),
                _ => None,
            };
            (waiting, terminal, live)
        }
    };
    repository
        .orchestration()
        .update_orchestration_subscription(project, task_id, waiting, terminal, live)
        .map_err(ErrorInput::from)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn admit_acceptance_operation(
    coordinator: &crate::commands::work_round::CoordinatorRead<'_>,
    repository: &mut sdable_core::authority_storage::AuthorityRepository,
    project: &ProjectId,
    task: &OrchestrationSubscription,
    id: &str,
    kind: OperationKind,
    basis: serde_json::Value,
) -> Result<Option<AdmittedOperation>, ErrorInput> {
    let lifecycle = repository.observe_change_lifecycle(project, &task.change_id)?;
    let work = coordinator.current_work(repository, project, &task.change_id, lifecycle.stage)?;
    if lifecycle.stage != sdable_core::authority::Stage::Ready
        || Some(lifecycle.revision) != basis.get("revision").and_then(serde_json::Value::as_u64)
        || work.human_wait
        || work.live
    {
        return Ok(None);
    }
    repository
        .orchestration()
        .admit_orchestration_operation(project, &task.id, id, kind, basis)
        .map_err(ErrorInput::from)
}
