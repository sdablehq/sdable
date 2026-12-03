use super::*;

pub(super) fn prepared_original_commit(
    controller: &ChangeController,
    progress: &sdable_core::acceptance::AcceptProgress,
    basis: &sdable_core::acceptance::AcceptIntegrationBasis,
    receipt: &sdable_core::authority::EffectReceipt,
) -> Result<String, ErrorInput> {
    let (stored, change) = super::super::acceptance_execution::read_authority(
        controller,
        &progress.project_id,
        |authority| {
            authority.with_read_snapshot(|authority| {
                Ok((
                    authority
                        .accept_progress(&progress.change_id)?
                        .ok_or("Historical Accept progress is unavailable")?,
                    authority.change(&progress.project_id, &progress.change_id)?,
                ))
            })
        },
    )?;
    let presented = progress
        .presented_basis
        .as_ref()
        .ok_or("Historical Accept presentation is unavailable")?;
    if stored != *progress
        || change.project_id != progress.project_id
        || change.id != progress.change_id
        || change.revision != progress.revision
        || presented.final_commit_message.is_some()
        || presented.integration.as_ref() != Some(basis)
        || basis.definition_digest
            != super::super::acceptance_preparation::definition_digest(&change)?
        || receipt.project_id != progress.project_id
        || receipt.change_id.as_ref() != Some(&progress.change_id)
        || receipt.lease.project_id != progress.project_id
        || !matches_legacy_description(progress, receipt)
    {
        return Err("Historical prepared commit does not match its original Accept plan".into());
    }
    let item = progress
        .step(AcceptStep::CommitWorktree)
        .ok_or("Historical prepared commit step is missing")?;
    if item.receipt_id.as_ref() != Some(&receipt.id) {
        return Err("Historical prepared commit receipt changed".into());
    }
    if item.state == AcceptStepState::Completed
        && receipt.state == sdable_core::authority::ReceiptState::Settled
        && item.result == receipt.result
    {
        return item
            .result
            .clone()
            .ok_or("Historical prepared commit identity is missing".into());
    }
    Err("Historical prepared commit outcome is unknown; retain the original plan and receipt".into())
}

fn matches_legacy_description(
    progress: &sdable_core::acceptance::AcceptProgress,
    receipt: &sdable_core::authority::EffectReceipt,
) -> bool {
    let prefix = format!(
        "accept|{}|{}|{}|",
        progress.project_id.as_str(),
        progress.change_id.as_str(),
        progress.revision
    );
    let suffix = format!("|{}", accept_step_key(AcceptStep::CommitWorktree));
    let Some(command) = receipt
        .description
        .strip_prefix(&prefix)
        .and_then(|value| value.strip_suffix(&suffix))
    else {
        return false;
    };
    !command.is_empty()
        && receipt.description
            == super::super::acceptance_steps::accept_step_description(
                &progress.project_id,
                &progress.change_id,
                progress.revision,
                command,
                AcceptStep::CommitWorktree,
            )
}
