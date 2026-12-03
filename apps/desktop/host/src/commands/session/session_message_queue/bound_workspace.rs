use super::*;
use sdable_core::authority::{ChangeRecord, WorkspaceState};
use sdable_core::error::{ErrorInput, ErrorScope};
use sdable_core::session::{AgentSession, SessionId, SessionStore, TurnId};
use std::path::Path;

pub(super) fn require_available_for_input(
    state: &RegistryState,
    id: &SessionId,
    turn: &TurnId,
) -> Result<(), ErrorInput> {
    let store = state.sessions.read_queue_projection(id)?;
    if store.queued_message(id, turn).is_some() {
        return Ok(());
    }
    require_available(state, &store, id)
}

fn require_available(
    state: &RegistryState,
    store: &SessionStore,
    id: &SessionId,
) -> Result<(), ErrorInput> {
    let session = store.session(id).ok_or("agent session not found")?;
    if session.provider_binding().is_none() {
        return Ok(());
    }
    let Some(change_id) = session.change_id().cloned() else {
        return Ok(());
    };
    let project = session.project_id.clone();
    let change = state.change.authority.read_owned(&project, |authority| {
        authority
            .change(&project, &change_id)
            .map_err(ErrorInput::from)
    })?;
    let source = super::super::workspace_resolution::registered_project_source(state, &project)?;
    let invalid = confirmed_invalid(&session, &change, &source, |workspace_id| {
        state.git.execute_sync(|git| {
            git.observe_workspace_availability(&source, workspace_id)
                .map_err(ErrorInput::source)
        })
    })?;
    if invalid {
        Err(unavailable(&session, &change))
    } else {
        Ok(())
    }
}

fn confirmed_invalid(
    session: &AgentSession,
    change: &ChangeRecord,
    source: &Path,
    availability: impl FnOnce(&str) -> Result<crate::git::WorkspaceAvailability, ErrorInput>,
) -> Result<bool, ErrorInput> {
    let Some((_, bound)) = session.provider_binding() else {
        return Ok(false);
    };
    let Some(workspace_id) = change.workspace.id.as_ref().map(|id| id.as_str()) else {
        return Ok(false);
    };
    let expected = crate::git::workspace_path(source, workspace_id).map_err(ErrorInput::source)?;
    if Path::new(bound) != expected.as_path() {
        return Ok(false);
    }
    match change.workspace.state {
        WorkspaceState::Removed => Ok(true),
        WorkspaceState::Active => Ok(matches!(
            availability(workspace_id)?,
            crate::git::WorkspaceAvailability::Missing { .. }
        )),
        WorkspaceState::Planned => Ok(false),
    }
}

fn unavailable(session: &AgentSession, change: &ChangeRecord) -> ErrorInput {
    let mut error = ErrorScope::named("enqueue_session_message").message(
        "The Workspace bound to this Session was reclaimed or is no longer available; the conversation and its earlier queue were preserved",
    );
    error.context = serde_json::json!({
        "sessionId": session.id.as_str(),
        "changeId": change.id.as_str(),
        "workspace": session.provider_workspace,
    });
    error.into()
}

#[cfg(test)]
#[path = "bound_workspace_tests.rs"]
mod tests;
