use super::report::*;
use super::*;
use sdable_core::acceptance::{
    AcceptPreflight, AcceptPreflightBlocker as B, AcceptPreflightOperation as Operation,
    AcceptPresentedBasis,
};
use sdable_core::checks::{CheckConclusion as C, CheckDetail};

#[allow(clippy::too_many_arguments)]
pub(super) fn qualify(
    context: &AcceptReadContext<'_>,
    project_id: ProjectId,
    change_id: sdable_core::authority::ChangeId,
    runtime: &sdable_core::change_runtime::ChangeRuntime,
    writer_holder: Option<String>,
    operation: Operation,
    mut presented: Option<AcceptPresentedBasis>,
    material_untouched: bool,
    recovery_basis_changed: bool,
    capability_blocker: Option<B>,
) -> Result<AcceptPreflight, ErrorInput> {
    let git = context.git;
    let change = &runtime.change;
    let frozen = change.frozen_definition.as_ref();
    let attempt = runtime.attempt.as_ref();
    let basis_facts = (matches!(operation, Operation::Accept | Operation::Recover))
        .then(|| {
            super::super::acceptance_execution::read_authority(
                context.change,
                &project_id,
                |repository| {
                    repository.with_read_snapshot(|repo| {
                        Ok((
                            repo.authority_for_change(&project_id, &change_id)?,
                            repo.actions_for_change(&project_id, &change_id)?,
                            repo.evidence_for_change(&project_id, &change_id)?,
                            repo.candidates_for_change(&project_id, &change_id)?,
                        ))
                    })
                },
            )
        })
        .transpose()?;
    let mut checks = Vec::new();
    if change.definition_documents.is_none() {
        checks.push(settled(
            "openSpecRuntime",
            C::NotApplicable {
                reason: reason(
                    "openSpecNotRequired",
                    "当前 Definition 不需要 OpenSpec 工具资格",
                ),
            },
        ));
        checks.push(skipped(
            "openSpecValidation",
            "openSpecNotRequired",
            "当前 Definition 不需要 OpenSpec 内容检查",
            &["definition"],
        ));
    }
    if operation == Operation::Recover {
        checks.push(skipped(
            "candidate",
            "receiptBasisRetained",
            "恢复沿用回执已确认的 Candidate",
            &[],
        ));
    }
    let mut blockers = capability_blocker.into_iter().collect::<Vec<_>>();
    if !runtime.integrity.is_healthy() {
        blockers.push(B::RuntimeInconsistent);
    }
    if change.stage != sdable_core::authority::Stage::Ready {
        blockers.push(B::NotReady);
    }
    if recovery_basis_changed {
        blockers.push(B::AcceptanceBasisChanged);
    }
    if frozen.is_none() {
        blockers.push(B::NoFrozenDefinition);
    }
    if attempt.is_none() {
        blockers.push(B::NoAttempt);
    }
    if change.candidate_basis.is_none() {
        blockers.push(B::CandidateBasisMissing);
    }
    if writer_holder.is_some() {
        blockers.push(B::WriterBusy);
    }
    if operation == Operation::Accept
        && change.definition_documents.is_some()
        && !context.openspec.cli_available
    {
        blockers.push(B::OpenSpecUnavailable);
    }
    if let Some(attempt) = attempt {
        if attempt.project_id != project_id
            || attempt.change_id != change_id
            || attempt.state != sdable_core::authority::AttemptState::Bound
        {
            blockers.push(B::AttemptNotBound);
        }
    }
    if operation == Operation::Accept
        && let Some((_, _, _, candidates)) = &basis_facts
    {
        if let (Some(basis), Some(attempt)) = (change.candidate_basis.as_deref(), attempt) {
            if !candidates.has_sealed_accept_basis(&project_id, &change_id, &attempt.id, basis) {
                blockers.push(B::CandidateNotSealed);
            }
        }
    }
    let workspace = if attempt.is_some_and(|a| {
        a.workspace_id.is_some() && a.workspace_id.as_ref() == change.workspace.id.as_ref()
    }) {
        match verified_change_workspace(git, context.source_path, change) {
            Ok(workspace) => Some(workspace),
            Err(error) => {
                if let Some(crate::git::GitMaterialError::SourceMissing(path)) = error
                    .find_source::<crate::git::GitMaterialError>()
                    .map(crate::git::GitMaterialError::root_failure)
                {
                    blockers.push(B::WorktreeMissing);
                    let mut detail = reason("worktreeMissing", "执行工作区已不存在");
                    detail.details.push(CheckDetail::Paths {
                        label: "workspace".into(),
                        paths: vec![path.to_string_lossy().into_owned()],
                    });
                    checks.push(settled("worktree", C::Blocked { reason: detail }));
                } else {
                    checks.push(failed("worktree", error));
                }
                None
            }
        }
    } else {
        blockers.push(B::WorktreeMissing);
        None
    };
    let source = context.source_path;
    let path = workspace.as_ref().map(|w| w.path.as_path());
    let validate = operation == Operation::Accept
        && change.definition_documents.is_some()
        && context.openspec.cli_available;
    let validation_args = if validate {
        path.zip(change.open_spec_change_name.as_deref())
    } else {
        None
    };
    let resource = context.resource_dir;
    let executor = context.executor;
    let node = context.node_command.as_deref();
    #[expect(
        clippy::disallowed_methods,
        reason = "This finite synchronous preflight owns and joins all three observers, and converts every panic or result into its corresponding check."
    )]
    let (destination, worktree, validation) = std::thread::scope(|scope| {
        let destination = scope.spawn(|| {
            git.observe_settled_checkout(source)
                .map_err(ErrorInput::source)
        });
        let worktree = path.map(|path| {
            scope.spawn(move || {
                git.observe_managed_worktree(path)
                    .map_err(ErrorInput::source)
            })
        });
        let validation = validation_args.map(|(path, name)| {
            scope.spawn(move || {
                sdable_core::openspec::validate_openspec_change(
                    executor, path, resource, node, name,
                )
                .map_err(ErrorInput::source)
            })
        });
        (join(destination), worktree.map(join), validation.map(join))
    });
    let destination = probe(&mut checks, "destination", destination);
    let worktree = worktree.and_then(|result| probe(&mut checks, "worktree", result));
    let validation = validation.and_then(|result| probe(&mut checks, "openSpecValidation", result));
    if workspace.is_none() && !checks.iter().any(|c| c.id == "worktree") {
        blockers.push(B::WorktreeMissing);
    }
    if worktree
        .as_ref()
        .is_some_and(|w| !w.git.conflicts.is_empty())
    {
        blockers.push(B::WorktreeConflict);
    }
    if let Some(observation) = &destination {
        if let Some(frozen) = frozen {
            blockers.extend(destination_blockers(&frozen.destination_ref, observation));
        } else {
            checks.push(skipped(
                "destination",
                "prerequisiteUnavailable",
                "缺少冻结目标，未判断目标资格",
                &["definition"],
            ));
        }
    }
    if validation.as_ref().is_some_and(|v| !v.valid) {
        blockers.push(B::OpenSpecInvalid);
    }
    if validate && path.is_some() && change.open_spec_change_name.is_none() {
        blockers.push(B::OpenSpecInvalid);
    }
    if !checks.iter().any(|c| c.id == "openSpecValidation")
        && validation.is_none()
        && !blockers.contains(&B::OpenSpecInvalid)
    {
        checks.push(skipped(
            "openSpecValidation",
            if operation == Operation::Recover {
                "receiptBasisRetained"
            } else {
                "prerequisiteUnavailable"
            },
            "OpenSpec 内容检查所需前置未满足",
            &["worktree", "openSpecRuntime", "definition"],
        ));
    }
    if operation == Operation::Recover && material_untouched {
        let verification = (context.current_basis)(change).and_then(|basis| {
            let progress = runtime
                .accept_progress
                .as_ref()
                .ok_or("Accept recovery plan is missing")?;
            super::super::acceptance_recovery::verify_current_input(
                context.change,
                change,
                progress,
                &basis,
            )
        });
        match verification {
            Ok(()) => checks.push(settled("review", C::Passed)),
            Err(error) => {
                blockers.push(B::AcceptanceBasisChanged);
                checks.push(failed("review", error));
            }
        }
    } else if operation == Operation::Accept {
        if let (Some(_), Some(_), Some(_)) = (
            change.candidate_basis.as_deref(),
            attempt,
            worktree.as_ref(),
        ) {
            let input = probe(
                &mut checks,
                "review",
                (context.current_basis)(change).and_then(|basis| {
                    super::super::acceptance_execution::review_input(
                        context.change,
                        &project_id,
                        &change_id,
                        &basis,
                    )
                }),
            );
            if let (Some(input), Some((authority, actions, evidence, candidates))) =
                (input, &basis_facts)
            {
                let selected = sdable_core::rework_context::successful_ready_candidate(
                    actions, candidates, change, authority,
                )
                .map_err(ErrorInput::source)
                .and_then(|source| match source {
                    Some((_, candidate)) => Ok(
                        match AcceptPresentedBasis::inspect_current(
                            &candidate, evidence, actions, &input,
                        ) {
                            Ok(basis) => {
                                sdable_core::candidate::AcceptBasisApplicability::Applicable(
                                    candidate, basis,
                                )
                            }
                            Err(reason) => {
                                sdable_core::candidate::AcceptBasisApplicability::NotApplicable(
                                    reason,
                                )
                            }
                        },
                    ),
                    None => Ok(sdable_core::candidate::AcceptBasisApplicability::Missing),
                });
                match selected {
                    Ok(sdable_core::candidate::AcceptBasisApplicability::Applicable(
                        _,
                        current,
                    )) => {
                        if operation == Operation::Recover
                            && presented.as_ref().is_some_and(|p| p != &current)
                        {
                            blockers.push(B::ReviewNotApplicable);
                            checks.push(settled(
                                "review",
                                C::Blocked {
                                    reason: reason(
                                        "recoveryReviewChanged",
                                        "当前 Review 与恢复回执的依据不同",
                                    ),
                                },
                            ));
                        } else if operation == Operation::Accept
                            && current.final_commit_message.is_none()
                        {
                            blockers.push(B::ReviewNotApplicable);
                            checks.push(settled("review", C::Blocked {
                                reason: reason("commitMessageMissing", "该历史 Ready 缺少已复核的完整提交说明；请通过返工重新请求 Ready"),
                            }));
                        } else {
                            if operation == Operation::Accept {
                                presented = Some(current);
                            }
                            checks.push(settled("review", C::Passed));
                        }
                    }
                    Ok(sdable_core::candidate::AcceptBasisApplicability::Missing) => {
                        blockers.push(B::CandidateNotSealed);
                        checks.push(skipped(
                            "review",
                            "prerequisiteUnavailable",
                            "当前材料没有已封存 Candidate",
                            &["candidate"],
                        ));
                    }
                    Ok(sdable_core::candidate::AcceptBasisApplicability::NotApplicable(reason)) => {
                        blockers.push(B::ReviewNotApplicable);
                        let mut reason = reason.0;
                        if reason.details.iter().any(|detail| {
                            matches!(
                                detail,
                                CheckDetail::Comparison { label, expected, actual }
                                    if label == "materialBasis" && expected != actual
                            )
                        }) {
                            reason.code = "gitMaterialChanged".into();
                        }
                        checks.push(settled("review", C::Blocked { reason }));
                    }
                    Err(error) => checks.push(failed("review", error.into())),
                }
            }
        } else {
            checks.push(skipped(
                "review",
                "prerequisiteUnavailable",
                "缺少当前材料、Attempt 或工作区",
                &["candidate", "attempt", "worktree"],
            ));
        }
    } else {
        checks.push(skipped(
            "review",
            "receiptBasisRetained",
            "恢复使用回执中已确认的材料依据",
            &[],
        ));
    }
    let basis_changes = if let (Some(frozen), Some(observation), Some(candidate_head)) = (
        frozen,
        destination.as_ref(),
        worktree.as_ref().and_then(|w| w.git.head.as_deref()),
    ) {
        probe(
            &mut checks,
            "destinationBasis",
            destination_basis_changes(git, source, frozen, observation, Some(candidate_head)),
        )
        .flatten()
    } else {
        checks.push(skipped(
            "destinationBasis",
            "prerequisiteUnavailable",
            "缺少冻结目标或目标观察",
            &["definition", "destination", "worktree"],
        ));
        None
    };
    if let Some(changes) = &basis_changes {
        let mut detail = reason(
            "destinationAdvanced",
            "目标基础已变化，需要 Human 显式准备并确认",
        );
        detail.details.push(CheckDetail::Paths {
            label: "currentSpecPaths".into(),
            paths: changes
                .current_spec_paths
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect(),
        });
        checks.push(settled(
            "destinationBasis",
            C::NotApplicable { reason: detail },
        ));
    }
    let acceptance_basis = probe(
        &mut checks,
        "acceptanceBasis",
        sdable_core::acceptance::acceptance_basis(
            &project_id,
            &change_id,
            change.revision,
            operation,
            presented.as_ref(),
            runtime
                .accept_progress
                .as_ref()
                .filter(|_| operation == Operation::Recover)
                .map(|p| p.command_id.as_str()),
        ),
    )
    .flatten();
    let failed = super::report::has_failures(&checks);
    blockers.sort_by_key(|b| format!("{b:?}"));
    blockers.dedup();
    let final_commit_message = presented
        .as_ref()
        .and_then(|basis| basis.final_commit_message.clone());
    let mut result = AcceptPreflight {
        final_commit_message,
        project_id,
        change_id,
        revision: change.revision,
        operation,
        eligible: blockers.is_empty() && !failed && acceptance_basis.is_some(),
        acceptance_basis,
        blockers,
        checks,
        attempt_id: change.attempt_id.clone(),
        candidate_basis: change.candidate_basis.clone(),
        destination_ref: frozen.map(|f| f.destination_ref.clone()),
        destination_observation: destination,
        worktree_observation: worktree,
        openspec: context.openspec.clone(),
        openspec_validation: validation,
        writer_holder,
        basis_changes,
    };
    complete(&mut result);
    Ok(result)
}

fn join<T>(
    worker: std::thread::ScopedJoinHandle<'_, Result<T, ErrorInput>>,
) -> Result<T, ErrorInput> {
    worker.join().map_err(|_| {
        ErrorInput::from(
            sdable_core::error::ErrorScope::named("hostBlockingTaskFailed")
                .message("Accept observation worker panicked"),
        )
    })?
}
