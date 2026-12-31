#![deny(unused_must_use)]

use crate::response::unwind;
use sdable_core::error::{ErrorInput, ErrorScope, ScopedError};
use std::{
    collections::HashMap,
    future::Future,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    task::{Context, Poll, Wake, Waker},
    time::Duration,
};
use tokio::task::{Id, JoinSet};

mod app;
pub(crate) use app::{install, report, report_component, report_retained, supervisor};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TaskLifetime {
    Work,
    Maintenance,
    Shutdown,
}

#[must_use = "A refused handoff still belongs to its original resource owner"]
pub(crate) struct SubmitRejected<F, S> {
    pub(crate) error: ScopedError,
    _work: F,
    _settle: S,
}

impl<F, S> std::fmt::Debug for SubmitRejected<F, S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SubmitRejected")
            .field("error", &self.error)
            .finish_non_exhaustive()
    }
}

#[must_use = "An owned task must deliver its result to the existing receiver"]
pub(crate) struct TaskOutcome<T> {
    value: T,
    primary: Option<ScopedError>,
}
impl<T> TaskOutcome<T> {
    pub(crate) fn infallible(value: T) -> Self {
        Self {
            value,
            primary: None,
        }
    }

    pub(crate) fn with_primary(value: T, primary: Option<ScopedError>) -> Self {
        Self { value, primary }
    }
}
impl<T> TaskOutcome<Result<T, ScopedError>> {
    pub(crate) fn from_scoped_result(value: Result<T, ScopedError>) -> Self {
        let primary = value.as_ref().err().cloned();
        Self { value, primary }
    }
}
struct Entry {
    operation: &'static str,
    lifetime: TaskLifetime,
}
#[derive(Default)]
struct Tasks {
    joins: JoinSet<Result<(), ScopedError>>,
    entries: HashMap<Id, Entry>,
}

pub(crate) struct TaskSupervisor {
    tasks: Mutex<Tasks>,
    runtime: tokio::runtime::Handle,
    wake: Arc<dyn Fn() + Send + Sync>,
    report: Arc<dyn Fn(ScopedError) + Send + Sync>,
    stopping_maintenance: AtomicBool,
    maintenance_stop: tokio::sync::Notify,
    polling: AtomicBool,
    poll_requested: AtomicBool,
}
struct PollingGuard<'a>(&'a AtomicBool);
impl Drop for PollingGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}
struct AppWake(Arc<dyn Fn() + Send + Sync>);
impl Wake for AppWake {
    fn wake(self: Arc<Self>) {
        (self.0)();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        (self.0)();
    }
}

impl TaskSupervisor {
    pub(crate) fn new(
        runtime: tokio::runtime::Handle,
        wake: impl Fn() + Send + Sync + 'static,
        report: impl Fn(ScopedError) + Send + Sync + 'static,
    ) -> Self {
        Self {
            tasks: Mutex::new(Tasks::default()),
            runtime,
            wake: Arc::new(wake),
            report: Arc::new(report),
            stopping_maintenance: AtomicBool::new(false),
            maintenance_stop: tokio::sync::Notify::new(),
            polling: AtomicBool::new(false),
            poll_requested: AtomicBool::new(false),
        }
    }

    pub(crate) fn submit<T, F, S, SF>(
        &self,
        operation: &'static str,
        lifetime: TaskLifetime,
        work: F,
        settle: S,
    ) -> Result<(), ScopedError>
    where
        T: Send + 'static,
        F: Future<Output = TaskOutcome<T>> + Send + 'static,
        S: FnOnce(Result<T, ScopedError>) -> SF + Send + 'static,
        SF: Future<Output = Result<(), ScopedError>> + Send + 'static,
    {
        self.try_submit(operation, lifetime, work, settle)
            .map_err(|rejected| rejected.error)
    }

