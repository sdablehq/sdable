use super::*;

pub(in crate::commands) enum ReadyPreparation {
    Continue(serde_json::Value),
    Review {
        execution: sdable_core::action::ActionExecution,
        change: ChangeRecord,
        attempt: sdable_core::authority::AttemptId,
        material_basis: String,
        material_fingerprint: String,
        destination_head: String,
        workspace: std::path::PathBuf,
        git: sdable_core::evidence::review::ReviewGitObservation,
        handoff: crate::git::GitHandoffBasis,
    },
}

pub(in crate::commands) async fn request_implement_change_ready(
    app: &tauri::AppHandle,
    request: &sdable_core::action::ready_request::ReadyRequest,
    output_locale: sdable_core::session_context::OutputLocale,
    prepared: ReadyPreparation,
    allow_dispatch: bool,
) -> Result<serde_json::Value, ErrorInput> {
    let ReadyPreparation::Review {
        execution,
        change,
        attempt,
        material_basis,
        material_fingerprint,
        destination_head,
        workspace,
        git,
        handoff,
    } = prepared
    else {
        let ReadyPreparation::Continue(result) = prepared else {
            unreachable!()
        };
        return Ok(result);
    };
    let review_result = crate::commands::evidence_review::review_before_ready(
        app,
        &execution,
        request,
        &change,
        &attempt,
        &material_basis,
        git,
        output_locale,
        allow_dispatch,
    )
    .await;
    let review = match review_result {
        Ok(crate::commands::evidence_review::ReviewGate::Review(review)) => review,
        Ok(crate::commands::evidence_review::ReviewGate::Paused) => {
            return Ok(serde_json::json!({
                "status": "continue",
                "reason": "paused",
                "instruction": "WorkRound auto-advance is paused; play to continue.",
            }));
        }
        Ok(crate::commands::evidence_review::ReviewGate::Waiting) => {
            return Ok(serde_json::json!({
                "status": "continue",
                "reason": "executorWaiting",
                "instruction": "The reviewer instance is recovering; the review continues when it is ready.",
            }));
        }
        Ok(crate::commands::evidence_review::ReviewGate::Unavailable) => {
            return Err(agents::tool_rejection(
                "The saved Review no longer matches the material of the original Ready request",
            ));
        }
        Err(error) => return crate::commands::ready_synchronization::material_change_or_fault(error),
    };
    if !review.codebase.approved {
        return Ok(serde_json::json!({
            "status": "continue", "reason": "codebaseReview", "review": review.review,
            "instruction": review.codebase.reason,
        }));
    }
    let app = app.clone();
    let request = request.clone();
    control_plane::blocking::run("Ready formation", move || {
        let project_id = execution.project_id.as_str().to_string();
        let change_id = change.id.as_str().to_string();
        let attempt_id = attempt.as_str().to_string();
        let execution_id = execution.id.as_str();
        let state = app.state::<RegistryState>();
        let source_path = registered_project_source(&state, &execution.project_id)?;
        let node = selected_node_command(&state)?;
        let trial_id = format!(
            "ready-trial-{}-{}",
            std::process::id(),
            state
                .action_sequence
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        let temporary_index = state.management_root.join(format!("{trial_id}.index"));
        let executor = control_plane::process::command_executor();
        let trial = state.git.execute_sync(|git| {
            let scoped = git
                .with_business_scope(change.project_id.clone(), Some(change.id.clone()))
                .with_receipt_owner(crate::git::ReceiptOwner {
                    project_id: change.project_id.clone(),
                    command_id: format!("{execution_id}:trial:{}", request.request_id),
                });
            crate::commands::trial_archive::trial_ready(&crate::commands::trial_archive::ReadyTrial {
                git: &scoped,
                executor: executor.as_ref(),
                source: &source_path,
                workspace: &workspace,
                change: &change,
                resource_dir: &state.resource_dir,
                node: node.as_deref(),
                destination_head: &destination_head,
                expected_fingerprint: &material_fingerprint,
                temporary_index: &temporary_index,
                id: &trial_id,
            })
        });
        if let Err(error) = trial {
            return crate::commands::ready_synchronization::material_change_or_fault(error);
        }
        let candidate = match seal_candidate_result(
            app.state(),
            project_id.clone(),
            change_id.clone(),
            attempt_id.clone(),
            material_basis.clone(),
            review.review.review_session_id.clone(),
            &request,
            format!("{execution_id}:seal:{}", request.request_id),
            &handoff,
        ) {
            Ok(candidate) => candidate,
            Err(error) if matches!(
                error.find_source::<sdable_core::candidate::CandidateError>(),
                Some(sdable_core::candidate::CandidateError::CandidateGateIncomplete)
            ) => {
                return Ok(serde_json::json!({
                    "status": "continue", "kind": "mechanicalGap", "reason": "candidateGateIncomplete",
                    "message": "Candidate gate has not succeeded on the exact material and configuration basis",
                    "reverify": "Run the configured Candidate verification on the current material before requesting Ready",
                }));
            }
            Err(error) => return crate::commands::ready_synchronization::material_change_or_fault(error),
        };
        form_ready_result(
            app.state(),
            project_id,
            change_id,
            attempt_id,
            material_basis,
            change.revision,
            candidate.id,
            request.request_id.clone(),
            format!("{execution_id}:ready:{}", request.request_id),
        ).or_else(crate::commands::ready_synchronization::material_change_or_fault)
    })
    .await
}

pub(in crate::commands) fn preflight_ready_request(
    app: &tauri::AppHandle,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    request: &sdable_core::action::ready_request::ReadyRequest,
) -> Result<Option<serde_json::Value>, ErrorInput> {
    match prepare(app, project, change, request, true)? {
        ReadyPreparation::Continue(result) => Ok(Some(result)),
        ReadyPreparation::Review { .. } => Ok(None),
    }
}

pub(in crate::commands) fn prepare_ready_request(
    app: &tauri::AppHandle,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    request: &sdable_core::action::ready_request::ReadyRequest,
    _output_locale: sdable_core::session_context::OutputLocale,
) -> Result<ReadyPreparation, ErrorInput> {
    prepare(app, project, change, request, false)
}

fn prepare(
    app: &tauri::AppHandle,
    project: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    request: &sdable_core::action::ready_request::ReadyRequest,
    preflight: bool,
) -> Result<ReadyPreparation, ErrorInput> {
    let state = app.state::<RegistryState>();
    let (execution, change, attempt, capability) =
        state.change.authority.read_owned(project, |repository| {
            repository.ready_preparation_context(project, change_id, request, preflight)
        })?;
    let project_key = project.clone();
    if change
        .definition_revision
        .as_ref()
        .is_some_and(|pending| pending.approved)
    {
        return Err(agents::tool_rejection(
            "Resolve the pending Definition revision before requesting Ready",
        ));
    }
    if !preflight && state.change.authority.read_owned(project, |repository| {
        Ok(!repository.definition_workspace_revisions(project, change_id)?.is_empty())
    })? {
        return Ok(ReadyPreparation::Continue(serde_json::json!({
            "status": "continue", "reason": "definitionRevised",
            "instruction": "A new Definition was confirmed. Read the current plan and verify the revised material before requesting Ready again.",
        })));
    }
    require_change_capability("Request Ready", capability)?;
    let workspace = verified_attempt_workspace(&state, &execution.project_id, &attempt)?;
    let frozen = change
        .frozen_definition
        .as_ref()
        .ok_or_else(|| "ImplementChange Change has no frozen Definition")?;
    let source_path = registered_project_source(&state, &execution.project_id)?;
    let observed = state.git.execute_sync(|git| {
        let destination_head = git
            .resolve_ref_or_unborn(&source_path, &frozen.destination_ref)
            .map_err(ErrorInput::source)?;
        match git.read_material(&workspace.path) {
            Ok(material) => Ok(Ok((destination_head, material))),
            Err(error) => Ok(Err(
                crate::commands::ready_synchronization::observation_failure_outcome(
                    error,
                    &workspace.path,
                )?,
            )),
        }
    })?;
    let (destination_head, material) = match observed {
        Ok(observed) => observed,
        Err(result) => return Ok(ReadyPreparation::Continue(result)),
    };
    if material.operation != crate::git::GitWorktreeOperation::None {
        return Ok(ReadyPreparation::Continue(serde_json::json!({
            "status":"continue", "reason":"workspaceOperationInProgress",
            "gitOperation":material.operation, "conflictingPaths":material.conflicts,
            "instruction":"Inspect the original Git operation. Resolve authorized files and use native Git continue. Use abort or quit only as an explicit choice for that operation. Rerun affected validation before requesting Ready.",
        })));
    }
    if !state.git.execute_sync(|git| {
        git.candidate_contains_destination(
            &workspace.path,
            &destination_head,
            material.head.as_deref(),
        )
        .map_err(ErrorInput::source)
    })? {
        if !preflight {
            return Ok(ReadyPreparation::Continue(serde_json::json!({
                "status": "continue", "reason": "destinationAdvanced",
                "instruction": "The destination advanced after Ready was admitted. The next worker must synchronize and re-verify the material."
            })));
        }
        return Ok(ReadyPreparation::Continue(
            crate::commands::ready_synchronization::synchronize(
                app,
                request,
                &project_key,
                &workspace,
                &destination_head,
            )?,
        ));
    }
    let material_basis = attempt_verification_basis(
        &state,
        &project_key,
        &attempt.id,
        material.material_fingerprint.clone(),
    )?;
    let material_fingerprint = material.material_fingerprint;
    let trial_destination_head = destination_head.clone();
    let workspace_path = workspace.path.clone();
    let git = sdable_core::evidence::review::ReviewGitObservation {
        head: material.head,
        target_head: (destination_head != crate::git::UNBORN_HEAD).then(|| destination_head.clone()),
    };
    let handoff = crate::git::GitHandoffBasis {
        project_id: project_key,
        change_id: Some(change.id.clone()),
        command_id: format!("{}:seal:{}", execution.id.as_str(), request.request_id),
        workspace: workspace.path.clone(),
        session_id: request.requester_session_id.clone(),
        turn_id: request.requester_turn_id.clone(),
        attempt_id: Some(attempt.id.clone()),
        expected_head: Some(destination_head),
        revision: Some(change.revision),
        definition_revision: change
            .frozen_definition
            .as_ref()
            .map(|definition| definition.revision),
        definition_fingerprint: change
            .frozen_definition
            .as_ref()
            .map(|definition| definition.semantic_fingerprint.clone()),
    };
    Ok(ReadyPreparation::Review {
        execution,
        change,
        attempt: attempt.id,
        material_basis,
        material_fingerprint,
        destination_head: trial_destination_head,
        workspace: workspace_path,
        git,
        handoff,
    })
}
