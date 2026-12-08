use super::acceptance_and_worktree::stop_accept_change_sessions;
use super::acceptance_effects::{AcceptFailure, abandon_accept_effect_plan, execute_accept_step};
use super::acceptance_integration_guard::{fast_forward_accept_target, observe_accept_target};
use super::command_support::wait_for_execution_admission;
use super::*;
use sdable_core::error::ErrorInput;
mod archive_observation;
mod input;
mod integrated_cleanup;
pub(super) use input::verify_current_input;
use integrated_cleanup::resume_integrated_cleanup;

pub(super) fn verify_pre_effect_review_basis(
    progress: &sdable_core::acceptance::AcceptProgress,
    verify: impl FnOnce() -> Result<(), ErrorInput>,
) -> Result<(), ErrorInput> {
    if material_is_untouched(progress)? {
        verify()?;
    }
    Ok(())
}

fn verify_recovery_presentation(
    progress: &sdable_core::acceptance::AcceptProgress,
    expected: &str,
) -> Result<(), ErrorInput> {
    let basis = sdable_core::acceptance::acceptance_basis(
        &progress.project_id,
        &progress.change_id,
        progress.revision,
        sdable_core::acceptance::AcceptPreflightOperation::Recover,
        progress.presented_basis.as_ref(),
        Some(&progress.command_id),
    )?;
    if basis.as_deref() != Some(expected) {
        return Err("Accept recovery presentation changed; do not resume this plan".into());
    }
    Ok(())
}

fn verify_recovery_owner(
    authority: &sdable_core::authority::AuthorityStore,
    progress: &sdable_core::acceptance::AcceptProgress,
    expected: &str,
) -> Result<(), ErrorInput> {
    let current = authority
        .changes()
        .find(|change| change.id == progress.change_id)
        .ok_or("Accept recovery Change disappeared")?;
    if current.revision != progress.revision
        || current.stage != sdable_core::authority::Stage::Ready
    {
        return Err("Accept recovery basis changed before the plan was admitted".into());
    }
    verify_recovery_presentation(progress, expected)
}

pub(super) fn material_is_untouched(
    progress: &sdable_core::acceptance::AcceptProgress,
) -> Result<bool, ErrorInput> {
    use sdable_core::acceptance::{AcceptStep, AcceptStepState};
    let mut material_untouched = true;
    for step in [AcceptStep::ArchiveOpenSpec, AcceptStep::CommitWorktree] {
        let item = progress
            .step(step)
            .ok_or("Accept material step is missing")?;
        match item.state {
            AcceptStepState::Pending | AcceptStepState::Skipped => {}
            AcceptStepState::Active | AcceptStepState::Failed | AcceptStepState::Completed => {
                if item.receipt_id.is_none() {
                    return Err("Started Accept material step has no effect receipt".into());
                }
                material_untouched = false;
            }
        }
    }
    Ok(material_untouched)
}

#[tauri::command(root = "crate")]
pub async fn recover_accept(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    expected_acceptance_basis: String,
    command_id: String,
    force_remaining: Option<Vec<sdable_core::acceptance::AcceptClosingRemaining>>,
) -> Result<
    control_plane::change::accept_observation::AcceptObservation,
    crate::response::CommandError,
> {
    crate::command_error_scope!("recover_accept", AcceptFailure, async {
        let request = command_id.clone();
        super::acceptance_execution::run(
            &state,
            project_id.clone(),
            change_id.clone(),
            command_id.clone(),
            None,
            move |app, git, executor| {
                use tauri::Manager;
                let state = app.state::<RegistryState>();
                let project = ProjectId::from(project_id.clone());
                let change = sdable_core::authority::ChangeId::from(change_id.clone());
                let original = super::acceptance_execution::read_authority(
                    &state.change,
                    &project,
                    |authority| {
                        authority
                            .accept_progress(&change)?
                            .ok_or_else(|| ErrorInput::from("No interrupted Accept receipt exists"))
                    },
                )?;
                super::acceptance_execution::accept_with_progress(
                    &state,
                    project,
                    change_id.clone(),
                    command_id.clone(),
                    original.command_id,
                    |owner| {
                        recover_accept_impl(
                            executor,
                            &git,
                            owner,
                            force_remaining.as_deref(),
                            state.clone(),
                            project_id,
                            change_id,
                            expected_revision,
                            expected_acceptance_basis,
                            command_id,
                        )
                        .map_err(|error| error.0)
                    },
                )
                .map_err(ErrorInput::from)
                .map(|progress| {
                    super::acceptance_execution::committed_observation(&state, &request, progress)
                })
            },
        )
        .await
        .map_err(AcceptFailure::from)
    })
}

