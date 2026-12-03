use super::command_support::{
    wait_for_execution_admission_off_worker, wait_for_session_quiescence_off_worker,
};
use super::*;
use sdable_core::error::ErrorInput;

pub(crate) mod preview_progress;
pub(crate) mod progress;
mod removal_recovery;
pub(crate) mod residual;
mod stop_change;
#[cfg(test)]
pub(crate) use removal_recovery::completed_removal_stop;
pub(crate) use removal_recovery::stop_project_removal_under_fence;

fn project_stop_failure(error: ErrorInput) -> ErrorInput {
    sdable_core::error::ErrorScope::named("stop_project_execution")
        .capture(error)
        .into()
}

pub fn stop_change(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    command_id: String,
) -> Result<ChangeRecord, ErrorInput> {
    let project_id = ProjectId::from(project_id);
    ensure_registered_project(&state, &project_id)?;
    let change_id = sdable_core::authority::ChangeId::from(change_id);
    let runtime = load_change_runtime(&state, &project_id, &change_id)?;
    require_change_capability("Stop", runtime.capabilities.stop)?;
    stop_change_admitted(&state, project_id, change_id, expected_revision, command_id)
}

pub(super) fn stop_change_owned(
    state: &RegistryState,
    project_id: ProjectId,
    change_id: sdable_core::authority::ChangeId,
    expected_revision: u64,
    command_id: String,
    owner_command: &str,
) -> Result<ChangeRecord, ErrorInput> {
    let runtime = load_change_runtime(state, &project_id, &change_id)?;
    let owns_plan = runtime.action_executions.iter().any(|action| {
        matches!(
            action.kind,
            sdable_core::action::ActionKey::ApproveAndRun
                | sdable_core::action::ActionKey::ResumeChange
        ) && action.status == sdable_core::action::ActionStatus::Active
            && action.source_command_id.as_deref() == Some(owner_command)
    });
    if !owns_plan {
        return Err(
            "Startup compensation does not own an active startup plan; use the public Stop entry"
                .into(),
        );
    }
    stop_change_admitted(state, project_id, change_id, expected_revision, command_id)
}

fn stop_change_admitted(
    state: &RegistryState,
    project_id: ProjectId,
    change_id: sdable_core::authority::ChangeId,
    expected_revision: u64,
    command_id: String,
) -> Result<ChangeRecord, ErrorInput> {
    let (change, changed_rounds) =
        state
            .change
            .authority
            .write_owned(&project_id, |authority| {
                let mut next = authority
                    .begin_change(
                        &project_id,
                        &change_id,
                        &[sdable_core::authority::CommandId::from(command_id.clone())],
                        &[],
                    )
                    .map_err(ErrorInput::from)?;
                let change = next
                    .stop_change(
                        &project_id,
                        &change_id,
                        sdable_core::authority::CommandId::from(command_id),
                        expected_revision,
                    )
                    .map_err(ErrorInput::from)?;
                next.commit().map_err(ErrorInput::from)?;
                Ok(change)
            })?;
    emit_change_projection_invalidation(&state, &project_id);
    if !changed_rounds.is_empty() {
        super::work_round::publish_round_change(
            state,
            &project_id,
            &change_id,
            &changed_rounds,
            None,
        );
    }
    state.publish_change_summaries(&project_id, std::slice::from_ref(&change_id));
    Ok(change)
}

#[tauri::command(root = "crate")]
pub async fn stop_change_execution(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    command_id: String,
) -> Result<ChangeRecord, crate::response::CommandError> {
    stop_change::stop_change_execution_inner(
        app,
        project_id,
        change_id,
        expected_revision,
        command_id,
    )
    .await
}

fn stop_all_changes_under_fence(
    state: State<'_, RegistryState>,
    project_id: ProjectId,
    command_id: String,
    recovery: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
) -> Result<Vec<ChangeRecord>, ErrorInput> {
    let changes = match recovery {
        Some(recovery) => {
            state
                .change
                .authority
                .write_owned_recovery(&project_id, recovery, |authority| {
                    authority
                        .stop_all(
                            &project_id,
                            sdable_core::authority::CommandId::from(command_id),
                        )
                        .map_err(ErrorInput::from)
                })?
        }
        None => state
            .change
            .authority
            .write_owned(&project_id, |authority| {
                authority
                    .stop_all(
                        &project_id,
                        sdable_core::authority::CommandId::from(command_id),
                    )
                    .map_err(ErrorInput::from)
            })?,
    };
    emit_change_projection_invalidation(&state, &project_id);
    let ids: Vec<_> = changes.iter().map(|change| change.id.clone()).collect();
    state.publish_change_summaries(&project_id, &ids);
    Ok(changes)
}

