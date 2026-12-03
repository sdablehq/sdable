use super::command_support::{QUIESCENCE_WAIT, wait_for_execution_admission};
use super::*;
use sdable_core::authority::ChangeId;
use sdable_core::error::ErrorInput;

pub(super) struct ProjectionFence {
    registry: Arc<Mutex<ExecutionRegistry>>,
    key: (ProjectId, ChangeId),
}
impl Drop for ProjectionFence {
    fn drop(&mut self) {
        if let Ok(mut registry) = self.registry.lock() {
            registry.revising_changes.remove(&self.key);
        }
    }
}

pub(super) fn acquire(
    execution_registry: &Arc<Mutex<ExecutionRegistry>>,
    sessions: &agent_runtime::SessionController,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<ProjectionFence, ErrorInput> {
    acquire_for(
        execution_registry,
        sessions,
        project,
        change,
        "Definition projection",
    )
}

pub(super) fn acquire_for(
    execution_registry: &Arc<Mutex<ExecutionRegistry>>,
    sessions: &agent_runtime::SessionController,
    project: &ProjectId,
    change: &ChangeId,
    operation: &str,
) -> Result<ProjectionFence, ErrorInput> {
    acquire_inner(
        execution_registry,
        sessions,
        project,
        change,
        operation,
        None,
    )
}

pub(super) fn acquire_owned(
    execution_registry: &Arc<Mutex<ExecutionRegistry>>,
    sessions: &agent_runtime::SessionController,
    project: &ProjectId,
    change: &ChangeId,
    command: &str,
    permit: &crate::control_plane::project_handle::ProjectContinuation,
) -> Result<ProjectionFence, ErrorInput> {
    acquire_inner(
        execution_registry,
        sessions,
        project,
        change,
        "Definition projection",
        Some((command, permit)),
    )
}

pub(super) fn try_acquire(
    registry: &Arc<Mutex<ExecutionRegistry>>,
    sessions: &agent_runtime::SessionController,
    project: &ProjectId,
    change: &ChangeId,
    startup: Option<&super::command_support::ProjectExecutionStartGuard>,
) -> Result<Option<ProjectionFence>, ErrorInput> {
    let key = (project.clone(), change.clone());
    {
        let mut entry = registry.lock().map_err(|_| "execution registry lock poisoned")?;
        let owned_start = u32::from(startup.is_some_and(|owner| owner.owns_change(registry, project, change)));
        let starts = entry.starting_changes.get(&key).copied().unwrap_or_default();
        if entry.blocks_project_starts(project)
            || entry.is_change_stopping(project, change)
            || starts > owned_start
            || !entry.revising_changes.insert(key.clone())
        {
            return Ok(None);
        }
    }
    let fence = ProjectionFence { registry: Arc::clone(registry), key };
    let scope = sdable_core::session::SessionReadScope::Change(change.clone());
    let ids = sessions.read_scope(project, &scope)?
        .sessions_for_project(project).into_iter()
        .filter(|session| session.change_id() == Some(change))
        .map(|session| session.id).collect::<Vec<_>>();
    Ok((!sessions.any_session_active(&ids)).then_some(fence))
}

fn acquire_inner(
    execution_registry: &Arc<Mutex<ExecutionRegistry>>,
    sessions: &agent_runtime::SessionController,
    project: &ProjectId,
    change: &ChangeId,
    operation: &str,
    owner: Option<(
        &str,
        &crate::control_plane::project_handle::ProjectContinuation,
    )>,
) -> Result<ProjectionFence, ErrorInput> {
    let key = (project.clone(), change.clone());
    {
        let mut registry = execution_registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?;
        if let Some((command, _permit)) = owner {
            if !registry
                .definition_save_owners
                .contains_key(&(project.clone(), command.to_owned()))
            {
                return Err("Definition save owner is no longer active".into());
            }
        } else if registry.blocks_project_starts(project) {
            return Err("Project execution is stopping".into());
        }
        if registry.is_change_stopping(project, change) {
            return Err("Change execution is stopping".into());
        }
        if !registry.revising_changes.insert(key.clone()) {
            return Err("A Workspace material operation is already in progress".into());
        }
    }
    let fence = ProjectionFence {
        registry: Arc::clone(execution_registry),
        key,
    };
    if !wait_for_execution_admission(execution_registry, project, change) {
        return Err(
            sdable_core::error::ErrorScope::named("changeAuthorityRejected")
                .message(format!(
                    "{operation} requires confirmed execution-admission quiescence"
                ))
                .into(),
        );
    }
    let scope = sdable_core::session::SessionReadScope::Change(change.clone());
    let store = match owner {
        Some((_, permit)) => sessions.read_continuation_scope(project, &scope, permit)?,
        None => sessions.read_scope(project, &scope)?,
    };
    let session_ids = store
        .sessions_for_project(project)
        .into_iter()
        .filter(|session| session.change_id() == Some(change))
        .map(|session| session.id)
        .collect::<Vec<_>>();
    if !sessions.wait_for_sessions_inactive(&session_ids, QUIESCENCE_WAIT)? {
        return Err(
            sdable_core::error::ErrorScope::named("changeAuthorityRejected")
                .message(format!("{operation} requires confirmed writer quiescence"))
                .into(),
        );
    }
    Ok(fence)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_project_rejects_projection_before_registering_fence() {
        let project = ProjectId::from("closing".to_owned());
        let change = ChangeId::from("change".to_owned());
        let registry = Arc::new(Mutex::new(ExecutionRegistry::default()));
        registry
            .lock()
            .unwrap()
            .closing_projects
            .insert(project.clone());
        let sessions = agent_runtime::SessionController::new();
        assert!(acquire(&registry, &sessions, &project, &change).is_err());
        assert!(registry.lock().unwrap().revising_changes.is_empty());
    }
}
