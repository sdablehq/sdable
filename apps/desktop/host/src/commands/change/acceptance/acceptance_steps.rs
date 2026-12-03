use super::*;
use sdable_core::error::ErrorInput;

pub(super) fn accept_step_key(step: sdable_core::acceptance::AcceptStep) -> &'static str {
    match step {
        sdable_core::acceptance::AcceptStep::ArchiveOpenSpec => "archive-openspec",
        sdable_core::acceptance::AcceptStep::CommitWorktree => "commit-worktree",
        sdable_core::acceptance::AcceptStep::FastForwardDestination => "fast-forward-destination",
        sdable_core::acceptance::AcceptStep::CleanupWorktree => "cleanup-worktree",
        sdable_core::acceptance::AcceptStep::StopChangeSessions => "stop-change-sessions",
    }
}

pub(super) fn accept_step_description(
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    revision: u64,
    command_id: &str,
    step: sdable_core::acceptance::AcceptStep,
) -> String {
    format!(
        "accept|{}|{}|{}|{}|{}",
        project_id.as_str(),
        change_id.as_str(),
        revision,
        command_id,
        accept_step_key(step)
    )
}

pub(super) fn mark_accept_step_active(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    step: sdable_core::acceptance::AcceptStep,
) -> Result<(), ErrorInput> {
    mark_accept_step_active_with_owner(state, project_id, change_id, step, None)
}
pub(super) fn mark_accept_step_active_with_continuation(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    step: sdable_core::acceptance::AcceptStep,
    permit: &crate::control_plane::project_handle::ProjectContinuation,
) -> Result<(), ErrorInput> {
    mark_accept_step_active_with_owner(state, project_id, change_id, step, Some(permit))
}
fn mark_accept_step_active_with_owner(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    step: sdable_core::acceptance::AcceptStep,
    permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
) -> Result<(), ErrorInput> {
    let marked = match permit {
        Some(permit) => {
            state
                .change
                .authority
                .write_owned_continuation(project_id, permit, |authority| {
                    mark_accept_step_active_in_transaction(authority, project_id, change_id, step)
                })?
        }
        None => state
            .change
            .authority
            .write_owned(project_id, |authority| {
                mark_accept_step_active_in_transaction(authority, project_id, change_id, step)
            })?,
    };
    let Some(project_id) = marked else {
        return Ok(());
    };
    emit_change_projection_invalidation(state, &project_id);
    state.publish_change_summaries(&project_id, std::slice::from_ref(change_id));
    Ok(())
}

fn mark_accept_step_active_in_transaction(
    authority: &mut sdable_core::authority_storage::AuthorityRepository,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    step: sdable_core::acceptance::AcceptStep,
) -> Result<Option<ProjectId>, ErrorInput> {
    let mut next = authority
        .begin_change(project_id, change_id, &[], &[])
        .map_err(ErrorInput::from)?;
    let mut progress = next
        .accept_progress(change_id)
        .ok_or_else(|| "Accept progress is missing")?;
    let progress_project = progress.project_id.clone();
    let item = progress
        .step_mut(step)
        .ok_or_else(|| "Accept progress step is missing")?;
    if item.state == sdable_core::acceptance::AcceptStepState::Skipped
        || item.state == sdable_core::acceptance::AcceptStepState::Completed
    {
        return Ok(None);
    }
    item.state = sdable_core::acceptance::AcceptStepState::Active;
    next.set_accept_progress(progress)
        .map_err(ErrorInput::from)?;
    next.commit().map_err(ErrorInput::from)?;
    Ok(Some(progress_project))
}

