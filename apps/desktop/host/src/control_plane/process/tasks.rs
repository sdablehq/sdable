use crate::control_plane::task_supervisor::{
    SubmitRejected, TaskLifetime, TaskOutcome, TaskSupervisor,
};
use sdable_core::error::{ErrorInput, ErrorScope, ScopedError};
use std::{
    future::Future,
    sync::{Arc, LazyLock},
};

static TASKS: LazyLock<Arc<TaskSupervisor>> = LazyLock::new(|| {
    Arc::new_cyclic(|weak: &std::sync::Weak<TaskSupervisor>| {
        let weak = weak.clone();
        TaskSupervisor::new(
            tauri::async_runtime::handle().inner().clone(),
            move || {
                if let Some(owner) = weak.upgrade() {
                    owner.poll();
                }
            },
            report,
        )
    })
});

pub(crate) fn report(mut error: ScopedError) {
    if !crate::control_plane::resource_closing::ResourceClosing::in_scoped(&error) {
        crate::runtime_log::host_diagnostics::record(&mut error);
    }
}

pub(super) fn outcome<T>(result: Result<T, ErrorInput>) -> TaskOutcome<Result<T, ErrorInput>> {
    match result {
        Ok(value) => TaskOutcome::infallible(Ok(value)),
        Err(error) => {
            let primary = ErrorScope::named("processTaskFailed").capture(error);
            TaskOutcome::with_primary(Err(primary.clone().into()), Some(primary))
        }
    }
}

pub(super) fn try_submit<T, F, S, SF>(
    operation: &'static str,
    lifetime: TaskLifetime,
    work: F,
    settle: S,
) -> Result<(), SubmitRejected<F, S>>
where
    T: Send + 'static,
    F: Future<Output = TaskOutcome<T>> + Send + 'static,
    S: FnOnce(Result<T, ScopedError>) -> SF + Send + 'static,
    SF: Future<Output = Result<(), ScopedError>> + Send + 'static,
{
    TASKS.try_submit(operation, lifetime, work, settle)
}

pub(super) fn try_submit_blocking<T, F, S, SF>(
    operation: &'static str,
    lifetime: TaskLifetime,
    work: F,
    settle: S,
) -> Result<(), SubmitRejected<F, S>>
where
    T: Send + 'static,
    F: FnOnce() -> TaskOutcome<T> + Send + 'static,
    S: FnOnce(Result<T, ScopedError>) -> SF + Send + 'static,
    SF: Future<Output = Result<(), ScopedError>> + Send + 'static,
{
    TASKS.try_submit_blocking(operation, lifetime, work, settle)
}

#[cfg(test)]
pub(crate) async fn finish(budget: std::time::Duration) -> Result<(), ErrorInput> {
    TASKS.finish_all(budget).await
}

pub(crate) async fn wait_settled(
    deadline: std::time::Instant,
) -> crate::control_plane::shutdown::CloseReport {
    TASKS.settlement_report(deadline, true).await
}
