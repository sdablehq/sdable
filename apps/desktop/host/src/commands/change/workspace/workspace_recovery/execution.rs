use super::*;
use sdable_core::{action::ActionKey, authority::Stage};
use startup_execution::{StartupFailure, StartupOutcome};

pub(super) async fn run(
    app: tauri::AppHandle,
    project: ProjectId,
    change: ChangeId,
    confirmation_basis: String,
    locale: sdable_core::session_context::OutputLocale,
    command: String,
) -> Result<StartupOutcome<crate::ChangeStartResult>, StartupFailure> {
    if cfg!(windows) {
        return Err("Workspace recovery requires persistent Windows Job verification".into());
    }
    let approval: RecoveryApproval =
        serde_json::from_str(&confirmation_basis).map_err(ErrorInput::from)?;
    if approval.project_id != project || approval.change_id != change || command.trim().is_empty() {
        return Err(
            "Recovery approval belongs to a different Change or has no command identity".into(),
        );
    }
    let recovery_command = approval
        .continuation
        .as_ref()
        .map(|prior| prior.command_id.clone())
        .unwrap_or_else(|| command.clone());
    let request = serde_json::json!({"confirmationBasis": confirmation_basis, "outputLocale": locale, "recoveryCommandId": recovery_command});
    let state = app.state::<RegistryState>();
    if let Some(result) = startup_execution::completed_raw_off_worker(
        app.clone(),
        project.clone(),
        change.as_str().to_owned(),
        ActionKey::ResumeChange,
        command.clone(),
        request.clone(),
    )
    .await?
    {
        return Ok(result);
    }
    let components = startup_execution::preview_component_guard(&state).await?;
    let fence = resources::fence(&state, &project, &change).await?;
    let current = observation::read(&state, &project, &change).await?;
    if let Some(fresh) = current.recovery.as_ref() {
        let fresh: RecoveryApproval =
            serde_json::from_str(&fresh.confirmation_basis).map_err(ErrorInput::from)?;
        if fresh.git != approval.git {
            return Err(
                ErrorInput::source(crate::git::GitMaterialError::BasisChanged(
                    "The worktree material changed after recovery was shown".into(),
                ))
                .into(),
            );
        }
    }
    if current
        .recovery
        .as_ref()
        .map(|value| &value.confirmation_basis)
        != Some(&confirmation_basis)
    {
        return Err(
            "Recovery approval is stale; reread the actual materials and approve them again".into(),
        );
    }
    let (receipt_project, receipt_change, receipt_command) =
        (project.clone(), change.as_str().to_owned(), command.clone());
    let plan = sdable_core::action::startup::recovery_plan(&approval.startup.services)
        .map_err(ErrorInput::message)?;
    let execution = control_plane::managed_execution::ManagedExecution::begin_startup(
        &state,
        ActionKey::ResumeChange,
        receipt_project,
        receipt_change,
        receipt_command,
        request,
        plan,
    )
    .await?;
    let execution_app = app.clone();
    let outcome = execution
        .execute_async(
            move |execution| {
                Box::pin(async move {
                    execute(
                        execution_app,
                        approval,
                        command,
                        recovery_command,
                        locale,
                        fence,
                        components,
                        execution,
                    )
                    .await
                    .map_err(|error| error.0)
                })
            },
            |value| {
                (
                    serde_json::to_value(value).ok(),
                    Some(value.change().revision),
                )
            },
        )
        .await
        .map_err(startup_execution::StartupFailure::from)?;
    if let crate::ChangeStartResult::Committed(_) = &outcome {
        crate::commands::work_round::observation::wake(
            &app.state::<RegistryState>(),
            &project,
            Some(change),
        );
    }
    Ok(StartupOutcome::Started(outcome))
}