fn recover_accept_impl(
    executor: &dyn sdable_core::command_execution::CommandExecutor,
    git: &crate::git::GitSession,
    owner: &mut control_plane::managed_execution::ManagedExecution<'_>,
    force: Option<&[sdable_core::acceptance::AcceptClosingRemaining]>,
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    expected_acceptance_basis: String,
    command_id: String,
) -> Result<sdable_core::acceptance::AcceptProgress, AcceptFailure> {
    let project_id = ProjectId::from(project_id);
    ensure_registered_project(&state, &project_id)?;
    let _execution_start = begin_project_execution_start(&state, &project_id)?;
    let change_id = sdable_core::authority::ChangeId::from(change_id);
    let _change_fence = begin_change_execution_stop(&state, &project_id, &change_id)?;
    if !wait_for_execution_admission(&state.execution_registry, &project_id, &change_id) {
        return Err("Change Session admission did not settle before Accept recovery".into());
    }
    let runtime = super::acceptance_execution::load_runtime(&state, &project_id, &change_id)?;
    let progress = runtime
        .accept_progress
        .clone()
        .filter(|progress| progress.project_id == project_id)
        .ok_or_else(|| "no interrupted Accept action_execution exists")?;
    if runtime.change.revision != expected_revision || progress.revision != expected_revision {
        return Err("Accept recovery revision changed".into());
    }
    verify_recovery_presentation(&progress, &expected_acceptance_basis)?;
    if progress.done {
        return Ok(progress);
    }
    super::acceptance_closing::validate_force(progress.closing.as_ref(), force)?;
    require_change_capability("Recover Accept", runtime.capabilities.recover_accept)?;
    if !matches!(
        &runtime.state,
        sdable_core::change_runtime::ChangeRuntimeState::Ready {
            acceptance: sdable_core::change_runtime::ReadyRuntimeActivity::Recoverable { .. }
        }
    ) {
        return Err("Accept is still active and cannot be recovered concurrently".into());
    }
    if progress.external_effects_complete() {
        let source = super::acceptance_preparation::source_path(&state, &project_id)?;
        let destination = runtime
            .change
            .frozen_definition
            .as_ref()
            .ok_or("Accept has no frozen target")?
            .destination_ref
            .as_str();
        super::acceptance_integration_guard::verify_recovery_postcondition(
            &state.change,
            git,
            &source,
            &progress,
            destination,
        )?;
        let lease = super::acceptance_execution::update_authority(
            &state.change,
            &project_id,
            &change_id,
            &[],
            &[],
            |next| {
                let persisted = next
                    .accept_progress(&change_id)
                    .ok_or("Accept recovery plan disappeared")?;
                verify_recovery_owner(next, &persisted, &expected_acceptance_basis)?;
                next.acquire_writer_lease(&project_id, "desktop-accept-finalization-recovery")
                    .map_err(ErrorInput::from)
            },
        )?;
        super::acceptance_execution::adopt(&lease);
        return super::accept_finalization::finish(&state, &project_id, &change_id, &lease)
            .map_err(AcceptFailure::from);
    }
    if progress.integration_effects_complete() {
        let source = super::acceptance_preparation::source_path(&state, &project_id)?;
        let destination = runtime
            .change
            .frozen_definition
            .as_ref()
            .ok_or("Accept has no frozen target")?
            .destination_ref
            .as_str();
        super::acceptance_integration_guard::verify_recovery_postcondition(
            &state.change,
            git,
            &source,
            &progress,
            destination,
        )?;
        let lease = super::acceptance_execution::update_authority(
            &state.change,
            &project_id,
            &change_id,
            &[],
            &[],
            |next| {
                let persisted = next
                    .accept_progress(&change_id)
                    .ok_or("Accept recovery plan disappeared")?;
                verify_recovery_owner(next, &persisted, &expected_acceptance_basis)?;
                next.acquire_writer_lease(&project_id, "desktop-accept-session-recovery")
                    .map_err(ErrorInput::from)
            },
        )?;
        super::acceptance_execution::adopt(&lease);
        if !stop_accept_change_sessions(
            owner,
            force,
            &state,
            &project_id,
            &change_id,
            &lease,
            &command_id,
        )? {
            return super::acceptance_closing::read(&state, &project_id, &change_id)
                .map_err(AcceptFailure::from);
        }
        super::acceptance_execution::adopt(&lease);
        return super::accept_finalization::finish(&state, &project_id, &change_id, &lease)
            .map_err(AcceptFailure::from);
    }
    if progress
        .presented_basis
        .as_ref()
        .is_some_and(|basis| basis.integration.is_some())
    {
        let attempt = runtime
            .attempt
            .as_ref()
            .ok_or("Prepared Accept has no persisted Attempt")?;
        return super::acceptance_prepared_execution::recover(
            git,
            owner,
            force,
            &state,
            &project_id,
            &runtime.change,
            attempt,
            &command_id,
        );
    }
    let registry = state.registry.lock()?;
    let source_path = registry
        .projects()
        .iter()
        .find(|project| project.id == project_id)
        .ok_or_else(|| "project is not registered")?
        .source_path
        .clone();
    drop(registry);
    let change = runtime.change;
    let attempt = runtime
        .attempt
        .ok_or_else(|| "change has no persisted Attempt")?;
    if change.revision != progress.revision {
        return Err("Accept basis changed; do not resume this effect plan".into());
    }
    let frozen = change
        .frozen_definition
        .clone()
        .ok_or_else(|| "change has no frozen Definition")?;
    if attempt.workspace_id.as_ref() != change.workspace.id.as_ref() {
        return Err("Attempt is not bound to the Change Workspace".into());
    }
    if progress
        .step(sdable_core::acceptance::AcceptStep::FastForwardDestination)
        .is_some_and(|step| step.state == sdable_core::acceptance::AcceptStepState::Completed)
    {
        return resume_integrated_cleanup(
            git,
            owner,
            force,
            &state,
            &project_id,
            &change,
            &attempt,
            &progress,
            &source_path,
            &frozen.destination_ref,
            &expected_acceptance_basis,
            &command_id,
        );
    }
    let legacy_without_message = progress
        .presented_basis
        .as_ref()
        .is_none_or(|basis| basis.final_commit_message.is_none());
    if legacy_without_message
        && progress
            .step(sdable_core::acceptance::AcceptStep::CommitWorktree)
            .is_some_and(|step| step.state == sdable_core::acceptance::AcceptStepState::Pending)
    {
        let safely_unexecuted = super::acceptance_execution::read_authority(
            &state.change,
            &project_id,
            |authority| {
                authority.with_read_snapshot(|authority| {
                    super::acceptance_prepared_execution::can_abandon_prepared(&progress, |id| {
                        authority.effect_receipt(id)
                    })
                })
            },
        )?;
        if safely_unexecuted {
            abandon_accept_effect_plan(
                &state,
                &project_id,
                &change_id,
                "历史 Accept 未开始提交，缺少已确认的完整说明；请使用现有 Rework",
            )?;
            return Err("历史 Accept 未开始提交，缺少已确认的完整说明；请使用现有 Rework".into());
        }
    }
    if let Some(settled) = super::acceptance_commit_effect::reconcile_target(
        &state,
        git,
        &progress,
        &source_path,
        &frozen.destination_ref,
        &command_id,
    )? {
        return resume_integrated_cleanup(
            git,
            owner,
            force,
            &state,
            &project_id,
            &change,
            &attempt,
            &settled,
            &source_path,
            &frozen.destination_ref,
            &expected_acceptance_basis,
            &command_id,
        );
    }
    if progress
        .step(sdable_core::acceptance::AcceptStep::CleanupWorktree)
        .is_some_and(|item| {
            matches!(
                item.state,
                sdable_core::acceptance::AcceptStepState::Active
                    | sdable_core::acceptance::AcceptStepState::Failed
                    | sdable_core::acceptance::AcceptStepState::Completed
            )
        })
    {
        return Err("Cleanup was started without a confirmed integration; retain the original plan for inspection".into());
    }
    let workspace = verified_change_workspace(git, &source_path, &change)?;
    let worktree_id = workspace.id;
    let worktree_path = workspace.path;
    let archive = super::acceptance_archive::ArchiveWorkspace::read(&state, &change, &progress)?;
    let (commit_path, managed_branch) = match &archive {
        Some(archive) => (archive.path(&source_path)?, archive.branch()?),
        None => (worktree_path.clone(), workspace.branch),
    };
    super::acceptance_commit_effect::require_known_started_commit(
        &state.change,
        git,
        &progress,
        &commit_path,
    )?;
    git.observe_managed_worktree(&worktree_path)
        .map_err(ErrorInput::source)?;
    verify_pre_effect_review_basis(&progress, || {
        let basis = super::acceptance_execution::basis_for_change_with_git(&state, git, &change)?;
        verify_current_input(&state.change, &change, &progress, &basis)
    })?;
    let target = match observe_accept_target(git, &source_path, &frozen, &worktree_path, true) {
        Err(reason)
            if reason
                .find_source::<super::acceptance_integration_guard::DestinationAdvanced>()
                .is_some() =>
        {
            let safe_to_abandon = super::acceptance_execution::read_authority(
                &state.change,
                &project_id,
                |authority| {
                    authority.with_read_snapshot(|authority| {
                        super::acceptance_prepared_execution::can_abandon_prepared(&progress, |id| {
                            authority.effect_receipt(id)
                        })
                    })
                },
            )?;
            if !safe_to_abandon {
                return Err(reason.into());
            }
            abandon_accept_effect_plan(
                &state,
                &project_id,
                &change_id,
                &reason.as_error().to_string(),
            )?;
            return Err(reason.into());
        }
        result => result?,
    };
    let integration_parent = target.integration_parent;
    if let Some(archive) = &archive {
        archive.verify_original(&state, git, &change, &progress)?;
    } else {
        archive_observation::verify_interrupted_archive_basis(
            &progress,
            &worktree_path,
            change.open_spec_change_name.as_deref(),
            || {
                let basis =
                    super::acceptance_execution::basis_for_change_with_git(&state, git, &change)?;
                verify_current_input(&state.change, &change, &progress, &basis)
            },
        )?;
    }
    let archive_already_settled = progress
        .step(sdable_core::acceptance::AcceptStep::ArchiveOpenSpec)
        .is_some_and(|item| item.state == sdable_core::acceptance::AcceptStepState::Completed);
    let lease = super::acceptance_execution::lock_authority(
        &state.change,
        &project_id,
        |authority| {
        let mut next = authority
            .begin_change(
                &project_id,
                &change_id,
                &sdable_core::acceptance::AcceptStep::ALL.map(|step| {
                    sdable_core::authority::CommandId::from(format!(
                        "{command_id}:{}",
                        accept_step_key(step)
                    ))
                }),
                &[],
            )
            .map_err(ErrorInput::from)?;
        let persisted = next
            .accept_progress(&change_id)
            .ok_or("Accept recovery plan disappeared")?;
        verify_recovery_owner(&next, &persisted, &expected_acceptance_basis)?;
        super::acceptance_effects::require_settled_failed_receipts(&persisted, |id| {
            Ok(next.effect_receipt(id))
        })?;
        let lease = next
            .acquire_writer_lease(&project_id, "desktop-accept-recovery")
            .map_err(ErrorInput::from)?;
        super::acceptance_execution::adopt(&lease);
        next.commit().map_err(ErrorInput::from)?;
        Ok(lease)
        },
    )?;
    emit_change_projection_invalidation(&state, &project_id);
    state.publish_change_summaries(&project_id, std::slice::from_ref(&change_id));
    let progress = super::acceptance_execution::lock_authority(
        &state.change,
        &project_id,
        |authority| {
        let mut next = authority
            .begin_change(
                &project_id,
                &change_id,
                &sdable_core::acceptance::AcceptStep::ALL.map(|step| {
                    sdable_core::authority::CommandId::from(format!(
                        "{command_id}:{}",
                        accept_step_key(step)
                    ))
                }),
                &[],
            )
            .map_err(ErrorInput::from)?;
        let mut retry = next
            .accept_progress(&change_id)
            .ok_or_else(|| "Accept progress disappeared before recovery")?;
        let failed_steps = retry
            .steps
            .iter()
            .filter(|item| item.state == sdable_core::acceptance::AcceptStepState::Failed)
            .map(|item| item.step)
            .collect::<Vec<_>>();
        for step in failed_steps {
            if step == sdable_core::acceptance::AcceptStep::CommitWorktree {
                continue;
            }
            let receipt = next
                .prepare_change_effect(
                    sdable_core::authority::CommandId::from(format!(
                        "{command_id}:{}",
                        accept_step_key(step)
                    )),
                    &lease,
                    &change_id,
                    accept_step_description(
                        &project_id,
                        &change_id,
                        retry.revision,
                        &command_id,
                        step,
                    ),
                )
                .map_err(ErrorInput::from)?;
            let item = retry
                .step_mut(step)
                .ok_or_else(|| "Accept progress step is missing")?;
            item.receipt_id = Some(receipt.id);
            item.state = if matches!(
                step,
                sdable_core::acceptance::AcceptStep::ArchiveOpenSpec
                    | sdable_core::acceptance::AcceptStep::CommitWorktree
            ) {
                sdable_core::acceptance::AcceptStepState::Active
            } else {
                sdable_core::acceptance::AcceptStepState::Pending
            };
            item.result = None;
            item.error = None;
        }
        retry.failed = false;
        retry.failure = None;
        next.set_accept_progress(retry.clone())
            .map_err(ErrorInput::from)?;
        next.commit().map_err(ErrorInput::from)?;
        Ok(retry)
        },
    )?;
    super::acceptance_effects::remember_turn_admission(&state, &project_id, &change_id, progress.blocks_new_session_turn())?;
    emit_change_projection_invalidation(&state, &project_id);
    state.publish_change_summaries(&project_id, std::slice::from_ref(&change_id));
    let recover_result = (|| {
        if progress
            .step(sdable_core::acceptance::AcceptStep::ArchiveOpenSpec)
            .is_some_and(|item| {
                !matches!(
                    item.state,
                    sdable_core::acceptance::AcceptStepState::Completed
                        | sdable_core::acceptance::AcceptStepState::Skipped
                )
            })
        {
            if let Some(archive) = &archive {
                archive.execute(
                    &super::acceptance_archive::ArchiveRuntime {
                        state: &state,
                        git,
                        executor,
                        change: &change,
                        source: &source_path,
                        candidate: &worktree_path,
                    },
                    &lease,
                )?;
            } else {
                execute_accept_step(
                    &state,
                    &lease,
                    &change_id,
                    sdable_core::acceptance::AcceptStep::ArchiveOpenSpec,
                    || {
                        crate::commands::context_governance::archive_change(
                            executor,
                            &worktree_path,
                            &state.resource_dir,
                            selected_node_command(&state)?.as_deref(),
                            change
                                .open_spec_change_name
                                .as_deref()
                                .ok_or_else(|| "Change has no OpenSpec identity")?,
                        )
                        .map(|(result, _)| result.path.to_string_lossy().into_owned())
                    },
                )?;
            }
        }
        if progress
            .step(sdable_core::acceptance::AcceptStep::CommitWorktree)
            .is_some_and(|item| item.state != sdable_core::acceptance::AcceptStepState::Completed)
        {
            if let Some(archive) = &archive {
                archive.verify_sealed(&state, git, &source_path, &change)?;
            } else if archive_already_settled {
                let name = change
                    .open_spec_change_name
                    .as_deref()
                    .ok_or("Archived Change has no OpenSpec identity")?;
                let node = selected_node_command(&state)?;
                sdable_core::openspec::verify_archived_change_material(
                    executor,
                    &worktree_path,
                    &state.resource_dir,
                    node.as_deref(),
                    name,
                    None,
                )
                .map_err(ErrorInput::source)?;
            }
            let message = progress.presented_basis.as_ref()
                .and_then(|basis| basis.final_commit_message.as_deref())
                .ok_or("Accept recovery has no recorded commit message; original effect must be settled before Rework")?;
            let commit_basis = super::acceptance_commit_effect::prepare(
                &state,
                git,
                &lease,
                &change_id,
                &commit_path,
                &integration_parent,
                message,
                &command_id,
            )?;
            execute_accept_step(
                &state,
                &lease,
                &change_id,
                sdable_core::acceptance::AcceptStep::CommitWorktree,
                || {
                    git.apply_accept_commit_effect(&commit_path, &commit_basis)
                        .map_err(ErrorInput::source)
                },
            )?;
        }
        if progress
            .step(sdable_core::acceptance::AcceptStep::FastForwardDestination)
            .is_some_and(|item| item.state != sdable_core::acceptance::AcceptStepState::Completed)
        {
            let recorded = super::acceptance_execution::read_authority(
                &state.change,
                &project_id,
                |authority| {
                    authority
                        .accept_progress(&change_id)?
                        .ok_or_else(|| ErrorInput::from("Accept progress disappeared"))
                },
            )?;
            let committed = super::acceptance_commit_effect::settled_commit(
                &state,
                git,
                &recorded,
                &source_path,
                Some(&integration_parent),
            )?;
            execute_accept_step(
                &state,
                &lease,
                &change_id,
                sdable_core::acceptance::AcceptStep::FastForwardDestination,
                || {
                    fast_forward_accept_target(
                        git,
                        &source_path,
                        &managed_branch,
                        &frozen.destination_ref,
                        &integration_parent,
                        &committed,
                    )
                },
            )?;
        }
        if !stop_accept_change_sessions(
            owner,
            force,
            &state,
            &project_id,
            &change_id,
            &lease,
            &command_id,
        )? {
            return Ok(false);
        }
        if progress
            .step(sdable_core::acceptance::AcceptStep::CleanupWorktree)
            .is_some_and(|item| item.state != sdable_core::acceptance::AcceptStepState::Completed)
        {
            execute_accept_step(
                &state,
                &lease,
                &change_id,
                sdable_core::acceptance::AcceptStep::CleanupWorktree,
                || {
                    super::attempt_runtime_remove::remove_attempt_runtime_for_accept(
                        &state,
                        &project_id,
                        &attempt.id,
                        Some(owner),
                    )?;
                    let completed =
                        super::acceptance_closing::read(&state, &project_id, &change_id)?;
                    let cleanup_commit = completed
                        .step(sdable_core::acceptance::AcceptStep::CommitWorktree)
                        .and_then(|step| step.result.as_deref())
                        .ok_or("Accept cleanup has no original committed Workspace result")?;
                    let bases = match &archive {
                        Some(archive) => archive.cleanup_bases(cleanup_commit).to_vec(),
                        None => vec![sdable_core::git_material::WorkspaceCleanupBasis {
                            workspace_id: worktree_id.clone(),
                            common_directory: workspace.common_dir.clone(),
                            commit: cleanup_commit.into(),
                        }],
                    };
                    super::acceptance_archive::cleanup_worktrees(
                        git,
                        owner,
                        &state,
                        &change,
                        &source_path,
                        &bases,
                    )
                },
            )?;
        }
        Ok::<bool, AcceptFailure>(true)
    })();
    if let Err(mut error) = recover_result {
        if let Err(handling) = super::acceptance_execution::release_after_failure(&state, &lease) {
            error.0.handling_failed(
                sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
            );
        }
        return Err(error);
    }
    if !recover_result.unwrap_or(false) {
        return super::acceptance_closing::read(&state, &project_id, &change_id)
            .map_err(AcceptFailure::from);
    }
    super::accept_finalization::finish(&state, &project_id, &change_id, &lease)
        .map_err(AcceptFailure::from)
}

#[cfg(test)]
mod tests;
