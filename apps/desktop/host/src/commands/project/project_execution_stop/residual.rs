use super::*;
use sdable_core::authority::AttemptId;
use sdable_core::runtime::{AttemptServiceBinding, RuntimeStore};
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) fn discover_attempts(
    runtime: &RuntimeStore,
    root: &Path,
    project: &ProjectId,
    native: impl IntoIterator<Item = AttemptId>,
) -> Result<BTreeSet<AttemptId>, ErrorInput> {
    let mut attempts = crate::control_plane::exit::pending_preview_bindings(runtime, root)
        .into_iter()
        .map(|binding| binding.attempt_id)
        .collect::<BTreeSet<_>>();
    attempts.extend(native);
    attempts.extend(
        crate::resource_owner::scopes_for_project(root, project)?
            .into_iter()
            .map(|scope| AttemptId::from(scope.attempt_id)),
    );
    Ok(attempts)
}

pub(super) async fn stop_unlisted(
    state: &RegistryState,
    project: &ProjectId,
    lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    known: &BTreeSet<AttemptId>,
    force: bool,
    settled: &mut Vec<AttemptServiceBinding>,
    pending: &mut Vec<crate::StopProjectExecutionPending>,
    failures: &mut Vec<crate::StopProjectExecutionFailure>,
) -> Result<(), ErrorInput> {
    let root = state.project_preview_runtime_for_recovery(project, lifecycle)?;
    let runtime = state.runtime.recovery_snapshot(project, lifecycle)?;
    let native = state
        .runtime
        .native_release_instances()?
        .into_iter()
        .filter(|(id, _)| id == project)
        .map(|(_, instance)| instance.attempt_id);
    for attempt in discover_attempts(&runtime, &root, project, native)?.difference(known) {
        match super::super::attempt_runtime_stop::stop_attempt_services_for_candidate(
            state,
            project,
            attempt,
            Arc::clone(lifecycle),
            force,
        )
        .await
        {
            Ok(outcome) => {
                settled.extend(outcome.settled);
                for instance in outcome.pending {
                    pending.push(crate::StopProjectExecutionPending {
                        target: "attemptServices".into(),
                        resource_id: attempt.as_str().into(),
                        service_id: Some(instance.service_id.as_str().into()),
                        notice: format!(
                            "Preview Service {} is still closing",
                            instance.service_id.as_str()
                        ),
                    });
                }
                for (instance, error) in outcome.failures {
                    failures.push(crate::StopProjectExecutionFailure {
                        target: "attemptServices".into(),
                        resource_id: attempt.as_str().into(),
                        service_id: Some(instance.service_id.as_str().into()),
                        error: error.as_error().to_string(),
                        diagnostic: crate::response::diagnostic("stop_project_execution", error),
                    });
                }
                for error in outcome.unscoped_failures {
                    failures.push(crate::StopProjectExecutionFailure {
                        target: "attemptServices".into(),
                        resource_id: attempt.as_str().into(),
                        service_id: None,
                        error: error.as_error().to_string(),
                        diagnostic: crate::response::diagnostic("stop_project_execution", error),
                    });
                }
            }
            Err(error) => failures.push(crate::StopProjectExecutionFailure {
                target: "attemptServices".into(),
                resource_id: attempt.as_str().into(),
                service_id: None,
                error: error.as_error().to_string(),
                diagnostic: crate::response::diagnostic("stop_project_execution", error),
            }),
        }
    }
    Ok(())
}

pub(super) fn schedule_draft_cleanup(app: &tauri::AppHandle, project: &sdable_core::ProjectId) {
    use crate::control_plane::task_supervisor::{TaskLifetime, report, supervisor};
    use tauri::Manager;
    let scope = sdable_core::error::ErrorScope::named("draftTransportCleanup");
    let work_app = app.clone();
    let project = project.clone();
    let submitted = supervisor(app).and_then(|owner| {
        owner.submit_reported(
            "draftTransportCleanup",
            TaskLifetime::Maintenance,
            async move {
                crate::control_plane::blocking::run("Draft transport cleanup", move || {
                    work_app
                        .state::<crate::RegistryState>()
                        .sessions
                        .discard_draft_transports(&project, None, None)
                })
                .await
                .map_err(|error| scope.capture(error))
            },
        )
    });
    if let Err(error) = submitted {
        report(app, error);
    }
}
