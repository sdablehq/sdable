use super::*;
use sdable_core::{authority::AttemptId, error::ErrorInput, runtime_instance::ServiceRuntimeRef};

use crate::control_plane::preview::stopping::close_targets_with_recovery;
pub(crate) use crate::control_plane::preview::stopping::{
    AttemptStopMode, AttemptStopOutcome, close_attempt_services_admitted,
};
#[cfg(test)]
pub(crate) use crate::control_plane::preview::stopping::{record_stop_outcome, stop_order};
pub(crate) fn request_stop_for_exit(
    app: tauri::AppHandle,
    project: ProjectId,
    attempt: AttemptId,
    mode: crate::control_plane::shutdown::StopMode,
) -> Result<crate::control_plane::shutdown::CloseObservation, ErrorInput> {
    let supervisor = crate::control_plane::task_supervisor::supervisor(&app)?;
    let lease = app
        .state::<RegistryState>()
        .runtime
        .begin_stop_lifecycle(&attempt)?;
    crate::control_plane::shutdown::CloseObservation::request_stop(
        supervisor.as_ref(),
        format!("Preview {}", attempt.as_str()),
        async move {
            let state = app.state::<RegistryState>();
            let result = stop_attempt_services_with_lease(
                &state,
                &project,
                &attempt,
                AttemptStopMode::Exit {
                    force: mode == crate::control_plane::shutdown::StopMode::Force,
                },
                None,
                Some(lease),
                None,
                None,
            )
            .await;
            super::app_exit::preview_close_report(project, attempt, result)
        },
        |_| {},
    )
}

pub(super) async fn stop_attempt_services_inner(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &AttemptId,
    mode: AttemptStopMode,
    progress: Option<&mut control_plane::managed_execution::ManagedExecution<'_>>,
) -> Result<AttemptStopOutcome, ErrorInput> {
    stop_attempt_services_with_lease(state, project, attempt, mode, progress, None, None, None)
        .await
}

pub(super) async fn stop_attempt_services_observed(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &AttemptId,
    mode: AttemptStopMode,
    observer: Option<crate::control_plane::preview::stopping::StopObserver>,
) -> Result<AttemptStopOutcome, ErrorInput> {
    stop_attempt_services_with_lease(state, project, attempt, mode, None, None, observer, None)
        .await
}
pub(super) async fn stop_attempt_services_for_removal(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &AttemptId,
    recovery: Arc<crate::control_plane::project_handle::ProjectLifecycle>,
) -> Result<AttemptStopOutcome, ErrorInput> {
    stop_attempt_services_with_lease(
        state,
        project,
        attempt,
        AttemptStopMode::Explicit,
        None,
        None,
        None,
        Some(recovery),
    )
    .await
}

pub(super) async fn stop_attempt_services_for_candidate(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &AttemptId,
    recovery: Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    force: bool,
) -> Result<AttemptStopOutcome, ErrorInput> {
    stop_attempt_services_with_lease(
        state,
        project,
        attempt,
        AttemptStopMode::Exit { force },
        None,
        None,
        None,
        Some(recovery),
    )
    .await
}

