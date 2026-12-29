use super::*;
use sdable_core::acceptance::{AcceptStep, AcceptStepState};
use sdable_core::error::ErrorInput;

mod legacy;

const PREFIX: &str = "accept-commit-effect:v2:";
const LEGACY_PREFIX: &str = "accept-commit-effect:v1:";

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReceiptBasis {
    command: String,
    basis: crate::git::AcceptCommitEffect,
}

const PREPARED_PREFIX: &str = "accept-prepared-commit:v2:";
const LEGACY_PREPARED_PREFIX: &str = "accept-prepared-commit:v1:";
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PreparedReceipt {
    command: String,
    commit: String,
    parent: String,
    tree: String,
    message: String,
}

pub(super) fn prepared_description(
    command: &str,
    commit: &str,
    basis: &sdable_core::acceptance::AcceptIntegrationBasis,
    message: &str,
) -> Result<String, ErrorInput> {
    let receipt = PreparedReceipt {
        command: command.into(),
        commit: commit.into(),
        parent: basis.destination_parent.clone(),
        tree: basis.final_tree.clone(),
        message: message.into(),
    };
    Ok(format!(
        "{PREPARED_PREFIX}{}",
        serde_json::to_string(&receipt).map_err(ErrorInput::from)?
    ))
}

pub(super) fn retry_prepared_description(
    description: &str,
    command: &str,
) -> Result<String, ErrorInput> {
    let raw = description
        .strip_prefix(PREPARED_PREFIX)
        .or_else(|| description.strip_prefix(LEGACY_PREPARED_PREFIX))
        .ok_or("Historical prepared commit lacks a fixed object identity")?;
    let mut receipt: PreparedReceipt = serde_json::from_str(raw).map_err(ErrorInput::from)?;
    receipt.command = command.into();
    Ok(format!(
        "{PREPARED_PREFIX}{}",
        serde_json::to_string(&receipt).map_err(ErrorInput::from)?
    ))
}

pub(super) fn prepared_original_commit(
    controller: &ChangeController,
    progress: &sdable_core::acceptance::AcceptProgress,
    basis: &sdable_core::acceptance::AcceptIntegrationBasis,
) -> Result<String, ErrorInput> {
    let item = progress
        .step(AcceptStep::CommitWorktree)
        .ok_or("Prepared commit step is missing")?;
    let id = item
        .receipt_id
        .as_ref()
        .ok_or("Prepared commit receipt is missing")?;
    let receipt = super::acceptance_execution::read_authority(
        controller,
        &progress.project_id,
        |authority| {
            authority
                .effect_receipt(id)?
                .ok_or_else(|| ErrorInput::from("Prepared commit receipt is unavailable"))
        },
    )?;
    if receipt.project_id != progress.project_id
        || receipt.change_id.as_ref() != Some(&progress.change_id)
    {
        return Err("Prepared commit receipt belongs to another Change".into());
    }
    if let Some(raw) = receipt
        .description
        .strip_prefix(PREPARED_PREFIX)
        .or_else(|| receipt.description.strip_prefix(LEGACY_PREPARED_PREFIX))
    {
        let stored: PreparedReceipt = serde_json::from_str(raw).map_err(ErrorInput::from)?;
        let message = progress
            .presented_basis
            .as_ref()
            .and_then(|p| p.final_commit_message.as_deref())
            .ok_or("Prepared commit has no accepted message")?;
        if stored.parent != basis.destination_parent
            || stored.tree != basis.final_tree
            || stored.message != message
        {
            return Err("Prepared commit receipt differs from the accepted basis".into());
        }
        if item.state == AcceptStepState::Completed
            && (receipt.state != sdable_core::authority::ReceiptState::Settled
                || item.result.as_deref() != Some(stored.commit.as_str())
                || receipt.result.as_deref() != Some(stored.commit.as_str()))
        {
            return Err("Prepared commit result differs from its original receipt".into());
        }
        Ok(stored.commit)
    } else {
        legacy::prepared_original_commit(controller, progress, basis, &receipt)
    }
}

fn decode(description: &str) -> Result<crate::git::AcceptCommitEffect, ErrorInput> {
    let raw = description.strip_prefix(PREFIX).or_else(|| description.strip_prefix(LEGACY_PREFIX)).ok_or("Historical commit effect has no fixed creation basis; inspect original Git result before Rework")?;
    let receipt: ReceiptBasis = serde_json::from_str(raw).map_err(ErrorInput::from)?;
    Ok(receipt.basis)
}

