use super::*;
use crate::control_plane::shutdown::{CloseFailure, CloseResource};
use crate::control_plane::task_supervisor::{self, TaskLifetime};
use crate::response::unwind;
use sdable_core::error::{ErrorScope, ScopedError};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};
mod progress;

pub(super) struct NativeRelease {
    provider: crate::preview_provider::PreviewProviderRegistry,
    node: PathBuf,
    instance: ServiceRuntimeRef,
    project: ProjectId,
    lease_id: String,
    requested: AtomicBool,
    running: AtomicBool,
    completed: AtomicBool,
    provider_released: AtomicBool,
    failure: Mutex<Option<ScopedError>>,
    #[cfg(feature = "definition-command-test-support")]
    probe: Option<Arc<probe_support::Hooks>>,
}

impl std::fmt::Debug for NativeRelease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeRelease")
            .field("lease_id", &self.lease_id)
            .finish()
    }
}

struct ReleasePermit(Arc<NativeRelease>);
impl Drop for ReleasePermit {
    fn drop(&mut self) {
        self.0.running.store(false, Ordering::Release);
    }
}

impl NativeRelease {
    fn close_failure(&self, error: ErrorInput) -> CloseFailure {
        CloseFailure {
            resource: Some(CloseResource {
                project: self.project.as_str().into(),
                target: "attemptServices".into(),
                resource: self.instance.attempt_id.as_str().into(),
                service: Some(self.instance.service_id.as_str().into()),
            }),
            summary: format!(
                "Preview {} / {} native release: {}",
                self.instance.attempt_id.as_str(),
                self.instance.service_id.as_str(),
                error.as_error()
            ),
            error,
        }
    }

    pub(super) fn request(&self) {
        self.requested.store(true, Ordering::Release);
        // Interrupt first. Cleanup may have to wait for the instance operation.
        #[cfg(windows)]
        self.provider
            .interrupt_native_control(&self.instance, &self.lease_id);
    }

    pub(super) fn requested(&self) -> bool {
        self.requested.load(Ordering::Acquire)
    }

    fn begin(self: &Arc<Self>) -> Option<ReleasePermit> {
        if self.completed.load(Ordering::Acquire) {
            return None;
        }
        self.running
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| ReleasePermit(Arc::clone(self)))
    }

    fn run(&self) -> Result<(), ScopedError> {
        self.run_with(|| {
            #[cfg(feature = "definition-command-test-support")]
            if let Some(probe) = &self.probe {
                return probe.provider();
            }
            self.provider.release_native_control_blocking(
                &self.instance,
                &self.node,
                &self.lease_id,
                false,
            )
        })
    }

    fn run_with(
        &self,
        release_provider: impl FnOnce() -> Result<(), ErrorInput>,
    ) -> Result<(), ScopedError> {
        if self.provider_released.load(Ordering::Acquire) {
            return Ok(());
        }
        unwind::sync(
            "previewNativeRelease",
            std::panic::AssertUnwindSafe(|| {
                release_provider().map_err(|error| {
                    ErrorScope::named("previewResourceManagementFailed").capture(error)
                })?;
                self.provider_released.store(true, Ordering::Release);
                Ok(())
            }),
        )
        .and_then(std::convert::identity)
    }

    fn record(&self, error: ScopedError) {
        *self
            .failure
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(error);
    }
}

impl PreviewCaptureLease {
    pub(crate) fn indicator_release(&self) -> Box<dyn FnOnce() + Send> {
        let release = Arc::downgrade(
            self.native_release
                .as_ref()
                .expect("native release retained"),
        );
        let controller = Arc::downgrade(&self.controller);
        let app = self.app.clone();
        Box::new(move || {
            if let (Some(release), Some(controller)) = (release.upgrade(), controller.upgrade()) {
                if release.requested() {
                    return;
                }
                release.request();
                if let Err(error) = controller.start_native_release(&app, release) {
                    task_supervisor::report(&app, error);
                }
            }
        })
    }
    // Only install a cancellation hook for a transport that can revoke a live call.
    #[cfg(not(windows))]
    pub(crate) fn turn_interrupt(&self) -> Option<Box<dyn Fn() + Send + Sync>> {
        None
    }