#[derive(Clone, Copy)]
enum ProjectStopMode {
    Existing,
    Exit { force: bool },
}

fn stop_all_execution_plan() -> Vec<sdable_core::action::ActionStep> {
    sdable_core::action::ActionDefinition::registered(sdable_core::action::ActionKey::StopAll)
        .initial_steps()
}

pub(crate) async fn stop_for_project_close(
    app: tauri::AppHandle,
    project: ProjectId,
    request: String,
    lifecycle: Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    force: bool,
    removal: bool,
) -> Result<StopProjectExecutionResult, ErrorInput> {
    if removal {
        return stop_project_removal_under_fence(app, project, request, lifecycle).await;
    }
    stop_project_execution_body(
        app,
        project.as_str().to_owned(),
        request,
        ProjectStopMode::Exit { force },
        None,
        None,
        Some(lifecycle),
    )
    .await
}

async fn stop_project_execution_body(
    app: tauri::AppHandle,
    project_id: String,
    command_id: String,
    mode: ProjectStopMode,
    mut execution: Option<&mut control_plane::managed_execution::ManagedExecution<'_>>,
    progress: Option<progress::ExitProgress>,
    recovery: Option<Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
) -> Result<StopProjectExecutionResult, ErrorInput> {
    let project_key = ProjectId::from(project_id.clone());
    let state = app.state::<RegistryState>();

    let mut progress = progress::ProjectProgress::new(progress);
    let inspect = progress.begin("inspect", "核查并通知项目工作停止", None);
    let inspect_app = app.clone();
    let inspect_project = project_key.clone();
    let inspect_recovery = recovery.clone();
    let sessions = control_plane::blocking::run("Stop Session inspection", move || {
        super::session_context::project_sessions_with_recovery(
            &inspect_app.state::<RegistryState>(),
            &inspect_project,
            inspect_recovery.as_ref(),
        )
        .map_err(project_stop_failure)
    })
    .await
    .map_err(project_stop_failure);
    if let Err(error) = &sessions {
        inspect.returned::<()>(&Err(error.clone()));
        return Err(error.clone());
    }
    let sessions = sessions?;
    let preserved_session_ids = sessions
        .iter()
        .map(|session| session.id.as_str().to_string())
        .collect::<Vec<_>>();
    let signal_app = app.clone();
    let signal_project = project_key.clone();
    let signal_recovery = recovery.clone();
    let signal = control_plane::blocking::run("Stop Session signals", move || {
        let state = signal_app.state::<RegistryState>();
        let ids = state
            .sessions
            .signal_project_turns_with_recovery(&signal_project, signal_recovery.as_ref())?;
        state
            .sessions
            .signal_project_session_families_with_recovery(
                &signal_project,
                signal_recovery.as_ref(),
            )?;
        Ok(ids)
    })
    .await
    .map_err(project_stop_failure);
    inspect.returned(&signal);
    let cancelled_turn_session_ids = signal?;
    let acceptance = if progress.enabled() {
        let acceptance_app = app.clone();
        let acceptance_project = project_key.clone();
        control_plane::blocking::run("Stop acceptance inventory", move || {
            super::acceptance_execution::project_active(
                &acceptance_app.state::<RegistryState>(),
                &acceptance_project,
            )
        })
        .await
        .ok()
    } else {
        None
    };
    let acceptance_step = (progress.enabled()
        && acceptance.as_ref().is_none_or(|items| !items.is_empty()))
    .then(|| {
        progress.begin(
            "acceptance",
            "等待已有验收工作收尾",
            acceptance.as_ref().map(|items| {
                items
                    .iter()
                    .map(|item| format!("Change {}", item.change_id.as_str()))
                    .collect::<Vec<_>>()
                    .join("\n")
            }),
        )
    });
    let acceptance = super::acceptance_execution::stop_project(&state, &project_key)
        .await
        .map_err(project_stop_failure);
    if let Some(step) = acceptance_step {
        step.returned(&acceptance);
    }
    acceptance?;

    let starts = progress.enabled()
        && state
            .execution_registry
            .lock()
            .ok()
            .is_none_or(|registry| registry.starting_projects.contains_key(&project_key));
    let start_step = starts.then(|| progress.begin("starts", "等待已有启动工作收尾", None));
    match mode {
        ProjectStopMode::Existing => {
            wait_for_project_execution_starts(&state, &project_key).await?
        }
        ProjectStopMode::Exit { .. } => {
            match tokio::time::timeout(
                Duration::from_secs(5),
                wait_for_project_execution_starts(&state, &project_key),
            )
            .await
            {
                Ok(result) => {
                    let result = result.map_err(project_stop_failure);
                    if let Some(step) = start_step {
                        step.returned(&result);
                    }
                    result?;
                }
                Err(_) => {
                    if let Some(step) = start_step {
                        step.pending("An admitted Project start is still settling");
                    }
                    return Ok(StopProjectExecutionResult {
                        stopped_change_count: 0,
                        stopped_runtime_count: 0,
                        cancelled_turn_count: cancelled_turn_session_ids.len(),
                        stopped_changes: Vec::new(),
                        stopped_runtimes: Vec::new(),
                        cancelled_turn_session_ids,
                        released_transport_session_ids: Vec::new(),
                        preserved_session_ids,
                        failures: Vec::new(),
                        pending: vec![crate::StopProjectExecutionPending {
                            target: "projectExecution".into(),
                            resource_id: project_id,
                            service_id: None,
                            notice: "An admitted Project start is still settling".into(),
                        }],
                    });
                }
            }
        }
    }

    residual::schedule_draft_cleanup(&app, &project_key);
    let work_sessions = {
        let app = app.clone();
        let project_key = project_key.clone();
        let recovery = recovery.clone();
        control_plane::blocking::run("Stop Session inventory", move || {
            let state = app.state::<RegistryState>();
            state
                .sessions
                .project_stop_sessions_with_recovery(&project_key, recovery.as_ref())
                .map_err(project_stop_failure)
        })
        .await?
    };

    let changes_step = progress.begin(
        "changes",
        "核查并暂停变更，保存停止结果",
        progress::session_context(&work_sessions),
    );
    let stopped_changes = if let Some(owner) = execution.as_deref_mut() {
        let settle_app = app.clone();
        let settle_project = project_key.clone();
        let settle_command = command_id.clone();
        let settle_recovery = recovery.clone();
        owner
            .step_blocking("Stop project changes", "settleChanges", move || {
                stop_all_changes_under_fence(
                    settle_app.state(),
                    settle_project,
                    format!("{settle_command}:changes"),
                    settle_recovery.as_ref(),
                )
                .map_err(|error| {
                    sdable_core::error::ErrorScope::named("stop_project_execution").capture(error)
                })
            })
            .await
            .map_err(ErrorInput::from)
    } else {
        let settle_app = app.clone();
        let settle_project = project_key.clone();
        let settle_command = command_id.clone();
        let settle_recovery = recovery.clone();
        control_plane::blocking::run("Stop project changes", move || {
            stop_all_changes_under_fence(
                settle_app.state(),
                settle_project,
                format!("{settle_command}:changes"),
                settle_recovery.as_ref(),
            )
            .map_err(|error| {
                ErrorInput::from(
                    sdable_core::error::ErrorScope::named("stop_project_execution").capture(error),
                )
            })
        })
        .await
    };
    match &stopped_changes {
        Ok(changes) => changes_step.completed(if changes.is_empty() {
            "核查完成，没有活动变更需要暂停".into()
        } else {
            changes
                .iter()
                .map(|change| format!("Change {}：{}", change.id.as_str(), change.title))
                .collect::<Vec<_>>()
                .join("\n")
        }),
        Err(error) => changes_step.returned::<()>(&Err(error.clone())),
    }
    let stopped_changes = stopped_changes?;

    let mut failures = Vec::new();
    let turn_step = (!work_sessions.is_empty() || state.sessions.has_project_turns(&project_key))
        .then(|| {
            progress.begin(
                "turns",
                "核查 Agent 任务并等待回执收尾",
                progress::session_context(&work_sessions),
            )
        });
    match mode {
        ProjectStopMode::Existing => {
            let wait = async {
                super::session_context::wait_for_project_agent_turns_with_recovery(
                    &state,
                    &project_key,
                    recovery.as_ref(),
                )
                .await
                .map_err(|error| {
                    sdable_core::error::ErrorScope::named("stop_project_execution").capture(error)
                })
            };
            if let Some(owner) = execution.as_deref_mut() {
                owner.step_async("stopTurns", wait).await?;
            } else {
                wait.await?;
            }
        }
        ProjectStopMode::Exit { .. } => {
            match tokio::time::timeout(
                Duration::from_secs(10),
                super::session_context::wait_for_project_agent_turns_with_recovery(
                    &state,
                    &project_key,
                    recovery.as_ref(),
                ),
            )
            .await
            {
                Ok(result) => {
                    let result = result.map_err(project_stop_failure);
                    if let Some(step) = turn_step {
                        step.returned(&result);
                    }
                    result?;
                }
                Err(_) => {
                    if let Some(step) = turn_step {
                        step.pending("Agent Turn or its receipt is still settling");
                    }
                    return Ok(StopProjectExecutionResult {
                        stopped_change_count: stopped_changes.len(),
                        stopped_runtime_count: 0,
                        cancelled_turn_count: cancelled_turn_session_ids.len(),
                        stopped_changes,
                        stopped_runtimes: Vec::new(),
                        cancelled_turn_session_ids,
                        released_transport_session_ids: Vec::new(),
                        preserved_session_ids,
                        failures: Vec::new(),
                        pending: vec![crate::StopProjectExecutionPending {
                            target: "agentSessions".into(),
                            resource_id: project_id,
                            service_id: None,
                            notice: "Agent Turn or its receipt is still settling".into(),
                        }],
                    });
                }
            }
        }
    }
    let work_sessions = {
        let app = app.clone();
        let project_key = project_key.clone();
        let recovery = recovery.clone();
        control_plane::blocking::run("Stop Session reinspection", move || {
            app.state::<RegistryState>()
                .sessions
                .project_stop_sessions_with_recovery(&project_key, recovery.as_ref())
                .map_err(project_stop_failure)
        })
        .await?
    };
    let stop_resources = async {
        let result: Result<StopProjectExecutionResult, ErrorInput> = async {
            let released_transport_session_ids = match {
                let step = (!work_sessions.is_empty()).then(|| {
                    progress.begin(
                        "references",
                        "释放项目连接引用并保存会话结果",
                        progress::session_context(&work_sessions),
                    )
                });
                let transport_app = app.clone();
                let transport_sessions = work_sessions.clone();
                let transport_recovery = recovery.clone();
                let result =
                    control_plane::blocking::run("Stop Session transport release", move || {
                        super::session_context::release_project_agent_transports_with_recovery(
                            &transport_app.state::<RegistryState>(),
                            &transport_sessions,
                            transport_recovery.as_ref(),
                        )
                    })
                    .await
                    .map_err(project_stop_failure);
                if let Some(step) = step {
                    step.returned(&result);
                }
                result
            } {
                Ok(ids) => ids,
                Err(error) => {
                    failures.push(StopProjectExecutionFailure {
                        target: "agentSessions".into(),
                        resource_id: project_id.clone(),
                        service_id: None,
                        error: error.as_error().to_string(),
                        diagnostic: crate::response::diagnostic("stop_project_execution", error),
                    });
                    Vec::new()
                }
            };

            let inspect = progress.begin("previewScope", "核查项目 Preview 关闭范围", None);
            let attempts = {
                let app = app.clone();
                let project_key = project_key.clone();
                let recovery = recovery.clone();
                control_plane::blocking::run("Stop Attempt inventory", move || {
                    let state = app.state::<RegistryState>();
                    let attempts = match recovery.as_ref() {
                        Some(recovery) => state.change.authority.read_owned_recovery(
                            &project_key,
                            recovery,
                            |authority| {
                                authority
                                    .attempts_for_project(&project_key)
                                    .map_err(project_stop_failure)
                            },
                        )?,
                        None => state
                            .change
                            .authority
                            .read_owned(&project_key, |authority| {
                                authority
                                    .attempts_for_project(&project_key)
                                    .map_err(project_stop_failure)
                            })?,
                    };
                    Ok::<_, ErrorInput>(attempts)
                })
                .await
            }
            .map_err(project_stop_failure);
            inspect.returned(&attempts);
            let attempts = attempts?;
            let known_attempts = attempts.iter().map(|attempt| attempt.id.clone()).collect();
            let mut stopped_runtimes = Vec::new();
            let mut pending = Vec::new();
            for attempt in attempts {
                let mode = match mode {
                    ProjectStopMode::Existing => AttemptStopMode::Explicit,
                    ProjectStopMode::Exit { force } => AttemptStopMode::Exit { force },
                };
                let preview_progress = if let Some(observer) = progress.observer() {
                    let read_app = app.clone();
                    let read_project = project_key.clone();
                    let read_attempt = attempt.clone();
                    let (title, names) =
                        control_plane::blocking::run("Stop preview projection facts", move || {
                            let state = read_app.state::<RegistryState>();
                            let title = state
                                .change
                                .authority
                                .read_owned(&read_project, |authority| {
                                    Ok(authority
                                        .change_title(&read_project, &read_attempt.change_id)
                                        .ok()
                                        .flatten())
                                })
                                .ok()
                                .flatten();
                            let names = state
                                .runtime
                                .snapshot(&read_project)
                                .ok()
                                .and_then(|snapshot| snapshot.runtime_basis(&read_attempt.id))
                                .map(|basis| {
                                    basis
                                        .effective_services
                                        .into_iter()
                                        .map(|service| {
                                            (
                                                service.id.as_str().to_owned(),
                                                service.configuration.name,
                                            )
                                        })
                                        .collect()
                                })
                                .unwrap_or_default();
                            Ok((title, names))
                        })
                        .await?;
                    Some(preview_progress::PreviewProgress::new(
                        observer, &attempt, title, names,
                    ))
                } else {
                    None
                };
                let outcome = match recovery.as_ref() {
                    Some(recovery) => {
                        super::attempt_runtime_stop::stop_attempt_services_for_removal(
                            &state,
                            &project_key,
                            &attempt.id,
                            Arc::clone(recovery),
                        )
                        .await
                    }
                    None => {
                        super::attempt_runtime_stop::stop_attempt_services_observed(
                            &state,
                            &project_key,
                            &attempt.id,
                            mode,
                            preview_progress
                                .as_ref()
                                .map(|progress| progress.observer()),
                        )
                        .await
                    }
                }
                .map_err(project_stop_failure);
                if let Some(progress) = preview_progress {
                    progress.returned(&outcome);
                }
                match outcome {
                    Ok(outcome) => {
                        stopped_runtimes.extend(outcome.settled);
                        for instance in outcome.pending {
                            pending.push(crate::StopProjectExecutionPending {
                                target: "attemptServices".into(),
                                resource_id: attempt.id.as_str().into(),
                                service_id: Some(instance.service_id.as_str().into()),
                                notice: format!(
                                    "Preview Service {} is still closing",
                                    instance.service_id
                                ),
                            });
                        }
                        for (instance, error) in outcome.failures {
                            failures.push(StopProjectExecutionFailure {
                                target: "attemptServices".into(),
                                resource_id: attempt.id.as_str().into(),
                                service_id: Some(instance.service_id.as_str().into()),
                                error: error.as_error().to_string(),
                                diagnostic: crate::response::diagnostic(
                                    "stop_project_execution",
                                    error,
                                ),
                            });
                        }
                        for error in outcome.unscoped_failures {
                            failures.push(StopProjectExecutionFailure {
                                target: "attemptServices".into(),
                                resource_id: attempt.id.as_str().into(),
                                service_id: None,
                                error: error.as_error().to_string(),
                                diagnostic: crate::response::diagnostic(
                                    "stop_project_execution",
                                    error,
                                ),
                            });
                        }
                    }
                    Err(error) => failures.push(StopProjectExecutionFailure {
                        target: "attemptServices".into(),
                        resource_id: attempt.id.as_str().into(),
                        service_id: None,
                        error: error.as_error().to_string(),
                        diagnostic: crate::response::diagnostic("stop_project_execution", error),
                    }),
                }
            }

            if let Some(lifecycle) = recovery.as_ref() {
                residual::stop_unlisted(
                    &state,
                    &project_key,
                    lifecycle,
                    &known_attempts,
                    matches!(mode, ProjectStopMode::Exit { force: true }),
                    &mut stopped_runtimes,
                    &mut pending,
                    &mut failures,
                )
                .await?;
            }

            Ok(StopProjectExecutionResult {
                stopped_change_count: stopped_changes.len(),
                stopped_runtime_count: stopped_runtimes.len(),
                cancelled_turn_count: cancelled_turn_session_ids.len(),
                stopped_changes,
                stopped_runtimes,
                cancelled_turn_session_ids,
                released_transport_session_ids,
                preserved_session_ids,
                failures,
                pending,
            })
        }
        .await;
        result.map_err(|error| {
            sdable_core::error::ErrorScope::named("stop_project_execution").capture(error)
        })
    };
    if let Some(owner) = execution.as_deref_mut() {
        owner
            .step_stop_result_async("stopRuntimes", stop_resources)
            .await
            .map_err(Into::into)
    } else {
        stop_resources.await.map_err(Into::into)
    }
}

#[cfg(test)]
mod tests;
