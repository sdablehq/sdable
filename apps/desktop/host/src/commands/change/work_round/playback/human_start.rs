use super::*;
use sdable_core::orchestration::{OperationState, OrchestrationOperation};

pub(super) async fn play(
    app: &tauri::AppHandle,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    command: &str,
) -> Result<WorkflowControl, ErrorInput> {
    if command.trim().is_empty() {
        return Err("WorkRound playback requires a source command identity".into());
    }
    let state = app.state::<RegistryState>();
    let (owner, operation, replay) = state.change.authority.write_owned(project, |repository| {
        let owner = crate::commands::orchestration::human_play::claim(
            &state.orchestration_drivers,
            project,
            change,
        )?;
        let operation = if repository.change(project, change)?.stage
            == sdable_core::authority::Stage::Running
        {
            repository.orchestration().begin_human_start(
                project,
                change,
                command,
                now(),
                "humanWorkRoundPlay",
            )?
        } else {
            None
        };
        let replay = if owner.is_none() {
            Some(
                repository
                    .read_workflow_control(project, change)?
                    .ok_or_else(|| {
                        ErrorInput::message("Recorded Human play has no WorkRound control")
                    })?,
            )
        } else {
            None
        };
        Ok((owner, operation, replay))
    })?;
    if let Some(control) = replay {
        return Ok(control);
    }
    if operation.is_some() {
        crate::commands::orchestration::wake(&state, project);
    }
    let result = play_owned(app, project, change, command, operation).await;
    drop(owner);
    crate::commands::orchestration::wake(&state, project);
    result
}

async fn play_owned(
    app: &tauri::AppHandle,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    command: &str,
    operation: Option<OrchestrationOperation>,
) -> Result<WorkflowControl, ErrorInput> {
    let state = app.state::<RegistryState>();
    if let Some(operation) = operation.as_ref() {
        if !operation.state.unsettled() || command_completed(operation, command) {
            return workflow_control(&state, project, change)?.ok_or_else(|| {
                ErrorInput::message("Recorded Human play has no WorkRound control")
            });
        }
        if operation
            .result
            .as_ref()
            .and_then(|r| r.get("pendingCommand"))
            .and_then(serde_json::Value::as_str)
            == Some(command)
        {
            return Err("Original Human play outcome is unknown; inspect its WorkRound facts before a new explicit play".into());
        }
        let before = workflow_control(&state, project, change)?;
        let mut result = operation
            .result
            .clone()
            .unwrap_or_else(|| serde_json::json!({}));
        result["pendingCommand"] = command.into();
        result["controlBefore"] = serde_json::to_value(before)?;
        save_result(&state, project, operation, OperationState::Unknown, result)?;
    }
    match super::play(app, project.clone(), change.clone()).await {
        Ok(control) => {
            if let Some(operation) = operation.as_ref() {
                let mut result = operation
                    .result
                    .clone()
                    .unwrap_or_else(|| serde_json::json!({}));
                let receipts = result
                    .as_object_mut()
                    .ok_or("Human play result must be an object")?
                    .entry("completedCommands")
                    .or_insert_with(|| serde_json::json!([]));
                receipts
                    .as_array_mut()
                    .ok_or("Human play receipts must be an array")?
                    .push(command.into());
                result.as_object_mut().unwrap().remove("pendingCommand");
                result.as_object_mut().unwrap().remove("controlBefore");
                save_result(&state, project, operation, OperationState::Accepted, result)?;
            }
            Ok(control)
        }
        Err(error) => {
            if let Some(operation) = operation.as_ref() {
                return Err(record_failed_start(
                    &state, project, operation, command, error,
                ));
            }
            Err(error)
        }
    }
}

fn command_completed(operation: &OrchestrationOperation, command: &str) -> bool {
    operation
        .result
        .as_ref()
        .and_then(|r| r.get("completedCommands"))
        .and_then(serde_json::Value::as_array)
        .is_some_and(|ids| ids.iter().any(|id| id.as_str() == Some(command)))
}

fn save_result(
    state: &RegistryState,
    project: &ProjectId,
    operation: &OrchestrationOperation,
    status: OperationState,
    result: serde_json::Value,
) -> Result<(), ErrorInput> {
    state.change.authority.write_owned(project, |repository| {
        repository
            .orchestration()
            .settle_orchestration_operation(project, &operation.id, status, Some(result))
            .map_err(ErrorInput::from)
    })
}

fn record_failed_start(
    state: &RegistryState,
    project: &ProjectId,
    operation: &OrchestrationOperation,
    command: &str,
    error: ErrorInput,
) -> ErrorInput {
    let mut primary = sdable_core::error::ErrorScope::named("agentToolFailed").capture(error);
    let result = serde_json::json!({"reason":"workerStartFailed", "pendingCommand":command,
        "completedCommands":operation.result.as_ref().and_then(|r|r.get("completedCommands")).cloned().unwrap_or_else(||serde_json::json!([])),
        "error":crate::response::AppResponse::failure(sdable_core::session_context::OutputLocale::ZhCn, primary.clone())});
    let handling = state.change.authority.write_owned(project, |repository| {
        repository
            .orchestration()
            .settle_orchestration_operation(
                project,
                &operation.id,
                OperationState::Unknown,
                Some(result),
            )
            .map_err(ErrorInput::from)
    });
    if let Err(handling) = handling {
        primary.handling_failed(
            sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
        );
    }
    primary.into()
}