    #[cfg(windows)]
    pub(crate) fn turn_interrupt(&self) -> Option<Box<dyn Fn() + Send + Sync>> {
        let release = Arc::downgrade(
            self.native_release
                .as_ref()
                .expect("native release retained"),
        );
        Some(Box::new(move || {
            if let Some(release) = release.upgrade() {
                release.request();
            }
        }))
    }
    pub(crate) fn check_native_release(&self) -> Result<(), ErrorInput> {
        if let Some(release) = &self.native_release {
            if release.requested() {
                release.request();
                return Err("Preview control ended during authorization".into());
            }
        }
        Ok(())
    }

    pub(crate) fn retain_native(
        &mut self,
        provider: crate::preview_provider::PreviewProviderRegistry,
        node: PathBuf,
    ) -> Result<(), ErrorInput> {
        if self.native_release.is_some() {
            return Ok(());
        }
        let release = Arc::new(NativeRelease {
            provider,
            node,
            instance: self.instance_ref(),
            project: self.project_id.clone(),
            lease_id: self.lease_id.clone(),
            requested: AtomicBool::new(false),
            running: AtomicBool::new(false),
            completed: AtomicBool::new(false),
            provider_released: AtomicBool::new(false),
            failure: Mutex::new(None),
            #[cfg(feature = "definition-command-test-support")]
            probe: None,
        });
        let mut activities = self.controller.activities.lock().map_err(|_| {
            ErrorScope::named("previewResourceManagementFailed")
                .message("Preview activity lock poisoned")
        })?;
        let activity = activities
            .get_mut(&release.instance)
            .filter(|activity| {
                activity
                    .automation
                    .as_ref()
                    .is_some_and(|(lease, _)| lease == &release.lease_id)
            })
            .ok_or("Preview control lease ended before native setup")?;
        activity
            .native_releases
            .insert(release.lease_id.clone(), Arc::clone(&release));
        self.native_release = Some(release);
        Ok(())
    }

    pub(crate) fn close_native(
        mut self,
        provider: crate::preview_provider::PreviewProviderRegistry,
        node: PathBuf,
    ) -> Result<(), ErrorInput> {
        self.retain_native(provider, node)?;
        let release = self.native_release.take().expect("native release retained");
        self.release_on_drop = false;
        release.request();
        let Some(_permit) = release.begin() else {
            return if release.completed.load(Ordering::Acquire) {
                Ok(())
            } else {
                Err("Preview native release is still running".into())
            };
        };
        let result = self.controller.run_native_release(&release);
        self.controller
            .settle_native_release(&self.app, &release, result)
            .map_err(ErrorInput::from)
    }

    pub(crate) fn defer_native_release(
        mut self,
        provider: crate::preview_provider::PreviewProviderRegistry,
        node: PathBuf,
    ) {
        if let Err(error) = self.retain_native(provider, node) {
            task_supervisor::report(
                &self.app,
                ErrorScope::named("previewResourceManagementFailed").capture(error),
            );
            return;
        }
        self.defer_retained_native();
    }

    pub(super) fn defer_retained_native(&mut self) -> bool {
        let Some(release) = self.native_release.take() else {
            return false;
        };
        self.release_on_drop = false;
        release.request();
        if let Err(error) = self.controller.start_native_release(&self.app, release) {
            task_supervisor::report(&self.app, error);
        }
        true
    }
}

impl PreviewController {
    fn run_native_release(&self, release: &NativeRelease) -> Result<(), ScopedError> {
        self.with_instance_operation(&release.instance, || {
            release.run().map_err(ErrorInput::from)
        })
        .map_err(|error| ErrorScope::named("previewResourceManagementFailed").capture(error))
    }

