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
        #[cfg(test)]
        CLOSING_LOCKED.with(|hook| {
            if let Some(hook) = hook.borrow_mut().take() {
                hook();
            }
        });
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

#[cfg(test)]
thread_local! {
    static CLOSING_LOCKED: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = Default::default();
}
#[cfg(test)]
impl SessionController {
    pub(crate) fn on_closing_admission_locked(hook: impl FnOnce() + 'static) {
        CLOSING_LOCKED.with(|slot| *slot.borrow_mut() = Some(Box::new(hook)));
    }
}
