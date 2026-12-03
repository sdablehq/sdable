use super::*;
mod human_start;

pub(crate) async fn play(
    app: &tauri::AppHandle,
    project: ProjectId,
    change: sdable_core::authority::ChangeId,
) -> Result<WorkflowControl, ErrorInput> {
    let _advance = lock_change(app, &project, &change).await?;
    let state = app.state::<RegistryState>();
    let record = state.change.authority.read_owned(&project, |repository| {
        repository
            .change(&project, &change)
            .map_err(ErrorInput::from)
    })?;
    if record.stage == sdable_core::authority::Stage::Running
        && let Some(reason) = advance_block_reason(&state, &project, &change)?
    {
        let control = commit_workflow_control(&state, &project, || {
            WorkflowControl::paused(change.clone(), reason, now())
        })?;
        super::observation::wake_work_round_summary(&state, &project, &change);
        return Ok(control);
    }
    commit_workflow_control(&state, &project, || {
        WorkflowControl::playing(change.clone(), now())
    })?;
    super::executor_wait::clear_after_dispatch(app, &project, &change);
    super::observation::wake_work_round_summary(&state, &project, &change);
    reconciliation::advance(app, &project, &change).await?;
    workflow_control(&state, &project, &change)?
        .ok_or_else(|| ErrorInput::message("WorkRound playback control disappeared"))
}

pub(super) async fn observe_changes(
    app: &tauri::AppHandle,
    project: &ProjectId,
    exact: Option<sdable_core::authority::ChangeId>,
) -> Result<(), ErrorInput> {
    let mut after = String::new();
    loop {
        let read_app = app.clone();
        let read_project = project.clone();
        let cursor = after.clone();
        let exact_id = exact.clone();
        let ids = control_plane::blocking::run("WorkRound advance observation", move || {
            let state = read_app.state::<RegistryState>();
            match exact_id {
                Some(id) => Ok(vec![id]),
                None => state
                    .change
                    .authority
                    .read_owned(&read_project, |repository| {
                        repository.running_change_ids_page(&read_project, &cursor, 200)
                    }),
            }
        })
        .await?;
        if ids.is_empty() {
            break;
        }
        for change in &ids {
            let _advance = lock_change(app, project, change).await?;
            reconciliation::advance(app, project, change).await?;
        }
        if exact.is_some() {
            break;
        }
        after = ids.last().expect("nonempty page").as_str().to_owned();
    }
    Ok(())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkRoundStartup {
    expected_revision: u64,
    output_locale: sdable_core::session_context::OutputLocale,
}

#[derive(Debug, serde::Serialize)]
#[serde(untagged)]
pub(crate) enum PlaybackResult {
    Control(WorkflowControl),
    Startup(crate::commands::startup_execution::StartupOutcome<crate::ResumeChangeExecutionResult>),
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum WorkRoundPlayRoute {
    Play,
    Resume,
    RecoverStartup,
}

#[tauri::command(root = "crate")]
pub(crate) async fn get_work_round_play_route(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
) -> Result<WorkRoundPlayRoute, crate::response::CommandError> {
    crate::command_error_scope!("set_work_round_playback", async {
        crate::control_plane::blocking::run("Resolve WorkRound Play", move || {
            let project = ProjectId::from(project_id);
            let change = sdable_core::authority::ChangeId::from(change_id);
            let state = app.state::<RegistryState>();
            ensure_registered_project(&state, &project)?;
            state.change.authority.read_owned(&project, |repository| {
                repository.with_read_snapshot(|repository| {
                    let needs_resume = repository.running_change_needs_resume(&project, &change)?;
                    let plans = repository.startup_recovery_actions(&project, &change)?;
                    use sdable_core::action::startup::{PlanActivity, plan_activity};
                    if matches!(
                        plan_activity(&plans, &project, &change),
                        PlanActivity::Interrupted | PlanActivity::Decision
                    ) {
                        Ok(WorkRoundPlayRoute::RecoverStartup)
                    } else if needs_resume {
                        Ok(WorkRoundPlayRoute::Resume)
                    } else {
                        Ok(WorkRoundPlayRoute::Play)
                    }
                })
            })
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub async fn set_work_round_playback(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    playing: bool,
    command_id: String,
    startup: Option<WorkRoundStartup>,
) -> Result<PlaybackResult, crate::response::CommandError> {
    let Some(startup) = startup else {
        return set_work_round_control(app, project_id, change_id, playing, command_id)
            .await
            .map(PlaybackResult::Control);
    };
    crate::command_error_scope!("set_work_round_playback", async {
        if !playing {
            return Err("WorkRound startup requires a Play request".into());
        }
        let state = app.state::<RegistryState>();
        let project = ProjectId::from(project_id.clone());
        let change = sdable_core::authority::ChangeId::from(change_id.clone());
        let before = workflow_control(&state, &project, &change)?;
        let result = crate::commands::execution_and_acceptance::resume_change_execution_result(
            app.clone(),
            project_id,
            change_id,
            startup.expected_revision,
            startup.output_locale,
            command_id.clone(),
        )
        .await
        .map_err(|error| ErrorInput::from(error.0))?;
        if let crate::commands::startup_execution::StartupOutcome::Started(started) = &result {
            finish_startup_play(&app, &project, &change, before, started, &command_id);
        }
        Ok(PlaybackResult::Startup(result))
    })
}

pub(in crate::commands) fn finish_startup_play(
    app: &tauri::AppHandle,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    before: Option<WorkflowControl>,
    started: &crate::ResumeChangeExecutionResult,
    command_id: &str,
) {
    let state = app.state::<RegistryState>();
    let control = state.change.authority.write_owned(project, |repository| {
        let current = repository.change(project, change)?;
        if current.stage != sdable_core::authority::Stage::Running
            || current.revision != started.change.revision
            || repository.read_workflow_control(project, change)? != before
        {
            return Ok(None);
        }
        let control = WorkflowControl::playing(change.clone(), now());
        repository.save_workflow_control(project, &control)?;
        Ok(Some(control))
    });
    match control {
        Ok(Some(control)) => {
            control_plane::projection_events::emit_work_round_control(&state, project, &control);
            super::observation::wake_work_round_summary(&state, project, change);
            super::observe_work_round_release(
                app.clone(),
                started.session_id.clone(),
                crate::commands::startup_execution::target::turn_id(command_id),
            );
        }
        Ok(None) => {}
        Err(error) => control_plane::task_supervisor::report(
            app,
            sdable_core::error::ErrorScope::named("set_work_round_playback").capture(error),
        ),
    }
}

pub(crate) async fn set_work_round_control(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    playing: bool,
    command_id: String,
) -> Result<WorkflowControl, crate::response::CommandError> {
    crate::command_error_scope!("set_work_round_playback", async {
        let project = ProjectId::from(project_id);
        let change = sdable_core::authority::ChangeId::from(change_id);
        let state = app.state::<RegistryState>();
        ensure_registered_project(&state, &project)?;
        let control = if playing {
            human_start::play(&app, &project, &change, &command_id).await?
        } else {
            let _advance = lock_change(&app, &project, &change).await?;
            let control = admission::pause(
                &state.execution_registry,
                &state.change.authority,
                &project,
                &change,
            )?;
            super::executor_wait::clear_registration(&state, &project, &change);
            super::executor_wait::complete_startup_resume(&state, &project, &change);
            control_plane::projection_events::emit_work_round_control(&state, &project, &control);
            super::observation::wake_work_round_summary(&state, &project, &change);
            control
        };
        Ok(control)
    })
}