    fn settle_native_release(
        &self,
        app: &tauri::AppHandle,
        release: &Arc<NativeRelease>,
        result: Result<(), ScopedError>,
    ) -> Result<(), ScopedError> {
        #[cfg(feature = "definition-command-test-support")]
        let _fault = release
            .probe
            .as_ref()
            .and_then(|probe| probe.settlement_fault(self));
        let removed = self.settle_native_release_state(release, result)?;
        if removed {
            let _ = app.emit(
                "sdable-preview-capture-activity",
                PreviewCaptureActivityPayload {
                    project_id: release.project.as_str().to_owned(),
                    attempt_id: release.instance.attempt_id.as_str().to_owned(),
                    service_id: release.instance.service_id.as_str().to_owned(),
                    active: false,
                },
            );
            self.emit_activity(app, &release.project, &release.instance);
            let state = app.state::<crate::RegistryState>();
            emit_domain_projection_invalidation(
                &state,
                ActionDomain::Preview,
                release.project.clone(),
                Some(release.instance.attempt_id.as_str().to_owned()),
            );
        }
        Ok(())
    }

    fn settle_native_release_state(
        &self,
        release: &Arc<NativeRelease>,
        result: Result<(), ScopedError>,
    ) -> Result<bool, ScopedError> {
        if let Err(error) = result {
            release.record(error.clone());
            return Err(error);
        }
        let removed = {
            let mut activities = self.activities.lock().map_err(|_| {
                let error = ErrorScope::named("previewResourceManagementFailed")
                    .message("Preview release completed but its activity lock is unavailable");
                release.record(error.clone());
                error
            })?;
            let Some(activity) = activities.get_mut(&release.instance) else {
                return Ok(false);
            };
            if !activity
                .native_releases
                .get(&release.lease_id)
                .is_some_and(|current| Arc::ptr_eq(current, release))
            {
                return Ok(false);
            }
            release.completed.store(true, Ordering::Release);
            activity.native_releases.remove(&release.lease_id);
            let removed = activity
                .automation
                .as_ref()
                .is_some_and(|(lease, _)| lease == &release.lease_id);
            if removed {
                activity.automation = None;
                activity.agent_owner = None;
            }
            if activity.viewers.is_empty()
                && activity.automation.is_none()
                && activity.takeover.is_none()
                && activity.native_releases.is_empty()
            {
                activities.remove(&release.instance);
            }
            removed
        };
        Ok(removed)
    }

    fn start_native_release(
        self: &Arc<Self>,
        app: &tauri::AppHandle,
        release: Arc<NativeRelease>,
    ) -> Result<(), ScopedError> {
        let worker = Arc::clone(&release);
        let settlement = Arc::clone(&release);
        let controller = Arc::clone(self);
        let worker_controller = Arc::clone(self);
        let receiver = task_supervisor::supervisor(app);
        let app = app.clone();
        submit_native_release(
            release,
            receiver,
            move || {
                #[cfg(windows)]
                {
                    // The indicator can disconnect while the same instance is
                    // capturing. Keep the existing permit; never replay a
                    // provider operation that has already been attempted.
                    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(65);
                    loop {
                        match worker_controller
                            .try_with_instance_operation(&worker.instance, || {
                                worker.run().map_err(ErrorInput::from)
                            }) {
                            Ok(Some(())) => return Ok(()),
                            Ok(None) if std::time::Instant::now() < deadline => {
                                std::thread::sleep(std::time::Duration::from_millis(25))
                            }
                            Ok(None) => return Err(ErrorScope::named(
                                "previewResourceManagementFailed",
                            )
                            .message(
                                "Timed out waiting for the native Preview operation to finish",
                            )),
                            Err(error) => {
                                return Err(ErrorScope::named("previewResourceManagementFailed")
                                    .capture(error));
                            }
                        }
                    }
                }
                #[cfg(not(windows))]
                worker_controller.run_native_release(&worker)
            },
            move |result| async move { controller.settle_native_release(&app, &settlement, result) },
        )
    }

