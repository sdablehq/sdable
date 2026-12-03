use super::*;
use crate::RegistryState;
use sdable_core::{
    acceptance::AcceptProgress,
    action::{ActionExecution, ActionKey},
    error::ErrorScope,
};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AcceptObservation {
    pub request_command_id: String,
    pub progress: AcceptProgress,
    pub closing_state: sdable_core::acceptance::AcceptClosingState,
    pub closing_observation: Option<sdable_core::acceptance::AcceptClosing>,
    pub action_execution: Option<ActionExecution>,
    pub observation_revision: u64,
}

pub(crate) fn assemble(
    progress: AcceptProgress,
    request: &str,
    actions: Option<&ActionStore>,
    revision: u64,
) -> Option<AcceptObservation> {
    let selected = actions.map(|store| store.executions_for_project(&progress.project_id));
    assemble_selected(progress, request, selected.as_deref(), revision)
}

pub(crate) fn assemble_selected(
    progress: AcceptProgress,
    request: &str,
    actions: Option<&[ActionExecution]>,
    revision: u64,
) -> Option<AcceptObservation> {
    let matching = actions
        .map(|actions| {
            actions
                .iter()
                .filter(|action| {
                    action.kind == ActionKey::AcceptChange
                        && action.change_id.as_ref() == Some(&progress.change_id)
                        && action.source_command_id.as_deref() == Some(request)
                        && action.accept_command_id() == Some(progress.command_id.as_str())
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if request != progress.command_id && matching.is_empty() {
        return None;
    }
    let action_execution = if matching.len() == 1 {
        matching[0].observe_accept_progress(&progress)
    } else {
        None
    };
    Some(AcceptObservation {
        request_command_id: request.into(),
        closing_state: progress.closing_state(),
        closing_observation: None,
        progress,
        action_execution,
        observation_revision: revision,
    })
}

fn report(state: &RegistryState, error: ErrorInput) {
    super::super::task_supervisor::report(
        &state.app_handle,
        ErrorScope::named("errorHandlingFailed").capture(error),
    );
}

pub(crate) fn read(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
    request: &str,
) -> Result<Option<AcceptObservation>, ErrorInput> {
    read_with_continuation(state, project, change, request, None)
}

fn read_with_continuation(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
    request: &str,
    permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
) -> Result<Option<AcceptObservation>, ErrorInput> {
    let read = |authority: &sdable_core::authority_storage::AuthorityRepository, order: u64| {
        let (progress, actions) =
            authority.accept_observation_snapshot(project, change, request)?;
        Ok((progress, actions, order))
    };
    let (progress, actions, order) = match permit {
        Some(permit) => state.change.authority.read_owned_ordered_continuation(
            project,
            permit,
            &state.projection_revision,
            read,
        )?,
        None => {
            state
                .change
                .authority
                .read_owned_ordered(project, &state.projection_revision, read)?
        }
    };
    let Some(progress) = progress else {
        return Ok(None);
    };
    let mut result = assemble_selected(progress, request, Some(&actions), order);
    if let Some(observation) = result.as_mut() {
        attach_live_closing(state, observation);
    }
    Ok(result)
}

pub(crate) fn committed_with_continuation(
    state: &RegistryState,
    request: &str,
    progress: AcceptProgress,
    permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
) -> AcceptObservation {
    let observed = (|| -> Result<_, ErrorInput> {
        let read = |authority: &sdable_core::authority_storage::AuthorityRepository, order: u64| {
            let current = authority
                .accept_progress(&progress.change_id)?
                .filter(|current| current.command_id == progress.command_id)
                .unwrap_or_else(|| progress.clone());
            let actions = authority.actions_for_accept(
                &progress.project_id, &progress.change_id, &progress.command_id,
            );
            Ok((current, actions, order))
        };
        match permit {
            Some(permit) => state.change.authority.read_owned_ordered_continuation(
                &progress.project_id,
                permit,
                &state.projection_revision,
                read,
            ),
            None => state.change.authority.read_owned_ordered(
                &progress.project_id,
                &state.projection_revision,
                read,
            ),
        }
    })();
    let (current, actions, revision, diagnostic) = match observed {
        Ok((current, Ok(actions), order)) => (current, Some(actions), order, None),
        Ok((current, Err(error), order)) => (current, None, order, Some(error.into())),
        Err(error) => (
            progress,
            None,
            state.next_projection_revision(),
            Some(error),
        ),
    };
    let mut observation = assemble_selected(current.clone(), request, actions.as_deref(), revision)
        .unwrap_or_else(|| AcceptObservation {
            request_command_id: request.into(),
            closing_state: current.closing_state(),
            closing_observation: None,
            progress: current,
            action_execution: None,
            observation_revision: revision,
        });
    attach_live_closing(state, &mut observation);
    if let Some(error) = diagnostic {
        report(state, error);
    }
    observation
}

pub(crate) fn attach_live_closing(state: &RegistryState, observation: &mut AcceptObservation) {
    if observation.closing_state == sdable_core::acceptance::AcceptClosingState::Observing {
        match crate::commands::acceptance_execution::active(
            state,
            &observation.progress.project_id,
            &observation.progress.change_id,
        ) {
            Ok(owner) => project_execution_owner(observation, owner.is_some()),
            Err(error) => report(state, error),
        }
    }
    if observation.closing_state == sdable_core::acceptance::AcceptClosingState::Closed {
        return;
    }
    if let Some(previous) = observation.progress.closing.as_ref() {
        observation.closing_observation =
            Some(match state.sessions.observe_session_closing(previous) {
                Ok(current) => current,
                Err(error) => {
                    report(state, error);
                    previous.clone()
                }
            });
    }
}

fn project_execution_owner(observation: &mut AcceptObservation, owner_present: bool) {
    if !owner_present
        && observation.closing_state == sdable_core::acceptance::AcceptClosingState::Observing
    {
        observation.closing_state = sdable_core::acceptance::AcceptClosingState::AwaitingDecision;
        if observation.action_execution.as_ref().is_some_and(|action| {
            matches!(
                action.status,
                sdable_core::action::ActionStatus::Active
                    | sdable_core::action::ActionStatus::NeedsInput
            )
        }) {
            observation.action_execution = None;
        }
    }
}

#[cfg(test)]
mod tests;

pub(crate) fn publish(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
    request: &str,
) {
    publish_with_continuation(state, project, change, request, None);
}

pub(crate) fn publish_with_continuation(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
    request: &str,
    permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
) {
    use tauri::Emitter;
    match read_with_continuation(state, project, change, request, permit) {
        Ok(Some(observation)) => {
            let _ = state
                .app_handle
                .emit("sdable-accept-observation", observation);
        }
        Ok(None) => {}
        Err(error) => report(state, error),
    }
}
