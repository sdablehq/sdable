mod abandoned;
mod empty_runtime;
mod settle;

#[cfg(feature = "definition-command-test-support")]
pub(in crate::commands) use settle::settle_for_probe;
pub(in crate::commands) use settle::{observe_original_startup, settle_admitted};

use super::*;
use sdable_core::action::{ActionKey, ActionStatus, ActionStepStatus};
use tauri::Manager;

pub(in crate::commands) type RecoveryAgentAdmission = for<'a> fn(
    &'a tauri::AppHandle,
    &'a mut sdable_core::change_context::ChangeContext<sdable_core::change_context::RunAction>,
    &'a ChangeRecord,
    sdable_core::session_context::OutputLocale,
    &'a str,
    &'a Arc<super::super::command_support::ProjectExecutionStartGuard>,
) -> std::pin::Pin<
    Box<
        dyn std::future::Future<
                Output = Result<
                    control_plane::managed_execution::StepResult<sdable_core::session::SessionId>,
                    ErrorInput,
                >,
            > + Send
            + 'a,
    >,
>;

#[expect(
    clippy::disallowed_methods,
    reason = "The original startup step awaits each blocking worker with its retained guards and classifies the join result in the startup error scope."
)]
async fn recover_active(
    app: &tauri::AppHandle,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    mut original: sdable_core::action::ActionExecution,
    execution: &mut control_plane::managed_execution::ManagedExecution<'_>,
    guard: Arc<super::super::command_support::ProjectExecutionStartGuard>,
    admit: RecoveryAgentAdmission,
) -> Result<CompletedStartup, StartupFailure> {
    let state = app.state::<RegistryState>();
    let command = original
        .source_command_id
        .as_deref()
        .ok_or("Original startup command is missing")?
        .to_owned();
    sdable_core::action::startup::validate_execution(&original.steps)
        .map_err(StartupFailure::message)?;
    let request = original
        .result_summary
        .as_ref()
        .and_then(|summary| summary.get("startupRequest"))
        .cloned()
        .ok_or("Original startup request is missing")?;
    let runtime = {
        let app = app.clone();
        let project = project.clone();
        let change = change.clone();
        control_plane::blocking::run("Startup recovery Change observation", move || {
            load_change_runtime(&app.state::<RegistryState>(), &project, &change)
        })
        .await?
    };
    if runtime.change.stage != sdable_core::authority::Stage::Running
        || !runtime.integrity.is_healthy()
        || runtime.change.frozen_definition.is_none()
    {
        return Err(StartupFailure::message(
            "Original Change basis is no longer applicable",
        ));
    }
    let approved_revision = request
        .get("expectedRevision")
        .and_then(serde_json::Value::as_u64)
        .ok_or("Original approved revision is missing")?;
    let frozen_revision = runtime
        .change
        .frozen_definition
        .as_ref()
        .map(|definition| definition.revision);
    let valid_basis = match original.kind {
        ActionKey::ApproveAndRun => {
            let app = app.clone();
            let project = project.clone();
            let change = change.clone();
            let command = command.clone();
            let receipt =
                control_plane::blocking::run("Startup recovery approval receipt", move || {
                    app.state::<RegistryState>().change.authority.read_owned(
                        &project,
                        |authority| {
                            authority
                                .definition_revision_result(
                                    &project,
                                    &change,
                                    &format!("{command}:start").into(),
                                )
                                .map_err(ErrorInput::from)
                        },
                    )
                })
                .await?;
            receipt.is_some_and(|record| record == runtime.change)
                && (frozen_revision == Some(approved_revision)
                    || approved_revision.checked_add(1) == frozen_revision)
                && frozen_revision == Some(runtime.change.revision)
                && request
                    .get("expectedCommit")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|value| !value.is_empty())
        }
        ActionKey::ResumeChange => {
            let app = app.clone();
            let project = project.clone();
            let change = change.clone();
            let command = command.clone();
            let receipt =
                control_plane::blocking::run("Startup recovery resume receipt", move || {
                    app.state::<RegistryState>().change.authority.read_owned(
                        &project,
                        |authority| {
                            authority
                                .definition_revision_result(
                                    &project,
                                    &change,
                                    &format!("{command}:resume").into(),
                                )
                                .map_err(ErrorInput::from)
                        },
                    )
                })
                .await?;
            receipt.is_some_and(|record| {
                (record.revision == approved_revision
                    || approved_revision.checked_add(1) == Some(record.revision))
                    && record == runtime.change
            })
        }
        _ => false,
    };
    if !valid_basis {
        return Err(StartupFailure::message(
            "Original approved Definition basis cannot be confirmed",
        ));
    }
    let attempt = runtime
        .change
        .attempt_id
        .as_ref()
        .ok_or("Original Attempt is missing")?;
    if original.kind == ActionKey::ApproveAndRun && attempt.as_str() != format!("attempt:{command}")
    {
        return Err(StartupFailure::message(
            "Current Attempt differs from the original startup",
        ));
    }
    let workspace_id = runtime
        .change
        .workspace
        .id
        .as_ref()
        .ok_or("Original Workspace identity is missing")?;
    let work_app = app.clone();
    let work_project = project.clone();
    let work_workspace_id = workspace_id.clone();
    let work_guard = guard.clone();
    let workspace = control_plane::blocking::run("Observe original startup Workspace", move || {
        let _guard = work_guard;
        let state = work_app.state::<RegistryState>();
        let source =
            super::super::workspace_resolution::registered_project_source(&state, &work_project)?;
        state.git.execute_sync(|git| {
            git.verify_workspace(&source, work_workspace_id.as_str())
                .map_err(ErrorInput::source)
        })
    })
    .await?;
    if !matches_original_workspace_basis(
        &runtime.change,
        runtime.attempt.as_ref(),
        &workspace,
        if original.kind == ActionKey::ApproveAndRun {
            request
                .get("expectedCommit")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
        } else {
            None
        },
    ) {
        return Err(StartupFailure::message(
            "Original Workspace, Attempt and frozen execution basis do not match",
        ));
    }
    let turn = {
        let app = app.clone();
        let project = project.clone();
        let command = command.clone();
        control_plane::blocking::run("Startup recovery Turn observation", move || {
            let state = app.state::<RegistryState>();
            state
                .sessions
                .read_turn_in_project(&project, &super::target::turn_id(&command))
        })
        .await?
    };
    let preflight = original
        .steps
        .iter()
        .find(|step| step.key == "preflight")
        .ok_or("Original preflight step is missing")?;
    if preflight.status != ActionStepStatus::Completed {
        original = execution
            .observe_startup_step_off_worker(&runtime.change, "preflight")
            .await?;
    }
    let lifecycle_app = app.clone();
    let lifecycle_attempt = attempt.clone();
    let lifecycle = Arc::new(
        control_plane::blocking::run("Startup recovery lifecycle admission", move || {
            lifecycle_app
                .state::<RegistryState>()
                .runtime
                .begin_lifecycle(&lifecycle_attempt)
        })
        .await?,
    );
    let runtime_app = app.clone();
    let runtime_project = project.clone();
    let mut store =
        control_plane::blocking::run("Startup recovery runtime observation", move || {
            runtime_app
                .state::<RegistryState>()
                .runtime
                .snapshot(&runtime_project)
        })
        .await?;
    let managed_tools = original
        .steps
        .iter()
        .find(|step| step.key == "managedTools")
        .ok_or("Original managedTools step is missing")?;
    if managed_tools.status == ActionStepStatus::Pending
        && managed_tools.started_at_ms.is_none()
        && managed_tools.finished_at_ms.is_none()
    {
        if turn.is_some() {
            return Err(StartupFailure::message(
                "Original Agent Turn is admitted; managedTools cannot be replayed",
            ));
        }
        let resources = state.resource_dir.clone();
        let workspace_path = workspace.path.clone();
        let work_guard = guard.clone();
        let work_lifecycle = lifecycle.clone();
        execution
            .step_async("managedTools", async move {
                tauri::async_runtime::spawn_blocking(move || {
                    let _guard = work_guard;
                    let _lifecycle = work_lifecycle;
                    crate::managed_tools::prepare(&resources, &workspace_path)
                })
                .await
                .map_err(|error| {
                    sdable_core::error::ErrorScope::named("changeStartupFailed").capture(
                        crate::response::unwind::tauri_join_failure("recover_startup", error),
                    )
                })?
                .map_err(|error| {
                    sdable_core::error::ErrorScope::named("changeStartupFailed").capture(error)
                })
            })
            .await
            .map_err(StartupFailure)?;
        original = execution.startup_snapshot_off_worker().await?;
    } else if !matches!(
        managed_tools.status,
        ActionStepStatus::Completed | ActionStepStatus::Skipped
    ) {
        return Err(StartupFailure::message(
            "Original managedTools effect is unknown",
        ));
    }
    if original
        .steps
        .iter()
        .any(|step| step.key == "managedTools" && step.status == ActionStepStatus::Completed)
        && !crate::managed_tools::openspec_cli(&workspace.path).is_file()
    {
        return Err(StartupFailure::message(
            "Completed managedTools has no observable OpenSpec executable",
        ));
    }
    let preparation = store
        .workspace_preparation(attempt)
        .ok_or("Original Workspace preparation command is not recorded; retain the plan and choose rework or prepare the run again")?;
    let preparation_basis = sdable_core::runtime::WorkspacePreparationBasis {
        workspace_id: workspace_id.clone(),
        revision: runtime.change.workspace.revision,
    };
    if preparation.project_id != *project
        || preparation.attempt_id != *attempt
        || preparation.workspace != workspace.path
        || preparation.workspace_basis.as_ref() != Some(&preparation_basis)
        || !matches!(
            preparation.status,
            sdable_core::runtime::WorkspacePreparationStatus::Succeeded
                | sdable_core::runtime::WorkspacePreparationStatus::Skipped
        )
    {
        return Err(StartupFailure::message(
            "Original Workspace preparation outcome or basis is unconfirmed",
        ));
    }
    if !matches!(
        original
            .steps
            .iter()
            .find(|step| step.key == "workspacePreparation")
            .ok_or("Original Workspace preparation step is missing")?
            .status,
        ActionStepStatus::Completed | ActionStepStatus::Skipped
    ) {
        original = execution
            .observe_startup_step_off_worker(&runtime.change, "workspacePreparation")
            .await?;
    }
    let planned = original
        .steps
        .iter()
        .filter(|step| step.key.starts_with("service:"))
        .map(|step| step.key.clone())
        .collect::<std::collections::BTreeSet<_>>();
    if store.runtime_basis(attempt).is_none() {
        let step = original
            .steps
            .iter()
            .find(|step| step.key == "runtimeRecovery")
            .ok_or("Original runtime recovery step is missing")?;
        if !planned.is_empty()
            || step.status != ActionStepStatus::Pending
            || step.started_at_ms.is_some()
            || step.finished_at_ms.is_some()
            || !store.bindings_for_attempt(attempt).is_empty()
        {
            return Err(StartupFailure::message(
                "Original Service basis is missing or effects are unknown; retain the plan and choose rework or prepare the run again",
            ));
        }
        if turn.is_some() {
            return Err(StartupFailure::message(
                "Original Agent Turn is admitted; runtime recovery cannot be replayed",
            ));
        }
        let work_app = app.clone();
        let work_project = project.clone();
        let work_change = change.clone();
        let work_attempt = attempt.clone();
        let work_guard = guard.clone();
        let work_lifecycle = lifecycle.clone();
        execution
            .step_async("runtimeRecovery", async move {
                tauri::async_runtime::spawn_blocking(move || {
                    let _guard = work_guard;
                    let _lifecycle = work_lifecycle;
                    empty_runtime::adopt_original_empty_runtime_basis(
                        &work_app.state::<RegistryState>().runtime,
                        &work_project,
                        &work_change,
                        &work_attempt,
                    )
                })
                .await
                .map_err(|error| {
                    sdable_core::error::ErrorScope::named("changeStartupFailed").capture(
                        crate::response::unwind::tauri_join_failure("recover_startup", error),
                    )
                })?
                .map_err(|error| {
                    sdable_core::error::ErrorScope::named("changeStartupFailed").capture(error)
                })
            })
            .await
            .map_err(StartupFailure)?;
        original = execution.startup_snapshot_off_worker().await?;
        let runtime_app = app.clone();
        let runtime_project = project.clone();
        store = control_plane::blocking::run("Startup recovery runtime readback", move || {
            runtime_app
                .state::<RegistryState>()
                .runtime
                .snapshot(&runtime_project)
        })
        .await?;
    }
    let basis = store
        .runtime_basis(attempt)
        .ok_or("Original runtime basis is missing after recovery")?;
    if basis.project_id != *project || basis.change_id != *change || basis.attempt_id != *attempt {
        return Err(StartupFailure::message(
            "Original Service basis cannot be confirmed",
        ));
    }
    let expected = basis
        .effective_services
        .iter()
        .map(|service| sdable_core::action::startup::service_key(service.id.as_str()))
        .collect::<std::collections::BTreeSet<_>>();
    if planned != expected || expected.len() != basis.effective_services.len() {
        return Err(StartupFailure::message(
            "Original Service plan differs from the persisted basis",
        ));
    }
    let mut bindings = store.bindings_for_attempt(attempt);
    let mut published_generation = None;
    let mut supervisor_started = false;
    if !expected.is_empty()
        && turn.is_none()
        && supervisor_steps_unstarted(original.kind, &original.steps, &expected)
        && bindings_are_unstarted(&basis, &bindings, &workspace.path)
    {
        let scan_app = app.clone();
        let scan_project = project.clone();
        let scan_attempt = attempt.clone();
        let (component_use, supervision_present) =
            control_plane::blocking::run("Startup recovery supervision scan", move || {
                let state = scan_app.state::<RegistryState>();
                let component_use = state.preview_providers.bundles().service_guard(false)?;
                let root = state
                    .project_preview_runtime(&scan_project)
                    .map_err(ErrorInput::message)?;
                crate::attempt_runtime_removal::ensure_not_removing(
                    &root,
                    &scan_project,
                    &scan_attempt,
                )?;
                let present = crate::workspace_tilt::recorded_generation(
                    &root,
                    &scan_project,
                    &scan_attempt,
                )?
                .is_some();
                Ok((component_use, present))
            })
            .await?;
        if supervision_present {
            return Err(StartupFailure::message(
                "Original supervisor ownership is present; inspect it before recovery",
            ));
        }
        let _component_use = component_use;
        let node = super::super::execution_readiness::node_execution_basis_async(&state).await?;
        if basis.node_runtime_basis.as_deref() != Some(node.digest.as_str()) {
            return Err(StartupFailure::message(
                "Original Node basis is unavailable; choose rework or prepare the run again",
            ));
        }
        let started = super::super::attempt_runtime_lifecycle::start_supervisor(
            &state,
            project,
            attempt,
            execution,
            basis.clone(),
            bindings.clone(),
            node.command,
            lifecycle.clone(),
        )
        .await?;
        published_generation = started.published_generation;
        supervisor_started = true;
    }
    let resumed: Result<CompletedStartup, StartupFailure> = async {
    if supervisor_started {
        original = execution.startup_snapshot_off_worker().await?;
        let runtime_app = app.clone();
        let runtime_project = project.clone();
        store = control_plane::blocking::run("Startup recovery runtime readback", move || {
            runtime_app
                .state::<RegistryState>()
                .runtime
                .snapshot(&runtime_project)
        })
        .await?;
        bindings = store.bindings_for_attempt(attempt);
    }
    let mut services = Vec::with_capacity(expected.len());
    for service in &basis.effective_services {
        let candidates = bindings
            .iter()
            .filter(|binding| {
                binding.service_id == service.id
                    && binding.project_id == *project
                    && binding.change_id == *change
                    && binding.attempt_id == *attempt
                    && binding.runtime_revision == basis.runtime_revision
                    && binding.runtime_basis_digest == basis.digest
            })
            .collect::<Vec<_>>();
        if candidates.len() != 1 {
            return Err(StartupFailure::message(
                "Original Service binding is missing or ambiguous",
            ));
        }
        let original_binding = candidates[0];
        if original_binding.worktree_path != workspace.path {
            return Err(StartupFailure::message(
                "Original Service worktree does not match the verified Workspace",
            ));
        }
        let observed_binding = original_binding.clone();
        let observed =
            control_plane::blocking::run("Startup recovery Service observation", move || {
                crate::workspace_tilt::observe(&observed_binding)
            })
            .await?
            .ok_or("Original Service supervisor cannot be observed; retain the plan and choose rework or prepare the run again")?;
        if !matches_observed_service(&basis, &service.id, original_binding, &observed) {
            return Err(StartupFailure::message(
                "Original Service readiness or generation cannot be confirmed",
            ));
        }
        services.push(observed);
    }
    let observed_steps: Vec<String> = original
        .steps
        .iter()
        .filter(|step| {
            step.key == "runtimeRecovery"
                || (!services.is_empty()
                    && (step.key == "tiltStartup" || step.key.starts_with("service:")))
        })
        .filter(|step| {
            !matches!(
                step.status,
                ActionStepStatus::Completed | ActionStepStatus::Skipped
            )
        })
        .map(|step| step.key.clone())
        .collect();
    for key in observed_steps {
        original = execution
            .observe_startup_step_off_worker(&runtime.change, &key)
            .await?;
    }
    if turn.is_none() {
        let step = original
            .steps
            .iter()
            .find(|step| step.key == "agentStartup")
            .ok_or("Original Agent startup step is missing")?;
        if !agent_step_is_proven_unstarted(step) {
            return Err(StartupFailure::message(
                "Original Agent startup outcome is unknown; inspect the original Session",
            ));
        }
        if services
            .iter()
            .any(|binding| binding.worktree_path != workspace.path)
        {
            return Err(StartupFailure::message(
                "Original Service worktree does not match the verified Workspace",
            ));
        }
        let locale: sdable_core::session_context::OutputLocale = serde_json::from_value(
            request
                .get("outputLocale")
                .cloned()
                .ok_or("Original output locale is missing")?,
        )
        .map_err(ErrorInput::from)?;
        let command = command.to_owned();
        let scene = if original.kind == ActionKey::ApproveAndRun {
            "approveAndRun"
        } else {
            "run"
        };
        let mode = if original.kind == ActionKey::ApproveAndRun {
            sdable_core::change_context::RunMode::ApproveAndRun
        } else {
            sdable_core::change_context::RunMode::Resume
        };
        let mut context = sdable_core::change_context::ChangeContext::<
            sdable_core::change_context::RunAction,
        >::new(
            command.clone(),
            sdable_core::change_context::RunInput {
                mode,
                expected_revision: approved_revision,
            },
            sdable_core::change_context::ChangeScope {
                project_id: project.clone(),
                change_id: change.clone(),
            },
        );
        context.environment.execution_session =
            Some(sdable_core::change_context::ExecutionSessionDisposition::Create);
        let running = runtime.change.clone();
        let session_id = execution.continue_original_agent_startup(async {
            admit(app, &mut context, &running, locale, scene, &guard).await.map_err(|error| sdable_core::error::ErrorScope::named("changeStartupFailed").capture(error))
        }, |session_id| (serde_json::json!({"change": &running, "services": &services, "sessionId": session_id}), running.revision)).await.map_err(StartupFailure)?;
        let result = CompletedStartup {
            change: running,
            services,
            session_id,
        };
        let saved_app = app.clone();
        let saved_project = project.clone();
        let saved_id = original.id.clone();
        let saved = control_plane::blocking::run("Startup recovery settlement readback", move || {
            saved_app
                .state::<RegistryState>()
                .change
                .action_receipts(&saved_project, &saved_id)
                .map(|actions| actions.execution(&saved_id).cloned())
        })
        .await?
        .ok_or("Original startup disappeared after recovery")?;
        if saved.source_command_id.as_deref() != Some(command.as_str())
            || saved.status != ActionStatus::Completed
        {
            return Err(StartupFailure::message(
                "Original startup settlement could not be confirmed",
            ));
        }
        return Ok(result);
    }
    let turn = turn.expect("checked above");
    if turn.outcome == Some(sdable_core::session::AgentTurnOutcome::Unknown) {
        return Err(StartupFailure::message(
            "Original Agent Turn outcome is unknown",
        ));
    }
    let read_app = app.clone();
    let read_session = turn.session_id.clone();
    let sessions = control_plane::blocking::run("Startup recovery Session read", move || {
        read_app
            .state::<RegistryState>()
            .sessions
            .read_session(&read_session)
    })
    .await?;
    let session = sessions
        .session(&turn.session_id)
        .ok_or("Original Session is missing")?;
    if session.project_id != *project
        || session.change_id() != Some(change)
        || session.attempt_id.as_ref() != Some(attempt)
    {
        return Err(StartupFailure::message(
            "Original Session belongs to a different Attempt",
        ));
    }
    let goal_app = app.clone();
    let goal_project = project.clone();
    let goal_change = change.clone();
    let goal_attempt = attempt.clone();
    let goal_session = session.id.clone();
    let goals = control_plane::blocking::run("Startup recovery original goal", move || {
        let state = goal_app.state::<RegistryState>();
        state.change.authority.read_owned(&goal_project, |repository| {
            repository.startup_implementation_goal_count(
                &goal_project,
                &goal_change,
                &goal_attempt,
                &goal_session,
            )
        })
    })
    .await?;
    if goals != 1 {
        return Err(StartupFailure::message(
            "Original ImplementChange target is missing or ambiguous",
        ));
    }
    drop(sessions);
    let result = CompletedStartup {
        change: runtime.change.clone(),
        services,
        session_id: session.id,
    };
    let result_json = serde_json::json!({"change": &result.change, "services": &result.services, "sessionId": &result.session_id});
    execution
        .observe_startup_step_off_worker(&result.change, "agentStartup")
        .await?;
    execution
        .settle_startup_off_worker(result_json, result.change.revision)
        .await
        .map_err(StartupFailure)?;
    let saved_app = app.clone();
    let saved_project = project.clone();
    let saved_id = original.id.clone();
    let saved =
        control_plane::blocking::run("Startup recovery final readback", move || {
            saved_app
                .state::<RegistryState>()
                .change
                .action_receipts(&saved_project, &saved_id)
                .map(|actions| actions.execution(&saved_id).cloned())
        })
        .await?
        .ok_or("Original startup disappeared after settlement")?;
    if saved.source_command_id.as_deref() != Some(command.as_str())
        || saved.status != ActionStatus::Completed
    {
        return Err(StartupFailure::message(
            "Original startup settlement could not be confirmed",
        ));
    }
    Ok(result)
    }
    .await;
    match resumed {
        Ok(result) => Ok(result),
        Err(mut failure) => {
            drop(lifecycle);
            if let Some(generation) = published_generation.as_deref()
                && let Err(handling) =
                    super::super::attempt_runtime_lifecycle::compensate_started_attempt_inner(
                        &state, project, attempt, generation,
                    )
                    .await
            {
                failure.0.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
                );
            }
            Err(failure)
        }
    }
}

