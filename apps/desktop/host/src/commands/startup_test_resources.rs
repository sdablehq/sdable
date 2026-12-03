use sdable_core::error::ErrorInput;
use sdable_core::runtime::{AttemptRuntimeBasis, AttemptServiceBinding, ProjectStartupTestRun};
use std::{
    collections::HashMap,
    path::Path,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

static ACTIVE: OnceLock<Mutex<HashMap<String, (String, Arc<AtomicBool>)>>> = OnceLock::new();
pub(super) struct TestLease(String, Arc<AtomicBool>);
impl TestLease {
    pub(super) fn cancelling(project: &str) -> bool {
        ACTIVE
            .get_or_init(Mutex::default)
            .lock()
            .ok()
            .and_then(|active| {
                active
                    .get(project)
                    .map(|(_, cancelled)| cancelled.load(Ordering::SeqCst))
            })
            .unwrap_or(false)
    }
    pub(super) fn active(project: &str) -> bool {
        ACTIVE
            .get_or_init(Mutex::default)
            .lock()
            .map(|set| set.contains_key(project))
            .unwrap_or(true)
    }
    pub(super) fn acquire(project: &str) -> Result<Self, ErrorInput> {
        let mut active = ACTIVE
            .get_or_init(Mutex::default)
            .lock()
            .map_err(|_| "Startup test lock poisoned")?;
        if active.contains_key(project) {
            return Err("This project startup test is already running".into());
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        active.insert(project.to_string(), (String::new(), cancelled.clone()));
        Ok(Self(project.to_string(), cancelled))
    }
    pub(super) fn bind(&self, run_id: &str) -> Result<(), ErrorInput> {
        let mut active = ACTIVE
            .get_or_init(Mutex::default)
            .lock()
            .map_err(|_| "Startup test lock poisoned")?;
        active
            .get_mut(&self.0)
            .ok_or("Startup test is not running")?
            .0 = run_id.into();
        Ok(())
    }
    pub(super) fn request_cancel(project: &str, run_id: &str) -> Result<(), ErrorInput> {
        let active = ACTIVE
            .get_or_init(Mutex::default)
            .lock()
            .map_err(|_| "Startup test lock poisoned")?;
        let (id, cancelled) = active.get(project).ok_or("Startup test is not running")?;
        if id != run_id {
            return Err("Startup test identity changed; refresh before cancelling".into());
        }
        cancelled.store(true, Ordering::SeqCst);
        Ok(())
    }
    pub(super) fn check(&self) -> Result<(), ErrorInput> {
        if self.1.load(Ordering::SeqCst) {
            Err("Startup test cancelled by user".into())
        } else {
            Ok(())
        }
    }
}
impl Drop for TestLease {
    fn drop(&mut self) {
        if let Ok(mut active) = ACTIVE.get_or_init(Mutex::default).lock() {
            active.remove(&self.0);
        }
    }
}

pub(crate) fn bindings(run: &ProjectStartupTestRun) -> Vec<AttemptServiceBinding> {
    let Some(path) = run.workspace_path.as_ref() else {
        return vec![];
    };
    let basis = AttemptRuntimeBasis {
        project_id: run.project_id.clone(),
        change_id: format!("test:{}", run.id).into(),
        attempt_id: format!("test:{}", run.id).into(),
        runtime_revision: 1,
        selection_revision: 1,
        selected_service_ids: run.selected_service_ids.clone(),
        effective_services: run.nodes.iter().map(|n| n.service.clone()).collect(),
        node_runtime_basis: Some(run.node_runtime_basis.clone()),
        digest: format!("test:{}", run.id),
        created_at_ms: run.started_at_ms,
    };
    run.nodes
        .iter()
        .map(|node| AttemptServiceBinding::new(&basis, &node.service, path.clone()))
        .collect()
}

fn stop_all(
    count: usize,
    mut stop: impl FnMut(usize) -> Result<(), ErrorInput>,
) -> Result<(), ErrorInput> {
    let failures = (0..count)
        .rev()
        .filter_map(|index| stop(index).err())
        .collect::<Vec<_>>();
    if failures.is_empty() {
        Ok(())
    } else {
        Err(ErrorInput::combined("Startup cleanup failed", failures))
    }
}

pub(super) fn cleanup(
    git: &crate::git::GitSession,
    providers: &crate::preview_provider::PreviewProviderRegistry,
    run: &ProjectStartupTestRun,
    source: &Path,
) -> Result<(), ErrorInput> {
    let Some(path) = run.workspace_path.as_ref() else {
        return if run.workspace_cleanup.is_none() {
            Ok(())
        } else {
            Err("Startup test lost its original Workspace path binding; retaining resources".into())
        };
    };
    let git = git
        .with_business_scope(run.project_id.clone(), None)
        .with_step(&run.id);
    let bindings = bindings(run);
    crate::preview_startup::cleanup_workspace(
        path,
        || {
            stop_all(bindings.len(), |index| {
                providers.stop(&bindings[index]).map(|_| ())
            })
        },
        || {
            let basis = run
                .workspace_cleanup
                .as_ref()
                .ok_or("Startup test has no original cleanup commit; retaining its resources")?;
            let expected = crate::git::workspace_path(source, &basis.workspace_id)
                .map_err(ErrorInput::source)?;
            if basis.workspace_id != run.id || path != &expected {
                return Err(
                    "Startup test cleanup differs from its original Workspace binding".into(),
                );
            }
            git.remove_workspace_with_basis(source, basis)
                .map_err(ErrorInput::source)
        },
    )
}

#[cfg(test)]
mod tests;