fn read_basis(
    controller: &ChangeController,
    project: &ProjectId,
    progress: &sdable_core::acceptance::AcceptProgress,
) -> Result<Option<crate::git::AcceptCommitEffect>, ErrorInput> {
    let Some(id) = progress
        .step(AcceptStep::CommitWorktree)
        .and_then(|step| step.receipt_id.as_ref())
    else {
        return Ok(None);
    };
    let receipt = super::acceptance_execution::read_authority(controller, project, |authority| {
        authority
            .effect_receipt(id)?
            .ok_or_else(|| ErrorInput::from("CommitWorktree receipt is unavailable"))
    })?;
    if receipt.project_id != *project || receipt.change_id.as_ref() != Some(&progress.change_id) {
        return Err("CommitWorktree receipt belongs to another Change".into());
    }
    decode(&receipt.description).map(Some)
}

pub(super) fn require_known_started_commit(
    controller: &ChangeController,
    git: &crate::git::GitSession,
    progress: &sdable_core::acceptance::AcceptProgress,
    path: &std::path::Path,
) -> Result<(), ErrorInput> {
    let item = progress
        .step(AcceptStep::CommitWorktree)
        .ok_or("CommitWorktree step is missing")?;
    if !matches!(
        item.state,
        AcceptStepState::Active | AcceptStepState::Failed
    ) {
        return Ok(());
    }
    let receipt = super::acceptance_execution::read_authority(
        controller,
        &progress.project_id,
        |authority| {
            authority
                .effect_receipt(
                    item.receipt_id
                        .as_ref()
                        .ok_or("Started commit receipt is missing")?,
                )?
                .ok_or_else(|| ErrorInput::from("Started commit receipt is unavailable"))
        },
    )?;
    let consistent = match item.state {
        AcceptStepState::Active => {
            receipt.state == sdable_core::authority::ReceiptState::Prepared
                && receipt.result.is_none()
                && item.result.is_none()
        }
        AcceptStepState::Failed => {
            receipt.state == sdable_core::authority::ReceiptState::Failed
                && receipt.result.is_some()
                && receipt.result == item.result
                && item.error.is_some()
        }
        _ => false,
    };
    if receipt.project_id != progress.project_id
        || receipt.change_id.as_ref() != Some(&progress.change_id)
        || !consistent
    {
        return Err(
            "Started commit conflicts with its original receipt; retain the plan for inspection"
                .into(),
        );
    }
    let basis = read_basis(controller, &progress.project_id, progress)?
        .ok_or("Started commit has no original creation basis; retain the plan")?;
    let observed = git
        .observe_settled_checkout(path)
        .map_err(ErrorInput::source)?;
    if observed.head.as_deref() != Some(basis.commit.as_str()) {
        return Err("Commit outcome is unknown or the Workspace was reset; retain the original plan for inspection".into());
    }
    git.verify_accept_commit_effect(path, &basis)
        .map_err(ErrorInput::source)?;
    Ok(())
}

pub(super) fn prepare(
    state: &RegistryState,
    git: &crate::git::GitSession,
    lease: &sdable_core::authority::WriterLease,
    change: &sdable_core::authority::ChangeId,
    path: &std::path::Path,
    parent: &str,
    message: &str,
    command: &str,
) -> Result<crate::git::AcceptCommitEffect, ErrorInput> {
    let basis = prepare_in_controller(
        &state.change,
        git,
        lease,
        change,
        path,
        parent,
        message,
        command,
    )?;
    emit_change_projection_invalidation(state, &lease.project_id);
    state.publish_change_summaries(&lease.project_id, std::slice::from_ref(change));
    Ok(basis)
}