fn agent_step_is_proven_unstarted(step: &sdable_core::action::ActionStep) -> bool {
    step.status == ActionStepStatus::Pending
        && step.started_at_ms.is_none()
        && step.finished_at_ms.is_none()
}

fn supervisor_steps_unstarted(
    kind: ActionKey,
    steps: &[sdable_core::action::ActionStep],
    expected: &std::collections::BTreeSet<String>,
) -> bool {
    kind == ActionKey::ApproveAndRun
        && std::iter::once("runtimeRecovery")
            .chain(std::iter::once("tiltStartup"))
            .chain(expected.iter().map(String::as_str))
            .all(|key| {
                steps
                    .iter()
                    .find(|step| step.key == key)
                    .is_some_and(agent_step_is_proven_unstarted)
            })
}

fn bindings_are_unstarted(
    basis: &sdable_core::runtime::AttemptRuntimeBasis,
    bindings: &[sdable_core::runtime::AttemptServiceBinding],
    workspace: &std::path::Path,
) -> bool {
    use sdable_core::runtime::{AttemptServiceBinding, ServiceRuntimeState};
    bindings.len() == basis.effective_services.len()
        && basis.effective_services.iter().all(|service| {
            let mut initial = AttemptServiceBinding::new(basis, service, workspace.to_owned());
            initial.state = ServiceRuntimeState::Starting;
            bindings
                .iter()
                .filter(|binding| **binding == initial)
                .count()
                == 1
        })
}

