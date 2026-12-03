use super::*;

pub(in crate::commands) struct SaveOwner {
    registry: Arc<Mutex<crate::ExecutionRegistry>>,
    key: (ProjectId, String),
    admitted: Arc<std::sync::OnceLock<()>>,
    pub(super) continuation: Option<crate::control_plane::project_handle::ProjectContinuation>,
}
impl SaveOwner {
    pub(in crate::commands) fn permit(
        &self,
    ) -> Result<&crate::control_plane::project_handle::ProjectContinuation, ErrorInput> {
        self.continuation
            .as_ref()
            .ok_or_else(|| ErrorInput::message("Definition save owner has no continuation"))
    }
    pub(in crate::commands) fn mark_admission_finished(&self) {
        let _ = self.admitted.set(());
    }

    #[cfg(test)]
    pub(in crate::commands) fn with_session<T>(
        &self,
        sessions: &agent_runtime::SessionController,
        session: &SessionId,
        write: impl FnOnce(&mut agent_runtime::SessionStoreGuard) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        sessions.with_scope_continuation_owned(
            &self.key.0,
            &sdable_core::session::SessionReadScope::Session(session.clone()),
            self.permit()?,
            write,
        )
    }
    pub(in crate::commands) fn acquire_owned(
        registry: &Arc<Mutex<crate::ExecutionRegistry>>,
        sessions: &agent_runtime::SessionController,
        project: &ProjectId,
        command: &str,
    ) -> Result<Option<Self>, ErrorInput> {
        let mut registry_guard = registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?;
        let owner = Self::acquire_locked(registry, &mut registry_guard, project, command)?;
        let Some(mut owner) = owner else {
            return Ok(None);
        };
        let access = sessions.admit_project_continuation(project);
        drop(registry_guard);
        let (permit, _) = access?;
        owner.continuation = Some(permit);
        Ok(Some(owner))
    }
    fn acquire_locked(
        registry: &Arc<Mutex<crate::ExecutionRegistry>>,
        guard: &mut crate::ExecutionRegistry,
        project: &ProjectId,
        command: &str,
    ) -> Result<Option<Self>, ErrorInput> {
        let key = (project.clone(), command.to_owned());
        if guard.definition_save_owners.contains_key(&key) {
            return Ok(None);
        }
        guard.begin_scoped_start(project, None)?;
        let admitted = Arc::new(std::sync::OnceLock::new());
        guard.definition_save_owners.insert(key.clone(), Arc::clone(&admitted));
        Ok(Some(Self {
            registry: Arc::clone(registry),
            key,
            admitted,
            continuation: None,
        }))
    }
}
impl Drop for SaveOwner {
    fn drop(&mut self) {
        if let Some(permit) = &self.continuation {
            permit.revoke();
        }
        if let Ok(mut registry) = self.registry.lock() {
            registry.definition_save_owners.remove(&self.key);
            registry.finish_scoped_start(&self.key.0, None);
        }
        self.mark_admission_finished();
    }
}
