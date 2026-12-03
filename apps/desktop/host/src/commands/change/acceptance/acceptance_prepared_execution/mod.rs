use super::acceptance_effects::{AcceptFailure, execute_accept_step, fail_accept_progress};
use super::*;
use sdable_core::acceptance::{
    AcceptIntegrationBasis, AcceptProgress, AcceptStep, AcceptStepState,
};
use sdable_core::error::ErrorInput;

pub(super) fn verify_target(
    git: &crate::git::GitSession,
    source: &std::path::Path,
    basis: &AcceptIntegrationBasis,
) -> Result<(), ErrorInput> {
    verify_target_head(git, source, basis, &basis.destination_parent)
}
pub(super) fn verify_target_head(
    git: &crate::git::GitSession,
    source: &std::path::Path,
    basis: &AcceptIntegrationBasis,
    head: &str,
) -> Result<(), ErrorInput> {
    let observation = git
        .observe_settled_checkout(source)
        .map_err(ErrorInput::source)?;
    verify_target_observation(&observation, basis, head)
}
pub(super) fn verify_target_observation(
    observation: &crate::git::GitObservation,
    basis: &AcceptIntegrationBasis,
    head: &str,
) -> Result<(), ErrorInput> {
    let branch_matches = observation.branch.as_deref().is_some_and(|branch| {
        basis.destination_ref == "HEAD"
            || basis.destination_ref == branch
            || basis.destination_ref == format!("refs/heads/{branch}")
    });
    if !branch_matches || observation.dirty() || !observation.conflicts.is_empty() {
        return Err("Accept target checkout is dirty, conflicted, or on another branch".into());
    }
    if observation.head.as_deref() != Some(head) {
        return Err(ErrorInput::source(crate::git::GitMaterialError::BasisChanged(
            "Accept target changed after Git check".into(),
        )));
    }
    Ok(())
}
pub(super) fn target_includes_commit(
    git: &crate::git::GitSession,
    source: &std::path::Path,
    basis: &AcceptIntegrationBasis,
    observation: &crate::git::GitObservation,
    commit: &str,
) -> Result<bool, ErrorInput> {
    let Some(head) = observation.head.as_deref() else {
        return Ok(false);
    };
    if verify_target_observation(observation, basis, head).is_err() {
        return Ok(false);
    }
    git.is_ancestor(source, commit, head)
        .map_err(ErrorInput::source)
}
pub(super) fn prepared_commit(
    git: &crate::git::GitSession,
    source: &std::path::Path,
    basis: &AcceptIntegrationBasis,
) -> Result<String, ErrorInput> {
    let branch = crate::git::workspace_branch(&basis.preparation_id).map_err(ErrorInput::source)?;
    let commit = git
        .resolve_ref(source, &branch)
        .map_err(ErrorInput::source)?;
    git.verify_accept_commit(
        source,
        &commit,
        &basis.destination_parent,
        &basis.final_tree,
    )
    .map_err(ErrorInput::source)?;
    Ok(commit)
}
pub(super) fn preparation_ref_exists(
    observation: &crate::git::GitObservation,
    basis: &AcceptIntegrationBasis,
) -> Result<bool, ErrorInput> {
    let branch = crate::git::workspace_branch(&basis.preparation_id).map_err(ErrorInput::source)?;
    let qualified = format!("heads/{branch}");
    let full = format!("refs/heads/{branch}");
    Ok(observation
        .refs
        .iter()
        .any(|item| item == &branch || item == &qualified || item == &full))
}

