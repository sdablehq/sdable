use super::*;
use sdable_core::error::ErrorInput;
mod qualification;
pub(super) mod report;

pub(super) fn compute_accept_preflight(
    state: &RegistryState,
    project_id: ProjectId,
    change_id: sdable_core::authority::ChangeId,
) -> Result<sdable_core::acceptance::AcceptPreflight, ErrorInput> {
    let _usage = state.change.borrow_workspace(&project_id, &change_id)?;
    let runtime = super::acceptance_execution::load_runtime(state, &project_id, &change_id)?;
    state.git.execute_sync(|git| {
        with_read_context(
            crate::control_plane::process::command_executor().as_ref(),
            git,
            state,
            &project_id,
            |context| context.observe(&runtime),
        )
    })
}

pub(super) fn compute_accept_preflight_with_runtime(
    executor: &dyn sdable_core::command_execution::CommandExecutor,
    git: &crate::git::GitSession,
    state: &RegistryState,
    runtime: &sdable_core::change_runtime::ChangeRuntime,
) -> Result<sdable_core::acceptance::AcceptPreflight, ErrorInput> {
    with_read_context(
        executor,
        git,
        state,
        &runtime.change.project_id,
        |context| context.qualify(runtime),
    )
}

pub(super) fn with_read_context<T>(
    executor: &dyn sdable_core::command_execution::CommandExecutor,
    git: &crate::git::GitSession,
    state: &RegistryState,
    project_id: &ProjectId,
    read: impl FnOnce(&AcceptReadContext<'_>) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    let registry = state.registry.lock()?;
    let project = registry
        .projects()
        .iter()
        .find(|project| &project.id == project_id)
        .ok_or_else(|| "project is not registered")?;
    let source_path = project.source_path.clone();
    drop(registry);

    let current_basis = |change: &sdable_core::authority::ChangeRecord| {
        super::acceptance_execution::basis_for_change_with_git(state, git, change)
    };
    let configuration = node_runtime_configuration(state)?;
    let openspec = sdable_core::openspec::read_runtime(&state.resource_dir, &configuration);
    read(&AcceptReadContext {
        executor,
        git,
        change: &state.change,
        source_path: &source_path,
        resource_dir: &state.resource_dir,
        node_command: configuration.execution_command().ok().map(PathBuf::from),
        openspec,
        current_basis: &current_basis,
    })
}

pub(super) struct AcceptReadContext<'a> {
    executor: &'a dyn sdable_core::command_execution::CommandExecutor,
    git: &'a crate::git::GitSession,
    change: &'a ChangeController,
    source_path: &'a std::path::Path,
    resource_dir: &'a std::path::Path,
    node_command: Option<std::path::PathBuf>,
    openspec: sdable_core::openspec::OpenSpecRuntimeStatus,
    current_basis: &'a dyn Fn(&sdable_core::authority::ChangeRecord) -> Result<String, ErrorInput>,
}
impl AcceptReadContext<'_> {
    pub(super) fn observe(
        &self,
        runtime: &sdable_core::change_runtime::ChangeRuntime,
    ) -> Result<sdable_core::acceptance::AcceptPreflight, ErrorInput> {
        self.read(runtime, true)
    }

    pub(super) fn qualify(
        &self,
        runtime: &sdable_core::change_runtime::ChangeRuntime,
    ) -> Result<sdable_core::acceptance::AcceptPreflight, ErrorInput> {
        self.read(runtime, false)
    }

    fn read(
        &self,
        runtime: &sdable_core::change_runtime::ChangeRuntime,
        observe_execution: bool,
    ) -> Result<sdable_core::acceptance::AcceptPreflight, ErrorInput> {
        let mut result = compute_with_context(
            self,
            runtime.change.project_id.clone(),
            runtime.change.id.clone(),
            runtime,
            observe_execution,
        )?;
        report::complete(&mut result);
        Ok(result)
    }
}

