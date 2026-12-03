use super::*;
use sdable_core::error::ErrorInput;

impl SessionTurnGuard {
    pub fn bind_workspace(&self, cwd: &Path) -> Result<(), ErrorInput> {
        let actual = cwd.canonicalize().map_err(|error| {
            let detail = format!("Turn workspace is unavailable: {error}");
            ErrorInput::from(error).context(detail)
        })?;
        if !actual.is_dir() {
            return Err("Turn workspace is not a directory".into());
        }
        let mut turns = self
            .controller
            .active_turns
            .lock()
            .map_err(|_| "Session Controller turn lock poisoned")?;
        let turn = turns
            .get_mut(&self.key)
            .filter(|turn| turn.turn_id == self.turn_id)
            .ok_or("Active Turn is unavailable")?;
        match turn.workspace.as_ref() {
            Some(existing) if existing != &actual => {
                Err("An active Turn cannot change workspace".into())
            }
            Some(_) => Ok(()),
            None => {
                turn.workspace = Some(actual);
                Ok(())
            }
        }
    }
}

impl SessionController {
    pub(crate) fn require_no_other_workspace_turn(
        &self,
        session: &SessionId,
        turn: &sdable_core::session::TurnId,
        workspace: &Path,
    ) -> Result<(), ErrorInput> {
        let turns = self
            .active_turns
            .lock()
            .map_err(|_| "Session Controller turn lock poisoned")?;
        let caller = turns
            .values()
            .find(|active| active.session_id == *session && active.turn_id == *turn)
            .ok_or("Caller Turn is no longer active")?;
        if caller.workspace.as_deref() != Some(workspace) {
            return Err("Caller Workspace changed".into());
        }
        if let Some(writer) = turns.values().find(|active| {
            !(active.session_id == *session && active.turn_id == *turn)
                && active.workspace.as_deref() == Some(workspace)
        }) {
            return Err(crate::agents::tool_rejection(format!(
                "Workspace writer {} / {} is still active; no synchronization was started",
                writer.session_id.as_str(),
                writer.turn_id.as_str()
            )));
        }
        Ok(())
    }

    pub fn active_turn_workspace(
        &self,
        session_id: &SessionId,
        turn_id: &sdable_core::session::TurnId,
    ) -> Result<PathBuf, ErrorInput> {
        self.active_turns
            .lock()
            .map_err(|_| "Session Controller turn lock poisoned")?
            .values()
            .find(|turn| &turn.session_id == session_id && &turn.turn_id == turn_id)
            .and_then(|turn| turn.workspace.clone())
            .ok_or_else(|| "Source Turn has no bound active workspace".into())
    }
}

#[cfg(test)]
mod tests;
