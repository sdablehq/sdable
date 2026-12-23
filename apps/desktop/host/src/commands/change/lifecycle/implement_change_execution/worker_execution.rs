use super::*;
use crate::control_plane::task_supervisor::TaskOutcome;
pub(super) fn finish_interrupted_goal(
    app: &tauri::AppHandle,
    execution_id: &str,
    reason: &str,
    failure: Option<&sdable_core::error::ScopedError>,
) -> Result<(), ErrorInput> {
    let state = app.state::<RegistryState>();
    let execution = record_interrupted_goal(&state.change, execution_id, reason, failure)?;
    let _ = app.emit("sdable-action-execution-progress", &execution);
    Ok(())
}

pub(super) fn record_interrupted_goal(
    change: &ChangeController,
    execution_id: &str,
    reason: &str,
    failure: Option<&sdable_core::error::ScopedError>,
) -> Result<sdable_core::action::ActionExecution, ErrorInput> {
    change.interrupt_implementation(execution_id, reason, failure)
}

pub(in crate::commands) fn validate_managed_execution_permission(
    state: &RegistryState,
    agent: &str,
    permission: agents::AgentPermissionMode,
) -> Result<(), ErrorInput> {
    let connection = state.agent_configuration.verified()?;
    let custom = connection
        .custom_agents
        .iter()
        .any(|candidate| candidate.id == agent);
    require_declared_permission(
        agent,
        permission,
        &crate::agent_runtime::supported_permission_modes_for(agent, custom),
    )
}

pub(super) fn require_declared_permission(
    agent: &str,
    permission: agents::AgentPermissionMode,
    supported: &[agents::AgentPermissionMode],
) -> Result<(), ErrorInput> {
    if supported.contains(&permission) {
        return Ok(());
    }
    Err(ErrorInput::message(format!(
        "Managed execution permission {permission:?} declared by the execution choice is not supported by execution Agent {agent}; supported: {supported:?}. Update that choice in Settings and retry."
    )))
}