fn compute_with_context(
    context: &AcceptReadContext<'_>,
    project_id: ProjectId,
    change_id: sdable_core::authority::ChangeId,
    runtime: &sdable_core::change_runtime::ChangeRuntime,
    observe_execution: bool,
) -> Result<sdable_core::acceptance::AcceptPreflight, ErrorInput> {
    let git = context.git;
    let source_path = context.source_path;
    let runtime_healthy = runtime.integrity.is_healthy();
    let writer_holder = super::acceptance_execution::read_authority(
        &context.change,
        &project_id,
        |authority| Ok(authority.current_writer_lease(&project_id)?.map(|lease| lease.holder)),
    )?;
    let change = runtime.change.clone();
    use sdable_core::acceptance::{AcceptPreflightOperation as Operation, acceptance_basis};
    use sdable_core::change_runtime::{CapabilityDecision, ChangeRuntimeBlocker};
    let recovery = runtime
        .accept_progress
        .as_ref()
        .filter(|_| runtime.capabilities.recover_accept == CapabilityDecision::Allowed);
    let operation = if recovery.is_some() {
        Operation::Recover
    } else {
        Operation::Accept
    };
    let frozen = change.frozen_definition.clone();
    let candidate_basis = change.candidate_basis.clone();

    use sdable_core::change_runtime::{ChangeRuntimeState, ReadyRuntimeActivity};
    let terminal = matches!(
        change.stage,
        sdable_core::authority::Stage::Done | sdable_core::authority::Stage::Cancelled
    );
    let executing = (observe_execution && runtime.accept_execution.is_some())
        || matches!(
            runtime.state,
            ChangeRuntimeState::Ready {
                acceptance: ReadyRuntimeActivity::Integrating { .. }
                    | ReadyRuntimeActivity::Finalizing { .. }
            }
        );
    if terminal || executing {
        let mut checks = vec![
            report::observed_runtime(runtime_healthy),
            report::observed_writer(writer_holder.as_deref()),
        ];
        for &(id, _, _) in report::ITEMS {
            if !matches!(id, "runtime" | "writer" | "stage") {
                checks.push(report::skipped(
                    id,
                    "operationNotApplicable",
                    "当前阶段不执行验收资格检查",
                    &["stage"],
                ));
            }
        }
        return Ok(sdable_core::acceptance::AcceptPreflight {
            final_commit_message: None,
            checks,
            project_id,
            change_id,
            revision: change.revision,
            operation,
            acceptance_basis: None,
            eligible: false,
            blockers: vec![if terminal {
                sdable_core::acceptance::AcceptPreflightBlocker::NotReady
            } else {
                sdable_core::acceptance::AcceptPreflightBlocker::AcceptInProgress
            }],
            attempt_id: change.attempt_id,
            candidate_basis,
            destination_ref: frozen
                .as_ref()
                .map(|definition| definition.destination_ref.clone()),
            destination_observation: None,
            worktree_observation: None,
            openspec: context.openspec.clone(),
            openspec_validation: None,
            writer_holder,
            basis_changes: None,
        });
    }

    let openspec = context.openspec.clone();
    let presented_basis = recovery.and_then(|progress| progress.presented_basis.clone());
    let recovery_basis_changed =
        recovery.is_some_and(|progress| progress.revision != change.revision);
    let material_untouched = recovery
        .map(super::acceptance_recovery::material_is_untouched)
        .transpose()?
        .unwrap_or(true);
    let mut capability_blocker = None;
    if let CapabilityDecision::Busy { reason } | CapabilityDecision::Blocked { reason } =
        if recovery.is_some() {
            runtime.capabilities.recover_accept
        } else {
            runtime.capabilities.accept
        }
    {
        use sdable_core::acceptance::AcceptPreflightBlocker as B;
        capability_blocker = Some(match reason {
            ChangeRuntimeBlocker::AcceptInProgress
            | ChangeRuntimeBlocker::AcceptRecoveryRequired => B::AcceptInProgress,
            _ => B::RuntimeInconsistent,
        });
    }
    if let Some((progress, integration)) = recovery.and_then(|progress| {
        presented_basis
            .as_ref()
            .and_then(|basis| basis.integration.as_ref())
            .map(|basis| (progress, basis))
    }) {
        let mut blockers = capability_blocker.into_iter().collect::<Vec<_>>();
        if recovery_basis_changed {
            blockers.push(sdable_core::acceptance::AcceptPreflightBlocker::AcceptanceBasisChanged);
        }
        if writer_holder.is_some() {
            blockers.push(sdable_core::acceptance::AcceptPreflightBlocker::WriterBusy);
        }
        if !runtime_healthy {
            blockers.push(sdable_core::acceptance::AcceptPreflightBlocker::RuntimeInconsistent);
        }
        let mut checks = vec![report::observed_runtime(runtime_healthy)];
        report::skip_completed_material(&mut checks, progress.integration_effects_complete());
        if material_untouched {
            if report::probe(
                &mut checks,
                "review",
                (context.current_basis)(&change).and_then(|basis| {
                    super::acceptance_recovery::verify_current_input(
                        context.change,
                        &change,
                        progress,
                        &basis,
                    )
                }),
            )
            .is_none()
            {
                blockers
                    .push(sdable_core::acceptance::AcceptPreflightBlocker::AcceptanceBasisChanged);
            }
        }
        if report::probe(
            &mut checks,
            "definition",
            super::acceptance_preparation::definition_digest(&change),
        )
        .is_some_and(|digest| integration.definition_digest != digest)
        {
            blockers.push(sdable_core::acceptance::AcceptPreflightBlocker::AcceptanceBasisChanged);
        }
        let ff_complete = progress
            .step(sdable_core::acceptance::AcceptStep::FastForwardDestination)
            .is_some_and(|item| item.state == sdable_core::acceptance::AcceptStepState::Completed);
        let observation = if progress.integration_effects_complete() {
            None
        } else {
            report::probe(
                &mut checks,
                "destination",
                if ff_complete {
                    git.observe(source_path)
                } else {
                    git.observe_settled_checkout(source_path)
                }
                .map_err(ErrorInput::source),
            )
        };
        if let Some(observation) = observation.as_ref() {
            let verification = (|| -> Result<(), ErrorInput> {
                blockers.extend(destination_blockers(
                    &integration.destination_ref,
                    &observation,
                ));
                if ff_complete {
                    let commit = progress
                        .step(sdable_core::acceptance::AcceptStep::FastForwardDestination)
                        .and_then(|item| item.result.as_deref())
                        .ok_or("Settled integration commit is missing")?;
                    let integrated = observation
                        .head
                        .as_deref()
                        .map(|head| git.is_ancestor(source_path, commit, head))
                        .transpose()
                        .map_err(ErrorInput::source)?
                        .unwrap_or(false);
                    if !integrated {
                        blockers.push(
                            sdable_core::acceptance::AcceptPreflightBlocker::AcceptanceBasisChanged,
                        );
                    }
                } else {
                    let legacy_unstarted = progress
                        .presented_basis
                        .as_ref()
                        .is_none_or(|basis| basis.final_commit_message.is_none())
                        && progress
                            .step(sdable_core::acceptance::AcceptStep::CommitWorktree)
                            .is_some_and(|step| {
                                step.state == sdable_core::acceptance::AcceptStepState::Pending
                            });
                    if legacy_unstarted {
                        let safe = super::acceptance_execution::read_authority(
                            &context.change,
                            &project_id,
                            |authority| {
                                authority.with_read_snapshot(|authority| {
                                    super::acceptance_prepared_execution::can_abandon_prepared(
                                        progress,
                                        |id| authority.effect_receipt(id),
                                    )
                                })
                            },
                        )?;
                        if safe && !super::acceptance_prepared_execution::preparation_ref_exists(
                            &observation, integration,
                        )? {
                            let head = observation
                                .head
                                .as_deref()
                                .ok_or("Historical prepared target has no head")?;
                            return super::acceptance_prepared_execution::verify_target_observation(
                                &observation,
                                integration,
                                head,
                            );
                        }
                    }
                    let original = super::acceptance_commit_effect::prepared_original_commit(
                        context.change,
                        progress,
                        integration,
                    )?;
                    let commit = super::acceptance_prepared_execution::prepared_commit(
                        git,
                        source_path,
                        integration,
                    )?;
                    if commit != original {
                        return Err("Preparation ref differs from original accepted commit".into());
                    }
                    if let Some(message) = progress
                        .presented_basis
                        .as_ref()
                        .and_then(|basis| basis.final_commit_message.as_deref())
                    {
                        git.verify_host_commit(
                            source_path,
                            &commit,
                            &integration.final_tree,
                            &integration.destination_parent,
                            message,
                        )
                        .map_err(ErrorInput::source)?;
                    }
                    let potentially_applied = super::acceptance_execution::read_authority(
                        &context.change,
                        &project_id,
                        |authority| {
                            authority.with_read_snapshot(|authority| {
                                super::acceptance_prepared_execution::has_unsettled_integration(
                                    progress,
                                    |id| authority.effect_receipt(id),
                                )
                            })
                        },
                    )?;
                    let descendant = if potentially_applied
                        && observation.head.as_deref() != Some(commit.as_str())
                    {
                        super::acceptance_prepared_execution::target_includes_commit(
                            git,
                            source_path,
                            integration,
                            &observation,
                            &commit,
                        )?
                    } else {
                        false
                    };
                    if observation.head.as_deref() != Some(commit.as_str()) && !descendant {
                        if super::acceptance_prepared_execution::verify_target_observation(
                            &observation,
                            integration,
                            &integration.destination_parent,
                        )
                        .is_err()
                        {
                            let safe_drift = observation.head.as_deref().is_some_and(|head| {
                                head != integration.destination_parent
                                && super::acceptance_prepared_execution::verify_target_observation(
                                    &observation,
                                    integration,
                                    head,
                                )
                                .is_ok()
                            });
                            let unexecuted = super::acceptance_execution::read_authority(
                                &context.change,
                                &project_id,
                                |authority| {
                                    authority.with_read_snapshot(|authority| {
                                        super::acceptance_prepared_execution::can_abandon_prepared(
                                            progress,
                                            |id| authority.effect_receipt(id),
                                        )
                                    })
                                },
                            )?;
                            if !safe_drift || !unexecuted {
                                blockers.push(sdable_core::acceptance::AcceptPreflightBlocker::AcceptanceBasisChanged);
                            }
                        }
                    } else if !descendant
                        && super::acceptance_prepared_execution::verify_target_observation(
                            &observation,
                            integration,
                            &commit,
                        )
                        .is_err()
                    {
                        blockers.push(
                            sdable_core::acceptance::AcceptPreflightBlocker::AcceptanceBasisChanged,
                        );
                    }
                }
                Ok(())
            })();
            report::probe(&mut checks, "destinationBasis", verification);
        }
        let acceptance_basis = report::probe(
            &mut checks,
            "acceptanceBasis",
            acceptance_basis(
                &project_id,
                &change_id,
                change.revision,
                operation,
                presented_basis.as_ref(),
                Some(&progress.command_id),
            ),
        )
        .flatten();
        return Ok(sdable_core::acceptance::AcceptPreflight {
            final_commit_message: presented_basis
                .as_ref()
                .and_then(|basis| basis.final_commit_message.clone()),
            project_id,
            change_id,
            revision: change.revision,
            operation,
            basis_changes: None,
            eligible: blockers.is_empty()
                && !report::has_failures(&checks)
                && acceptance_basis.is_some(),
            checks,
            acceptance_basis,
            blockers,
            attempt_id: change.attempt_id,
            candidate_basis,
            destination_ref: Some(integration.destination_ref.clone()),
            destination_observation: observation,
            worktree_observation: None,
            openspec,
            openspec_validation: None,
            writer_holder,
        });
    }
    if let Some(progress) = recovery.filter(|progress| {
        progress
            .step(sdable_core::acceptance::AcceptStep::FastForwardDestination)
            .is_some_and(|step| step.state == sdable_core::acceptance::AcceptStepState::Completed)
    }) {
        let mut checks = vec![report::observed_runtime(runtime_healthy)];
        report::skip_completed_material(&mut checks, progress.integration_effects_complete());
        let acceptance_basis = report::probe(
            &mut checks,
            "acceptanceBasis",
            acceptance_basis(
                &project_id,
                &change_id,
                change.revision,
                operation,
                presented_basis.as_ref(),
                recovery.map(|progress| progress.command_id.as_str()),
            ),
        )
        .flatten();
        let mut blockers = capability_blocker.into_iter().collect::<Vec<_>>();
        if recovery_basis_changed {
            blockers.push(sdable_core::acceptance::AcceptPreflightBlocker::AcceptanceBasisChanged);
        }
        if writer_holder.is_some() {
            blockers.push(sdable_core::acceptance::AcceptPreflightBlocker::WriterBusy);
        }
        let destination_observation = report::probe(
            &mut checks,
            "destination",
            (|| -> Result<_, ErrorInput> {
                Ok(if progress.integration_effects_complete() {
                    None
                } else {
                    let observation = git.observe(source_path).map_err(ErrorInput::source)?;
                    let destination = frozen
                        .as_ref()
                        .ok_or("Accepted Definition is missing during cleanup recovery")?;
                    blockers.extend(destination_blockers(
                        &destination.destination_ref,
                        &observation,
                    ));
                    let commit = progress
                        .step(sdable_core::acceptance::AcceptStep::FastForwardDestination)
                        .and_then(|step| step.result.as_deref())
                        .ok_or("Settled integration commit is missing")?;
                    let integrated = observation
                        .head
                        .as_deref()
                        .map(|head| git.is_ancestor(source_path, commit, head))
                        .transpose()
                        .map_err(ErrorInput::source)?
                        .unwrap_or(false);
                    if !integrated {
                        blockers.push(
                            sdable_core::acceptance::AcceptPreflightBlocker::AcceptanceBasisChanged,
                        );
                    }
                    Some(observation)
                })
            })(),
        )
        .flatten();
        return Ok(sdable_core::acceptance::AcceptPreflight {
            final_commit_message: presented_basis
                .as_ref()
                .and_then(|basis| basis.final_commit_message.clone()),
            project_id,
            change_id,
            revision: change.revision,
            operation,
            basis_changes: None,
            eligible: blockers.is_empty()
                && !report::has_failures(&checks)
                && acceptance_basis.is_some(),
            checks,
            acceptance_basis,
            blockers,
            attempt_id: change.attempt_id,
            candidate_basis,
            destination_ref: frozen.as_ref().map(|f| f.destination_ref.clone()),
            destination_observation,
            worktree_observation: None,
            openspec,
            openspec_validation: None,
            writer_holder,
        });
    }
    qualification::qualify(
        context,
        project_id,
        change_id,
        runtime,
        writer_holder,
        operation,
        presented_basis,
        material_untouched,
        recovery_basis_changed,
        capability_blocker,
    )
}