pub(super) fn settle_accept_step(
    state: &RegistryState,
    lease: &sdable_core::authority::WriterLease,
    change_id: &sdable_core::authority::ChangeId,
    step: sdable_core::acceptance::AcceptStep,
    receipt_state: sdable_core::authority::ReceiptState,
    result: Option<String>,
    error: Option<String>,
) -> Result<sdable_core::acceptance::AcceptProgress, ErrorInput> {
    settle_accept_step_with_owner(
        state,
        lease,
        change_id,
        step,
        receipt_state,
        result,
        error,
        None,
    )
}
pub(super) fn settle_accept_step_with_continuation(
    state: &RegistryState,
    lease: &sdable_core::authority::WriterLease,
    change_id: &sdable_core::authority::ChangeId,
    step: sdable_core::acceptance::AcceptStep,
    receipt_state: sdable_core::authority::ReceiptState,
    result: Option<String>,
    error: Option<String>,
    permit: &crate::control_plane::project_handle::ProjectContinuation,
) -> Result<sdable_core::acceptance::AcceptProgress, ErrorInput> {
    settle_accept_step_with_owner(
        state,
        lease,
        change_id,
        step,
        receipt_state,
        result,
        error,
        Some(permit),
    )
}
fn settle_accept_step_with_owner(
    state: &RegistryState,
    lease: &sdable_core::authority::WriterLease,
    change_id: &sdable_core::authority::ChangeId,
    step: sdable_core::acceptance::AcceptStep,
    receipt_state: sdable_core::authority::ReceiptState,
    result: Option<String>,
    error: Option<String>,
    permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
) -> Result<sdable_core::acceptance::AcceptProgress, ErrorInput> {
    let progress = match permit {
        Some(permit) => state.change.authority.write_owned_continuation(
            &lease.project_id,
            permit,
            |authority| {
                settle_accept_step_with_repository(
                    authority,
                    lease,
                    change_id,
                    step,
                    receipt_state,
                    result,
                    error,
                )
            },
        )?,
        None => state
            .change
            .authority
            .write_owned(&lease.project_id, |authority| {
                settle_accept_step_with_repository(
                    authority,
                    lease,
                    change_id,
                    step,
                    receipt_state,
                    result,
                    error,
                )
            })?,
    };
    emit_change_projection_invalidation(state, &lease.project_id);
    state.publish_change_summaries(&lease.project_id, std::slice::from_ref(change_id));
    Ok(progress)
}

fn settle_accept_step_with_repository(
    authority: &mut sdable_core::authority_storage::AuthorityRepository,
    lease: &sdable_core::authority::WriterLease,
    change_id: &sdable_core::authority::ChangeId,
    step: sdable_core::acceptance::AcceptStep,
    receipt_state: sdable_core::authority::ReceiptState,
    result: Option<String>,
    error: Option<String>,
) -> Result<sdable_core::acceptance::AcceptProgress, ErrorInput> {
    let mut next = authority
        .begin_change(&lease.project_id, change_id, &[], &[])
        .map_err(ErrorInput::from)?;
    let progress = settle_accept_step_in_transaction(
        &mut next,
        lease,
        change_id,
        step,
        receipt_state,
        result,
        error,
    )?;
    next.commit().map_err(ErrorInput::from)?;
    Ok(progress)
}
pub(super) fn settle_accept_step_in_transaction(
    next: &mut sdable_core::authority::AuthorityTransaction<'_>,
    lease: &sdable_core::authority::WriterLease,
    change_id: &sdable_core::authority::ChangeId,
    step: sdable_core::acceptance::AcceptStep,
    receipt_state: sdable_core::authority::ReceiptState,
    result: Option<String>,
    error: Option<String>,
) -> Result<sdable_core::acceptance::AcceptProgress, ErrorInput> {
    next.settle_accept_step(change_id, lease, step, receipt_state, result, error, None)
        .map_err(ErrorInput::from)
}

pub(super) fn release_accept_lease(
    state: &RegistryState,
    lease: &sdable_core::authority::WriterLease,
) -> Result<(), ErrorInput> {
    state
        .change
        .authority
        .write_owned(&lease.project_id, |authority| {
            let mut next = authority
                .begin_project(&lease.project_id, &[], &[])
                .map_err(ErrorInput::from)?;
            next.release_writer_lease(lease).map_err(ErrorInput::from)?;
            next.commit().map_err(ErrorInput::from)?;
            Ok(())
        })?;
    emit_change_projection_invalidation(state, &lease.project_id);
    Ok(())
}
