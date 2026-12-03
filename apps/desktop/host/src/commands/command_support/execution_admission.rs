use super::*;

pub(in crate::commands) struct ProjectExecutionStartGuard {
    registry: Arc<Mutex<ExecutionRegistry>>,
    project_id: ProjectId,
    change_id: Option<sdable_core::authority::ChangeId>,
}

impl ProjectExecutionStartGuard {
    pub(in crate::commands) fn owns_change(
        &self,
        registry: &Arc<Mutex<ExecutionRegistry>>,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) -> bool {
        Arc::ptr_eq(&self.registry, registry)
            && &self.project_id == project
            && self.change_id.as_ref() == Some(change)
    }
}
impl Drop for ProjectExecutionStartGuard {
    fn drop(&mut self) {
        if let Ok(mut registry) = self.registry.lock() {
            registry.finish_scoped_start(&self.project_id, self.change_id.as_ref());
        }
    }
}
pub(in crate::commands) fn begin_project_execution_start(
    state: &RegistryState,
    project_id: &ProjectId,
) -> Result<ProjectExecutionStartGuard, ErrorInput> {
    begin_execution_start(state, project_id, None, false)
}

pub(in crate::commands) async fn begin_queued_session_start(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: Option<&sdable_core::authority::ChangeId>,
) -> Result<Arc<ProjectExecutionStartGuard>, ErrorInput> {
    let Some(change_id) = change_id.cloned() else {
        return begin_project_execution_start(state, project_id).map(Arc::new);
    };
    let app = state.app_handle.clone();
    let project = project_id.clone();
    control_plane::blocking::run("Queued Session admission", move || {
        let state = app.state::<RegistryState>();
        begin_execution_start(&state, &project, Some(&change_id), false).map(Arc::new)
    })
    .await
}

pub(in crate::commands) async fn begin_scoped_execution_start(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: Option<&sdable_core::authority::ChangeId>,
) -> Result<Arc<ProjectExecutionStartGuard>, ErrorInput> {
    let app = state.app_handle.clone();
    let project = project_id.clone();
    let change = change_id.cloned();
    control_plane::blocking::run("Execution start admission", move || {
        let state = app.state::<RegistryState>();
        begin_scoped_execution_start_sync(&state, &project, change.as_ref()).map(Arc::new)
    })
    .await
}

fn begin_scoped_execution_start_sync(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: Option<&sdable_core::authority::ChangeId>,
) -> Result<ProjectExecutionStartGuard, ErrorInput> {
    let guard = begin_execution_start(state, project_id, change_id, false)?;
    let workspace = super::super::workspace_resolution::scoped_execution_workspace(
        state, project_id, change_id,
    )?;
    state.git.execute_sync(|git| {
        git.ensure_workspace_writer_admission(&workspace)
            .map_err(ErrorInput::source)
    })?;
    Ok(guard)
}

fn begin_execution_start(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: Option<&sdable_core::authority::ChangeId>,
    recovery: bool,
) -> Result<ProjectExecutionStartGuard, ErrorInput> {
    state.exit_coordinator.admit(|| {
        let mut registry = state
            .execution_registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?;
        if change_id.is_some_and(|change| registry.closing_accepts.contains(&(project_id.clone(), change.clone()))) {
            return Err("Accept resource closure is pending; observe or explicitly recover the original acceptance".into());
        }
        register_start(&mut registry, project_id, change_id, recovery)
    })?;
    Ok(ProjectExecutionStartGuard {
        registry: Arc::clone(&state.execution_registry),
        project_id: project_id.clone(),
        change_id: change_id.cloned(),
    })
}

fn register_start(
    registry: &mut ExecutionRegistry,
    project_id: &ProjectId,
    change_id: Option<&sdable_core::authority::ChangeId>,
    recovery: bool,
) -> Result<(), ErrorInput> {
    if recovery && change_id.is_some_and(|change| registry.has_change_starts(project_id, change)) {
        return Err("Original Change execution is still starting".into());
    }
    registry.begin_scoped_start(project_id, change_id)
}

pub(in crate::commands) async fn begin_recovery_execution_start(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
) -> Result<Arc<ProjectExecutionStartGuard>, ErrorInput> {
    let app = state.app_handle.clone();
    let project = project_id.clone();
    let change = change_id.clone();
    control_plane::blocking::run("Recovery execution admission", move || {
        let state = app.state::<RegistryState>();
        let guard = begin_execution_start(&state, &project, Some(&change), true)?;
        let workspace = super::super::workspace_resolution::scoped_execution_workspace(
            &state,
            &project,
            Some(&change),
        )?;
        state.git.execute_sync(|git| {
            git.ensure_workspace_writer_admission(&workspace)
                .map_err(ErrorInput::source)
        })?;
        Ok(Arc::new(guard))
    })
    .await
}

pub(in crate::commands) async fn wait_for_project_execution_starts(
    state: &RegistryState,
    project_id: &ProjectId,
) -> Result<(), ErrorInput> {
    let changed = {
        let registry = state.execution_registry.lock().map_err(|_| "execution registry lock poisoned")?;
        Arc::clone(&registry.start_changed_async)
    };
    loop {
        let released = changed.notified();
        let starting = state.execution_registry.lock()
            .map_err(|_| "execution registry lock poisoned")?.has_starts(project_id);
        if !starting {
            return Ok(());
        }
        released.await;
    }
}

pub(in crate::commands) async fn wait_for_change_execution_starts(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
) -> Result<(), ErrorInput> {
    wait_for_change_starts(
        Arc::clone(&state.execution_registry),
        project_id.clone(),
        change_id.clone(),
    )
    .await
}

async fn wait_for_change_starts(
    execution_registry: Arc<Mutex<ExecutionRegistry>>,
    project_id: ProjectId,
    change_id: sdable_core::authority::ChangeId,
) -> Result<(), ErrorInput> {
    let changed = {
        let registry = execution_registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?;
        Arc::clone(&registry.start_changed_async)
    };
    loop {
        let released = changed.notified();
        let starting = execution_registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?
            .has_change_starts(&project_id, &change_id);
        if !starting {
            return Ok(());
        }
        released.await;
    }
}

#[cfg(test)]
mod tests;