fn destination_basis_changes(
    git: &crate::git::GitSession,
    source: &std::path::Path,
    frozen: &sdable_core::authority::FrozenDefinition,
    observation: &crate::git::GitObservation,
    candidate: Option<&str>,
) -> Result<Option<sdable_core::acceptance::AcceptBasisChanges>, ErrorInput> {
    let head = git
        .resolve_ref_or_unborn(source, &frozen.destination_ref)
        .map_err(ErrorInput::source)?;
    if git
        .candidate_contains_destination(source, &head, candidate)
        .map_err(ErrorInput::source)?
    {
        return Ok(None);
    }
    let Some(candidate) = candidate else {
        return Ok(None);
    };
    let paths = git
        .current_spec_paths(source, candidate, &head)
        .map_err(ErrorInput::source)?;
    let _ = observation;
    Ok(Some(sdable_core::acceptance::AcceptBasisChanges {
        current_spec_paths: paths,
    }))
}

fn destination_blockers(
    destination_ref: &str,
    destination_observation: &crate::git::GitObservation,
) -> Vec<sdable_core::acceptance::AcceptPreflightBlocker> {
    use sdable_core::acceptance::AcceptPreflightBlocker as Blocker;
    let mut blockers = Vec::new();
    if !destination_observation.conflicts.is_empty() {
        blockers.push(Blocker::DestinationConflict);
    }
    if destination_observation
        .branch
        .as_deref()
        .filter(|branch| {
            destination_ref == "HEAD"
                || destination_ref == *branch
                || destination_ref == format!("refs/heads/{branch}")
        })
        .is_none()
    {
        blockers.push(Blocker::DestinationNotCheckedOut);
    }
    if destination_observation.dirty() {
        blockers.push(Blocker::DestinationDirty);
    }
    blockers
}

#[cfg(test)]
pub(crate) mod tests;

#[tauri::command(root = "crate")]
pub async fn preflight_accept(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
) -> Result<sdable_core::acceptance::AcceptPreflight, crate::response::CommandError> {
    crate::command_error_scope!("preflight_accept", async {
        let app = state.app_handle.clone();
        crate::control_plane::blocking::run("Accept qualification", move || {
            let state = app.state::<RegistryState>();
            compute_accept_preflight(
                &state,
                ProjectId::from(project_id),
                sdable_core::authority::ChangeId::from(change_id),
            )
        })
        .await
    })
}
