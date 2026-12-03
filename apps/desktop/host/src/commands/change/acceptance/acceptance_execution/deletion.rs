use super::*;
use sdable_core::authority::ChangeRecord;

pub(in crate::commands) fn settle_for_deletion(
    controller: &ChangeController,
    git: &crate::git::GitSession,
    project: &ProjectId,
    change: &ChangeRecord,
    source: &std::path::Path,
    preparations: &Mutex<super::super::acceptance_preparation::AcceptPreparationOwner>,
) -> Result<(), ErrorInput> {
    let progress = controller.authority.read_owned(project, |repo| {
        let Some(progress) = repo.accept_progress(&change.id)? else {
            return Ok(None);
        };
        let uncertain =
            sdable_core::change_runtime::accept_progress_requires_recovery(&progress, |id| {
                repo.effect_receipt(id)
            })? && super::super::acceptance_prepared_execution::has_unsettled_integration(
                &progress,
                |id| repo.effect_receipt(id),
            )? && !progress
                .step(AcceptStep::FastForwardDestination)
                .is_some_and(|step| {
                    step.state == sdable_core::acceptance::AcceptStepState::Failed
                        && step
                            .diagnostic
                            .as_ref()
                            .and_then(|data| data.get("targetWriteIssued"))
                            .and_then(|value| value.as_bool())
                            == Some(false)
                });
        Ok(Some((progress, uncertain)))
    })?;
    let Some((progress, uncertain)) = progress else {
        return Ok(());
    };
    if uncertain {
        observe_issued_target(controller, git, project, change, source, &progress)?;
    }
    if let Some(basis) = progress
        .presented_basis
        .as_ref()
        .and_then(|basis| basis.integration.as_ref())
        && !progress
            .step(AcceptStep::CleanupWorktree)
            .is_some_and(|step| step.state == sdable_core::acceptance::AcceptStepState::Completed)
    {
        super::super::acceptance_preparation::reclaim_accepted(
            preparations,
            &git.with_business_scope(project.clone(), Some(change.id.clone())),
            source,
            &progress,
            basis,
            || {
                super::super::acceptance_commit_effect::prepared_original_commit(
                    controller, &progress, basis,
                )
            },
        )?;
    }
    Ok(())
}

fn observe_issued_target(
    controller: &ChangeController,
    git: &crate::git::GitSession,
    project: &ProjectId,
    change: &ChangeRecord,
    source: &std::path::Path,
    progress: &sdable_core::acceptance::AcceptProgress,
) -> Result<(), ErrorInput> {
    let integration = progress
        .presented_basis
        .as_ref()
        .and_then(|basis| basis.integration.as_ref());
    let destination = integration
        .map(|basis| basis.destination_ref.as_str())
        .or_else(|| {
            change
                .frozen_definition
                .as_ref()
                .map(|frozen| frozen.destination_ref.as_str())
        })
        .ok_or("Original Accept target is missing")?;
    if destination == "HEAD" {
        return Err("The issued Accept did not record a named target branch; retain the original write for inspection".into());
    }
    let commit = match integration {
        Some(basis) => super::super::acceptance_commit_effect::prepared_original_commit(
            controller, &progress, basis,
        )?,
        None => super::super::acceptance_commit_effect::settled_commit_in_controller(
            controller, git, &progress, source, None,
        )?,
    };
    let branch = format!(
        "refs/heads/{}",
        destination
            .strip_prefix("refs/heads/")
            .unwrap_or(destination)
    );
    let head = git
        .resolve_ref(source, &branch)
        .map_err(ErrorInput::source)?;
    if !git
        .is_ancestor(source, &commit, &head)
        .map_err(ErrorInput::source)?
    {
        return Err("The original target no longer proves the issued acceptance write; its receipt and workspace have been retained".into());
    }
    let step = AcceptStep::FastForwardDestination;
    if progress
        .step(step)
        .is_some_and(|item| item.state == sdable_core::acceptance::AcceptStepState::Active)
    {
        controller.update_authority(project, &change.id, &[], &[], |next| {
            let current = next
                .accept_progress(&change.id)
                .ok_or("Original acceptance receipt disappeared")?;
            if current.command_id != progress.command_id
                || current.step(step) != progress.step(step)
            {
                return Err("Acceptance target receipt changed during readback".into());
            }
            next.require_cleanup_handoff(
                &current,
                sdable_core::authority::cleanup::RecoveryOperation::SettleAcceptStep,
            )?;
            let lease = next.acquire_writer_lease(project, "desktop-accept-target-reconcile")?;
            next.settle_accept_step(
                &change.id,
                &lease,
                step,
                sdable_core::authority::ReceiptState::Settled,
                Some(commit),
                None,
                None,
            )?;
            next.release_writer_lease(&lease)?;
            Ok(())
        })?;
    }
    Ok(())
}
