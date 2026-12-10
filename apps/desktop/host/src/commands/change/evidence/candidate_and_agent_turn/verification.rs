use super::*;

use sdable_core::{
    action::{ActionExecution, ActionExecutionId, ActionStatus},
    error::ScopedError,
};
use std::{
    panic::AssertUnwindSafe,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

enum Preparation {
    Recorded(ActionExecution),
    Run {
        action_execution: ActionExecution,
        gate_command: Command,
        workspace: std::path::PathBuf,
    },
}

pub(in crate::commands) async fn verify_candidate_result(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    command_id: String,
) -> Result<ActionExecution, ErrorInput> {
    let project = ProjectId::from(project_id.clone());
    let change = sdable_core::authority::ChangeId::from(change_id.clone());
    let action = ActionExecutionId::from(format!("verify-candidate:{command_id}"));
    let admitted = Arc::new(AtomicBool::new(false));
    let outcome = crate::response::unwind::future(
        "verify_candidate",
        AssertUnwindSafe(run(
            app.clone(),
            project_id,
            change_id,
            command_id,
            Arc::clone(&admitted),
        )),
    )
    .await
    .map_err(ErrorInput::from)
    .and_then(std::convert::identity);
    match outcome {
        Ok(action) => Ok(action),
        Err(error)
            if !admitted.load(Ordering::Acquire)
                && crate::git::GitMaterialError::material_change(&error).is_some() =>
        {
            Err(error)
        }
        Err(error) => {
            let mut primary = ErrorScope::named("candidateGateExecutionFailed").capture(error);
            primary.context["projectId"] = project.as_str().into();
            primary.context["actionExecutionId"] = action.as_str().into();
            let source = primary.clone();
            let handling = control_plane::blocking::run("Candidate gate interruption", move || {
                let state = app.state::<RegistryState>();
                if let Some(stored) = observe_failure(
                    &state.change,
                    &project,
                    &change,
                    &action,
                    admitted.load(Ordering::Acquire),
                    &source,
                )? {
                    publish(&state, &stored);
                }
                Ok(())
            })
            .await;
            primary = retain_failure(primary, handling);
            crate::runtime_log::host_diagnostics::record(&mut primary);
            Err(primary.into())
        }
    }
}

async fn run(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    command_id: String,
    admitted: Arc<AtomicBool>,
) -> Result<ActionExecution, ErrorInput> {
    let worker_app = app.clone();
    let prepared = control_plane::blocking::run("Candidate gate preparation", move || {
        prepare(
            &worker_app.state::<RegistryState>(),
            project_id,
            change_id,
            command_id,
            &admitted,
        )
    })
    .await?;
    let (action_execution, gate_command, workspace) = match prepared {
        Preparation::Recorded(prior) => return Ok(prior),
        Preparation::Run {
            action_execution,
            gate_command,
            workspace,
        } => (action_execution, gate_command, workspace),
    };
    let outcome = control_plane::process::output_with_timeout_async(
        gate_command,
        std::time::Duration::from_secs(30 * 60),
        "Candidate gate",
    )
    .await
    .map_err(|error| ErrorScope::named("candidateGateExecutionFailed").capture(error));
    let primary = outcome.as_ref().err().cloned();
    let reporter = app.clone();
    let result = control_plane::blocking::run("Candidate gate settlement", move || {
        let state = app.state::<RegistryState>();
        let result = outcome.map_err(ErrorInput::from).and_then(|output| {
            let attempt = action_execution
                .attempt_id
                .as_ref()
                .ok_or("Candidate gate has no Attempt")?;
            let material = state.git.execute_sync(|git| {
                git.material_fingerprint(&workspace).map_err(ErrorInput::source)
            })?;
            let current = attempt_verification_basis(
                &state,
                &action_execution.project_id,
                attempt,
                material,
            )?;
            crate::git::GitMaterialError::check_material_basis(
                action_execution
                    .material_basis
                    .as_deref()
                    .ok_or("Candidate gate has no material basis")?,
                &current,
                "Verification basis changed while the Candidate gate was running",
            )
            .map_err(ErrorInput::source)?;
            Ok(output)
        });
        let stored = settle(&state.change, action_execution, result)?;
        publish(&state, &stored);
        Ok(stored)
    })
    .await;
    match (result, primary) {
        (Err(handling), Some(primary)) => Err(retain_failure(primary, Err(handling)).into()),
        (Ok(stored), Some(primary)) => {
            crate::control_plane::task_supervisor::report(&reporter, primary);
            Ok(stored)
        }
        (result, _) => result,
    }
}

fn publish(state: &RegistryState, action: &ActionExecution) {
    let _ = state.action_journal.append(action);
    let _ = state
        .app_handle
        .emit("sdable-action-execution-progress", action);
}

fn retain_failure(mut primary: ScopedError, handling: Result<(), ErrorInput>) -> ScopedError {
    if let Err(handling) = handling {
        primary.handling_failed(ErrorScope::named("errorHandlingFailed").capture(handling));
    }
    primary
}

fn observe_failure(
    controller: &control_plane::change::ChangeController,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    action: &ActionExecutionId,
    admitted: bool,
    primary: &ScopedError,
) -> Result<Option<ActionExecution>, ErrorInput> {
    if !admitted {
        return Ok(None);
    }
    let Some(current) = controller
        .action_snapshot(project, &ActionReadScope::Execution(action.clone()))?
        .execution(action)
        .cloned()
    else {
        return Ok(None);
    };
    if current.kind != sdable_core::action::ActionKey::VerifyCandidate
        || &current.project_id != project
        || current.change_id.as_ref() != Some(change)
    {
        return Err("Verify Candidate receipt identity changed before settlement".into());
    }
    if current.status != ActionStatus::Active {
        return Ok(None);
    }
    settle(controller, current, Err(primary.clone().into())).map(Some)
}

#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous ACP ToolGateway thread is the runtime bridge"
)]
pub(in crate::commands) fn verify_candidate_blocking(
    state: &RegistryState,
    project_id: String,
    change_id: String,
    command_id: String,
) -> Result<agents::ToolOutcome, ErrorInput> {
    tauri::async_runtime::block_on(verify_candidate_result(
        state.app_handle.clone(),
        project_id,
        change_id,
        command_id,
    ))
    .and_then(mcp_outcome)
}

