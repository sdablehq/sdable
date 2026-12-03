use super::*;
#[cfg(test)]
use sdable_core::session::SessionStore;

pub(super) fn read_operation_result(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    command: &str,
    kind: OperationKind,
) -> Result<
    (
        Option<sdable_core::acceptance::AcceptProgress>,
        Option<sdable_core::action::ActionExecution>,
        bool,
    ),
    ErrorInput,
> {
    use sdable_core::{action::ActionKey, authority::Stage};
    let expected = match kind {
        OperationKind::Start => ActionKey::ApproveAndRun,
        OperationKind::Accept => ActionKey::AcceptChange,
        _ => return Ok((None, None, false)),
    };
    state.change.authority.read_owned(project, |repository| {
        repository.with_read_snapshot(|repository| {
            let progress = if kind == OperationKind::Accept {
                repository
                    .accept_progress(change)?
                    .filter(|progress| progress.command_id == command)
            } else {
                None
            };
            let mut action =
                repository.action_for_change_command(project, change, expected, command)?;
            if let (Some(action), Some(progress)) = (&mut action, &progress) {
                action.project_accept_progress(progress);
            }
            let unadmitted = if action.is_some() || progress.is_some() {
                false
            } else if kind == OperationKind::Start {
                let lifecycle = repository.observe_change_lifecycle(project, change)?;
                lifecycle.stage == Stage::Draft && !lifecycle.has_attempt
            } else {
                true
            };
            Ok((progress, action, unadmitted))
        })
    })
}

pub(super) use sdable_core::orchestration::observed_waiting_reason;

pub(super) fn invalidate_changed_observations(
    snapshot: &OrchestrationSnapshot,
    changed: &std::collections::BTreeSet<sdable_core::authority::ChangeId>,
    observed: &mut BTreeMap<String, String>,
) {
    for task in &snapshot.subscriptions {
        if changed.contains(&task.change_id) {
            observed.remove(&task.id);
        }
    }
}

pub(super) fn next_ready_observation<'a>(
    snapshot: &'a OrchestrationSnapshot,
    ready: &BTreeMap<sdable_core::authority::ChangeId, (Option<u64>, u64)>,
    observed: &mut BTreeMap<String, String>,
    shared: &str,
) -> Result<Option<&'a OrchestrationSubscription>, ErrorInput> {
    let mut ordered = ready.iter().collect::<Vec<_>>();
    ordered.sort_by_key(|(change, (time, _))| (time.is_none(), *time, change.as_str()));
    for (change, (_, revision)) in ordered {
        let Some(task) = snapshot.current_subscription(change) else {
            continue;
        };
        if snapshot.has_active_human_start(&task.id) {
            continue;
        }
        let facts = serde_json::to_string(&(revision, shared, task.group))?;
        if observed.get(&task.id) == Some(&facts) {
            continue;
        }
        observed.insert(task.id.clone(), facts);
        return Ok(Some(task));
    }
    Ok(None)
}

#[cfg(test)]
pub(crate) fn has_pending_explicit_input(
    controller: &agent_runtime::SessionController,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<bool, ErrorInput> {
    let sessions = controller.read_scope(
        project,
        &sdable_core::session::SessionReadScope::Change(change.clone()),
    )?;
    sessions
        .sessions_for_project(project)
        .iter()
        .filter(|session| session.change_id() == Some(change))
        .try_fold(false, |pending, session| -> Result<bool, ErrorInput> {
            let queue = sessions
                .message_queue(&session.id)
                .map_err(ErrorInput::message)?;
            Ok(pending
                || queue.paused
                || sessions.active_turn_for_session(&session.id).is_some()
                || sessions.subagent_is_active(&session.id)
                || queue.messages.iter().any(|message| {
                    matches!(
                        message.state,
                        sdable_core::session::QueueMessageState::Pending
                            | sdable_core::session::QueueMessageState::Suspended
                            | sdable_core::session::QueueMessageState::Dispatching
                            | sdable_core::session::QueueMessageState::Steering
                            | sdable_core::session::QueueMessageState::Uncertain
                    )
                }))
        })
}

#[cfg(test)]
pub(super) fn has_queued_session_work(
    sessions: &SessionStore,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<bool, ErrorInput> {
    sessions
        .sessions_for_project(project)
        .iter()
        .filter(|session| session.change_id() == Some(change))
        .try_fold(false, |pending, session| -> Result<bool, ErrorInput> {
            let queue = sessions
                .message_queue(&session.id)
                .map_err(ErrorInput::message)?;
            Ok(pending
                || sessions.active_turn_for_session(&session.id).is_some()
                || sessions.subagent_is_active(&session.id)
                || queue.messages.iter().any(|m| {
                    matches!(
                        m.state,
                        sdable_core::session::QueueMessageState::Pending
                            | sdable_core::session::QueueMessageState::Dispatching
                            | sdable_core::session::QueueMessageState::Uncertain
                    )
                }))
        })
}
