use super::*;
use sdable_core::error::ErrorInput;
sdable_core::module_failure!(pub(super) AcceptFailure, "acceptFailed");

pub(super) fn at_material_step(error: ErrorInput, step: sdable_core::acceptance::AcceptStep) -> ErrorInput {
    if crate::git::GitMaterialError::material_change(&error).is_none() {
        return error;
    }
    let mut scoped = sdable_core::error::ErrorScope::named("acceptFailed").capture(error);
    scoped.context["gitMaterialStep"] = step.key().into();
    scoped.into()
}

pub(super) fn remember_turn_admission(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    blocked: bool,
) -> Result<(), ErrorInput> {
    let mut registry = state.execution_registry.lock().map_err(|_| "execution registry lock poisoned")?;
    let key = (project.clone(), change.clone());
    if blocked {
        registry.closing_accepts.insert(key);
    } else {
        registry.closing_accepts.remove(&key);
    }
    Ok(())
}

pub(super) fn fail_accept_progress(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    error: String,
) -> Result<sdable_core::acceptance::AcceptProgress, ErrorInput> {
    let progress =
        super::acceptance_execution::lock_authority(&state.change, project_id, |authority| {
            let mut next = authority
                .begin_change(project_id, change_id, &[], &[])
                .map_err(ErrorInput::from)?;
            let progress = next.record_accept_failure(change_id, error)?;
            next.commit().map_err(ErrorInput::from)?;
            Ok(progress)
        })?;
    remember_turn_admission(state, project_id, change_id, progress.blocks_new_session_turn())?;
    emit_change_projection_invalidation(state, &progress.project_id);
    state.publish_change_summaries(
        &progress.project_id,
        std::slice::from_ref(change_id),
    );
    Ok(progress)
}

pub(super) fn abandon_accept_effect_plan(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    reason: &str,
) -> Result<sdable_core::acceptance::AcceptProgress, ErrorInput> {
    let progress =
        super::acceptance_execution::lock_authority(&state.change, project_id, |authority| {
            let mut next = authority
                .begin_change(project_id, change_id, &[], &[])
                .map_err(ErrorInput::from)?;
            let lease = next
                .acquire_writer_lease(project_id, "desktop-accept-abandon")
                .map_err(ErrorInput::from)?;
            let progress =
                abandon_in_transaction(&mut next, project_id, change_id, &lease, reason)?;
            next.release_writer_lease(&lease)
                .map_err(ErrorInput::from)?;
            next.commit().map_err(ErrorInput::from)?;
            Ok(progress)
        })?;
    remember_turn_admission(state, project_id, change_id, progress.blocks_new_session_turn())?;
    emit_change_projection_invalidation(state, project_id);
    state.publish_change_summaries(project_id, std::slice::from_ref(change_id));
    Ok(progress)
}

pub(super) fn abandon_accept_effect_plan_with_lease(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    lease: &sdable_core::authority::WriterLease,
    reason: &str,
) -> Result<sdable_core::acceptance::AcceptProgress, ErrorInput> {
    let progress =
        super::acceptance_execution::lock_authority(&state.change, project_id, |authority| {
            let mut next = authority.begin_change(project_id, change_id, &[], &[])?;
            let progress =
                abandon_in_transaction(&mut next, project_id, change_id, lease, reason)?;
            next.commit()?;
            Ok(progress)
        })?;
    remember_turn_admission(state, project_id, change_id, progress.blocks_new_session_turn())?;
    emit_change_projection_invalidation(state, project_id);
    state.publish_change_summaries(project_id, std::slice::from_ref(change_id));
    Ok(progress)
}
pub(super) fn abandon_in_transaction(
    next: &mut sdable_core::authority::AuthorityTransaction<'_>,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    lease: &sdable_core::authority::WriterLease,
    reason: &str,
) -> Result<sdable_core::acceptance::AcceptProgress, ErrorInput> {
    let mut progress = next
        .accept_progress(change_id)
        .ok_or_else(|| "Accept progress is missing")?;
    let receipt_ids = progress.abandon_unfinished_steps(reason);
    let unresolved_ids = next
        .unresolved_receipts_for_change(project_id, change_id)
        .into_iter()
        .map(|receipt| receipt.id)
        .collect::<std::collections::BTreeSet<_>>();
    for receipt_id in receipt_ids {
        if unresolved_ids.contains(&receipt_id) {
            next.settle_change_effect(
                &receipt_id,
                lease,
                change_id,
                sdable_core::authority::ReceiptState::Failed,
                Some(reason.to_string()),
            )
            .map_err(ErrorInput::from)?;
        }
    }
    next.set_accept_progress(progress.clone())
        .map_err(ErrorInput::from)?;
    Ok(progress)
}