    pub(crate) fn try_submit<T, F, S, SF>(
        &self,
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
        self.register(operation, lifetime, work, settle, move |work| async move {
            unwind::future(operation, std::panic::AssertUnwindSafe(work)).await
        })
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "The owned task awaits this blocking worker."
    )]
    pub(crate) fn try_submit_blocking<T, F, S, SF>(
        &self,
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
        let runtime = self.runtime.clone();
        self.register(operation, lifetime, work, settle, move |work| async move {
            runtime
                .spawn_blocking(move || {
                    // Only a bounded unit of work has a meaningful execution
                    // duration. Protocol readers and acceptance sessions can
                    // legitimately wait for input for their entire lifetime.
                    let _duration =
                        matches!(operation, "processOutputSpool" | "previewNativeRelease").then(
                            || {
                                crate::runtime_log::host_diagnostics::crashes::activity(
                                    "background",
                                    operation,
                                )
                            },
                        );
                    work()
                })
                .await
                .map_err(|error| unwind::join_failure(operation, error))
        })
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "The App owns this task through work and result settlement."
    )]
    fn register<T, F, S, SF, W>(
        &self,
        operation: &'static str,
        lifetime: TaskLifetime,
        work: F,
        settle: S,
        execute: impl FnOnce(F) -> W + Send + 'static,
    ) -> Result<(), SubmitRejected<F, S>>
    where
        T: Send + 'static,
        F: Send + 'static,
        S: FnOnce(Result<T, ScopedError>) -> SF + Send + 'static,
        SF: Future<Output = Result<(), ScopedError>> + Send + 'static,
        W: Future<Output = Result<TaskOutcome<T>, ScopedError>> + Send,
    {
        let mut tasks = match self.tasks.lock() {
            Ok(tasks) => tasks,
            Err(_) => {
                return Err(SubmitRejected {
                    error: admission_failed("task ownership lock poisoned"),
                    _work: work,
                    _settle: settle,
                });
            }
        };
        let task = async move {
            let outcome = crate::runtime_log::host_diagnostics::crashes::observed(
                "background",
                operation,
                execute(work),
            )
            .await;
            let primary = match &outcome {
                Ok(output) => output.primary.clone(),
                Err(error) => Some(error.clone()),
            };
            settle(outcome.map(|output| output.value))
                .await
                .map_err(|handling| match primary {
                    Some(mut primary) if primary.error_id() != handling.error_id() => {
                        primary.handling_failed(handling);
                        primary
                    }
                    _ => handling,
                })
        };
        let id = tasks.joins.spawn_on(Box::pin(task), &self.runtime).id();
        tasks.entries.insert(
            id,
            Entry {
                operation,
                lifetime,
            },
        );
        drop(tasks);
        self.poll();
        Ok(())
    }

    pub(crate) fn submit_top_level<T, F, S, SF>(
        &self,
        exit: &super::exit::ExitCoordinator,
        operation: &'static str,
        work: F,
        settle: S,
    ) -> Result<(), ErrorInput>
    where
        T: Send + 'static,
        F: Future<Output = TaskOutcome<T>> + Send + 'static,
        S: FnOnce(Result<T, ScopedError>) -> SF + Send + 'static,
        SF: Future<Output = Result<(), ScopedError>> + Send + 'static,
    {
        exit.admit(|| {
            self.submit(operation, TaskLifetime::Work, work, settle)
                .map_err(ErrorInput::from)
        })
    }

    pub(crate) fn submit_reported<F>(
        &self,
        operation: &'static str,
        lifetime: TaskLifetime,
        work: F,
    ) -> Result<(), ScopedError>
    where
        F: Future<Output = Result<(), ScopedError>> + Send + 'static,
    {
        let report = Arc::clone(&self.report);
        self.submit(
            operation,
            lifetime,
            async move { TaskOutcome::from_scoped_result(work.await) },
            move |outcome| async move {
                if let Err(error) = outcome.and_then(|result| result) {
                    report_failure(report.as_ref(), error);
                }
                Ok(())
            },
        )
    }

    pub(crate) fn poll(&self) {
        self.poll_requested.store(true, Ordering::Release);
        loop {
            if self
                .polling
                .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .is_err()
            {
                return;
            }
            let polling = PollingGuard(&self.polling);
            while self.poll_requested.swap(false, Ordering::AcqRel) {
                self.poll_ready();
            }
            drop(polling);
            if !self.poll_requested.load(Ordering::Acquire) {
                return;
            }
        }
    }

    fn poll_ready(&self) {
        let waker = Waker::from(Arc::new(AppWake(Arc::clone(&self.wake))));
        let mut cx = Context::from_waker(&waker);
        let mut diagnostics = Vec::new();
        let mut tasks = match self.tasks.try_lock() {
            Ok(tasks) => tasks,
            Err(std::sync::TryLockError::WouldBlock) => return,
            Err(std::sync::TryLockError::Poisoned(_)) => {
                self.fail(supervision_failed("task result receiver lock poisoned"));
                return;
            }
        };
        loop {
            let ready = match tasks.joins.poll_join_next_with_id(&mut cx) {
                Poll::Ready(Some(result)) => result,
                Poll::Ready(None) | Poll::Pending => break,
            };
            let id = match &ready {
                Ok((id, _)) => *id,
                Err(error) => error.id(),
            };
            let entry = tasks.entries.remove(&id).expect("registered task result");
            let result = ready
                .map_err(|error| unwind::join_failure(entry.operation, error))
                .and_then(|(_, result)| result);
            if let Err(error) = result {
                diagnostics.push(error);
            }
        }
        drop(tasks);
        for error in diagnostics {
            self.report_failure(error);
        }
    }

    pub(crate) fn fail(&self, error: ScopedError) {
        self.report_failure(error);
    }

    fn report_failure(&self, error: ScopedError) {
        report_failure(self.report.as_ref(), error);
    }

    pub(crate) fn stop_maintenance(&self) {
        self.stopping_maintenance.store(true, Ordering::Release);
        self.maintenance_stop.notify_waiters();
    }
    pub(crate) async fn wait_for_maintenance_stop(&self) {
        let stop = self.maintenance_stop.notified();
        if !self.maintenance_stopping() {
            stop.await;
        }
    }
    pub(crate) fn maintenance_stopping(&self) -> bool {
        self.stopping_maintenance.load(Ordering::Acquire)
    }

    pub(crate) async fn resume_maintenance(
        &self,
        exit: &super::exit::ExitCoordinator,
        budget: Duration,
        restart: impl FnOnce() -> Result<(), ErrorInput>,
    ) -> Result<bool, ErrorInput> {
        if !self.maintenance_stopping() {
            return Ok(false);
        }
        let deadline = tokio::time::Instant::now() + budget;
        loop {
            self.poll();
            {
                let tasks = self
                    .tasks
                    .lock()
                    .map_err(|_| "task ownership lock poisoned")?;
                if tasks
                    .entries
                    .values()
                    .all(|entry| entry.lifetime != TaskLifetime::Maintenance)
                {
                    drop(tasks);
                    return exit.admit(|| {
                        if !self.maintenance_stopping() {
                            return Ok(false);
                        }
                        self.stopping_maintenance.store(false, Ordering::Release);
                        restart()?;
                        Ok(true)
                    });
                }
            }
            if tokio::time::Instant::now() >= deadline {
                return Err(supervision_failed(
                    "Previous maintenance results are still pending after cancelled exit",
                )
                .into());
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    #[cfg(test)]
    pub(crate) async fn finish_work(&self, budget: Duration) -> Result<(), ErrorInput> {
        self.finish(budget, false).await
    }

    pub(crate) async fn wait_settled(
        &self,
        deadline: std::time::Instant,
        include_shutdown: bool,
    ) -> Result<bool, ErrorInput> {
        self.finish_until(tokio::time::Instant::from_std(deadline), include_shutdown)
            .await
    }

    pub(crate) async fn settlement_report(
        &self,
        deadline: std::time::Instant,
        include_shutdown: bool,
    ) -> super::shutdown::CloseReport {
        let mut report = match self.wait_settled(deadline, include_shutdown).await {
            Ok(true) => return super::shutdown::CloseReport::default(),
            Ok(false) => super::shutdown::CloseReport::default(),
            Err(error) => super::shutdown::CloseReport::failed(error),
        };
        match self.tasks.lock() {
            Ok(tasks) => {
                for (id, entry) in &tasks.entries {
                    if include_shutdown || entry.lifetime != TaskLifetime::Shutdown {
                        report.pending.push(format!(
                            "Host task {} ({id}) result or required settlement remains unfinished",
                            entry.operation
                        ));
                    }
                }
            }
            Err(_) => report.failures.extend(
                super::shutdown::CloseReport::failed(
                    supervision_failed("task ownership lock poisoned").into(),
                )
                .failures,
            ),
        }
        report
    }

    pub(crate) async fn close_report(
        &self,
        deadline: std::time::Instant,
    ) -> super::shutdown::CloseReport {
        self.settlement_report(deadline, false).await
    }

    #[cfg(test)]
    pub(crate) async fn finish_all(&self, budget: Duration) -> Result<(), ErrorInput> {
        self.finish(budget, true).await
    }

    #[cfg(test)]
    async fn finish(&self, budget: Duration, include_shutdown: bool) -> Result<(), ErrorInput> {
        self.stop_maintenance();
        if self
            .finish_until(tokio::time::Instant::now() + budget, include_shutdown)
            .await?
        {
            Ok(())
        } else {
            Err(supervision_failed(
                "Host task results have not finished; resources were not assumed stopped",
            )
            .into())
        }
    }

    async fn finish_until(
        &self,
        deadline: tokio::time::Instant,
        include_shutdown: bool,
    ) -> Result<bool, ErrorInput> {
        loop {
            self.poll();
            {
                let tasks = self
                    .tasks
                    .lock()
                    .map_err(|_| supervision_failed("task ownership lock poisoned"))?;
                if tasks
                    .entries
                    .values()
                    .all(|entry| !include_shutdown && entry.lifetime == TaskLifetime::Shutdown)
                {
                    return Ok(true);
                }
            }
            if tokio::time::Instant::now() >= deadline {
                return Ok(false);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

fn report_failure(report: &(dyn Fn(ScopedError) + Send + Sync), error: ScopedError) {
    report(error);
}

fn admission_failed(detail: &str) -> ScopedError {
    ErrorScope::named("hostTaskAdmissionFailed").message(detail)
}
fn supervision_failed(detail: &str) -> ScopedError {
    ErrorScope::named("hostTaskSupervisionFailed").message(detail)
}

#[cfg(test)]
mod tests;