pub(in crate::commands) async fn run_implement_change_goal(
    app: &tauri::AppHandle,
    running: &ChangeRecord,
    session: &sdable_core::session::AgentSession,
    output_locale: sdable_core::session_context::OutputLocale,
    command_id: &str,
    trigger: &str,
    permission: agents::AgentPermissionMode,
    startup: Option<&Arc<crate::commands::command_support::ProjectExecutionStartGuard>>,
) -> Result<bool, ErrorInput> {
    #[cfg(feature = "definition-command-test-support")]
    if let Some(barrier) = app.try_state::<super::work_round::admission::WorkerAdmissionBarrier>()
        && barrier.command == command_id
    {
        let _ = barrier.entered.send(());
        barrier.proceed.notified().await;
    }
    let read_app = app.clone();
    let project = running.project_id.clone();
    let turn_id = super::startup_execution::target::turn_id(command_id);
    let prior = control_plane::blocking::run("Managed Turn continuation observation", move || {
        read_app
            .state::<RegistryState>()
            .sessions
            .read_turn_in_project(&project, &turn_id)
    })
    .await?;
    let state = app.state::<RegistryState>();
    if let Some(turn) = prior {
        if turn.session_id != session.id
            || session.change_id() != Some(&running.id)
            || session.attempt_id != running.attempt_id
        {
            return Err(
                "Original startup dispatch belongs to a different Session or Attempt".into(),
            );
        }
        if turn.outcome == Some(sdable_core::session::AgentTurnOutcome::Unknown) {
            return Err("Original Agent dispatch outcome is unknown; inspect the original Session before starting another run".into());
        }
        return Ok(true);
    }
    let Some(round) =
        crate::commands::work_round::current_worker(&state, &running.project_id, &running.id)?
            .filter(|round| {
                round.worker_session_id == session.id
                    && session.attempt_id.as_ref() == Some(&round.attempt_id)
            })
    else {
        return Err("ImplementChange requires the current WorkRound worker".into());
    };
    let recovering = command_id == super::work_round::admission::worker_resume_command(&round);
    validate_managed_execution_permission(&state, &session.adapter, permission)?;
    let automatic = trigger == crate::commands::work_round::WORK_ROUND_TRIGGER;
    use crate::control_plane::task_supervisor::{TaskLifetime, supervisor};
    let owner = supervisor(app)?;
    let admission_app = app.clone();
    let admission_running = running.clone();
    let admission_session = session.clone();
    let admission_trigger = trigger.to_owned();
    let startup = startup.cloned();
    let execution = control_plane::blocking::run("ImplementChange admission", move || {
        let state = admission_app.state::<RegistryState>();
        if !crate::commands::definition_revision::consume_workspace_revisions(
            &state,
            &admission_running.project_id,
            &admission_running.id,
            false,
            startup.as_deref(),
        )? {
            return Err(
                sdable_core::error::ErrorScope::named("changeAuthorityRejected")
                    .rejection("The approved Definition is waiting for exclusive workspace access")
                    .into(),
            );
        }
        begin_implement_change_execution(
            &admission_app,
            &admission_running,
            &admission_session,
            &admission_trigger,
        )
    })
    .await?;
    let (work_app, work_running, work_session, work_command, work_execution) = (
        app.clone(),
        running.clone(),
        session.clone(),
        command_id.to_string(),
        execution.clone(),
    );
    let (settle_app, settle_running, settle_command, execution_id) = (
        app.clone(),
        running.clone(),
        command_id.to_string(),
        execution.id.as_str().to_owned(),
    );
    let observed_session = session.id.clone();
    let observed_turn = super::startup_execution::target::turn_id(command_id);
    let observe_app = app.clone();
    let goal = super::work_round::own_goal_settlement(app, observed_turn)?;
    let (admitted, admission) = tokio::sync::oneshot::channel();
    let definition_revision = running
        .frozen_definition
        .as_ref()
        .ok_or("ImplementChange requires a frozen Definition")?
        .revision;
    let (settled, finished) = tokio::sync::oneshot::channel();
    let submitted = owner.submit(
        "implement_change_goal",
        TaskLifetime::Work,
        Box::pin(async move {
            let result = continue_implement_change_goal(
                &work_app,
                &work_running,
                &work_session,
                output_locale,
                &work_command,
                &work_execution,
                permission,
                automatic,
                super::agent_turn_submission::TurnAdmission {
                    reply: admitted,
                    definition_revision,
                },
                recovering,
            )
            .await
            .map_err(|error| error.0);
            TaskOutcome::from_scoped_result(result)
        }),
        move |outcome| {
            Box::pin(async move {
                let outcome = outcome.and_then(std::convert::identity);
                let result = match outcome {
                    Ok(()) => {
                        let _ = settled.send(Ok(()));
                        Ok(())
                    }
                    Err(error) => {
                        let handling = settle_interrupted_goal_off_worker(
                            settle_app,
                            settle_running,
                            execution_id,
                            settle_command,
                            error.clone(),
                        )
                        .await;
                        let failure = handling.as_ref().err().cloned().unwrap_or(error);
                        let _ = settled.send(Err(failure));
                        handling
                    }
                };
                goal.finish(observe_app, observed_session);
                result
            })
        },
    );
    if let Err(error) = submitted {
        settle_interrupted_goal_off_worker(
            app.clone(),
            running.clone(),
            execution.id.as_str().to_owned(),
            command_id.to_owned(),
            error.clone(),
        )
        .await?;
        return Err(error.into());
    }
    await_turn_admission(admission, finished).await?;
    Ok(false)
}

