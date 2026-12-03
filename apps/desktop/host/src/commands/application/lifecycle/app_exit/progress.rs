use super::{ExitCoordinator, exit_diagnostic};
use crate::control_plane::shutdown::CloseReport;
use sdable_core::action::{ActionStep, ActionStepStatus};
use sdable_core::error::{ErrorInput, ScopedError};
use std::sync::{Arc, OnceLock};
use tauri::{Emitter, Manager};

#[derive(Clone)]
pub(super) struct ShutdownProgress {
    pub(super) coordinator: Arc<ExitCoordinator>,
    pub(super) request_id: String,
    pub(super) round: u64,
    pub(super) publish: Arc<dyn Fn(Result<super::AppExitRequest, ErrorInput>) + Send + Sync>,
}

impl ShutdownProgress {
    pub(super) fn for_request(app: &tauri::AppHandle, request_id: &str) -> Option<Self> {
        let coordinator = Arc::clone(app.state::<Arc<ExitCoordinator>>().inner());
        let round = match coordinator.begin_owner_progress(request_id) {
            Ok(round) => round?,
            Err(error) => {
                crate::control_plane::task_supervisor::report(app, super::exit_failure(error));
                return None;
            }
        };
        let app = app.clone();
        Some(Self {
            coordinator,
            request_id: request_id.to_owned(),
            round,
            publish: Arc::new(move |request| {
                let result = request.and_then(|request| {
                    app.emit("sdable-app-exit-requested", request)
                        .map_err(ErrorInput::source)
                });
                if let Err(error) = result {
                    crate::control_plane::task_supervisor::report(&app, super::exit_failure(error));
                }
            }),
        })
    }

    pub(super) fn observe_timeout(&self, label: &str) -> bool {
        match self
            .coordinator
            .observation_expired(&self.request_id, self.round, label)
        {
            Ok(Some(request)) => {
                (self.publish)(Ok(request));
                true
            }
            Ok(None) => self
                .coordinator
                .with_owner_round(&self.request_id, self.round, || Ok(()))
                .ok()
                .flatten()
                .is_some(),
            Err(error) => {
                (self.publish)(Err(error));
                false
            }
        }
    }

    pub(super) fn phase(
        &self,
        phase: crate::control_plane::exit::AppExitPhase,
    ) -> Result<(), ErrorInput> {
        if let Some(request) =
            self.coordinator
                .set_owner_phase(&self.request_id, self.round, phase)?
        {
            (self.publish)(Ok(request));
        }
        Ok(())
    }

    #[cfg(any(test, feature = "definition-command-test-support"))]
    pub(super) fn project_steps(
        &self,
        project: &str,
    ) -> crate::commands::project_execution_stop::progress::ExitProgress {
        let progress = self.clone();
        let parent = format!("project:{project}");
        Arc::new(move |mut step| {
            step.key = format!("{parent}/{}", step.key);
            step.parent_key = Some(match step.parent_key {
                Some(key) => format!("{parent}/{key}"),
                None => parent.clone(),
            });
            step.depends_on = step.depends_on.map(|keys| {
                keys.into_iter()
                    .map(|key| format!("{parent}/{key}"))
                    .collect()
            });
            match progress.coordinator.observe_owner_step(
                &progress.request_id,
                progress.round,
                step,
            ) {
                Ok(Some(request)) => (progress.publish)(Ok(request)),
                Ok(None) => {}
                Err(error) => (progress.publish)(Err(error)),
            }
        })
    }

    pub(super) fn owner(&self, key: String, label: String) -> OwnerProgress {
        self.owner_with_detail(key, label, None)
    }

    pub(super) fn owner_with_detail(
        &self,
        key: String,
        label: String,
        detail: Option<String>,
    ) -> OwnerProgress {
        let owner = OwnerProgress {
            progress: self.clone(),
            key,
            label,
            detail,
            started_at: Arc::new(OnceLock::new()),
        };
        owner.observe(ActionStepStatus::Pending, None, None, false);
        owner
    }
}

#[derive(Clone)]
pub(super) struct OwnerProgress {
    progress: ShutdownProgress,
    key: String,
    label: String,
    detail: Option<String>,
    started_at: Arc<OnceLock<u64>>,
}

impl OwnerProgress {
    pub(super) fn started(&self) {
        if let Ok(now) = crate::control_plane::now_ms() {
            let _ = self.started_at.set(now);
        }
        self.observe(ActionStepStatus::Active, None, None, false);
    }

    pub(super) fn returned(&self, result: &Result<CloseReport, ScopedError>) {
        let (status, detail, diagnostic) = owner_result(result);
        self.observe(
            status,
            detail,
            diagnostic,
            status != ActionStepStatus::Pending,
        );
    }

    fn observe(
        &self,
        status: ActionStepStatus,
        detail: Option<String>,
        diagnostic: Option<serde_json::Value>,
        finished: bool,
    ) {
        let step = ActionStep {
            key: self.key.clone(),
            depends_on: Some(Vec::new()),
            label: Some(self.label.clone()),
            status,
            detail: match (&self.detail, detail) {
                (Some(identity), Some(result)) => Some(format!("{identity}\n{result}")),
                (Some(identity), None) => Some(identity.clone()),
                (None, result) => result,
            },
            diagnostic,
            started_at_ms: self.started_at.get().copied(),
            finished_at_ms: finished
                .then(crate::control_plane::now_ms)
                .and_then(Result::ok),
            ..ActionStep::default()
        };
        match self.progress.coordinator.observe_owner_step(
            &self.progress.request_id,
            self.progress.round,
            step,
        ) {
            Ok(Some(request)) => (self.progress.publish)(Ok(request)),
            Ok(None) => {}
            Err(error) => (self.progress.publish)(Err(error)),
        }
    }
}

fn owner_result(
    result: &Result<CloseReport, ScopedError>,
) -> (ActionStepStatus, Option<String>, Option<serde_json::Value>) {
    let mut failures = Vec::new();
    let mut pending = Vec::new();
    let mut diagnostic = None;
    match result {
        Err(source) => {
            failures.push(source.technical_detail.clone());
            diagnostic = Some(serde_json::json!(exit_diagnostic(source.clone().into())));
        }
        Ok(report) => {
            pending.extend(report.pending.iter().cloned());
            for failure in &report.failures {
                failures.push(failure.summary.clone());
                diagnostic.get_or_insert_with(|| {
                    serde_json::json!(exit_diagnostic(failure.error.clone()))
                });
            }
        }
    }
    let status = if !failures.is_empty() {
        ActionStepStatus::Failed
    } else if !pending.is_empty() {
        ActionStepStatus::Pending
    } else {
        ActionStepStatus::Completed
    };
    failures.extend(pending);
    let detail = (!failures.is_empty()).then(|| failures.join("\n"));
    (status, detail, diagnostic)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod preview_tests;

#[cfg(feature = "definition-command-test-support")]
pub mod native_probe;
