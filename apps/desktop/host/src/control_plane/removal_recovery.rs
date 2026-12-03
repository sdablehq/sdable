use super::*;
use std::sync::Arc;
use tauri::Manager;

#[derive(Clone)]
pub(crate) struct RemovalReceiptContext {
    app: tauri::AppHandle,
    project: ProjectId,
    lifecycle: Arc<project_handle::ProjectLifecycle>,
}
impl RemovalReceiptContext {
    pub(crate) fn new(
        app: tauri::AppHandle,
        project: ProjectId,
        lifecycle: Arc<project_handle::ProjectLifecycle>,
    ) -> Self {
        Self {
            app,
            project,
            lifecycle,
        }
    }
}
impl ActionReceiptContext for RemovalReceiptContext {
    fn retain(&self) -> Arc<dyn ActionReceiptContext> {
        Arc::new(self.clone())
    }
    fn change(&self) -> &change::ChangeController {
        &self.app.state::<RegistryState>().inner().change
    }
    fn next_identity(&self) -> u64 {
        ActionReceiptContext::next_identity(self.app.state::<RegistryState>().inner())
    }
    fn recovery_lifecycle(&self) -> Option<&Arc<project_handle::ProjectLifecycle>> {
        Some(&self.lifecycle)
    }
    fn publish(&self, execution: &ActionExecution) {
        if execution.project_id != self.project {
            return;
        }
        let state = self.app.state::<RegistryState>();
        if let Err(error) = state
            .action_journal
            .append_recovery(execution, &self.lifecycle)
        {
            self.report(
                sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(error),
            );
        }
        let _ = self.app.emit("sdable-action-execution-progress", execution);
    }
    fn report(&self, error: sdable_core::error::ScopedError) {
        task_supervisor::report(&self.app, error);
    }
}
