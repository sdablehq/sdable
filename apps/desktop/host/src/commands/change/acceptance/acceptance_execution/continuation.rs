use super::*;

pub(in crate::commands) fn mark_step(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    step: AcceptStep,
) -> Result<(), ErrorInput> {
    match continuation(project)? {
        Some(permit) => {
            super::super::acceptance_steps::mark_accept_step_active_with_continuation(
                state, project, change, step, &permit,
            )
        }
        None => super::super::acceptance_steps::mark_accept_step_active(
            state, project, change, step,
        ),
    }
}
pub(in crate::commands) fn settle_step(
    state: &RegistryState,
    lease: &WriterLease,
    change: &sdable_core::authority::ChangeId,
    step: AcceptStep,
    receipt: sdable_core::authority::ReceiptState,
    result: Option<String>,
    error: Option<String>,
) -> Result<sdable_core::acceptance::AcceptProgress, ErrorInput> {
    match continuation(&lease.project_id)? {
        Some(permit) => {
            super::super::acceptance_steps::settle_accept_step_with_continuation(
                state, lease, change, step, receipt, result, error, &permit,
            )
        }
        None => super::super::acceptance_steps::settle_accept_step(
            state, lease, change, step, receipt, result, error,
        ),
    }
}
pub(in crate::commands) fn review_input(
    controller: &ChangeController,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    basis: &str,
) -> Result<sdable_core::evidence::review::ReviewInput, ErrorInput> {
    match continuation(project)? {
        Some(permit) => {
            controller.current_review_input_with_continuation(project, change, basis, &permit)
        }
        None => controller.current_review_input(project, change, basis),
    }
}
pub(in crate::commands) fn accept_with_progress<'a>(
    state: &'a RegistryState,
    project: ProjectId,
    change: String,
    request: String,
    receipt: String,
    work: impl FnOnce(
        &mut control_plane::managed_execution::ManagedExecution<'a>,
    ) -> Result<
        sdable_core::acceptance::AcceptProgress,
        sdable_core::error::ScopedError,
    >,
) -> Result<sdable_core::acceptance::AcceptProgress, ErrorInput> {
    use control_plane::managed_execution::ManagedExecution;
    match continuation(&project)? {
        Some(permit) => ManagedExecution::accept_with_progress_and_continuation(
            state, project, change, request, receipt, &permit, work,
        ),
        None => {
            ManagedExecution::accept_with_progress(state, project, change, request, receipt, work)
        }
    }
    .map_err(ErrorInput::from)
}

pub(super) fn release_owned_lease(
    controller: &ChangeController,
    lease: &WriterLease,
    permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
) -> Result<(), ErrorInput> {
    let release = |authority: &mut sdable_core::authority_storage::AuthorityRepository| {
        if authority.lease_is_current(lease)? {
            let mut next = authority.begin_project(&lease.project_id, &[], &[])?;
            next.release_writer_lease(lease)?;
            next.commit()?;
        }
        Ok(())
    };
    match permit {
        Some(permit) => {
            controller
                .authority
                .write_owned_continuation(&lease.project_id, permit, release)
        }
        None => controller.authority.write_owned(&lease.project_id, release),
    }
}

pub(in crate::commands) fn lock_authority<T>(
    controller: &ChangeController,
    project: &ProjectId,
    write: impl FnOnce(
        &mut sdable_core::authority_storage::AuthorityRepository,
    ) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    match continuation(project)? {
        Some(permit) => controller
            .authority
            .write_owned_continuation(project, &permit, write),
        None => controller.authority.write_owned(project, write),
    }
}
pub(in crate::commands) fn read_authority<T>(
    controller: &ChangeController,
    project: &ProjectId,
    read: impl FnOnce(&sdable_core::authority_storage::AuthorityRepository) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    match continuation(project)? {
        Some(permit) => controller
            .authority
            .read_owned_continuation(project, &permit, read),
        None => controller.authority.read_owned(project, read),
    }
}
pub(in crate::commands) fn update_authority<T>(
    controller: &ChangeController,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    commands: &[sdable_core::authority::CommandId],
    references: &[sdable_core::authority::ChangeId],
    update: impl FnOnce(&mut sdable_core::authority::AuthorityStore) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    lock_authority(controller, project, |authority| {
        authority.update_change(project, change, commands, references, update)
    })
}
pub(in crate::commands) fn continuation(
    project: &ProjectId,
) -> Result<Option<crate::control_plane::project_handle::ProjectContinuation>, ErrorInput> {
    CURRENT.with(|slot| {
        let owner = slot.borrow();
        match owner.as_ref() {
            Some(owner) => {
                if owner.identity.project_id != *project {
                    return Err("Acceptance continuation belongs to another Project".into());
                }
                Ok(owner.continuation.clone())
            }
            None => Ok(None),
        }
    })
}
pub(in crate::commands) fn basis_for_change_with_git(
    state: &RegistryState,
    git: &GitSession,
    change: &sdable_core::authority::ChangeRecord,
) -> Result<String, ErrorInput> {
    let permit = continuation(&change.project_id)?;
    super::super::capture_evidence::basis_for_change_with_git_and_continuation(
        state,
        git,
        change,
        permit.as_ref(),
    )
}

pub(in crate::commands) fn preview_runtime(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<std::path::PathBuf, ErrorInput> {
    CURRENT.with(|slot| match slot.borrow().as_ref() {
        Some(owner) => {
            if owner.identity.project_id != *project {
                return Err("Acceptance runtime belongs to another Project".into());
            }
            Ok(owner.runtime_root.clone())
        }
        None => state
            .project_preview_runtime(project)
            .map_err(|error| ErrorScope::named("acceptFailed").message(error).into()),
    })
}

pub(in crate::commands) fn load_runtime(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<sdable_core::change_runtime::ChangeRuntime, ErrorInput> {
    match continuation(project)? {
        Some(permit) => super::super::command_support::load_owned_definition_runtime(
            state, project, change, &permit,
        ),
        None => super::super::command_support::load_change_runtime(state, project, change),
    }
}
pub(in crate::commands) fn committed_observation(
    state: &RegistryState,
    request: &str,
    progress: sdable_core::acceptance::AcceptProgress,
) -> control_plane::change::accept_observation::AcceptObservation {
    let permit = match continuation(&progress.project_id) {
        Ok(permit) => permit,
        Err(error) => {
            control_plane::task_supervisor::report(
                &state.app_handle,
                ErrorScope::named("errorHandlingFailed").capture(error),
            );
            None
        }
    };
    control_plane::change::accept_observation::committed_with_continuation(
        state,
        request,
        progress,
        permit.as_ref(),
    )
}

#[cfg(test)]
#[path = "reader_tests.rs"]
mod reader_tests;
