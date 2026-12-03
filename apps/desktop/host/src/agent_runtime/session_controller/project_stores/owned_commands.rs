use super::*;

impl SessionController {
    pub(crate) fn with_scope_owned<T>(
        &self,
        project: &ProjectId,
        scope: &SessionReadScope,
        write: impl FnOnce(&mut SessionStoreGuard) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let mut guard = self.lock_scope(project, scope)?;
        write(&mut guard)
    }
    pub(crate) fn with_scope_continuation_owned<T>(
        &self,
        project: &ProjectId,
        scope: &SessionReadScope,
        permit: &crate::control_plane::project_handle::ProjectContinuation,
        write: impl FnOnce(&mut SessionStoreGuard) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let mut guard = self.lock_continuation_scope(project, scope, permit)?;
        write(&mut guard)
    }
    pub(crate) fn with_scope_recovery_owned<T>(
        &self,
        project: &ProjectId,
        scope: &SessionReadScope,
        lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
        write: impl FnOnce(&mut SessionStoreGuard) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let mut guard = self.lock_writer_scope_with_recovery(project, scope, lifecycle)?;
        write(&mut guard)
    }
    pub(crate) fn with_session_owned<T>(
        &self,
        session: &SessionId,
        write: impl FnOnce(&mut SessionStoreGuard) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.with_scope_owned(
            &self.session_owner(session)?,
            &SessionReadScope::Session(session.clone()),
            write,
        )
    }
    pub(crate) fn with_family_owned<T>(
        &self,
        session: &SessionId,
        write: impl FnOnce(&mut SessionStoreGuard) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.with_scope_owned(
            &self.session_owner(session)?,
            &SessionReadScope::Family(session.clone()),
            write,
        )
    }
    pub(crate) fn with_turn_owned<T>(
        &self,
        turn: &sdable_core::session::TurnId,
        write: impl FnOnce(&mut SessionStoreGuard) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let (owner, scope) = self.turn_session_scope(turn)?;
        self.with_scope_owned(&owner, &scope, |guard| {
            Self::validate_turn_route(guard, turn)?;
            write(guard)
        })
    }
    pub(crate) fn with_turn_state_owned<T>(
        &self,
        turn: &sdable_core::session::TurnId,
        write: impl FnOnce(&mut SessionStoreGuard) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let owner = self
            .owners
            .lock()
            .turn_project(turn)
            .ok_or_else(|| format!("Turn is unavailable: {}", turn.as_str()))
            .map_err(ErrorInput::message)?;
        self.with_scope_owned(&owner, &SessionReadScope::Turn(turn.clone()), write)
    }
    pub(crate) fn with_change_owned<T>(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
        write: impl FnOnce(&mut SessionStoreGuard) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.with_scope_owned(project, &SessionReadScope::Change(change.clone()), write)
    }
    pub(crate) fn with_read_marker_owned<T>(
        &self,
        session: &SessionId,
        command: &str,
        write: impl FnOnce(&mut SessionStoreGuard) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.with_scope_owned(
            &self.session_owner(session)?,
            &SessionReadScope::ReadMarker {
                session: session.clone(),
                command: command.into(),
            },
            write,
        )
    }
    pub(crate) fn session_owner(&self, session: &SessionId) -> Result<ProjectId, ErrorInput> {
        self.owners
            .lock()
            .session_project(session)
            .ok_or_else(|| {
                ErrorInput::message(format!("Session is unavailable: {}", session.as_str()))
            })
    }
}