    #[cfg(windows)]
    pub(crate) fn retry_failed_release(
        self: &Arc<Self>,
        app: &tauri::AppHandle,
        instance: &ServiceRuntimeRef,
        lease: &str,
    ) -> Result<(), ErrorInput> {
        let release = self
            .activities
            .lock()
            .map_err(|_| "Preview activity lock poisoned")?
            .get(instance)
            .and_then(|a| a.native_releases.get(lease))
            .cloned();
        if let Some(release) = release {
            let failed = release
                .failure
                .lock()
                .map_err(|_| "Preview release lock poisoned")?
                .is_some();
            if failed && release.requested.load(Ordering::Acquire) {
                self.start_native_release(app, release)
                    .map_err(ErrorInput::from)?;
            }
        }
        Ok(())
    }

    fn native_releases(
        &self,
        attempt: Option<&AttemptId>,
    ) -> Result<Vec<Arc<NativeRelease>>, ErrorInput> {
        Ok(self
            .activities
            .lock()
            .map_err(|_| {
                ErrorScope::named("previewResourceManagementFailed")
                    .message("Preview activity lock poisoned")
            })?
            .iter()
            .filter(|(instance, _)| attempt.is_none_or(|attempt| &instance.attempt_id == attempt))
            .flat_map(|(_, activity)| activity.native_releases.values().cloned())
            .collect())
    }

    pub(crate) fn native_release_instances(
        &self,
    ) -> Result<Vec<(ProjectId, ServiceRuntimeRef)>, ErrorInput> {
        Ok(self
            .native_releases(None)?
            .into_iter()
            .map(|release| (release.project.clone(), release.instance.clone()))
            .collect())
    }

    fn request_native_release_snapshot(
        &self,
        attempt: Option<&AttemptId>,
    ) -> Result<Vec<Arc<NativeRelease>>, ErrorInput> {
        let releases = self.native_releases(attempt)?;
        for release in &releases {
            release.request();
        }
        Ok(releases)
    }

    pub(crate) fn request_stop_native_releases(
        self: &Arc<Self>,
        app: &tauri::AppHandle,
        attempt: Option<&AttemptId>,
    ) -> Result<NativeReleaseObservation, ErrorInput> {
        self.request_stop_native_releases_observed(app, attempt, None)
    }

    pub(crate) fn request_stop_native_releases_observed(
        self: &Arc<Self>,
        app: &tauri::AppHandle,
        attempt: Option<&AttemptId>,
        observer: Option<crate::control_plane::preview::stopping::StopObserver>,
    ) -> Result<NativeReleaseObservation, ErrorInput> {
        let progress = observer.map(progress::ReleaseProgress::new);
        let releases = match self.request_native_release_snapshot(attempt) {
            Ok(releases) => releases,
            Err(error) => {
                if let Some(progress) = progress {
                    progress.request_failed(&error);
                }
                return Err(error);
            }
        };
        let mut failures = Vec::new();
        for release in &releases {
            if let Err(error) = self.start_native_release(app, Arc::clone(release)) {
                failures.push(release.close_failure(error.into()));
            }
        }
        Ok(NativeReleaseObservation {
            releases,
            failures,
            progress,
        })
    }

    pub(crate) async fn finish_native_releases(
        self: &Arc<Self>,
        app: &tauri::AppHandle,
        attempt: Option<&AttemptId>,
        budget: Duration,
    ) -> Result<(), ErrorInput> {
        let report = self
            .request_stop_native_releases(app, attempt)?
            .wait_settled(Instant::now() + budget)
            .await;
        let mut failures = report
            .failures
            .into_iter()
            .map(|failure| failure.error)
            .collect::<Vec<_>>();
        failures.extend(report.pending.into_iter().map(ErrorInput::message));
        if failures.is_empty() {
            Ok(())
        } else {
            Err(ErrorInput::combined(
                "Preview native release remains unfinished",
                failures,
            ))
        }
    }
}

