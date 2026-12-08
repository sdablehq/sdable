pub(super) use super::acceptance_effects::{
    AcceptFailure, execute_accept_step, fail_accept_progress,
};
use super::acceptance_integration_guard::{fast_forward_accept_target, observe_accept_target};
use super::command_support::wait_for_execution_admission;
use super::*;
use sdable_core::error::ErrorInput;

pub(super) use super::acceptance_closing::stop_accept_change_sessions;

#[tauri::command(root = "crate")]
pub async fn get_accept_progress(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    command_id: String,
) -> Result<
    Option<control_plane::change::accept_observation::AcceptObservation>,
    crate::response::CommandError,
> {
    crate::command_error_scope!("get_accept_progress", async {
        let project = ProjectId::from(project_id);
        ensure_registered_project(&state, &project)?;
        control_plane::change::accept_observation::read(
            &state,
            &project,
            &sdable_core::authority::ChangeId::from(change_id),
            &command_id,
        )
    })
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AcceptOperationObservation {
    action_execution: Option<sdable_core::action::ActionExecution>,
    receipt: Option<control_plane::change::accept_observation::AcceptObservation>,
    active: Option<sdable_core::acceptance::AcceptExecution>,
    stage: Option<sdable_core::authority::Stage>,
    recovery: Option<AcceptRecoveryTarget>,
    receipt_diagnostic: Option<crate::response::CommandError>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AcceptRecoveryTarget {
    project_id: ProjectId,
    id: sdable_core::authority::ChangeId,
    revision: u64,
    recovery_basis: String,
}

#[tauri::command(root = "crate")]
pub async fn get_accept_operation_observation(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    execution_id: Option<String>,
    command_id: Option<String>,
) -> Result<AcceptOperationObservation, crate::response::CommandError> {
    crate::command_error_scope!("get_accept_operation_observation", async {
        control_plane::blocking::run("Accept operation observation", move || {
            use control_plane::change::accept_observation;
            use sdable_core::acceptance::{AcceptPreflightOperation, acceptance_basis};
            use sdable_core::action::{ActionExecutionId, ActionKey, ActionStatus};
            use sdable_core::authority::{ChangeId, Stage};

            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let change = ChangeId::from(change_id);
            ensure_registered_project(&state, &project)?;
            let (action, target, observed) = state.change.authority.read_owned_ordered(
                &project,
                &state.projection_revision,
                |authority, order| {
                    let action = execution_id.map(|id| {
                        let id = ActionExecutionId::from(id);
                        authority.action_execution(&project, &id)?
                            .filter(|action| action.kind == ActionKey::AcceptChange
                                && action.project_id == project
                                && action.change_id.as_ref() == Some(&change))
                            .ok_or_else(|| ErrorInput::message("Accept execution is outside the selected Change"))
                    }).transpose()?;
                    let target = authority.accept_recovery_target(&project, &change)?;
                    let observed = (|| {
                        let request = match &action {
                            Some(action) => action.source_command_id.as_deref(),
                            None => command_id.as_deref().filter(|id| !id.is_empty()),
                        };
                        let Some(request) = request else { return Ok((None, None)); };
                        let receipt = if let Some(action) = &action {
                            authority.accept_progress(&change)?
                                .filter(|progress| action.accept_command_id() == Some(progress.command_id.as_str()))
                                .and_then(|progress| accept_observation::assemble_selected(
                                    progress, request, Some(std::slice::from_ref(action)), order,
                                ))
                        } else {
                            let (progress, actions) = authority.accept_observation_snapshot(&project, &change, request)?;
                            progress.and_then(|progress| accept_observation::assemble_selected(progress, request, Some(&actions), order))
                        };
                        let recovery_basis = match (target, &receipt) {
                            (Some((Stage::Ready, revision)), Some(receipt))
                                if receipt.progress.revision == revision
                                    && !receipt.progress.done
                                    && action.as_ref().is_none_or(|action| action.status != ActionStatus::Active)
                                    && sdable_core::change_runtime::accept_progress_requires_recovery(
                                        &receipt.progress, |id| authority.effect_receipt(id),
                                    )? =>
                            {
                                acceptance_basis(&project, &change, revision, AcceptPreflightOperation::Recover,
                                    receipt.progress.presented_basis.as_ref(), Some(&receipt.progress.command_id))?
                            }
                            _ => None,
                        };
                        Ok::<_, ErrorInput>((receipt, recovery_basis))
                    })();
                    Ok((action, target, observed))
                },
            )?;
            let mut observation = AcceptOperationObservation {
                action_execution: action,
                receipt: None,
                active: None,
                stage: target.map(|(stage, _)| stage),
                recovery: None,
                receipt_diagnostic: None,
            };
            match observed.and_then(|(receipt, basis)| {
                Ok((receipt, basis, super::acceptance_execution::active(&state, &project, &change)?))
            }) {
                Ok((mut receipt, basis, active)) => {
                    if let Some(receipt) = receipt.as_mut() {
                        accept_observation::attach_live_closing(&state, receipt);
                    }
                    if let (None, Some(recovery_basis), Some((_, revision))) = (&active, basis, target) {
                        observation.recovery = Some(AcceptRecoveryTarget { project_id: project, id: change, revision, recovery_basis });
                    }
                    observation.receipt = receipt;
                    observation.active = active;
                }
                Err(error) => {
                    observation.receipt_diagnostic = Some(crate::response::CommandError::Failure(
                        crate::response::transport_error(sdable_core::error::ErrorScope::named("get_accept_operation_observation"), error),
                    ));
                }
            }
            Ok::<_, ErrorInput>(observation)
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub async fn accept_change(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    expected_acceptance_basis: String,
    command_id: String,
    preparation_id: Option<String>,
) -> Result<
    control_plane::change::accept_observation::AcceptObservation,
    crate::response::CommandError,
> {
    accept_change_from(
        state,
        project_id,
        change_id,
        expected_revision,
        expected_acceptance_basis,
        command_id,
        preparation_id,
        None,
    )
    .await
}

pub(super) async fn accept_change_from(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    expected_acceptance_basis: String,
    command_id: String,
    preparation_id: Option<String>,
    delegated: Option<sdable_core::orchestration::AdmittedOperation>,
) -> Result<
    control_plane::change::accept_observation::AcceptObservation,
    crate::response::CommandError,
> {
    crate::command_error_scope!("accept_change", AcceptFailure, async {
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
                let project_key = ProjectId::from(project_id.clone());
                ensure_registered_project(&state, &project_key)?;
                let change_key = sdable_core::authority::ChangeId::from(change_id.clone());
                let runtime =
                    super::acceptance_execution::load_runtime(&state, &project_key, &change_key)?;
                if let Some(progress) = runtime.accept_progress.as_ref() {
                    if progress.command_id != command_id
                        && super::acceptance_execution::read_authority(
                            &state.change,
                            &project_key,
                            |authority| {
                                authority.with_read_snapshot(|authority| {
                                    sdable_core::change_runtime::accept_progress_requires_recovery(
                                        progress,
                                        |id| authority.effect_receipt(id).map_err(ErrorInput::from),
                                    )
                                })
                            },
                        )?
                    {
                        return Err(
                            "Accept command is already in progress; recover it explicitly".into(),
                        );
                    }
                }
                let request_command = command_id.clone();
                super::acceptance_execution::accept_with_progress(
                    &state,
                    project_key,
                    change_id.clone(),
                    request_command,
                    command_id.clone(),
                    |owner| {
                        accept_change_impl(
                            executor,
                            &git,
                            owner,
                            state.clone(),
                            project_id,
                            change_id,
                            expected_revision,
                            expected_acceptance_basis,
                            command_id,
                            preparation_id,
                            delegated,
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

fn accept_change_impl(
    executor: &dyn sdable_core::command_execution::CommandExecutor,
    git: &crate::git::GitSession,
    owner: &mut control_plane::managed_execution::ManagedExecution<'_>,
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    expected_acceptance_basis: String,
    command_id: String,
    preparation_id: Option<String>,
    delegated: Option<sdable_core::orchestration::AdmittedOperation>,
) -> Result<sdable_core::acceptance::AcceptProgress, AcceptFailure> {
    let project_id = ProjectId::from(project_id);
    let change_id = sdable_core::authority::ChangeId::from(change_id);
    let _change_fence = begin_change_execution_stop(&state, &project_id, &change_id)?;
    if !wait_for_execution_admission(&state.execution_registry, &project_id, &change_id) {
        return Err("Change Session admission did not settle before Accept".into());
    }
    let runtime = super::acceptance_execution::load_runtime(&state, &project_id, &change_id)?;
    require_change_capability("Accept", runtime.capabilities.accept)?;
    if let Some(existing) = runtime.accept_progress.as_ref() {
        if existing.done {
            return Ok(existing.clone());
        }
        if existing.finalization_started_at_ms.is_some()
            || existing.external_effects_complete()
            || {
                super::acceptance_execution::read_authority(
                    &state.change,
                    &project_id,
                    |authority| {
                        authority.with_read_snapshot(|authority| {
                            sdable_core::change_runtime::accept_progress_requires_recovery(
                                existing,
                                |id| authority.effect_receipt(id).map_err(ErrorInput::from),
                            )
                        })
                    },
                )?
            }
            || existing.command_id == command_id
            || !existing.failed
        {
            return Err("Accept command is already in progress; recover it explicitly".into());
        }
    }
    let preflight = compute_accept_preflight_with_runtime(executor, git, &state, &runtime)?;
    super::acceptance_preflight::report::require_observed(&preflight)?;
    if preflight.operation != sdable_core::acceptance::AcceptPreflightOperation::Accept
        || preflight.acceptance_basis.as_deref() != Some(expected_acceptance_basis.as_str())
    {
        return Err("Accept presentation changed; review the current acceptance basis".into());
    }
    if !preflight.eligible {
        let blockers = preflight
            .blockers
            .iter()
            .map(|blocker| format!("{blocker:?}"))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(AcceptFailure::message(format!(
            "Accept preflight is blocked: {blockers}"
        )));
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
    if change.revision != expected_revision {
        return Err(sdable_core::authority::AuthorityError::StaleRevision {
            expected: expected_revision,
            actual: change.revision,
        }
        .into());
    }
    let frozen = change
        .frozen_definition
        .clone()
        .ok_or_else(|| "change has no frozen Definition")?;
    if attempt.workspace_id.as_ref() != change.workspace.id.as_ref() {
        return Err("Attempt is not bound to the Change Workspace".into());
    }
    let workspace = verified_change_workspace(git, &source_path, &change)?;
    let worktree_path = workspace.path.clone();
    git.observe_managed_worktree(&worktree_path)
        .map_err(ErrorInput::source)?;
    let managed_branch = workspace.branch.clone();
    let archive_openspec = change.definition_documents.is_some();
    let prepared_admission = preparation_id
        .as_deref()
        .map(|id| {
            super::acceptance_preparation::for_accept(
                git,
                &state,
                &project_id,
                &change,
                &expected_acceptance_basis,
                id,
            )
        })
        .transpose()?;
    let integration = prepared_admission
        .as_ref()
        .map(|admission| admission.integration.clone());
    let archive = (archive_openspec && integration.is_none()).then(|| {
        super::acceptance_archive::ArchiveWorkspace::new(&change, &command_id, &workspace)
    });
    if preflight.basis_changes.is_some() && integration.is_none() {
        return Err(ErrorInput::source(crate::git::GitMaterialError::BasisChanged(
            "Target basis changed; review the acceptance material again".into(),
        )).into());
    }
    let target = if integration.is_some() {
        super::acceptance_integration_guard::observe_safe_accept_target(
            git,
            &source_path,
            &frozen,
            false,
        )?
    } else {
        observe_accept_target(git, &source_path, &frozen, &worktree_path, false)?
    };
    let integration_parent = target.integration_parent;
    let current_basis =
        super::acceptance_execution::basis_for_change_with_git(&state, git, &change)?;
    let current_review_input = super::acceptance_execution::review_input(
        &state.change,
        &project_id,
        &change_id,
        &current_basis,
    )?;
    let execution_source = Some(if let Some(admitted) = delegated {
        super::orchestration::validate_admitted(
            &state,
            &admitted,
            &project_id,
            &change_id,
            &command_id,
            &serde_json::json!({"revision":expected_revision,"acceptanceBasis":expected_acceptance_basis,"preparationId":preparation_id}),
            sdable_core::orchestration::OperationKind::Accept,
        )?;
        let sdable_core::orchestration::OperationSource::Delegation { authorization } =
            &admitted.operation().source
        else {
            return Err("Human work cannot authorize delegated acceptance".into());
        };
        sdable_core::acceptance::AcceptExecutionSource::Delegated {
            authorization_id: authorization.id.clone(),
            policy: authorization.policy.clone(),
            granted_at_ms: authorization.granted_at_ms,
            task_id: admitted.link().task_id.clone(),
            operation_id: admitted.link().id.clone(),
        }
    } else {
        sdable_core::acceptance::AcceptExecutionSource::Human
    });
    let verified_facts = {
        let verify_project = project_id.clone();
        let project_id = verify_project.clone();
        let change_id = change_id.clone();
        let verify_command = command_id.clone();
        let expected_acceptance_basis = expected_acceptance_basis.clone();
        let current_review_input = current_review_input.clone();
        let verify = move |authority: &sdable_core::authority_storage::AuthorityRepository| {
            authority.with_read_snapshot(|authority| {
                let authority_store = authority.authority_for_change(&project_id, &change_id)?;
                let change_record = authority_store
                    .changes()
                    .find(|change| change.id == change_id)
                    .ok_or("Accept Change disappeared")?;
                if let Some(existing) = authority_store.accept_progress(&change_id)
                    && sdable_core::change_runtime::accept_progress_governs(
                        &existing,
                        change_record,
                    )
                    && existing.command_id == verify_command
                    && existing.done
                {
                    return Ok(None);
                }
                let basis = presented_basis_for_plan(
                    &authority_store,
                    &authority.actions_for_change(&project_id, &change_id)?,
                    &authority.evidence_for_change(&project_id, &change_id)?,
                    &authority.candidates_for_change(&project_id, &change_id)?,
                    &change_id,
                    expected_revision,
                    &expected_acceptance_basis,
                    &current_review_input,
                )?;
                let message = basis
                    .final_commit_message
                    .clone()
                    .ok_or("Ready Candidate has no reviewed commit message; Rework is required")?;
                Ok(Some(message))
            })
        };
        match super::acceptance_execution::continuation(&verify_project)? {
            Some(permit) => {
                state
                    .change
                    .authority
                    .read_owned_continuation(&verify_project, &permit, verify)?
            }
            None => state.change.authority.read_owned(&verify_project, verify)?,
        }
    };
    let verified = match verified_facts {
        Some(message) => {
            let prepared = if let Some(basis) = integration.as_ref() {
                let commit = super::acceptance_prepared_execution::prepared_commit(
                    git,
                    &source_path,
                    basis,
                )?;
                if prepared_admission
                    .as_ref()
                    .map(|admission| admission.commit.as_str())
                    != Some(commit.as_str())
                {
                    return Err("Prepared commit changed after admission".into());
                }
                git.verify_host_commit(
                    &source_path,
                    &commit,
                    &basis.final_tree,
                    &basis.destination_parent,
                    &message,
                )
                .map_err(ErrorInput::source)?;
                Some(commit)
            } else {
                None
            };
            Some((message, prepared))
        }
        None => None,
    };
    let start = |authority: &mut sdable_core::authority_storage::AuthorityRepository| -> Result<
        Result<
            (sdable_core::authority::WriterLease, String),
            sdable_core::acceptance::AcceptProgress,
        >,
        ErrorInput,
    > {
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
            .map_err(AcceptFailure::from)?;
        if let Some(existing) = next.accept_progress(&change_id)
            && sdable_core::change_runtime::accept_progress_governs(&existing, &change)
        {
            if existing.command_id == command_id {
                if existing.done {
                    return Ok(Err(existing));
                }
                return Err("Accept command is already in progress; recover it explicitly".into());
            }
            if !existing.done
                && (!existing.failed
                    || sdable_core::change_runtime::accept_progress_requires_recovery(
                        &existing,
                        |id| Ok(next.effect_receipt(id)),
                    )?)
            {
                return Err("another Accept action_execution is awaiting explicit recovery".into());
            }
        }
        let presented_basis = {
            presented_basis_for_plan(
                &next,
                &next.actions_for_change(&change_id)?,
                &next.evidence_for_change(&change_id)?,
                &next.candidates_for_change(&change_id)?,
                &change_id,
                expected_revision,
                &expected_acceptance_basis,
                &current_review_input,
            )?
        };
        let (verified_message, verified_commit) = verified
            .as_ref()
            .ok_or("Accept preparation was not verified for this command")?;
        let final_commit_message = presented_basis
            .final_commit_message
            .clone()
            .ok_or("Ready Candidate has no reviewed commit message; Rework is required")?;
        if &final_commit_message != verified_message {
            return Err("Accept basis changed after Git verification; retry".into());
        }
        let prepared_commit = verified_commit.clone();
        let lease = next.acquire_writer_lease(&project_id, "desktop-accept")?;
        super::acceptance_execution::adopt(&lease);
        let mut progress = sdable_core::acceptance::AcceptProgress::new(
            project_id.clone(),
            change_id.clone(),
            expected_revision,
            command_id.clone(),
        );
        let mut presented_basis = presented_basis;
        presented_basis.execution_source = execution_source;

        presented_basis.integration = integration.clone();
        progress.presented_basis = Some(presented_basis);
        if !archive_openspec {
            progress.skip_step(
                sdable_core::acceptance::AcceptStep::ArchiveOpenSpec,
                "Change has no materialized OpenSpec Definition",
            );
        }
        for step in sdable_core::acceptance::AcceptStep::ALL {
            let item = progress.step(step).expect("step declared in progress");
            if item.state == sdable_core::acceptance::AcceptStepState::Skipped
                || (integration.is_none()
                    && step == sdable_core::acceptance::AcceptStep::CommitWorktree)
            {
                continue;
            }
            let receipt = next.prepare_change_effect(
                sdable_core::authority::CommandId::from(format!(
                    "{command_id}:{}",
                    accept_step_key(step)
                )),
                &lease,
                &change_id,
                if step == sdable_core::acceptance::AcceptStep::CommitWorktree
                    && integration.is_some()
                {
                    super::acceptance_commit_effect::prepared_description(
                        &command_id,
                        prepared_commit
                            .as_deref()
                            .ok_or("Prepared commit is unavailable")?,
                        integration
                            .as_ref()
                            .ok_or("Prepared integration is unavailable")?,
                        &final_commit_message,
                    )?
                } else if step == sdable_core::acceptance::AcceptStep::ArchiveOpenSpec
                    && let Some(archive) = &archive
                {
                    archive.description()?
                } else {
                    accept_step_description(
                        &project_id,
                        &change_id,
                        expected_revision,
                        &command_id,
                        step,
                    )
                },
            )?;
            progress
                .step_mut(step)
                .expect("step declared in progress")
                .receipt_id = Some(receipt.id);
        }
        next.set_accept_progress(progress)?;
        next.commit()?;
        Ok(Ok((lease, final_commit_message)))
    };
    let started = match super::acceptance_execution::continuation(&project_id)? {
        Some(permit) => {
            state
                .change
                .authority
                .write_owned_continuation(&project_id, &permit, start)?
        }
        None => state.change.authority.write_owned(&project_id, start)?,
    };
    let (lease, final_commit_message) = match started {
        Ok(pair) => pair,
        Err(existing) => return Ok(existing),
    };
    super::acceptance_effects::remember_turn_admission(&state, &project_id, &change_id, true)?;
    emit_change_projection_invalidation(&state, &project_id);
    state.publish_change_summaries(&project_id, std::slice::from_ref(&change_id));

    if integration.is_some() {
        return super::acceptance_prepared_execution::execute(
            git,
            owner,
            None,
            &state,
            &project_id,
            &change_id,
            &lease,
            &source_path,
            &change,
            &attempt,
            &command_id,
        );
    }
    let accept_result: Result<bool, AcceptFailure> = (|| {
        let (commit_path, commit_branch) = if let Some(archive) = &archive {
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
            archive.verify_sealed(&state, git, &source_path, &change)?;
            (archive.path(&source_path)?, archive.branch()?)
        } else {
            (worktree_path.clone(), managed_branch)
        };
        let commit_basis = super::acceptance_commit_effect::prepare(
            &state,
            git,
            &lease,
            &change_id,
            &commit_path,
            &integration_parent,
            &final_commit_message,
            &command_id,
        )?;
        let committed_head = execute_accept_step(
            &state,
            &lease,
            &change_id,
            sdable_core::acceptance::AcceptStep::CommitWorktree,
            || {
                git.apply_accept_commit_effect(&commit_path, &commit_basis)
                    .map_err(ErrorInput::source)
            },
        )?;
        let destination_head = execute_accept_step(
            &state,
            &lease,
            &change_id,
            sdable_core::acceptance::AcceptStep::FastForwardDestination,
            || {
                fast_forward_accept_target(
                    git,
                    &source_path,
                    &commit_branch,
                    &frozen.destination_ref,
                    &integration_parent,
                    &committed_head,
                )
                .map_err(ErrorInput::from)
            },
        )?;
        if destination_head != committed_head {
            return Err(AcceptFailure::message(format!(
                "destination head {destination_head} does not match managed head {committed_head}"
            )));
        }
        if !stop_accept_change_sessions(
            owner,
            None,
            &state,
            &project_id,
            &change_id,
            &lease,
            &command_id,
        )? {
            return Ok(false);
        }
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
                let bases = match &archive {
                    Some(archive) => archive.cleanup_bases(&committed_head).to_vec(),
                    None => vec![sdable_core::git_material::WorkspaceCleanupBasis {
                        workspace_id: workspace.id.clone(),
                        common_directory: workspace.common_dir.clone(),
                        commit: committed_head.clone(),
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
        Ok(true)
    })();

    if let Err(mut error) = accept_result {
        for handling in [
            fail_accept_progress(
                &state,
                &project_id,
                &change_id,
                error.0.technical_detail.clone(),
            )
            .map(|_| ()),
            super::acceptance_execution::release_after_failure(&state, &lease),
        ] {
            if let Err(handling) = handling {
                error.0.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
                );
            }
        }
        return Err(error);
    }

    if !accept_result.unwrap_or(false) {
        return super::acceptance_closing::read(&state, &project_id, &change_id)
            .map_err(AcceptFailure::from);
    }
    super::accept_finalization::finish(&state, &project_id, &change_id, &lease)
        .map_err(AcceptFailure::from)
}

pub(super) fn presented_basis_for_plan(
    authority: &sdable_core::authority::AuthorityStore,
    actions: &sdable_core::action::ActionStore,
    evidence: &sdable_core::evidence::EvidenceStore,
    candidates: &sdable_core::candidate::CandidateStore,
    change_id: &sdable_core::authority::ChangeId,
    expected_revision: u64,
    expected_acceptance_basis: &str,
    current_input: &sdable_core::evidence::review::ReviewInput,
) -> Result<sdable_core::acceptance::AcceptPresentedBasis, ErrorInput> {
    let change = authority
        .changes()
        .find(|current| &current.id == change_id)
        .ok_or("Accept Change disappeared")?;
    if change.revision != expected_revision || change.stage != sdable_core::authority::Stage::Ready
    {
        return Err("Accept basis changed before the plan was admitted".into());
    }
    let presented = ChangeController::ready_presented_basis(
        authority,
        actions,
        evidence,
        candidates,
        change,
        current_input,
    )?
    .ok_or("Ready has no exact successful Candidate")?;
    let basis = sdable_core::acceptance::acceptance_basis(
        &change.project_id,
        change_id,
        expected_revision,
        sdable_core::acceptance::AcceptPreflightOperation::Accept,
        Some(&presented),
        None,
    )?;
    if basis.as_deref() != Some(expected_acceptance_basis) {
        return Err("Accept presentation changed before the plan was admitted".into());
    }
    Ok(presented)
}
