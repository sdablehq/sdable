use sdable_core::error::ErrorInput;
#[derive(Debug)]
pub(super) struct DestinationAdvanced;
impl std::fmt::Display for DestinationAdvanced {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("destination advanced beyond the Ready Candidate")
    }
}
impl std::error::Error for DestinationAdvanced {}

pub(super) struct AcceptTargetBasis {
    pub integration_parent: String,
}

pub(super) fn observe_accept_target(
    git: &crate::git::GitSession,
    source_path: &std::path::Path,
    frozen: &sdable_core::authority::FrozenDefinition,
    worktree_path: &std::path::Path,
    recovery: bool,
) -> Result<AcceptTargetBasis, ErrorInput> {
    let target = observe_safe_accept_target(git, source_path, frozen, recovery)?;
    let candidate_head = git
        .observe(worktree_path)
        .map_err(ErrorInput::source)?
        .head
        .ok_or("Ready Candidate has no committed head")?;
    if !git
        .candidate_contains_destination(
            source_path,
            &target.integration_parent,
            Some(&candidate_head),
        )
        .map_err(ErrorInput::source)?
    {
        return Err(ErrorInput::source(
            crate::git::GitMaterialError::BasisChanged("The destination advanced beyond the Ready Candidate".into())
                .with_cause(ErrorInput::source(DestinationAdvanced)),
        ));
    }
    Ok(target)
}

pub(super) fn observe_safe_accept_target(
    git: &crate::git::GitSession,
    source_path: &std::path::Path,
    frozen: &sdable_core::authority::FrozenDefinition,
    recovery: bool,
) -> Result<AcceptTargetBasis, ErrorInput> {
    let destination_observation = git
        .observe_settled_checkout(source_path)
        .map_err(ErrorInput::source)?;
    let branch_matches = destination_observation
        .branch
        .as_deref()
        .is_some_and(|branch| {
            frozen.destination_ref == "HEAD"
                || frozen.destination_ref == branch
                || frozen.destination_ref == format!("refs/heads/{branch}")
        });
    if !branch_matches {
        return Err(sdable_core::error::ErrorInput::message(format!(
            "destination ref is not the checked-out branch; switch the project checkout before {}",
            if recovery { "recovery" } else { "Accept" }
        )));
    }
    if !destination_observation.conflicts.is_empty() {
        return Err("destination checkout has unresolved conflicts".into());
    }
    if destination_observation.dirty() {
        return Err(ErrorInput::message(
            "destination checkout has uncommitted material; clean it before Accept".to_string(),
        ));
    }
    let integration_parent = destination_observation
        .head
        .clone()
        .unwrap_or_else(|| crate::git::UNBORN_HEAD.to_string());
    Ok(AcceptTargetBasis { integration_parent })
}

pub(super) fn fast_forward_accept_target(
    git: &crate::git::GitSession,
    source_path: &std::path::Path,
    managed_branch: &str,
    destination_ref: &str,
    integration_parent: &str,
    candidate_head: &str,
) -> Result<String, ErrorInput> {
    git.fast_forward_managed_branch(
        source_path,
        managed_branch,
        destination_ref,
        integration_parent,
        candidate_head,
    )
    .map_err(ErrorInput::source)
}

pub(super) fn verify_integrated_target(
    git: &crate::git::GitSession,
    source: &std::path::Path,
    destination_ref: &str,
    commit: &str,
) -> Result<(), ErrorInput> {
    let observation = git.observe(source).map_err(ErrorInput::source)?;
    let branch_matches = observation.branch.as_deref().is_some_and(|branch| {
        destination_ref == "HEAD"
            || destination_ref == branch
            || destination_ref == format!("refs/heads/{branch}")
    });
    if !branch_matches || observation.dirty() {
        return Err("Integrated target checkout is dirty, conflicted, or on another branch".into());
    }
    let head = observation
        .head
        .as_deref()
        .ok_or("Integrated target has no committed head")?;
    if !git
        .is_ancestor(source, commit, head)
        .map_err(ErrorInput::source)?
    {
        return Err(
            "Previously integrated acceptance commit is no longer contained by the target".into(),
        );
    }
    git.verify_lfs_checkout(source, head).map_err(ErrorInput::source)?;
    Ok(())
}

