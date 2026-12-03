use crate::control_plane::shutdown::{CloseFailure, CloseReport};
use crate::control_plane::task_supervisor::{self, TaskLifetime, TaskOutcome, TaskSupervisor};
use sdable_core::error::{ErrorInput, ErrorScope};
use std::future::Future;
use std::sync::Arc;
use tauri::{Emitter, Manager};
use tokio::sync::oneshot;
pub(super) enum OwnerCloseResult {
    Preview(
        crate::ProjectId,
        sdable_core::authority::AttemptId,
        Result<
            super::super::attempt_runtime_stop::AttemptStopOutcome,
            sdable_core::error::ErrorInput,
        >,
    ),
    Process(Result<Vec<u32>, sdable_core::error::ErrorInput>),
}

impl OwnerCloseResult {
    pub(super) fn report(self) -> CloseReport {
        let mut report = CloseReport::default();
        match self {
            Self::Preview(project, attempt, Ok(result)) => {
                report
                    .pending
                    .extend(result.pending.into_iter().map(|instance| {
                        format!(
                            "Preview {} / {} is still closing",
                            attempt.as_str(),
                            instance.service_id
                        )
                    }));
                for (instance, error) in result.failures {
                    report.failures.push(CloseFailure {
                        resource: Some(super::ExitResource::preview(
                            project.as_str(),
                            attempt.as_str(),
                            instance.service_id.as_str(),
                        )),
                        summary: format!(
                            "Preview {} / {}: {}",
                            attempt.as_str(),
                            instance.service_id,
                            error.as_error()
                        ),
                        error,
                    });
                }
                for error in result.unscoped_failures {
                    report.failures.extend(CloseReport::failed(error).failures);
                }
            }
            Self::Process(Ok(pids)) => {
                report.pending = pids
                    .into_iter()
                    .map(|pid| format!("Managed process PID {pid} is still closing"))
                    .collect()
            }
            Self::Preview(_, _, Err(error)) | Self::Process(Err(error)) => {
                return CloseReport::failed(error);
            }
        }
        report
    }
}

pub(super) struct ShutdownBatch {
    batch: crate::control_plane::shutdown::ShutdownBatch,
    progress: Option<super::progress::ShutdownProgress>,
}
impl ShutdownBatch {
    pub(super) fn new(owner: Arc<TaskSupervisor>) -> Self {
        Self {
            batch: crate::control_plane::shutdown::ShutdownBatch::new(
                owner,
                std::time::Instant::now() + std::time::Duration::from_secs(35),
            ),
            progress: None,
        }
    }
    pub(super) fn with_progress(
        mut self,
        progress: Option<super::progress::ShutdownProgress>,
    ) -> Self {
        self.progress = progress;
        self
    }
    pub(super) fn start_report(
        &mut self,
        key: impl Into<String>,
        label: impl Into<String>,
        work: impl Future<Output = CloseReport> + Send + 'static,
    ) {
        self.start_report_with_detail(key, label, None, work);
    }
    pub(super) fn start_report_with_detail(
        &mut self,
        key: impl Into<String>,
        label: impl Into<String>,
        detail: Option<String>,
        work: impl Future<Output = CloseReport> + Send + 'static,
    ) {
        self.start_report_observed(key, label, detail, work, |_| {});
    }
    pub(super) fn start_report_observed(
        &mut self,
        key: impl Into<String>,
        label: impl Into<String>,
        detail: Option<String>,
        work: impl Future<Output = CloseReport> + Send + 'static,
        observe: impl Fn(&Result<CloseReport, sdable_core::error::ScopedError>) + Send + Sync + 'static,
    ) {
        let key = key.into();
        let label = label.into();
        let progress = self
            .progress
            .as_ref()
            .map(|progress| progress.owner_with_detail(key.clone(), label.clone(), detail));
        if let Some(progress) = &progress {
            progress.started();
        }
        self.batch.request_stop(key, label, work, move |result| {
            observe(result);
            if let Some(progress) = &progress {
                progress.returned(result);
            }
        });
    }
    pub(super) async fn collect_with_late_receipts(
        self,
        follow_late: impl Fn(&str) -> bool,
    ) -> Vec<(String, CloseReport)> {
        self.batch.collect_receipts(follow_late).await
    }

    #[cfg(test)]
    pub(super) async fn collect(self) -> Vec<(String, CloseReport)> {
        self.batch.wait_settled().await
    }
}

pub(super) fn spawn_supervised_exit<T: Send + 'static>(
    app: &tauri::AppHandle,
    request_id: &str,
    work: impl Future<Output = Result<T, ErrorInput>> + Send + 'static,
) -> impl Future<Output = Result<Result<T, ErrorInput>, ErrorInput>> + Send + 'static {
    let (tx, rx) = oneshot::channel();
    let sender = Arc::new(std::sync::Mutex::new(Some(tx)));
    let delivery = Arc::clone(&sender);
    let receiver_app = app.clone();
    let receiver_id = request_id.to_owned();
    let coordinator = Arc::clone(app.state::<Arc<super::ExitCoordinator>>().inner());
    let decision = coordinator
        .decision_revision(request_id)
        .map_err(super::exit_failure);
    let submitted = decision.and_then(|revision| {
        let owner = task_supervisor::supervisor(app)?;
        owner.submit(
            "appExitRound",
            TaskLifetime::Shutdown,
            async move { TaskOutcome::from_scoped_result(work.await.map_err(super::exit_failure)) },
            move |result| async move {
                let result = result.map(|result| result.map_err(ErrorInput::from));
                let publication = if let (Err(error), Some(revision)) = (&result, revision) {
                    let diagnostic = super::exit_diagnostic(error.clone().into());
                    coordinator
                        .fail_for_decision(
                            &receiver_id,
                            Some(revision),
                            &[error.to_string()],
                            &[diagnostic],
                            &[],
                        )
                        .and_then(|request| {
                            if let Some(request) = request {
                                receiver_app
                                    .emit("sdable-app-exit-requested", request)
                                    .map_err(ErrorInput::source)?;
                            }
                            Ok(())
                        })
                        .map_err(super::exit_failure)
                } else {
                    Ok(())
                };
                if let Some(tx) = delivery
                    .lock()
                    .map_err(|_| {
                        ErrorScope::named("hostTaskSupervisionFailed")
                            .message("exit observation channel poisoned")
                    })?
                    .take()
                {
                    let _ = tx.send(result);
                }
                publication
            },
        )
    });
    if let Err(error) = submitted {
        let _ = super::report_exit_failure_for_request(app, request_id, &[error.clone()]);
        if let Some(tx) = sender.lock().ok().and_then(|mut tx| tx.take()) {
            let _ = tx.send(Err(error));
        }
    }
    async move {
        rx.await
            .map_err(|_| {
                ErrorScope::named("hostTaskSupervisionFailed")
                    .message("exit round result unavailable")
            })
            .and_then(|result| result)
            .map_err(ErrorInput::from)
    }
}

#[cfg(test)]
mod tests;
