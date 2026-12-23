use super::*;
use driver::boundary::{TaskRead, read_task_in};
use sdable_core::authority::Stage;
use sdable_core::authority_storage::AuthorityRepository;

pub(super) fn read(
    state: &RegistryState,
    repository: &AuthorityRepository,
    project: &ProjectId,
) -> Result<OrchestrationSnapshot, ErrorInput> {
    let mut snapshot = repository
        .orchestration_read()
        .orchestration_snapshot(project)?;
    for index in 0..snapshot.subscriptions.len() {
        let task_id = &snapshot.subscriptions[index].id;
        let active_human_start = snapshot.has_active_human_start(task_id);
        let task = &snapshot.subscriptions[index];
        let observation = read_task_in(
            state,
            repository,
            project,
            &task.change_id,
            task.active_operation_id.is_some(),
        )?;
        let TaskRead::Observed {
            lifecycle,
            workflow,
            round_live,
            human,
            accept_execution,
        } = observation
        else {
            snapshot.subscriptions[index].group = Group::Settled;
            continue;
        };
        let retain_history = matches!(lifecycle.stage, Stage::Done | Stage::Cancelled)
            && !task.handed_over
            && snapshot.retains_human_start_history(task_id);
        let task = &mut snapshot.subscriptions[index];
        let live = round_live || accept_execution.is_some();
        let last_operation = snapshot
            .operations
            .iter()
            .find(|operation| task.last_operation_id.as_deref() == Some(operation.id.as_str()));
        if !active_human_start && !retain_history {
            task.waiting_reason = observed_waiting_reason(
                task,
                lifecycle.stage,
                workflow.as_ref(),
                live,
                human
                    || (snapshot.configuration.wait_for_human
                        && lifecycle.stage == sdable_core::authority::Stage::Ready),
                lifecycle.revision,
                last_operation,
            );
        }
        if task.acceptance_wait.as_ref().is_some_and(|facts| {
            lifecycle.stage != Stage::Ready || facts.revision != lifecycle.revision
        }) {
            task.acceptance_wait = None;
        }
        if !live
            && task.active_operation_id.is_none()
            && (task.handed_over || matches!(lifecycle.stage, Stage::Done | Stage::Cancelled))
        {
            let reason = match lifecycle.stage {
                Stage::Done => "done",
                Stage::Cancelled => "cancelled",
                _ => "humanTakeover",
            };
            task.settle(reason.into(), retain_history);
        }
    }
    snapshot.rebalance();
    snapshot.subscriptions.extend(
        repository
            .orchestration_read()
            .retained_terminal_subscriptions(project)?,
    );
    Ok(snapshot)
}