pub(super) fn step_failure_detail(
    error: ErrorInput,
) -> Result<(AcceptFailure, serde_json::Value), ErrorInput> {
    let not_issued = matches!(
        error.find_source::<crate::git::GitMaterialError>(),
        Some(crate::git::GitMaterialError::TargetWriteNotIssued(_))
    );
    let change = crate::response::GitMaterialChange::from_input(&error);
    let failure =
        AcceptFailure(sdable_core::error::ErrorScope::named("acceptFailed").capture(error));
    let mut detail = match change {
        Some(change) => serde_json::to_value(change)?,
        None => serde_json::json!({
            "code": failure.0.code, "data": failure.0.diagnostic_data(), "message": failure.0.technical_detail
        }),
    };
    if not_issued {
        detail["targetWriteIssued"] = false.into();
    }
    Ok((failure, detail))
}

#[cfg(feature = "definition-command-test-support")]
static INTERRUPT_ARCHIVE_SETTLEMENT: std::sync::Mutex<Option<sdable_core::authority::ChangeId>> =
    std::sync::Mutex::new(None);

#[cfg(feature = "definition-command-test-support")]
pub(crate) fn interrupt_archive_settlement(change: sdable_core::authority::ChangeId) {
    *INTERRUPT_ARCHIVE_SETTLEMENT.lock().unwrap() = Some(change);
}

pub(super) fn execute_accept_step<F, E>(
    state: &RegistryState,
    lease: &sdable_core::authority::WriterLease,
    change_id: &sdable_core::authority::ChangeId,
    step: sdable_core::acceptance::AcceptStep,
    effect: F,
) -> Result<String, AcceptFailure>
where
    F: FnOnce() -> Result<String, E>,
    E: Into<sdable_core::error::ErrorInput>,
{
    execute_step(state, lease, change_id, step, false, effect)
}

pub(super) fn execute_isolated_archive(
    state: &RegistryState,
    lease: &sdable_core::authority::WriterLease,
    change_id: &sdable_core::authority::ChangeId,
    effect: impl FnOnce() -> Result<String, ErrorInput>,
) -> Result<String, AcceptFailure> {
    execute_step(
        state,
        lease,
        change_id,
        sdable_core::acceptance::AcceptStep::ArchiveOpenSpec,
        true,
        effect,
    )
}

fn execute_step<F, E>(
    state: &RegistryState,
    lease: &sdable_core::authority::WriterLease,
    change_id: &sdable_core::authority::ChangeId,
    step: sdable_core::acceptance::AcceptStep,
    replayable: bool,
    effect: F,
) -> Result<String, AcceptFailure>
where
    F: FnOnce() -> Result<String, E>,
    E: Into<sdable_core::error::ErrorInput>,
{
    if step == sdable_core::acceptance::AcceptStep::CleanupWorktree
        && !super::acceptance_closing::read(state, &lease.project_id, change_id)?
            .workspace_cleanup_admissible()
    {
        return Err(
            "Workspace cleanup requires confirmed Session, Turn and Attempt closure".into(),
        );
    }
    super::acceptance_execution::checkpoint(step)?;
    super::acceptance_execution::mark_step(state, &lease.project_id, change_id, step)?;
    super::acceptance_execution::publish_progress();
    match effect() {
        Ok(result) => {
            #[cfg(feature = "definition-command-test-support")]
            if step == sdable_core::acceptance::AcceptStep::ArchiveOpenSpec {
                let mut interrupt = INTERRUPT_ARCHIVE_SETTLEMENT
                    .lock()
                    .map_err(|_| "Archive test checkpoint lock poisoned")?;
                if interrupt.as_ref() == Some(change_id) {
                    interrupt.take();
                    return Err("Isolated archive checkpoint interrupted before settlement".into());
                }
            }
            super::acceptance_execution::settle_step(
                state,
                lease,
                change_id,
                step,
                sdable_core::authority::ReceiptState::Settled,
                Some(result.clone()),
                None,
            )
            .map_err(|error| {
                sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(error)
            })?;
            super::acceptance_execution::publish_progress();
            Ok(result)
        }
        Err(error) if replayable => Err(AcceptFailure::from(error.into())),
        Err(error) => {
            let (mut failure, detail) = step_failure_detail(error.into())?;
            let message = failure.0.technical_detail.clone();
            let settled = super::acceptance_execution::lock_authority(
                &state.change,
                &lease.project_id,
                |authority| {
                    let mut next =
                        authority.begin_change(&lease.project_id, change_id, &[], &[])?;
                    next.settle_accept_step(
                        change_id,
                        lease,
                        step,
                        sdable_core::authority::ReceiptState::Failed,
                        Some(message.clone()),
                        Some(message.clone()),
                        Some(detail),
                    )?;
                    next.commit()?;
                    Ok(())
                },
            );
            if let Err(handling) = settled {
                failure.0.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
                );
            }
            Err(failure)
        }
    }
}