#[allow(clippy::too_many_arguments)]
fn prepare_in_controller(
    controller: &ChangeController,
    git: &crate::git::GitSession,
    lease: &sdable_core::authority::WriterLease,
    change: &sdable_core::authority::ChangeId,
    path: &std::path::Path,
    parent: &str,
    message: &str,
    command: &str,
) -> Result<crate::git::AcceptCommitEffect, ErrorInput> {
    let progress =
        super::acceptance_execution::read_authority(controller, &lease.project_id, |authority| {
            authority
                .accept_progress(change)?
                .ok_or_else(|| ErrorInput::from("Accept progress is missing"))
        })?;
    let item = progress
        .step(AcceptStep::CommitWorktree)
        .ok_or("CommitWorktree step is missing")?;
    let stored = read_basis(controller, &lease.project_id, &progress)?;
    let basis = match stored {
        Some(basis) => basis,
        None if item.state == AcceptStepState::Pending => git
            .prepare_accept_commit_effect(path, parent, message)
            .map_err(ErrorInput::source)?,
        None => return Err("Started CommitWorktree has no original creation basis".into()),
    };
    if basis.parent != parent || basis.message != message {
        return Err("CommitWorktree creation basis differs from accepted parent or message".into());
    }
    if item.receipt_id.is_some() && item.state != AcceptStepState::Failed {
        return Ok(basis);
    }
    let description = format!(
        "{PREFIX}{}",
        serde_json::to_string(&ReceiptBasis {
            command: command.to_owned(),
            basis: basis.clone()
        })
        .map_err(ErrorInput::from)?
    );
    let command_id = sdable_core::authority::CommandId::from(format!(
        "{command}:{}",
        accept_step_key(AcceptStep::CommitWorktree)
    ));
    super::acceptance_execution::lock_authority(controller, &lease.project_id, |authority| {
        let mut next =
            authority.begin_change(&lease.project_id, change, &[command_id.clone()], &[])?;
        let mut current = next
            .accept_progress(change)
            .ok_or("Accept progress is missing")?;
        if current
            .step(AcceptStep::CommitWorktree)
            .and_then(|step| step.receipt_id.as_ref())
            != item.receipt_id.as_ref()
        {
            return Err("CommitWorktree receipt changed during preparation".into());
        }
        let receipt = next.prepare_change_effect(command_id, lease, change, description)?;
        let step = current
            .step_mut(AcceptStep::CommitWorktree)
            .ok_or("CommitWorktree step is missing")?;
        step.receipt_id = Some(receipt.id);
        step.state = AcceptStepState::Pending;
        step.error = None;
        step.diagnostic = None;
        step.result = None;
        next.set_accept_progress(current)?;
        next.commit()?;
        Ok(basis)
    })
}

pub(super) fn settled_commit(
    state: &RegistryState,
    git: &crate::git::GitSession,
    progress: &sdable_core::acceptance::AcceptProgress,
    repository: &std::path::Path,
    parent: Option<&str>,
) -> Result<String, ErrorInput> {
    settled_commit_in_controller(&state.change, git, progress, repository, parent)
}

pub(super) fn settled_commit_in_controller(
    controller: &ChangeController,
    git: &crate::git::GitSession,
    progress: &sdable_core::acceptance::AcceptProgress,
    repository: &std::path::Path,
    parent: Option<&str>,
) -> Result<String, ErrorInput> {
    let step = progress
        .step(AcceptStep::CommitWorktree)
        .ok_or("CommitWorktree step is missing")?;
    if step.state != AcceptStepState::Completed {
        return Err("CommitWorktree is not settled".into());
    }
    let oid = step
        .result
        .as_deref()
        .ok_or("CommitWorktree result is missing")?;
    let id = step
        .receipt_id
        .as_ref()
        .ok_or("CommitWorktree receipt is missing")?;
    let receipt = super::acceptance_execution::read_authority(
        controller,
        &progress.project_id,
        |authority| {
            authority
                .effect_receipt(id)?
                .ok_or_else(|| ErrorInput::from("CommitWorktree receipt is unavailable"))
        },
    )?;
    if receipt.project_id != progress.project_id
        || receipt.change_id.as_ref() != Some(&progress.change_id)
        || receipt.state != sdable_core::authority::ReceiptState::Settled
        || receipt.result.as_deref() != Some(oid)
    {
        return Err("CommitWorktree result differs from its settled original receipt".into());
    }
    git.verify_exact_commit(repository, oid)
        .map_err(ErrorInput::source)?;
    if receipt.description.starts_with(PREFIX) {
        let basis = decode(&receipt.description)?;
        if basis.commit != oid || parent.is_some_and(|expected| expected != basis.parent) {
            return Err("CommitWorktree identity or parent differs from original receipt".into());
        }
        git.verify_accept_commit_effect(repository, &basis)
            .map_err(ErrorInput::source)?;
    } else if progress
        .presented_basis
        .as_ref()
        .and_then(|basis| basis.final_commit_message.as_ref())
        .is_some()
    {
        return Err("Current CommitWorktree receipt has no fixed creation basis".into());
    } else if let Some(parent) = parent {
        let tree = git
            .resolve_ref(repository, &format!("{oid}^{{tree}}"))
            .map_err(ErrorInput::source)?;
        git.verify_accept_commit(repository, oid, parent, &tree)
            .map_err(ErrorInput::source)?;
    }
    Ok(oid.into())
}

