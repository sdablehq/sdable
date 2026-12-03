use super::*;

fn admit_agent<'a>(
    app: &'a tauri::AppHandle,
    context: &'a mut sdable_core::change_context::ChangeContext<
        sdable_core::change_context::RunAction,
    >,
    running: &'a ChangeRecord,
    locale: sdable_core::session_context::OutputLocale,
    scene: &'a str,
    startup_owner: &'a Arc<super::super::super::command_support::ProjectExecutionStartGuard>,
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
> {
    Box::pin(
        super::super::super::projections_and_capture::establish_run_session(
            app, context, running, locale, scene, startup_owner,
        ),
    )
}

pub(in crate::commands) fn observe_original_startup(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<Option<sdable_core::action::ActionExecution>, ErrorInput> {
    let actions = state.change.authority.read_owned(project, |repository| {
        repository.startup_recovery_actions(project, change)
    })?;
    sdable_core::action::startup::unfinished_plan(&actions, project, change)
        .map(|action| action.cloned())
        .map_err(ErrorInput::message)
}

pub(in crate::commands) async fn settle_admitted(
    app: &tauri::AppHandle,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    expected_command: Option<&str>,
) -> Result<CompletedStartup, StartupFailure> {
    settle_using(app, project, change, expected_command, admit_agent).await
}

#[cfg(feature = "definition-command-test-support")]
pub(in crate::commands) async fn settle_for_probe(
    app: &tauri::AppHandle,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    admit: RecoveryAgentAdmission,
) -> Result<CompletedStartup, StartupFailure> {
    settle_using(app, project, change, None, admit).await
}

async fn publish_settled(
    app: &tauri::AppHandle,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<(), StartupFailure> {
    let publish_app = app.clone();
    let publish_project = project.clone();
    let publish_change = change.clone();
    control_plane::blocking::run("Startup recovery projection", move || {
        let state = publish_app.state::<RegistryState>();
        emit_change_projection_invalidation(&state, &publish_project);
        state.publish_change_summaries(&publish_project, std::slice::from_ref(&publish_change));
        Ok(())
    })
    .await
    .map_err(StartupFailure::from)
}

async fn settle_using(
    app: &tauri::AppHandle,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    expected_command: Option<&str>,
    admit: RecoveryAgentAdmission,
) -> Result<CompletedStartup, StartupFailure> {
    let state = app.state::<RegistryState>();
    let guard = super::super::super::command_support::begin_recovery_execution_start(
        &state, project, change,
    )
    .await?;
    let work_app = app.clone();
    let work_project = project.clone();
    let work_change = change.clone();
    let (original, current) =
        control_plane::blocking::run("Startup recovery settled facts", move || {
            let state = work_app.state::<RegistryState>();
            let original = observe_original_startup(&state, &work_project, &work_change)?
                .ok_or("No unfinished startup plan exists")?;
            let current = load_change_runtime(&state, &work_project, &work_change)?;
            Ok((original, current))
        })
        .await?;
    if !matches!(original.status, ActionStatus::Failed | ActionStatus::Active) {
        return Err(StartupFailure::message(
            "The original startup is not a recoverable failure",
        ));
    }
    if expected_command
        .is_some_and(|command| original.source_command_id.as_deref() != Some(command))
    {
        return Err(StartupFailure::message(
            "The original startup operation changed",
        ));
    }
    let settled_unstarted =
        if original.kind == ActionKey::ResumeChange && original.status == ActionStatus::Failed {
            let settle_app = app.clone();
            let settle_project = project.clone();
            let settle_change = change.clone();
            let settle_original = original.clone();
            control_plane::blocking::run("Startup recovery unstarted settlement", move || {
                let state = settle_app.state::<RegistryState>();
                abandoned::settle_unstarted_resume(
                    &state.change,
                    &settle_project,
                    &settle_change,
                    &settle_original,
                )
            })
            .await?
        } else {
            false
        };
    if settled_unstarted {
        publish_settled(app, project, change).await?;
        return Err(StartupFailure::message(
            "旧 Resume 计划未留下效果并已结束，请重新继续",
        ));
    }
    if current.change.stage == sdable_core::authority::Stage::Draft {
        let work_app = app.clone();
        let work_project = project.clone();
        let work_change = change.clone();
        let work_original = original.clone();
        let work_guard = guard.clone();
        let settled =
            control_plane::blocking::run("Observe compensated Draft startup", move || {
                let _guard = work_guard;
                let state = work_app.state::<RegistryState>();
                let source = super::super::super::workspace_resolution::registered_project_source(
                    &state,
                    &work_project,
                )?;
                state.git.execute_sync(|git| {
                    abandoned::settle_compensated_draft(
                        &state.change,
                        git,
                        &source,
                        &work_project,
                        &work_change,
                        &work_original,
                    )
                })
            })
            .await?;
        if settled {
            publish_settled(app, project, change).await?;
            return Err(StartupFailure::message(
                "旧计划未留下效果并已结束，请重新批准运行",
            ));
        }
    }
    let running_app = app.clone();
    let running_project = project.clone();
    let running_change = change.clone();
    let running_current = current.clone();
    let running_original = original.clone();
    let settled_running =
        control_plane::blocking::run("Startup recovery running settlement", move || {
            abandoned::settle_compensated_running(
                &running_app.state::<RegistryState>(),
                &running_project,
                &running_change,
                &running_current,
                &running_original,
            )
        })
        .await?;
    if settled_running {
        publish_settled(app, project, change).await?;
        return Err(StartupFailure::message(
            "旧启动计划没有可继续的外部效果，已安全结束；请重新继续或开始新的运行",
        ));
    }
    let previous = original
        .result_summary
        .as_ref()
        .and_then(crate::response::error_from_response);
    let claim_app = app.clone();
    let claim_original = original.clone();
    let claim_change = current.change.clone();
    let claimed = control_plane::blocking::run("Startup recovery owner claim", move || {
        let state = claim_app.state::<RegistryState>();
        control_plane::managed_execution::ManagedExecution::claim_original_startup_recovery_record(
            state.inner(),
            &claim_original,
            &claim_change,
        )
    })
    .await?;
    let owner =
        control_plane::managed_execution::ManagedExecution::adopt_original_startup_recovery_off_worker(
            state.inner(),
            claimed,
        )
        .await?;
    owner
        .execute_async(
            |execution| {
                Box::pin(async move {
                    recover_active(app, project, change, original, execution, guard, admit)
                        .await
                        .map_err(|failure| {
                            let failure = failure.0;
                            if let Some(mut old) = previous {
                                old.handling_failed(failure);
                                old
                            } else {
                                failure
                            }
                        })
                })
            },
            |_| (None, None),
        )
        .await
        .map_err(StartupFailure)
}