pub(super) fn retry_failed_accept_steps(
    state: &RegistryState,
    lease: &sdable_core::authority::WriterLease,
    change: &sdable_core::authority::ChangeId,
    command: &str,
) -> Result<(), ErrorInput> {
    retry_failed_accept_steps_in_controller(&state.change, lease, change, command)?;
    emit_change_projection_invalidation(state, &lease.project_id);
    state.publish_change_summaries(&lease.project_id, std::slice::from_ref(change));
    Ok(())
}

pub(super) fn retry_failed_accept_steps_in_controller(
    controller: &ChangeController,
    lease: &sdable_core::authority::WriterLease,
    change: &sdable_core::authority::ChangeId,
    command: &str,
) -> Result<(), ErrorInput> {
    super::acceptance_execution::lock_authority(controller, &lease.project_id, |authority| {
    let current = authority
        .accept_progress(change)?
        .ok_or("Accept progress is missing")?;
    let failed = current
        .steps
        .iter()
        .filter(|item| item.state == sdable_core::acceptance::AcceptStepState::Failed)
        .map(|item| item.step)
        .collect::<Vec<_>>();
    let commands = failed
        .iter()
        .map(|step| {
            sdable_core::authority::CommandId::from(format!("{command}:{}", accept_step_key(*step)))
        })
        .collect::<Vec<_>>();
    let mut next = authority.begin_change(&lease.project_id, change, &commands, &[])?;
    let mut progress = next
        .accept_progress(change)
        .ok_or("Accept progress is missing")?;
    require_settled_failed_receipts(&progress, |id| Ok(next.effect_receipt(id)))?;
    for step in failed {
        let description = if step == sdable_core::acceptance::AcceptStep::CommitWorktree {
            let id = progress
                .step(step)
                .and_then(|item| item.receipt_id.as_ref())
                .ok_or("Failed commit receipt is missing")?;
            let old = next
                .effect_receipt(id)
                .ok_or("Failed commit receipt is unavailable")?;
            super::acceptance_commit_effect::retry_prepared_description(&old.description, command)?
        } else {
            accept_step_description(&lease.project_id, change, progress.revision, command, step)
        };
        let receipt = next.prepare_change_effect(
            sdable_core::authority::CommandId::from(format!("{command}:{}", accept_step_key(step))),
            lease,
            change,
            description,
        )?;
        let item = progress.step_mut(step).ok_or("Accept step disappeared")?;
        item.receipt_id = Some(receipt.id);
        item.state = sdable_core::acceptance::AcceptStepState::Pending;
        item.error = None;
        item.diagnostic = None;
        item.result = None;
    }
    progress.failed = false;
    progress.failure = None;
    next.set_accept_progress(progress)?;
    next.commit()?;
    Ok(())
    })
}

pub(super) fn require_settled_failed_receipts(
    progress: &sdable_core::acceptance::AcceptProgress,
    mut read: impl FnMut(
        &sdable_core::authority::ReceiptId,
    ) -> Result<Option<sdable_core::authority::EffectReceipt>, ErrorInput>,
) -> Result<(), ErrorInput> {
    for step in progress
        .steps
        .iter()
        .filter(|step| step.state == sdable_core::acceptance::AcceptStepState::Failed)
    {
        let id = step
            .receipt_id
            .as_ref()
            .ok_or("Failed Accept effect has no receipt; inspect the original plan")?;
        let receipt = read(id)?
            .ok_or("Failed Accept effect receipt is missing; inspect the original plan")?;
        if receipt.project_id != progress.project_id
            || receipt.change_id.as_ref() != Some(&progress.change_id)
            || receipt.state != sdable_core::authority::ReceiptState::Failed
            || receipt.result.is_none()
            || receipt.result != step.result
            || step.error.is_none()
        {
            return Err("Accept effect outcome is unconfirmed; inspect the original receipt before recovery".into());
        }
    }
    Ok(())
}