fn matches_original_workspace_basis(
    change: &ChangeRecord,
    attempt: Option<&sdable_core::authority::AttemptRecord>,
    workspace: &crate::git::VerifiedWorkspace,
    expected_commit: Option<&str>,
) -> bool {
    let (Some(id), Some(attempt), Some(frozen)) = (
        change.workspace.id.as_ref(),
        attempt,
        change.frozen_definition.as_ref(),
    ) else {
        return false;
    };
    if workspace.id != id.as_str()
        || attempt.workspace_id.as_ref() != Some(id)
        || change.attempt_id.as_ref() != Some(&attempt.id)
        || attempt.project_id != change.project_id
        || attempt.change_id != change.id
        || attempt.target_ref != frozen.destination_ref
        || change.workspace.base_head.as_deref() != Some(frozen.destination_head.as_str())
    {
        return false;
    }
    expected_commit.is_none_or(|commit| {
        !commit.is_empty()
            && change.workspace.base_head.as_deref() == Some(commit)
            && frozen.destination_head == commit
    })
}

fn matches_observed_service(
    basis: &sdable_core::runtime::AttemptRuntimeBasis,
    service: &sdable_core::runtime::ServiceId,
    original: &sdable_core::runtime::AttemptServiceBinding,
    observed: &sdable_core::runtime::AttemptServiceBinding,
) -> bool {
    observed.project_id == basis.project_id
        && observed.change_id == basis.change_id
        && observed.attempt_id == basis.attempt_id
        && &observed.service_id == service
        && observed.runtime_revision == basis.runtime_revision
        && observed.runtime_basis_digest == basis.digest
        && observed.runtime_instance_name == original.runtime_instance_name
        && observed.worktree_path == original.worktree_path
        && observed.orchestration_directory.is_some()
        && observed.orchestration_directory == original.orchestration_directory
        && observed.state == sdable_core::runtime::ServiceRuntimeState::Ready
}

#[cfg(test)]
mod tests;
