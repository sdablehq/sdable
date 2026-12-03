use super::task_supervisor::{TaskLifetime, TaskOutcome, TaskSupervisor};
use sdable_core::error::{ErrorInput, ErrorScope, ScopedError};
use std::{future::Future, sync::Arc, time::Instant};
use tokio::sync::oneshot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StopMode {
    Normal,
    Force,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CloseResource {
    pub(crate) project: String,
    pub(crate) target: String,
    pub(crate) resource: String,
    pub(crate) service: Option<String>,
}
#[derive(Clone)]
#[cfg_attr(test, derive(Debug))]
pub(crate) struct CloseFailure {
    pub(crate) resource: Option<CloseResource>,
    pub(crate) summary: String,
    pub(crate) error: ErrorInput,
}
#[derive(Clone, Default)]
#[cfg_attr(test, derive(Debug))]
pub(crate) struct CloseReport {
    pub(crate) pending: Vec<String>,
    pub(crate) failures: Vec<CloseFailure>,
    pub(crate) recovery: Vec<String>,
}
impl CloseReport {
    pub(crate) fn settled(&self) -> bool {
        self.pending.is_empty() && self.failures.is_empty()
    }
    pub(crate) fn failed(error: ErrorInput) -> Self {
        Self {
            failures: vec![CloseFailure {
                resource: None,
                summary: error.as_error().to_string(),
                error,
            }],
            ..Self::default()
        }
    }
    pub(crate) fn waiting(detail: impl Into<String>) -> Self {
        Self {
            pending: vec![detail.into()],
            ..Self::default()
        }
    }
    fn outcome(mut self) -> TaskOutcome<Self> {
        let mut primary = None;
        for failure in &mut self.failures {
            let error = ErrorScope::named("resolve_app_exit").capture(failure.error.clone());
            primary.get_or_insert_with(|| error.clone());
            failure.error = error.into();
        }
        TaskOutcome::with_primary(self, primary)
    }
}

type ReportObserver = Arc<dyn Fn(&Result<CloseReport, ScopedError>) + Send + Sync>;

pub(crate) struct CloseObservation {
    label: String,
    receiver: oneshot::Receiver<Result<CloseReport, ScopedError>>,
    returned: ReportObserver,
}
impl CloseObservation {
    pub(crate) fn request_stop(
        supervisor: &TaskSupervisor,
        label: impl Into<String>,
        work: impl Future<Output = CloseReport> + Send + 'static,
        returned: impl Fn(&Result<CloseReport, ScopedError>) + Send + Sync + 'static,
    ) -> Result<Self, ErrorInput> {
        let label = label.into();
        let (tx, receiver) = oneshot::channel();
        let returned: ReportObserver = Arc::new(returned);
        let delivered = Arc::clone(&returned);
        let submitted = supervisor.submit(
            "ownerStop",
            TaskLifetime::Shutdown,
            async move { work.await.outcome() },
            move |result| async move {
                delivered(&result);
                let _ = tx.send(result);
                Ok(())
            },
        );
        if let Err(error) = submitted {
            returned(&Err(error.clone()));
            return Err(error.into());
        }
        Ok(Self {
            label,
            receiver,
            returned,
        })
    }
    pub(crate) async fn wait_settled(self, deadline: Instant) -> CloseReport {
        self.wait_for_receipt(deadline, |_| false).await
    }

    pub(crate) async fn wait_for_receipt(
        mut self,
        deadline: Instant,
        follow_late: impl FnOnce(&str) -> bool,
    ) -> CloseReport {
        let result = match tokio::time::timeout_at(deadline.into(), &mut self.receiver).await {
            Ok(result) => result,
            Err(_) if follow_late(&self.label) => self.receiver.await,
            Err(_) => {
                let report = CloseReport::waiting(format!(
                    "{} is still closing; original owner retains settlement",
                    self.label
                ));
                (self.returned)(&Ok(report.clone()));
                return report;
            }
        };
        match result {
            Ok(Ok(report)) => report,
            Ok(Err(error)) => CloseReport::failed(error.into()),
            Err(_) => CloseReport::failed(
                ErrorScope::named("hostTaskSupervisionFailed")
                    .message("shutdown observation channel closed")
                    .into(),
            ),
        }
    }
}

pub(crate) struct ShutdownBatch {
    supervisor: Arc<TaskSupervisor>,
    deadline: Instant,
    observations: Vec<(String, Result<CloseObservation, ErrorInput>)>,
}
impl ShutdownBatch {
    pub(crate) fn new(supervisor: Arc<TaskSupervisor>, deadline: Instant) -> Self {
        Self {
            supervisor,
            deadline,
            observations: Vec::new(),
        }
    }
    pub(crate) fn request_stop(
        &mut self,
        key: impl Into<String>,
        label: impl Into<String>,
        work: impl Future<Output = CloseReport> + Send + 'static,
        returned: impl Fn(&Result<CloseReport, ScopedError>) + Send + Sync + 'static,
    ) {
        let key = key.into();
        let observation = CloseObservation::request_stop(&self.supervisor, label, work, returned);
        self.observations.push((key, observation));
    }
    #[cfg(test)]
    pub(crate) async fn wait_settled(self) -> Vec<(String, CloseReport)> {
        self.collect_receipts(|_| false).await
    }

    pub(crate) async fn collect_receipts(
        self,
        follow_late: impl Fn(&str) -> bool,
    ) -> Vec<(String, CloseReport)> {
        let mut reports = Vec::with_capacity(self.observations.len());
        for (key, observation) in self.observations {
            let report = match observation {
                Ok(observation) => {
                    observation
                        .wait_for_receipt(self.deadline, &follow_late)
                        .await
                }
                Err(error) => CloseReport::failed(error),
            };
            reports.push((key, report));
        }
        reports
    }
}

pub(crate) async fn wait_generation_settled(
    active: &std::sync::atomic::AtomicBool,
    generation: &std::sync::atomic::AtomicU64,
    accepted_generation: u64,
    deadline: Instant,
) -> CloseReport {
    use std::sync::atomic::Ordering;
    loop {
        if generation.load(Ordering::SeqCst) != accepted_generation {
            return CloseReport::waiting(
                "Original discovery generation result reception remains with its task supervisor",
            );
        }
        if !active.load(Ordering::SeqCst) {
            return CloseReport::default();
        }
        if Instant::now() >= deadline {
            return CloseReport::waiting("Agent discovery is still closing");
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

#[cfg(test)]
mod tests;