pub(super) fn reconcile_target(
    state: &RegistryState,
    git: &crate::git::GitSession,
    progress: &sdable_core::acceptance::AcceptProgress,
    source: &std::path::Path,
    destination_ref: &str,
    command: &str,
) -> Result<Option<sdable_core::acceptance::AcceptProgress>, ErrorInput> {
    let settled = reconcile_target_in_controller(
        &state.change,
        git,
        progress,
        source,
        destination_ref,
        command,
    )?;
    if settled.is_some() {
        emit_change_projection_invalidation(state, &progress.project_id);
        state.publish_change_summaries(
            &progress.project_id,
            std::slice::from_ref(&progress.change_id),
        );
    }
    Ok(settled)
}

#[allow(clippy::too_many_arguments)]
fn reconcile_target_in_controller(
    controller: &ChangeController,
    git: &crate::git::GitSession,
    progress: &sdable_core::acceptance::AcceptProgress,
    source: &std::path::Path,
    destination_ref: &str,
    command: &str,
) -> Result<Option<sdable_core::acceptance::AcceptProgress>, ErrorInput> {
    let target = progress
        .step(AcceptStep::FastForwardDestination)
        .ok_or("Accept target step is missing")?;
    if !matches!(
        target.state,
        AcceptStepState::Active | AcceptStepState::Failed
    ) {
        return Ok(None);
    }
    let observed = git
        .observe_settled_checkout(source)
        .map_err(ErrorInput::source)?;
    let original = settled_commit_in_controller(controller, git, progress, source, None)?;
    let parent = git
        .exact_accept_commit_parent(source, &original)
        .map_err(ErrorInput::source)?;
    let actual = observed.head.as_deref().unwrap_or(crate::git::UNBORN_HEAD);
    if actual == parent {
        return Err("Unknown target write may have been applied and subsequently reset; inspect the original plan before recovery".into());
    }
    if !git
        .is_ancestor(source, &original, actual)
        .map_err(ErrorInput::source)?
    {
        return Err(
            "Unknown target write cannot be reconciled with original commit and parent".into(),
        );
    }
    super::acceptance_integration_guard::verify_integrated_target(
        git,
        source,
        destination_ref,
        &original,
    )?;
    let receipt_id = target
        .receipt_id
        .as_ref()
        .ok_or("Unknown target write has no original receipt")?;
    super::acceptance_execution::lock_authority(controller, &progress.project_id, |authority| {
        let new_command = sdable_core::authority::CommandId::from(format!(
            "{command}:{}",
            accept_step_key(AcceptStep::FastForwardDestination)
        ));
        let mut next = authority.begin_change(
            &progress.project_id,
            &progress.change_id,
            &[new_command.clone()],
            &[],
        )?;
        let mut current = next
            .accept_progress(&progress.change_id)
            .ok_or("Accept progress disappeared")?;
        if current != *progress {
            return Err("Accept progress changed before target reconciliation".into());
        }
        let previous = next
            .effect_receipt(receipt_id)
            .ok_or("Unknown target receipt disappeared")?;
        if previous.project_id != progress.project_id
            || previous.change_id.as_ref() != Some(&progress.change_id)
        {
            return Err("Unknown target receipt belongs to another Change".into());
        }
        let lease =
            next.acquire_writer_lease(&progress.project_id, "desktop-accept-target-reconcile")?;
        if previous.state == sdable_core::authority::ReceiptState::Failed {
            let receipt = next.prepare_change_effect(
                new_command,
                &lease,
                &progress.change_id,
                accept_step_description(
                    &progress.project_id,
                    &progress.change_id,
                    progress.revision,
                    command,
                    AcceptStep::FastForwardDestination,
                ),
            )?;
            let item = current
                .step_mut(AcceptStep::FastForwardDestination)
                .ok_or("Accept target step is missing")?;
            item.receipt_id = Some(receipt.id);
            item.state = AcceptStepState::Active;
            next.set_accept_progress(current)?;
        } else if previous.state != sdable_core::authority::ReceiptState::Prepared {
            return Err("Unknown target receipt is not recoverable".into());
        }
        super::acceptance_integration_guard::verify_integrated_target(
            git,
            source,
            destination_ref,
            &original,
        )?;
        let settled = super::acceptance_steps::settle_accept_step_in_transaction(
            &mut next,
            &lease,
            &progress.change_id,
            AcceptStep::FastForwardDestination,
            sdable_core::authority::ReceiptState::Settled,
            Some(original),
            None,
        )?;
        next.release_writer_lease(&lease)?;
        next.commit()?;
        Ok(Some(settled))
    })
}

#[cfg(test)]
mod tests;