async fn execute(
    app: tauri::AppHandle,
    approval: RecoveryApproval,
    command: String,
    recovery_command: String,
    locale: sdable_core::session_context::OutputLocale,
    fence: super::super::definition_projection_fence::ProjectionFence,
    components: Option<Arc<crate::preview_bundle::ServiceUseGuard>>,
    execution: &mut control_plane::managed_execution::ManagedExecution<'_>,
) -> Result<crate::ChangeStartResult, StartupFailure> {
    let state = app.state::<RegistryState>();
    let fence = Arc::new(fence);
    let phase_app = app.clone();
    let (phase_approval, phase_command, phase_recovery) =
        (approval.clone(), command.clone(), recovery_command.clone());
    let committed_rework = execution
        .step_blocking("Recovery preparation", "preflight", move || {
            let state = phase_app.state::<RegistryState>();
            let (approval, command, recovery_command) =
                (phase_approval, phase_command, phase_recovery);

            let result: Result<_, StartupFailure> = (|| {
                let runtime =
                    load_change_runtime(&state, &approval.project_id, &approval.change_id)?;
                observation::qualify(&runtime)?;
                startup_execution::qualify(&state, &approval.startup)?;
                let mut context = load_run_change_context(
                    &state,
                    approval.project_id.clone(),
                    approval.change_id.clone(),
                    runtime.change.revision,
                    command.clone(),
                    sdable_core::change_context::RunMode::Resume,
                )?;
                plan_run_session(&state, &mut context, "run")?;
                if runtime.change.stage == Stage::Ready {
                    super::super::change_draft::commit_rework_inner(
                        &state,
                        &approval.project_id,
                        &approval.change_id,
                        runtime.change.revision,
                        format!("{recovery_command}:rework"),
                    )?;
                    Ok(true)
                } else {
                    Ok(false)
                }
            })();
            result.map_err(|error| error.0)
        })
        .await?;
    let registered_app = state.app_handle.clone();
    let registered_approval = approval.clone();
    let registered =
        control_plane::blocking::run("Workspace recovery continuation check", move || {
            continuation::registered(
                &registered_app.state::<RegistryState>(),
                &registered_approval,
            )
        })
        .await?;
    let recovered = if let Some(registered) = registered {
        for key in ["workspaceUsers", "workspaceRebuild", "workspaceCommit"] {
            execution.step_result_async(key, async {
                Ok(control_plane::managed_execution::StepResult::Reused {
                    value: (), reason: "Original recovery and Workspace revision are already committed; no reconstruction effects repeated".into(),
                })
            }).await?;
        }
        registered
    } else {
        let lease_app = app.clone();
        let lease_approval = approval.clone();
        let lease_command = recovery_command.clone();
        let lease = control_plane::blocking::run("Workspace recovery lease", move || {
            let state = lease_app.state::<RegistryState>();
            state.change.update_authority(
                &lease_approval.project_id,
                &lease_approval.change_id,
                &[],
                &[],
                |authority| {
                    authority
                        .acquire_writer_lease(
                            &lease_approval.project_id,
                            format!("workspace-recovery:{lease_command}"),
                        )
                        .map_err(ErrorInput::from)
                },
            )
        })
        .await?;
        let recovered: Result<_, StartupFailure> = async {
            let prepare_app = app.clone();
            let prepare_approval = approval.clone();
            let prepare_command = recovery_command.clone();
            let prepare_lease = lease.clone();
            let prepare_fence = Arc::clone(&fence);
            let prepare_components = components.clone();
            let (basis, receipt) =
                control_plane::blocking::run("Workspace recovery intent", move || {
                    let _fence = prepare_fence;
                    let _components = prepare_components;
                    let state = prepare_app.state::<RegistryState>();
                    material::prepare(
                        &state.git,
                        &state.change,
                        &prepare_approval,
                        &prepare_command,
                        &prepare_lease,
                    )
                })
                .await?;
            let close_app = app.clone();
            let close_approval = approval.clone();
            let close_command = recovery_command.clone();
            execution
                .step_with_async("workspaceUsers", move |owner| {
                    Box::pin(async move {
                        resources::close_users(
                            &close_app.state::<RegistryState>(),
                            &close_approval,
                            &close_command,
                            owner,
                        )
                        .await
                        .map_err(|error| StartupFailure::from(error).0)
                    })
                })
                .await?;
            let rebuild_app = app.clone();
            let rebuild_approval = approval.clone();
            let rebuild_basis = basis.clone();
            let rebuild_receipt = receipt.clone();
            let rebuild_lease = lease.clone();
            let source = registered_project_source(&state, &approval.project_id)?;
            let rebuild_source = source.clone();
            let rebuild_fence = Arc::clone(&fence);
            let rebuild_components = components.clone();
            execution
                .step_blocking("Workspace reconstruction", "workspaceRebuild", move || {
                    let _fence = rebuild_fence;
                    let _components = rebuild_components;
                    material::rebuild(
                        &rebuild_app.state::<RegistryState>().git,
                        &rebuild_app.state::<RegistryState>().change,
                        &rebuild_source,
                        &rebuild_approval,
                        &rebuild_basis,
                        &rebuild_receipt,
                        &rebuild_lease,
                    )
                    .map_err(|error| StartupFailure::from(error).0)
                })
                .await?;
            let commit_app = app.clone();
            let commit_approval = approval.clone();
            let commit_command = recovery_command.clone();
            let commit_lease = lease.clone();
            let commit_fence = Arc::clone(&fence);
            let commit_components = components.clone();
            execution
                .step_blocking("Workspace recovery commit", "workspaceCommit", move || {
                    let _fence = commit_fence;
                    let _components = commit_components;
                    let state = commit_app.state::<RegistryState>();
                    state
                        .git
                        .execute_sync(|git| {
                            material::commit(
                                git,
                                &state.change,
                                &source,
                                &commit_approval,
                                &commit_command,
                                &basis,
                                &receipt,
                                &commit_lease,
                            )
                        })
                        .map_err(|error| StartupFailure::from(error).0)
                })
                .await
                .map_err(Into::into)
        }
        .await;
        let release_app = app.clone();
        let release_approval = approval.clone();
        let release_lease = lease.clone();
        let released =
            control_plane::blocking::run("Workspace recovery lease release", move || {
                let state = release_app.state::<RegistryState>();
                state.change.update_authority(
                    &release_approval.project_id,
                    &release_approval.change_id,
                    &[],
                    &[],
                    |authority| {
                        authority
                            .release_writer_lease(&release_lease)
                            .map_err(ErrorInput::from)
                    },
                )
            })
            .await;
        match (recovered, released) {
            (Err(mut error), Err(handling)) => {
                error.0.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
                );
                return Err(error);
            }
            (Err(error), _) => return Err(error),
            (Ok(_), Err(error)) => return Err(error.into()),
            (Ok(change), Ok(())) => change,
        }
    };
    let pending_rework_review = if committed_rework {
        false
    } else {
        rework_pending(&app, &approval).await?
    };
    let handoff = recovery_hands_off(committed_rework, pending_rework_review);
    if handoff {
        skip_remaining_startup(execution, &approval.startup.services).await?;
        execution
            .settle_startup_off_worker(
                serde_json::json!({"change": &recovered}),
                recovered.revision,
            )
            .await?;
    }
    let publish_app = app.clone();
    let publish_approval = approval.clone();
    control_plane::blocking::run("Workspace recovery projection", move || {
        let state = publish_app.state::<RegistryState>();
        if handoff {
            super::super::change_draft::publish_committed_rework(
                &state,
                &publish_approval.project_id,
                &publish_approval.change_id,
            );
        } else {
            emit_change_projection_invalidation(&state, &publish_approval.project_id);
            state.publish_change_summaries(
                &publish_approval.project_id,
                std::slice::from_ref(&publish_approval.change_id),
            );
        }
        Ok(())
    })
    .await?;
    drop(fence);
    if handoff {
        return Ok(crate::ChangeStartResult::Committed(
            crate::ReworkChangeResult { change: recovered },
        ));
    }
    let _start =
        begin_scoped_execution_start(&state, &approval.project_id, Some(&approval.change_id))
            .await?;
    let start_app = app.clone();
    let start_approval = approval.clone();
    let start_guard = Arc::clone(&_start);
    let start_components = components.clone();
    let recovered_revision = recovered.revision;
    let (mut context, resumed) =
        control_plane::blocking::run("Recovered execution preparation", move || {
            let _execution_start = start_guard;
            let _components = start_components;
            let state = start_app.state::<RegistryState>();
            let approval = start_approval;
            let mut context = load_run_change_context(
                &state,
                approval.project_id.clone(),
                approval.change_id.clone(),
                recovered_revision,
                recovery_command,
                sdable_core::change_context::RunMode::Resume,
            )?;
            plan_run_session(&state, &mut context, "run")?;
            refresh_run_context_facts(&state, &mut context)?;
            context
                .advance(sdable_core::change_context::ChangeContextPhase::Prepared)
                .map_err(ErrorInput::message)?;
            let resumed = resume_change_inner(
                &state,
                &approval.project_id,
                &approval.change_id,
                recovered_revision,
                format!("{command}:resume"),
            )
            .map_err(|error| ErrorInput::from(error.0))?;
            Ok((context, resumed))
        })
        .await?;
    let services = execute_run_context(
        &app,
        &mut context,
        &resumed,
        locale,
        "run",
        execution,
        &approval.startup,
        &_start,
    )
    .await?;
    let session_id = context
        .action
        .session_id
        .ok_or("Recovery startup has no Session result")?;
    Ok(crate::ChangeStartResult::Started(
        ResumeChangeExecutionResult {
            change: resumed,
            services,
            session_id,
        },
    ))
}