fn mcp_outcome(action: ActionExecution) -> Result<agents::ToolOutcome, ErrorInput> {
    let value = serde_json::to_value(&action).map_err(ErrorInput::from)?;
    if let Some(summary) = action.result_summary.as_ref().filter(|summary| {
        action.status == ActionStatus::Cancelled && summary["reason"] == "basisChanged"
    }) && let Some(instruction) = summary["instruction"].as_str()
    {
        let detail = action.result_reason.as_deref().unwrap_or("Git material changed");
        return Ok(agents::ToolOutcome::success(
            format!("{detail}. {instruction}"),
            value,
        ));
    }
    Ok(value.into())
}

fn prepare(
    state: &RegistryState,
    project_id: String,
    change_id: String,
    command_id: String,
    admitted: &AtomicBool,
) -> Result<Preparation, ErrorInput> {
    let project_id = ProjectId::from(project_id);
    ensure_registered_project(&state, &project_id)?;
    let change_id = sdable_core::authority::ChangeId::from(change_id);
    let execution_id =
        sdable_core::action::ActionExecutionId::from(format!("verify-candidate:{command_id}"));
    if let Some(prior) = state
        .change
        .action_receipts(&project_id, &execution_id)?
        .execution(&execution_id)
        .cloned()
    {
        if prior.kind != sdable_core::action::ActionKey::VerifyCandidate
            || prior.project_id != project_id
            || prior.change_id.as_ref() != Some(&change_id)
        {
            return Err("Verify Candidate command identity belongs to another Change".into());
        }
        if prior.status == sdable_core::action::ActionStatus::Active {
            return Err("Verify Candidate command is already running".into());
        }
        return Ok(Preparation::Recorded(prior));
    }
    let source_path = registered_project_source(&state, &project_id)?;
    let runtime = load_bound_running_runtime(state, &project_id, &change_id)?;
    let attempt = runtime
        .attempt
        .as_ref()
        .filter(|attempt| attempt.state == sdable_core::authority::AttemptState::Bound)
        .ok_or_else(|| "Running Change has no bound Attempt")?;
    let attempt_id = attempt.id.clone();
    let worktree_path = state
        .git
        .execute_sync(|git| verified_change_workspace(git, &source_path, &runtime.change))?
        .path;
    let configured_gate = state
        .change
        .gate_configuration(&project_id)?
        .gate(&project_id)
        .ok_or_else(|| "project has no configured Candidate gate")?;
    let node_basis = node_execution_basis_blocking(&state)?;
    let gate = configured_gate.bind_runtime(&node_basis.digest);
    let material_basis = attempt_verification_basis(
        &state,
        &project_id,
        &attempt_id,
        state.git.execute_sync(|git| {
            git.material_fingerprint(&worktree_path)
                .map_err(ErrorInput::source)
        })?,
    )?;
    let session_id = runtime
        .sessions
        .first()
        .map(|session| &session.session.id)
        .ok_or_else(|| "Verify Candidate requires a bound Change session")?;
    let mut gate_command = Command::new(&gate.command[0]);
    gate_command
        .args(&gate.command[1..])
        .current_dir(&worktree_path);
    node_basis
        .configure_command(&mut gate_command)
        .map_err(sdable_core::error::ErrorInput::message)?;
    let now_ms = control_plane::now_ms()?;
    let action_execution = state.change.admit_candidate_verification(
        &runtime.change,
        session_id,
        &command_id,
        &material_basis,
        &gate.configuration_basis,
        now_ms,
    )?;
    admitted.store(true, Ordering::Release);
    publish(state, &action_execution);
    Ok(Preparation::Run {
        action_execution,
        gate_command,
        workspace: worktree_path,
    })
}

fn settle(
    controller: &control_plane::change::ChangeController,
    action: ActionExecution,
    outcome: Result<std::process::Output, ErrorInput>,
) -> Result<ActionExecution, ErrorInput> {
    controller.settle_candidate_verification(&action.id, action.revision, outcome)
}

#[cfg(test)]
mod tests;