async fn settle_interrupted_goal_off_worker(
    app: tauri::AppHandle,
    running: ChangeRecord,
    execution_id: String,
    command_id: String,
    mut primary: sdable_core::error::ScopedError,
) -> Result<(), sdable_core::error::ScopedError> {
    let read_app = app.clone();
    let read_running = running.clone();
    let read_execution = execution_id.clone();
    let observed = control_plane::blocking::run("Worker failure reconciliation", move || {
        let app = &read_app;
        let running = &read_running;
        let state = app.state::<RegistryState>();
        let turn_id = super::startup_execution::target::turn_id(&command_id);
        let facts = state.sessions.read_scope(
            &running.project_id,
            &sdable_core::session::SessionReadScope::Turn(turn_id.clone()),
        )?;
        let Some(turn) = facts.turn(&turn_id).filter(|turn| turn.outcome.is_some()) else {
            return Ok(None);
        };
        let session = facts
            .session(&turn.session_id)
            .ok_or("Worker Session disappeared")?;
        if session.change_id() != Some(&running.id) || session.attempt_id != running.attempt_id {
            return Err("Failed worker Turn belongs to another Change or Attempt".into());
        }
        let submitted = state
            .change
            .authority
            .read_owned(&running.project_id, |repository| {
                let round = repository
                    .current_work_round(&running.project_id, &running.id)?
                    .filter(|round| round.worker_session_id == session.id);
                let Some(submission_id) = round.and_then(|round| round.submission_id) else {
                    return Ok(false);
                };
                Ok(repository
                    .ready_request_for_change(&running.project_id, &running.id, &submission_id)?
                    .is_some_and(|request| {
                        request.requester_session_id.as_ref() == Some(&session.id)
                    }))
            })?;
        if !submitted {
            let receipt = state
                .change
                .settle_implementation_turn(&read_execution, &turn)?;
            let _ = app.emit("sdable-action-execution-progress", &receipt);
        }
        Ok(Some(submitted))
    })
    .await;
    let terminal_observed = matches!(&observed, Ok(Some(_)));
    let unrecoverable_worker = matches!(&observed, Ok(Some(false)))
        && !sdable_core::error::catalog()
            .values()
            .any(|descriptor| descriptor.code == primary.code && descriptor.recoverable);
    let result = match observed {
        Ok(Some(_)) => Ok(()),
        Ok(None) => finish_interrupted_goal(
            &app,
            &execution_id,
            &primary.technical_detail,
            Some(&primary),
        ),
        Err(error) => Err(error),
    };
    let incomplete = result.is_err();
    if let Err(error) = result {
        primary.handling_failed(ErrorScope::named("errorHandlingFailed").capture(error));
    }
    if incomplete || !terminal_observed || unrecoverable_worker {
        primary = ErrorScope::named("agentToolFailed").capture(
            crate::commands::work_round::record_start_failure(app.clone(), running, primary.into())
                .await,
        );
    }
    crate::control_plane::task_supervisor::report(&app, primary.clone());
    if incomplete { Err(primary) } else { Ok(()) }
}

pub(super) async fn await_turn_admission(
    admission: tokio::sync::oneshot::Receiver<super::agent_turn_submission::TurnAdmissionOutcome>,
    finished: tokio::sync::oneshot::Receiver<Result<(), sdable_core::error::ScopedError>>,
) -> Result<super::agent_turn_submission::TurnAdmissionOutcome, ErrorInput> {
    if let Ok(outcome) = admission.await {
        return Ok(outcome);
    }
    match finished.await {
        Ok(Err(error)) => Err(error.into()),
        Ok(Ok(())) | Err(_) => Err(
            "Agent Turn admission was not confirmed; inspect the original startup before retrying"
                .into(),
        ),
    }
}

type ImplementationEvent = (
    sdable_core::session::SessionEventKind,
    Option<sdable_core::session::SessionMessageSource>,
    String,
    sdable_core::action::ActionActor,
);

pub(super) fn implementation_event(
    automatic: bool,
    output_locale: sdable_core::session_context::OutputLocale,
    change_title: &str,
    session_id: &str,
    command: crate::i18n::PredefinedMessage,
) -> ImplementationEvent {
    if automatic {
        (
            sdable_core::session::SessionEventKind::SystemNotice,
            Some(sdable_core::session::SessionMessageSource::Sdable),
            crate::i18n::work_round_advance_summary(output_locale, change_title),
            sdable_core::action::ActionActor::Agent {
                session_id: session_id.to_owned(),
            },
        )
    } else {
        (
            sdable_core::session::SessionEventKind::HumanCommand,
            None,
            crate::i18n::change_command_summary(command, change_title),
            sdable_core::action::ActionActor::Human,
        )
    }
}