async fn stop_attempt_services_with_lease(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &AttemptId,
    mode: AttemptStopMode,
    mut progress: Option<&mut control_plane::managed_execution::ManagedExecution<'_>>,
    lease: Option<crate::control_plane::preview::PreviewLifecycleLease>,
    observer: Option<crate::control_plane::preview::stopping::StopObserver>,
    recovery: Option<Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
) -> Result<AttemptStopOutcome, ErrorInput> {
    let setup_app = state.app_handle.clone();
    let setup_project = project.clone();
    let setup_attempt = attempt.clone();
    let setup_lease = lease;
    let setup_recovery = recovery.clone();
    let (root, providers, lease, snapshot, ordered) =
        control_plane::blocking::run("Attempt stop owner setup", move || {
            let state = setup_app.state::<RegistryState>();
            let root = match setup_recovery.as_ref() {
                Some(recovery) => {
                    state.project_preview_runtime_for_recovery(&setup_project, recovery)?
                }
                None => state
                    .project_preview_runtime(&setup_project)
                    .map_err(ErrorInput::message)?,
            };
            let providers = state.preview_providers.with_runtime_root(root.clone());
            let lease = match setup_lease {
                Some(lease) => lease,
                None => state.runtime.begin_stop_lifecycle(&setup_attempt)?,
            };
            let snapshot = state
                .runtime
                .snapshot_for_recovery(&setup_project, setup_recovery.as_ref())?;
            let (_, ordered, _, _) = close_targets_with_recovery(
                &state.runtime,
                &root,
                &setup_project,
                &setup_attempt,
                setup_recovery.as_ref(),
            )?;
            Ok((root, providers, lease, snapshot, ordered))
        })
        .await?;
    emit_preview_projection_invalidation(state, project);
    for binding in snapshot.bindings_for_attempt(attempt) {
        state.runtime.emit_activity(
            &state.app_handle,
            project,
            &ServiceRuntimeRef::new(attempt.clone(), binding.service_id),
        );
    }
    if let Some(progress) = progress.as_deref_mut() {
        let services = snapshot
            .runtime_basis(attempt)
            .map(|basis| basis.effective_services)
            .unwrap_or_default();
        let plan = stop_plan(&ordered, &services);
        progress.plan_async(plan).await?;
    }
    let native_report = match state.runtime.request_stop_native_releases_observed(
        &state.app_handle,
        Some(attempt),
        observer.clone(),
    ) {
        Ok(observation) => {
            observation
                .wait_settled(std::time::Instant::now() + Duration::from_secs(35))
                .await
        }
        Err(error) => crate::control_plane::shutdown::CloseReport::failed(error),
    };
    let native_pending = if native_report.pending.is_empty() {
        Vec::new()
    } else {
        state
            .runtime
            .native_release_instances()?
            .into_iter()
            .filter(|(_, instance)| &instance.attempt_id == attempt)
            .map(|(_, instance)| instance)
            .collect::<Vec<_>>()
    };
    let controller = state.runtime.clone();
    let projection_project = project.clone();
    let project = project.clone();
    let native_attempt = attempt.clone();
    let attempt = attempt.clone();
    let (task, mut receiver) = crate::control_plane::preview::stopping::spawn_close(
        controller,
        providers,
        root,
        project,
        attempt,
        mode,
        lease,
        progress.is_some(),
        observer,
        recovery,
    );
    let projection_errors = if let Some(owner) = progress.as_deref_mut() {
        owner.drain_domain_progress(&mut receiver, |_| Ok(())).await
    } else {
        while receiver.recv().await.is_some() {}
        Vec::new()
    };
    let outcome = task
        .await
        .map_err(|error| {
            ErrorInput::from(crate::response::unwind::tauri_join_failure(
                "stop_attempt_services_inner",
                error,
            ))
        })
        .and_then(|result| result);
    emit_preview_projection_invalidation(state, &projection_project);
    let outcome = match outcome {
        Ok(outcome) => Ok(outcome.merge_native_report(
            &projection_project,
            &native_attempt,
            native_report,
            native_pending,
        )),
        Err(primary) => {
            let mut primary =
                sdable_core::error::ErrorScope::named("stop_change_execution").capture(primary);
            for failure in native_report.failures {
                primary.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed")
                        .capture(failure.error),
                );
            }
            Err(primary.into())
        }
    };
    if projection_errors.is_empty() {
        outcome
    } else {
        let primary = match outcome {
            Err(error) => error,
            Ok(_) => ErrorInput::from("Preview stop progress could not be recorded"),
        };
        let mut error =
            sdable_core::error::ErrorScope::named("stop_change_execution").capture(primary);
        for handling in projection_errors {
            error.handling_failed(
                sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
            );
        }
        Err(error.into())
    }
}

pub(super) fn stop_plan(
    ordered: &[ServiceRuntimeRef],
    services: &[sdable_core::runtime::ProjectServiceDefinition],
) -> Vec<sdable_core::action::ActionStep> {
    let mut plan = Vec::new();
    plan.extend(ordered.iter().map(|binding| {
        let key = format!("stop:{}", binding.service_id);
        let step = sdable_core::action::ActionStep {
            key: key.clone(),
            label: services
                .iter()
                .find(|service| service.id == binding.service_id)
                .map(|service| service.name.clone()),
            depends_on: None,
            ..Default::default()
        };
        step
    }));
    plan.push(sdable_core::action::ActionStep {
        key: "stop:tilt".into(),
        ..Default::default()
    });
    plan
}
