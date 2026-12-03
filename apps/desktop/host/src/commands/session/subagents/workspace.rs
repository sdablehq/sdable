use super::*;
use sdable_core::error::ErrorInput;
use std::path::Path;

pub(super) fn parent_workspace(
    state: &RegistryState,
    parent: &sdable_core::session::AgentSession,
    source_turn_id: &sdable_core::session::TurnId,
    _output_locale: sdable_core::session_context::OutputLocale,
) -> Result<PathBuf, ErrorInput> {
    let actual = state
        .sessions
        .active_turn_workspace(&parent.id, source_turn_id)?;
    let current = super::super::workspace_resolution::session_execution_workspace(state, parent)?;
    require_same_workspace(&actual, &current)?;
    Ok(actual)
}

pub(crate) fn require_child_workspace(
    session: &sdable_core::session::AgentSession,
    cwd: &Path,
) -> Result<(), ErrorInput> {
    if session.parent_session_id.is_none() {
        return Ok(());
    }
    let bound = session
        .delegated_workspace
        .as_ref()
        .ok_or("Child workspace binding is unavailable; it cannot be silently recreated")?;
    require_same_workspace(Path::new(bound), cwd)
}

fn require_same_workspace(bound: &Path, current: &Path) -> Result<(), ErrorInput> {
    let actual = current.canonicalize().map_err(|error| {
        let detail = format!("Delegated workspace is unavailable: {error}");
        ErrorInput::from(error).context(detail)
    })?;
    if !actual.is_dir() || actual != bound {
        return Err(agents::tool_rejection(
            "The workspace changed since this Turn or subagent was accepted; continue from a matching parent workspace",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