async fn continue_implement_change_goal(
    app: &tauri::AppHandle,
    running: &ChangeRecord,
    session: &sdable_core::session::AgentSession,
    output_locale: sdable_core::session_context::OutputLocale,
    command_id: &str,
    execution: &sdable_core::action::ActionExecution,
    permission: agents::AgentPermissionMode,
    automatic: bool,
    admission: super::agent_turn_submission::TurnAdmission,
    recovering: bool,
) -> Result<(), startup_execution::StartupFailure> {
    let command = crate::i18n::advance_change_command(output_locale);
    let work_app = app.clone();
    let project = running.project_id.clone();
    let change = running.id.clone();
    let worker = session.clone();
    let (round_context, rework) = control_plane::blocking::run("Prepare worker input", move || {
        let state = work_app.state::<RegistryState>();
        let assignment = if recovering {
            None
        } else {
            super::work_round::role_assignment(&state, &worker, &change, false)?
        };
        let rework = state.change.authority.read_owned(&project, |repository| {
            repository.pending_rework_worker_review(&project, &change)
        })?;
        Ok((assignment, rework))
    })
    .await?;
    let human_input = rework.as_ref().and_then(|review| {
        let overall = review.comments.overall.trim();
        let mut lines = Vec::new();
        if !overall.is_empty() {
            lines.push(overall.to_owned());
        }
        lines.extend(
            review
                .comments
                .requirements
                .iter()
                .filter_map(|(key, text)| {
                    let text = text.trim();
                    (!text.is_empty()).then(|| format!("{key}\n{text}"))
                }),
        );
        for item in &review.comments.observations {
            lines.push(format!(
                "Candidate {} · Requirement {} · Scene {}{}\\n{}",
                review.candidate_basis,
                item.requirement,
                item.scene,
                item.original
                    .as_ref()
                    .map(|v| format!(" · Original {v}"))
                    .unwrap_or_default(),
                item.comment
            ));
        }
        (!lines.is_empty()).then(|| crate::agent_runtime::PredefinedHumanInput {
            text: lines.join("\n\n"),
            task_bytes: None,
        })
    });
    let reason = round_context
        .as_ref()
        .and_then(|round| round["reason"].as_str());
    let content = match reason {
        _ if recovering => "Continue this worker task. Verify uncertain prior operation results before retrying them.".to_owned(),
        Some("reviewRejected") => "Address the formal review in context.workRound and verify the affected paths.".to_owned(),
        Some("blockersDecided") => "Continue using the saved Human decisions in context.workRound.".to_owned(),
        Some(_) => "Continue from the available work report and inspect unfinished work in the current workspace.".to_owned(),
        None => command.content.to_owned(),
    };
    let (kind, source, mut title, actor) = implementation_event(
        automatic,
        output_locale,
        &running.title,
        session.id.as_str(),
        command,
    );
    if rework.is_some() {
        title = match output_locale {
            sdable_core::session_context::OutputLocale::ZhCn => format!("返工 · {}", running.title),
            sdable_core::session_context::OutputLocale::EnUs => {
                format!("Rework · {}", running.title)
            }
        };
    }
    let result = super::agent_turn_submission::send_agent_message_inner_with_actor(
        app.clone(),
        app.state(),
        session.id.as_str().to_string(),
        session.model.clone().unwrap_or_default(),
        session.reasoning_effort.clone(),
        session.service_tier.clone(),
        content,
        Vec::new(),
        Vec::new(),
        output_locale,
        permission,
        super::startup_execution::target::turn_id(command_id)
            .as_str()
            .to_owned(),
        None,
        None,
        source,
        kind,
        Some(title),
        actor,
        Some(super::agent_turn_submission::AssignedTurn::Worker(
            admission,
            round_context,
        )),
        human_input,
    )
    .await;
    let result = match result {
        Ok(result) => result,
        Err(error) => {
            let input = ErrorInput::from(error.0);
            if crate::commands::work_round::admission::is_paused(&input) {
                return Ok(());
            }
            return Err(input.into());
        }
    };
    let receipt = app
        .state::<RegistryState>()
        .change
        .settle_implementation_turn(execution.id.as_str(), &result.turn)?;
    let _ = app.emit("sdable-action-execution-progress", &receipt);
    Ok(())
}