pub(super) fn recovery_hands_off(committed_rework: bool, pending_rework_review: bool) -> bool {
    committed_rework || pending_rework_review
}

async fn skip_remaining_startup(
    execution: &mut control_plane::managed_execution::ManagedExecution<'_>,
    services: &[sdable_core::runtime::ProjectServiceDefinition],
) -> Result<(), StartupFailure> {
    let plan =
        sdable_core::action::startup::recovery_plan(services).map_err(StartupFailure::message)?;
    let current = execution
        .startup_snapshot_off_worker()
        .await
        .map_err(StartupFailure::from)?;
    for step in plan {
        let pending = current.steps.iter().any(|current| {
            current.key == step.key
                && current.status == sdable_core::action::ActionStepStatus::Pending
        });
        if pending {
            execution
                .step_result_async(&step.key, async {
                    Ok(control_plane::managed_execution::StepResult::Reused {
                        value: (),
                        reason: "Rework is handed to the WorkRound coordinator, which decides the next round and role Session; this recovery does not start the Agent".into(),
                    })
                })
                .await?;
        }
    }
    Ok(())
}

async fn rework_pending(
    app: &tauri::AppHandle,
    approval: &RecoveryApproval,
) -> Result<bool, StartupFailure> {
    let handoff_app = app.clone();
    let handoff_approval = approval.clone();
    control_plane::blocking::run("Rework handoff observation", move || {
        let state = handoff_app.state::<RegistryState>();
        state
            .change
            .authority
            .read_owned(&handoff_approval.project_id, |repository| {
                repository
                    .pending_rework_worker_review(
                        &handoff_approval.project_id,
                        &handoff_approval.change_id,
                    )
                    .map(|review| review.is_some())
            })
    })
    .await
    .map_err(Into::into)
}