pub(super) fn verify_recovery_postcondition<'a>(
    controller: &crate::control_plane::change::ChangeController,
    git: &crate::git::GitSession,
    source: &std::path::Path,
    progress: &'a sdable_core::acceptance::AcceptProgress,
    destination_ref: &str,
) -> Result<&'a str, ErrorInput> {
    use sdable_core::{
        acceptance::{AcceptStep, AcceptStepState},
        authority::ReceiptState,
    };
    let workspace_id = super::acceptance_execution::read_authority(
        controller,
        &progress.project_id,
        |authority| authority.with_read_snapshot(|authority| {
    for step in [
        AcceptStep::ArchiveOpenSpec,
        AcceptStep::FastForwardDestination,
        AcceptStep::StopChangeSessions,
        AcceptStep::CleanupWorktree,
    ] {
        let Some(item) = progress.step(step) else {
            if step == AcceptStep::StopChangeSessions {
                continue;
            }
            return Err("Accept integration step is missing".into());
        };
        if matches!(
            step,
            AcceptStep::StopChangeSessions | AcceptStep::CleanupWorktree
        ) && item.state != AcceptStepState::Completed
        {
            continue;
        }
        if step == AcceptStep::ArchiveOpenSpec && item.state == AcceptStepState::Skipped {
            continue;
        }
        let receipt = authority
            .effect_receipt(
                item.receipt_id
                    .as_ref()
                    .ok_or("Completed Accept effect receipt is missing")?,
            )?
            .ok_or("Completed Accept effect receipt is unavailable")?;
        if item.state != AcceptStepState::Completed
            || item.result.is_none()
            || receipt.project_id != progress.project_id
            || receipt.change_id.as_ref() != Some(&progress.change_id)
            || receipt.state != ReceiptState::Settled
            || receipt.result != item.result
            || progress
                .steps
                .iter()
                .any(|other| other.step != step && other.receipt_id.as_ref() == Some(&receipt.id))
        {
            return Err("Completed Accept effect conflicts with its original receipt; retain the plan for inspection".into());
        }
    }
    Ok(authority
        .change(&progress.project_id, &progress.change_id)?
        .workspace
        .id)
    }))?;
    let integrated = progress
        .step(sdable_core::acceptance::AcceptStep::FastForwardDestination)
        .and_then(|step| step.result.as_deref())
        .ok_or("Completed integration has no recorded commit")?;
    if let Some(basis) = progress
        .presented_basis
        .as_ref()
        .and_then(|basis| basis.integration.as_ref())
    {
        let original = super::acceptance_commit_effect::prepared_original_commit(
            controller, progress, basis,
        )?;
        if integrated != original {
            return Err(
                "Completed integration differs from the accepted preparation receipt".into(),
            );
        }
        git.verify_accept_commit(
            source,
            integrated,
            &basis.destination_parent,
            &basis.final_tree,
        )
        .map_err(ErrorInput::source)?;
        if let Some(message) = progress
            .presented_basis
            .as_ref()
            .and_then(|basis| basis.final_commit_message.as_deref())
        {
            git.verify_host_commit(
                source,
                integrated,
                &basis.final_tree,
                &basis.destination_parent,
                message,
            )
            .map_err(ErrorInput::source)?;
        }
    } else {
        let original = super::acceptance_commit_effect::settled_commit_in_controller(
            controller, git, progress, source, None,
        )?;
        if integrated != original {
            return Err("Completed integration differs from original commit receipt".into());
        }
    }
    verify_integrated_target(git, source, destination_ref, integrated)?;
    if progress
        .step(AcceptStep::CleanupWorktree)
        .is_some_and(|step| step.state == AcceptStepState::Completed)
    {
        let workspace_id =
            workspace_id.ok_or("Completed cleanup has no original Workspace identity")?;
        let common = git
            .git_common_directory(source)
            .map_err(ErrorInput::source)?;
        let preparation = progress
            .presented_basis
            .as_ref()
            .and_then(|basis| basis.integration.as_ref());
        let original = preparation
            .and_then(|basis| basis.original_workspace_cleanup.clone())
            .unwrap_or_else(|| sdable_core::git_material::WorkspaceCleanupBasis {
                workspace_id: workspace_id.as_str().to_owned(),
                common_directory: common.clone(),
                commit: integrated.to_owned(),
            });
        if original.workspace_id != workspace_id.as_str() {
            return Err("Completed cleanup differs from the original Workspace identity".into());
        }
        git.verify_workspace_removed_with_basis(source, &original)
            .map_err(ErrorInput::source)?;
        if let Some(preparation) = preparation {
            let prepared = sdable_core::git_material::WorkspaceCleanupBasis {
                workspace_id: preparation.preparation_id.clone(),
                common_directory: original.common_directory.clone(),
                commit: integrated.to_owned(),
            };
            git.verify_workspace_removed_with_basis(source, &prepared)
                .map_err(ErrorInput::source)?;
        }
    }
    Ok(integrated)
}

#[cfg(test)]
mod tests;