pub(super) fn can_abandon_prepared(
    progress: &AcceptProgress,
    mut receipt: impl FnMut(
        &sdable_core::authority::ReceiptId,
    ) -> Result<Option<sdable_core::authority::EffectReceipt>, ErrorInput>,
) -> Result<bool, ErrorInput> {
    if progress
        .step(AcceptStep::FastForwardDestination)
        .is_none_or(|step| step.state != AcceptStepState::Pending)
    {
        return Ok(false);
    }
    for step in &progress.steps {
        if !matches!(
            step.state,
            AcceptStepState::Pending | AcceptStepState::Skipped
        ) {
            return Ok(false);
        }
        if step.state == AcceptStepState::Skipped {
            continue;
        }
        let Some(id) = &step.receipt_id else {
            let unprepared_current_commit = step.step == AcceptStep::CommitWorktree
                && step.state == AcceptStepState::Pending
                && progress.presented_basis.as_ref().is_some_and(|basis| {
                    basis.final_commit_message.is_some() && basis.integration.is_none()
                });
            if unprepared_current_commit {
                continue;
            }
            return Ok(false);
        };
        let Some(receipt) = receipt(id)? else {
            return Ok(false);
        };
        if receipt.project_id != progress.project_id
            || receipt.change_id.as_ref() != Some(&progress.change_id)
        {
            return Ok(false);
        }
        let expected = match step.state {
            AcceptStepState::Pending => sdable_core::authority::ReceiptState::Prepared,
            _ => return Ok(false),
        };
        if receipt.state != expected {
            return Ok(false);
        }
    }
    Ok(true)
}
pub(super) fn has_unsettled_integration(
    progress: &AcceptProgress,
    mut receipt: impl FnMut(
        &sdable_core::authority::ReceiptId,
    ) -> Result<Option<sdable_core::authority::EffectReceipt>, ErrorInput>,
) -> Result<bool, ErrorInput> {
    let Some(step) = progress.step(AcceptStep::FastForwardDestination) else {
        return Ok(false);
    };
    if !matches!(
        step.state,
        AcceptStepState::Active | AcceptStepState::Failed
    ) {
        return Ok(false);
    }
    let id = step
        .receipt_id
        .as_ref()
        .ok_or("Integration receipt missing")?;
    let record = receipt(id)?.ok_or("Integration receipt unavailable")?;
    if record.project_id != progress.project_id
        || record.change_id.as_ref() != Some(&progress.change_id)
        || record.lease.project_id != progress.project_id
    {
        return Err("Integration receipt belongs to another plan".into());
    }
    let valid = match step.state {
        AcceptStepState::Active => {
            record.state == sdable_core::authority::ReceiptState::Prepared
                && record.result.is_none()
                && step.result.is_none()
        }
        AcceptStepState::Failed => {
            record.state == sdable_core::authority::ReceiptState::Failed
                && record.result.is_some()
                && record.result == step.result
                && step.error.is_some()
        }
        _ => false,
    };
    if !valid {
        return Err("Integration receipt differs from its plan".into());
    }
    Ok(true)
}
pub(super) fn reconcile_unknown_integration(
    git: &crate::git::GitSession,
    source: &std::path::Path,
    basis: &AcceptIntegrationBasis,
    progress: &AcceptProgress,
    expected_commit: &str,
    mut settle: impl FnMut(
        sdable_core::authority::ReceiptState,
        Option<String>,
        Option<String>,
    ) -> Result<(), ErrorInput>,
) -> Result<(), ErrorInput> {
    if progress
        .step(AcceptStep::FastForwardDestination)
        .is_none_or(|step| step.state != AcceptStepState::Active)
    {
        return Ok(());
    }
    let commit = prepared_commit(git, source, basis)?;
    if commit != expected_commit {
        return Err("Preparation ref differs from original accepted commit".into());
    }
    let observation = git
        .observe_settled_checkout(source)
        .map_err(ErrorInput::source)?;
    let head = observation
        .head
        .as_deref()
        .ok_or("Unknown integration target has no head")?;
    verify_target_observation(&observation, basis, head)?;
    if target_includes_commit(git, source, basis, &observation, &commit)? {
        settle(
            sdable_core::authority::ReceiptState::Settled,
            Some(commit),
            None,
        )
    } else if head == basis.destination_parent {
        Err("Unknown integration may have been applied and subsequently reset; inspect the original plan before recovery".into())
    } else {
        Err("Unknown integration result cannot be proven from target readback".into())
    }
}
fn finish_prepared_integration(
    git: &crate::git::GitSession,
    source: &std::path::Path,
    basis: &AcceptIntegrationBasis,
    commit: &str,
    possibly_applied: bool,
    settle: impl FnOnce(String) -> Result<(), ErrorInput>,
    fast_forward: impl FnOnce(&str) -> Result<(), ErrorInput>,
) -> Result<(), ErrorInput> {
    let observed = git
        .observe_settled_checkout(source)
        .map_err(ErrorInput::source)?;
    if (possibly_applied && target_includes_commit(git, source, basis, &observed, commit)?)
        || observed.head.as_deref() == Some(commit)
    {
        let head = observed
            .head
            .as_deref()
            .ok_or("Integration target has no head")?;
        verify_target_observation(&observed, basis, head)?;
        settle(commit.to_owned())
    } else {
        verify_target(git, source, basis).map_err(|error| {
            super::acceptance_effects::at_material_step(error, AcceptStep::FastForwardDestination)
        })?;
        let branch =
            crate::git::workspace_branch(&basis.preparation_id).map_err(ErrorInput::source)?;
        fast_forward(&branch)
    }
}
fn completed(progress: &AcceptProgress, step: AcceptStep) -> bool {
    progress.step(step).is_some_and(|item| {
        matches!(
            item.state,
            AcceptStepState::Completed | AcceptStepState::Skipped
        )
    })
}
fn read(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<AcceptProgress, ErrorInput> {
    super::acceptance_execution::read_authority(&state.change, project, |authority| {
        authority
            .accept_progress(change)?
            .ok_or_else(|| ErrorInput::from("Accept progress is missing"))
    })
}
fn settle_observed(
    state: &RegistryState,
    lease: &sdable_core::authority::WriterLease,
    change: &sdable_core::authority::ChangeId,
    step: AcceptStep,
    result: String,
) -> Result<(), ErrorInput> {
    super::acceptance_execution::settle_step(
        state,
        lease,
        change,
        step,
        sdable_core::authority::ReceiptState::Settled,
        Some(result),
        None,
    )
    .map(|_| ())
}

pub(super) fn recover(
    git: &crate::git::GitSession,
    owner: &mut control_plane::managed_execution::ManagedExecution<'_>,
    force: Option<&[sdable_core::acceptance::AcceptClosingRemaining]>,
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeRecord,
    attempt: &sdable_core::authority::AttemptRecord,
    command: &str,
) -> Result<AcceptProgress, AcceptFailure> {
    let source = super::acceptance_preparation::source_path(state, project)?;
    let progress = read(state, project, &change.id)?;
    let basis = progress
        .presented_basis
        .as_ref()
        .and_then(|item| item.integration.as_ref())
        .ok_or("Accept integration basis is missing")?;
    if basis.definition_digest != super::acceptance_preparation::definition_digest(change)? {
        return Err("Accepted Definition changed; do not resume this plan".into());
    }
    let missing_historical_message = progress
        .presented_basis
        .as_ref()
        .is_none_or(|value| value.final_commit_message.is_none());
    if missing_historical_message
        && progress
            .step(AcceptStep::CommitWorktree)
            .is_some_and(|item| item.state == AcceptStepState::Pending)
    {
        let safe = super::acceptance_execution::read_authority(
            &state.change,
            project,
            |authority| {
                authority.with_read_snapshot(|authority| {
                    can_abandon_prepared(&progress, |id| authority.effect_receipt(id))
                })
            },
        )?;
        let observation = git
            .observe_settled_checkout(&source)
            .map_err(ErrorInput::source)?;
        if safe && !preparation_ref_exists(&observation, basis)? {
            let head = observation
                .head
                .as_deref()
                .ok_or("Historical prepared target has no head")?;
            verify_target_observation(&observation, basis, head)?;
            super::acceptance_effects::abandon_accept_effect_plan(
                state,
                project,
                &change.id,
                "历史 Accept 未开始提交，缺少已确认的完整说明；请使用现有 Rework",
            )?;
            return Err("历史 Accept 未开始提交，缺少已确认的完整说明；请使用现有 Rework".into());
        }
    }
    if missing_historical_message {
        super::acceptance_commit_effect::prepared_original_commit(&state.change, &progress, basis)?;
    }
    super::acceptance_recovery::verify_pre_effect_review_basis(&progress, || {
        let current = super::acceptance_execution::basis_for_change_with_git(state, git, change)?;
        super::acceptance_recovery::verify_current_input(&state.change, change, &progress, &current)
    })?;
    let lease = super::acceptance_execution::update_authority(
        &state.change,
        project,
        &change.id,
        &[],
        &[],
        |next| {
            next.acquire_writer_lease(project, "desktop-prepared-accept-recovery")
                .map_err(ErrorInput::from)
        },
    )?;
    super::acceptance_execution::adopt(&lease);
    execute(
        git, owner, force, state, project, &change.id, &lease, &source, change, attempt, command,
    )
}
pub(super) fn execute(
    git: &crate::git::GitSession,
    owner: &mut control_plane::managed_execution::ManagedExecution<'_>,
    force: Option<&[sdable_core::acceptance::AcceptClosingRemaining]>,
    state: &RegistryState,
    project: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    lease: &sdable_core::authority::WriterLease,
    source: &std::path::Path,
    change: &sdable_core::authority::ChangeRecord,
    attempt: &sdable_core::authority::AttemptRecord,
    command: &str,
) -> Result<AcceptProgress, AcceptFailure> {
    let result = execute_inner(
        git, owner, force, state, project, change_id, lease, source, change, attempt, command,
    );
    match result {
        Ok(false) => {
            super::acceptance_closing::read(state, project, change_id).map_err(AcceptFailure::from)
        }
        Ok(true) => super::accept_finalization::finish(state, project, change_id, lease)
            .map_err(AcceptFailure::from),
        Err(mut error) => {
            for handling in [
                fail_accept_progress(state, project, change_id, error.0.technical_detail.clone())
                    .map(|_| ()),
                super::acceptance_execution::release_after_failure(state, lease),
            ] {
                if let Err(handling) = handling {
                    error.0.handling_failed(
                        sdable_core::error::ErrorScope::named("errorHandlingFailed")
                            .capture(handling),
                    );
                }
            }
            Err(error)
        }
    }
}
fn execute_inner(
    git: &crate::git::GitSession,
    owner: &mut control_plane::managed_execution::ManagedExecution<'_>,
    force: Option<&[sdable_core::acceptance::AcceptClosingRemaining]>,
    state: &RegistryState,
    project: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    lease: &sdable_core::authority::WriterLease,
    source: &std::path::Path,
    change: &sdable_core::authority::ChangeRecord,
    attempt: &sdable_core::authority::AttemptRecord,
    command: &str,
) -> Result<bool, AcceptFailure> {
    let progress = read(state, project, change_id)?;
    let basis = progress
        .presented_basis
        .as_ref()
        .and_then(|item| item.integration.as_ref())
        .ok_or("Accept integration basis is missing")?
        .clone();
    if basis.definition_digest != super::acceptance_preparation::definition_digest(change)? {
        return Err("Accepted Definition changed".into());
    }
    let original_commit = super::acceptance_commit_effect::prepared_original_commit(
        &state.change,
        &progress,
        &basis,
    )?;
    let integration_complete = completed(&progress, AcceptStep::FastForwardDestination);
    let commit = if integration_complete {
        progress
            .step(AcceptStep::FastForwardDestination)
            .and_then(|item| item.result.clone())
            .ok_or("Settled integration commit is missing")?
    } else {
        prepared_commit(git, source, &basis)?
    };
    if commit != original_commit {
        return Err("Prepared commit differs from its original accepted receipt".into());
    }
    if let Some(message) = progress
        .presented_basis
        .as_ref()
        .and_then(|basis| basis.final_commit_message.as_deref())
    {
        git.verify_host_commit(
            source,
            &commit,
            &basis.final_tree,
            &basis.destination_parent,
            message,
        )
        .map_err(ErrorInput::source)?;
    }
    if integration_complete {
        git.verify_accept_commit(
            source,
            &commit,
            &basis.destination_parent,
            &basis.final_tree,
        )
        .map_err(ErrorInput::source)?;
        super::acceptance_integration_guard::verify_integrated_target(
            git,
            source,
            &basis.destination_ref,
            &commit,
        )?;
    }
    let observed = if integration_complete {
        git.observe(source)
    } else {
        git.observe_settled_checkout(source)
    }
    .map_err(ErrorInput::source)?;
    let possibly_applied = super::acceptance_execution::read_authority(
        &state.change,
        project,
        |authority| {
            authority.with_read_snapshot(|authority| {
                has_unsettled_integration(&progress, |id| authority.effect_receipt(id))
            })
        },
    )?;
    let already_integrated = if !integration_complete && possibly_applied {
        target_includes_commit(git, source, &basis, &observed, &commit)?
    } else {
        false
    };
    if possibly_applied && !already_integrated {
        return Err("Unknown integration is not present on the target; retain the original plan for inspection".into());
    }
    if !integration_complete
        && observed.head.as_deref() != Some(commit.as_str())
        && !already_integrated
    {
        if let Err(reason) = verify_target(git, source, &basis) {
            let safe_drift = observed.head.as_deref().is_some_and(|head| {
                head != basis.destination_parent
                    && verify_target_head(git, source, &basis, head).is_ok()
            });
            let unexecuted = super::acceptance_execution::read_authority(
                &state.change,
                project,
                |authority| {
                    authority.with_read_snapshot(|authority| {
                        can_abandon_prepared(&progress, |id| authority.effect_receipt(id))
                    })
                },
            )?;
            if safe_drift && unexecuted {
                super::acceptance_effects::abandon_accept_effect_plan_with_lease(
                    state,
                    project,
                    change_id,
                    lease,
                    &reason.as_error().to_string(),
                )?;
            }
            return Err(reason.into());
        }
    }
    reconcile_unknown_integration(
        git,
        source,
        &basis,
        &progress,
        &original_commit,
        |receipt_state, result, error| {
            super::acceptance_execution::settle_step(
                state,
                lease,
                change_id,
                AcceptStep::FastForwardDestination,
                receipt_state,
                result,
                error,
            )
            .map(|_| ())
        },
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
        let original = basis.original_workspace_cleanup.as_ref().ok_or(
            "Accepted preparation has no original Workspace cleanup basis; retaining resources",
        )?;
        super::acceptance_closing::observe_cleanup_target(git, source, original)?;
        let prepared = sdable_core::git_material::WorkspaceCleanupBasis {
            workspace_id: basis.preparation_id.clone(),
            common_directory: original.common_directory.clone(),
            commit: commit.clone(),
        };
        super::acceptance_closing::observe_cleanup_target(git, source, &prepared)?;
    }
    super::acceptance_effects::retry_failed_accept_steps(state, lease, change_id, command)?;
    let progress = read(state, project, change_id)?;
    for step in [AcceptStep::ArchiveOpenSpec, AcceptStep::CommitWorktree] {
        if !completed(&progress, step) {
            if prepared_commit(git, source, &basis)? != original_commit {
                return Err("Preparation ref changed after acceptance".into());
            }
            settle_observed(
                state,
                lease,
                change_id,
                step,
                if step == AcceptStep::CommitWorktree {
                    commit.clone()
                } else {
                    basis.final_tree.clone()
                },
            )?;
        }
    }
    if !completed(&progress, AcceptStep::FastForwardDestination) {
        finish_prepared_integration(
            git,
            source,
            &basis,
            &commit,
            possibly_applied,
            |result| {
                settle_observed(
                    state,
                    lease,
                    change_id,
                    AcceptStep::FastForwardDestination,
                    result,
                )
            },
            |branch| {
                execute_accept_step(
                    state,
                    lease,
                    change_id,
                    AcceptStep::FastForwardDestination,
                    || {
                        super::acceptance_integration_guard::fast_forward_accept_target(
                            git,
                            source,
                            branch,
                            &basis.destination_ref,
                            &basis.destination_parent,
                            &commit,
                        )
                    },
                )
                .map(|_| ())
                .map_err(ErrorInput::from)
            },
        )?;
    }
    if !super::acceptance_and_worktree::stop_accept_change_sessions(
        owner, force, state, project, change_id, lease, command,
    )? {
        return Ok(false);
    }
    if !completed(
        &read(state, project, change_id)?,
        AcceptStep::CleanupWorktree,
    ) {
        execute_accept_step(state, lease, change_id, AcceptStep::CleanupWorktree, || {
            super::attempt_runtime_remove::remove_attempt_runtime_for_accept(
                state,
                project,
                &attempt.id,
                Some(owner),
            )?;
            let original = change
                .workspace
                .id
                .as_ref()
                .ok_or("Change Workspace identity is missing")?;
            let original_cleanup = basis.original_workspace_cleanup.as_ref().ok_or(
                "Accepted preparation has no original Workspace cleanup basis; retaining resources",
            )?;
            if original_cleanup.workspace_id != original.as_str() {
                return Err("Accepted cleanup differs from the original Workspace binding".into());
            }
            let original_path = crate::git::workspace_path(source, original.as_str())
                .map_err(ErrorInput::source)?;
            super::acceptance_closing::remove_worktree(
                git,
                owner,
                state,
                project,
                change_id,
                source,
                original.as_str(),
                &original_cleanup.commit,
                Some(&original_cleanup.common_directory),
                "removeChangeWorktree",
            )?;
            super::acceptance_closing::remove_worktree(
                git,
                owner,
                state,
                project,
                change_id,
                source,
                &basis.preparation_id,
                &commit,
                Some(&original_cleanup.common_directory),
                "removePreparedWorktree",
            )?;
            Ok::<String, ErrorInput>(original_path.to_string_lossy().into())
        })?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests;
