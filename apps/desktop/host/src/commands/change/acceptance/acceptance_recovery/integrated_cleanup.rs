use super::*;

pub(super) fn resume_integrated_cleanup(
    git: &crate::git::GitSession,
    owner: &mut control_plane::managed_execution::ManagedExecution<'_>,
    force: Option<&[sdable_core::acceptance::AcceptClosingRemaining]>,
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeRecord,
    attempt: &sdable_core::authority::AttemptRecord,
    progress: &sdable_core::acceptance::AcceptProgress,
    source: &std::path::Path,
    destination_ref: &str,
    expected_basis: &str,
    command: &str,
) -> Result<sdable_core::acceptance::AcceptProgress, AcceptFailure> {
    use sdable_core::acceptance::{AcceptStep, AcceptStepState};
    let integrated = super::acceptance_integration_guard::verify_recovery_postcondition(
        &state.change,
        git,
        source,
        progress,
        destination_ref,
    )?;
    if progress
        .step(AcceptStep::CleanupWorktree)
        .is_some_and(|step| {
            matches!(
                step.state,
                AcceptStepState::Active | AcceptStepState::Failed
            )
        })
    {
        let workspace_id = change
            .workspace
            .id
            .as_ref()
            .ok_or("Change Workspace identity is missing")?;
        let basis = sdable_core::git_material::WorkspaceCleanupBasis {
            workspace_id: workspace_id.as_str().to_owned(),
            common_directory: git
                .git_common_directory(source)
                .map_err(ErrorInput::source)?,
            commit: integrated.to_owned(),
        };
        super::acceptance_closing::observe_cleanup_target(git, source, &basis)?;
    }
    let lease = super::acceptance_execution::update_authority(
        &state.change,
        project,
        &change.id,
        &[],
        &[],
        |next| {
            let persisted = next
                .accept_progress(&change.id)
                .ok_or("Accept recovery plan disappeared")?;
            if persisted != *progress {
                return Err(
                    "Accept progress changed after cleanup observation; retain the original plan"
                        .into(),
                );
            }
            verify_recovery_owner(next, &persisted, expected_basis)?;
            next.acquire_writer_lease(project, "desktop-accept-cleanup-recovery")
                .map_err(ErrorInput::from)
        },
    )?;
    super::acceptance_execution::adopt(&lease);
    let result = (|| {
        super::acceptance_effects::retry_failed_accept_steps(state, &lease, &change.id, command)?;
        if !stop_accept_change_sessions(owner, force, state, project, &change.id, &lease, command)?
        {
            return super::acceptance_closing::read(state, project, &change.id)
                .map_err(AcceptFailure::from);
        }
        if progress
            .step(AcceptStep::CleanupWorktree)
            .is_none_or(|step| step.state != AcceptStepState::Completed)
        {
            execute_accept_step(
                state,
                &lease,
                &change.id,
                AcceptStep::CleanupWorktree,
                || {
                    super::attempt_runtime_remove::remove_attempt_runtime_for_accept(
                        state,
                        project,
                        &attempt.id,
                        Some(owner),
                    )?;
                    let workspace = change
                        .workspace
                        .id
                        .as_ref()
                        .ok_or("Change Workspace identity is missing")?;
                    let path = crate::git::workspace_path(source, workspace.as_str())
                        .map_err(ErrorInput::source)?;
                    super::acceptance_closing::remove_worktree(
                        git,
                        owner,
                        state,
                        project,
                        &change.id,
                        source,
                        workspace.as_str(),
                        integrated,
                        None,
                        "removeChangeWorktree",
                    )?;
                    Ok::<_, ErrorInput>(path.to_string_lossy().into_owned())
                },
            )?;
        }
        super::accept_finalization::finish(state, project, &change.id, &lease)
            .map_err(AcceptFailure::from)
    })();
    if let Err(mut error) = result {
        if let Err(handling) = super::acceptance_execution::release_after_failure(state, &lease) {
            error.0.handling_failed(
                sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
            );
        }
        return Err(error);
    }
    result
}