pub(crate) struct NativeReleaseObservation {
    releases: Vec<Arc<NativeRelease>>,
    failures: Vec<CloseFailure>,
    progress: Option<progress::ReleaseProgress>,
}
impl NativeReleaseObservation {
    pub(crate) async fn wait_settled(
        mut self,
        deadline: Instant,
    ) -> crate::control_plane::shutdown::CloseReport {
        use crate::control_plane::shutdown::CloseReport;
        loop {
            if let Some(progress) = &mut self.progress {
                progress.publish(&self.releases, false);
            }
            if self
                .releases
                .iter()
                .all(|release| release.completed.load(Ordering::Acquire))
                || Instant::now() >= deadline
                || self
                    .releases
                    .iter()
                    .all(|release| !release.running.load(Ordering::Acquire))
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        if let Some(progress) = &mut self.progress {
            progress.publish(&self.releases, true);
        }
        let mut report = CloseReport {
            failures: self.failures,
            ..CloseReport::default()
        };
        for release in self.releases {
            if release.completed.load(Ordering::Acquire) {
                continue;
            }
            report.pending.push(format!(
                "Preview {} / {} control release is unfinished",
                release.instance.attempt_id.as_str(),
                release.instance.service_id.as_str()
            ));
            match release.failure.lock() {
                Ok(failure) => {
                    if let Some(error) = failure.as_ref() {
                        let source = error.error_id();
                        let existing = source.and_then(|_| {
                            report.failures.iter().position(|failure| {
                                failure.resource.as_ref().is_some_and(|resource| {
                                    resource.project == release.project.as_str()
                                        && resource.resource == release.instance.attempt_id.as_str()
                                        && resource.service.as_deref()
                                            == Some(release.instance.service_id.as_str())
                                }) && ErrorScope::named("previewResourceManagementFailed")
                                    .capture(failure.error.clone())
                                    .error_id()
                                    == source
                            })
                        });
                        let failure = release.close_failure(error.clone().into());
                        if let Some(index) = existing {
                            report.failures[index] = failure;
                        } else {
                            report.failures.push(failure);
                        }
                    }
                }
                Err(_) => report.failures.push(
                    release.close_failure(
                        ErrorScope::named("previewResourceManagementFailed")
                            .message("Preview release diagnostic lock poisoned")
                            .into(),
                    ),
                ),
            }
        }
        report
    }
}

fn submit_native_release<F, S, SF>(
    release: Arc<NativeRelease>,
    receiver: Result<Arc<task_supervisor::TaskSupervisor>, ScopedError>,
    work: F,
    settle: S,
) -> Result<(), ScopedError>
where
    F: FnOnce() -> Result<(), ScopedError> + Send + 'static,
    S: FnOnce(Result<(), ScopedError>) -> SF + Send + 'static,
    SF: std::future::Future<Output = Result<(), ScopedError>> + Send + 'static,
{
    let Some(permit) = release.begin() else {
        return Ok(());
    };
    let receiver = receiver.inspect_err(|error| release.record(error.clone()))?;
    receiver
        .try_submit_blocking(
            "previewNativeRelease",
            TaskLifetime::Shutdown,
            move || task_supervisor::TaskOutcome::from_scoped_result(work()),
            move |outcome| async move {
                let _permit = permit;
                settle(outcome.and_then(std::convert::identity)).await
            },
        )
        .map_err(|rejected| {
            release.record(rejected.error.clone());
            rejected.error
        })
}

#[cfg(test)]
mod tests;

#[cfg(feature = "definition-command-test-support")]
pub(crate) mod probe_support;
