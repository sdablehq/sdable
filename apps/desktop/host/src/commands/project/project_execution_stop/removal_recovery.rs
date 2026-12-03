use super::*;

pub(crate) async fn stop_project_removal_under_fence(
    app: tauri::AppHandle,
    project: ProjectId,
    command: String,
    recovery: Arc<crate::control_plane::project_handle::ProjectLifecycle>,
) -> Result<StopProjectExecutionResult, ErrorInput> {
    let completed = {
        let read_app = app.clone();
        let read_project = project.clone();
        let read_command = command.clone();
        let read_recovery = Arc::clone(&recovery);
        crate::control_plane::blocking::run("Project removal stop observation", move || {
            let state = read_app.state::<RegistryState>();
            state
                .change
                .authority
                .read_owned_recovery(&read_project, &read_recovery, |authority| {
                    let actions = authority.actions_for_command(&read_project, &read_command)?;
                    completed_removal_stop_from_receipts(actions, &read_command)
                })
        })
        .await?
    };
    if let Some(completed) = completed {
        return Ok(completed);
    }
    let context = control_plane::RemovalReceiptContext::new(
        app.clone(),
        project.clone(),
        Arc::clone(&recovery),
    );
    let owner = control_plane::managed_execution::ManagedExecution::begin_removal_stop_all(
        &context,
        project.clone(),
        command.clone(),
        stop_all_execution_plan(),
    )
    .await?;
    owner
        .execute_stop_all_async(move |owner| {
            Box::pin(async move {
                stop_project_execution_body(
                    app,
                    project.as_str().to_owned(),
                    command,
                    ProjectStopMode::Existing,
                    Some(owner),
                    None,
                    Some(recovery),
                )
                .await
                .map_err(|error| {
                    sdable_core::error::ErrorScope::named("stop_project_execution").capture(error)
                })
            })
        })
        .await
        .map_err(Into::into)
}

#[cfg(test)]
pub(crate) fn completed_removal_stop(
    actions: &sdable_core::action::ActionStore,
    project: &ProjectId,
    command: &str,
) -> Result<Option<StopProjectExecutionResult>, ErrorInput> {
    completed_removal_stop_from_receipts(actions.executions_for_project(project), command)
}

fn completed_removal_stop_from_receipts(
    actions: Vec<sdable_core::action::ActionExecution>,
    command: &str,
) -> Result<Option<StopProjectExecutionResult>, ErrorInput> {
    let mut completed = actions.into_iter().filter(|action| {
        action.kind == sdable_core::action::ActionKey::StopAll
            && action.source_command_id.as_deref() == Some(command)
            && action.status == sdable_core::action::ActionStatus::Completed
    });
    let first = completed.next();
    if completed.next().is_some() {
        return Err("Multiple completed StopAll receipts claim the original removal".into());
    }
    first
        .map(|completed| {
            let summary = completed
                .result_summary
                .ok_or("Completed removal StopAll has no original result")?;
            serde_json::from_value(summary).map_err(ErrorInput::source)
        })
        .transpose()
}
