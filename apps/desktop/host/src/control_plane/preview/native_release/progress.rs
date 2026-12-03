use super::*;
use sdable_core::action::{ActionStep, ActionStepStatus};
use std::collections::BTreeMap;

pub(super) struct ReleaseProgress {
    observer: crate::control_plane::preview::stopping::StopObserver,
    started_at_ms: Option<u64>,
    previous: BTreeMap<String, ActionStep>,
}
impl ReleaseProgress {
    pub(super) fn new(observer: crate::control_plane::preview::stopping::StopObserver) -> Self {
        Self {
            observer,
            started_at_ms: crate::control_plane::now_ms().ok(),
            previous: BTreeMap::new(),
        }
    }
    pub(super) fn request_failed(self, error: &ErrorInput) {
        (self.observer)(ActionStep {
            key: "nativeReleaseScope".into(),
            status: ActionStepStatus::Failed,
            detail: Some(error.as_error().to_string()),
            diagnostic: Some(crate::response::diagnostic(
                "previewResourceManagementFailed",
                error.clone(),
            )),
            started_at_ms: self.started_at_ms,
            finished_at_ms: crate::control_plane::now_ms().ok(),
            ..Default::default()
        });
    }
    pub(super) fn publish(&mut self, releases: &[Arc<NativeRelease>], finished_wait: bool) {
        for release in releases {
            let running = release.running.load(Ordering::Acquire);
            let completed = release.completed.load(Ordering::Acquire);
            let failure = if !running || finished_wait {
                release
                    .failure
                    .lock()
                    .ok()
                    .and_then(|failure| failure.clone())
            } else {
                None
            };
            let status = if completed {
                ActionStepStatus::Completed
            } else if failure.is_some() {
                ActionStepStatus::Failed
            } else if finished_wait || !running {
                ActionStepStatus::Pending
            } else {
                ActionStepStatus::Active
            };
            let key = format!(
                "nativeRelease:{}/{}",
                release.instance.service_id.as_str(),
                release.lease_id
            );
            let previous = self.previous.get(&key);
            let detail = format!(
                "Project {}\nAttempt {}\nService {}\nLease {}\n用时范围：本轮等待与核查{}",
                release.project.as_str(),
                release.instance.attempt_id.as_str(),
                release.instance.service_id.as_str(),
                release.lease_id,
                if status == ActionStepStatus::Pending {
                    "\n原生预览控制权释放仍未确认，原所有者继续收尾"
                } else {
                    ""
                }
            );
            let step = ActionStep {
                key: key.clone(),
                status,
                detail: Some(detail),
                diagnostic: failure.filter(|_| !completed).map(|error| {
                    crate::response::diagnostic("previewResourceManagementFailed", error)
                }),
                started_at_ms: self.started_at_ms,
                finished_at_ms: if status == ActionStepStatus::Active {
                    None
                } else {
                    previous
                        .and_then(|step| step.finished_at_ms)
                        .or_else(|| crate::control_plane::now_ms().ok())
                },
                ..Default::default()
            };
            if previous != Some(&step) {
                self.previous.insert(key, step.clone());
                (self.observer)(step);
            }
        }
    }
}
