use super::attempt_runtime_stop::close_attempt_services_admitted;
use super::*;
use sdable_core::{authority::AttemptId, error::ErrorInput};

pub(super) fn remove_attempt_runtime_inner(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &AttemptId,
) -> Result<(), ErrorInput> {
    remove_attempt_runtime_with_progress(state, project, attempt, None)
}

pub(super) fn remove_attempt_runtime_with_progress(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &AttemptId,
    progress: Option<&mut control_plane::managed_execution::ManagedExecution<'_>>,
) -> Result<(), ErrorInput> {
    remove_attempt_runtime_with_access(state, project, attempt, progress, None, None)
}

pub(super) fn remove_attempt_runtime_for_accept(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &AttemptId,
    progress: Option<&mut control_plane::managed_execution::ManagedExecution<'_>>,
) -> Result<(), ErrorInput> {
    let permit = super::acceptance_execution::continuation(project)?;
    let root = super::acceptance_execution::preview_runtime(state, project)?;
    remove_attempt_runtime_with_access(
        state,
        project,
        attempt,
        progress,
        Some(root),
        permit.as_ref(),
    )
}

fn remove_attempt_runtime_with_access(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &AttemptId,
    mut progress: Option<&mut control_plane::managed_execution::ManagedExecution<'_>>,
    root: Option<std::path::PathBuf>,
    permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
) -> Result<(), ErrorInput> {
    let root = match root {
        Some(root) => root,
        None => state
            .project_preview_runtime(project)
            .map_err(ErrorInput::message)?,
    };
    let providers = state.preview_providers.with_runtime_root(root.clone());
    let _lease = state.runtime.begin_stop_lifecycle(attempt)?;
    emit_preview_projection_invalidation(state, project);
    let snapshot = match permit {
        Some(permit) => state.runtime.snapshot_with_continuation(project, permit)?,
        None => state.runtime.snapshot(project)?,
    };
    for binding in snapshot.bindings_for_attempt(attempt) {
        state.runtime.emit_activity(
            &state.app_handle,
            project,
            &sdable_core::runtime_instance::ServiceRuntimeRef::new(
                attempt.clone(),
                binding.service_id,
            ),
        );
    }
    remove_attempt_runtime_admitted_with_progress(
        &state.runtime,
        &providers,
        &root,
        project,
        attempt,
        progress.as_deref_mut(),
        permit,
    )?;
    super::terminal_capture::release(state, project, attempt)?;
    emit_preview_projection_invalidation(state, project);
    Ok(())
}

#[cfg(test)]
pub(crate) fn remove_attempt_runtime_admitted(
    controller: &crate::control_plane::preview::PreviewController,
    providers: &crate::preview_provider::PreviewProviderRegistry,
    root: &std::path::Path,
    project: &ProjectId,
    attempt: &AttemptId,
) -> Result<(), ErrorInput> {
    remove_attempt_runtime_admitted_with_progress(
        controller, providers, root, project, attempt, None, None,
    )
}

fn remove_attempt_runtime_admitted_with_progress(
    controller: &crate::control_plane::preview::PreviewController,
    providers: &crate::preview_provider::PreviewProviderRegistry,
    root: &std::path::Path,
    project: &ProjectId,
    attempt: &AttemptId,
    mut progress: Option<&mut control_plane::managed_execution::ManagedExecution<'_>>,
    permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
) -> Result<(), ErrorInput> {
    controller.retire_resources(project, attempt, || {
        let receipt = match crate::attempt_runtime_removal::load(root, project, attempt)? {
            Some(receipt) => Some(receipt),
            None => {
                match permit {
                    Some(permit) => {
                        control_plane::preview::stopping::close_attempt_services_with_continuation(
                            controller,
                            providers,
                            root,
                            project,
                            attempt,
                            AttemptStopMode::Explicit,
                            None,
                            permit,
                        )
                    }
                    None => close_attempt_services_admitted(
                        controller,
                        providers,
                        root,
                        project,
                        attempt,
                        AttemptStopMode::Explicit,
                        None,
                    ),
                }?
                .require_settled()?;
                let scopes = crate::resource_owner::scopes_for_attempt(root, project, attempt)?;
                let mut targets = Vec::new();
                for scope in scopes {
                    if let Some(target) = crate::resource_owner::settled_run_target(&scope)? {
                        targets.push(target);
                    }
                }
                let tilt = crate::workspace_tilt::settled_attempt_target(root, project, attempt)?;
                if targets.is_empty() && tilt.is_none() {
                    None
                } else {
                    Some(crate::attempt_runtime_removal::publish_settled(
                        root, project, attempt, targets, tilt,
                    )?)
                }
            }
        };
        if let Some(receipt) = receipt {
            if let Some(owner) = progress.as_deref_mut() {
                owner.admit_children(
                    "cleanupWorktree",
                    [
                        (
                            "removePrivateRuntimeDirectories",
                            "Remove settled private runtime directories",
                        ),
                        (
                            "commitRuntimeBindings",
                            "Commit Attempt bindings and capture retirement",
                        ),
                        (
                            "finishRuntimeRemovalReceipt",
                            "Finish original removal receipt",
                        ),
                    ]
                    .into_iter()
                    .map(|(key, label)| sdable_core::action::ActionStep {
                        key: key.into(),
                        label: Some(label.into()),
                        ..Default::default()
                    })
                    .collect(),
                )?;
            }
            observed(&mut progress, "removePrivateRuntimeDirectories", || {
                crate::attempt_runtime_removal::retire_and_remove_targets(&receipt)
            })?;
            observed(&mut progress, "commitRuntimeBindings", || {
                remove_bindings(controller, project, attempt, permit)
            })?;
            observed(&mut progress, "finishRuntimeRemovalReceipt", || {
                crate::attempt_runtime_removal::finish(receipt)
            })?;
        } else {
            crate::attempt_runtime_removal::finish_empty_scope(root, project, attempt)?;
            remove_bindings(controller, project, attempt, permit)?;
        }
        Ok(())
    })
}

fn remove_bindings(
    controller: &crate::control_plane::preview::PreviewController,
    project: &ProjectId,
    attempt: &AttemptId,
    permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
) -> Result<(), ErrorInput> {
    let update = |store: &mut sdable_core::runtime::RuntimeStore| {
        store.remove_bindings_for_attempt(attempt);
        store.remove_captures_for_attempt(project, attempt);
        Ok(())
    };
    match permit {
        Some(permit) => controller.update_with_continuation(project, permit, update),
        None => controller.update_store(project, update),
    }
}

#[cfg(test)]
mod tests;

fn observed<T>(
    owner: &mut Option<&mut control_plane::managed_execution::ManagedExecution<'_>>,
    key: &str,
    work: impl FnOnce() -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    match owner.as_deref_mut() {
        Some(owner) => owner
            .step(key, || {
                work().map_err(|error| {
                    sdable_core::error::ErrorScope::named("acceptFailed").capture(error)
                })
            })
            .map_err(ErrorInput::from),
        None => work(),
    }
}
