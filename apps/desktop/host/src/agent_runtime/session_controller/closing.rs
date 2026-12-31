use super::*;

impl SessionController {
    pub(crate) fn with_closing_sessions<T>(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
        permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
        save: impl FnOnce(&mut SessionStoreGuard, &dyn Fn(&SessionId) -> bool) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let turns = self
            .active_turns
            .lock()
            .map_err(|_| "Session Controller turn lock poisoned")?;
        let scope = sdable_core::session::SessionReadScope::Change(change.clone());
        let closing = |id: &SessionId| turns.values().any(|turn| turn.session_id == *id);
        match permit {
            Some(permit) => self.with_scope_continuation_owned(
                project,
                &scope,
                permit,
                |sessions| save(sessions, &closing),
            ),
            None => self.with_scope_owned(project, &scope, |sessions| save(sessions, &closing)),
        }
    }
}
