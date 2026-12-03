use sdable_core::{
    ProjectId,
    action::{ActionActor, ActionExecution, ActionKey, ActionStatus, ActionStepStatus},
    authority::{AttemptId, ChangeId, CommandId, Stage},
    error::ErrorInput,
};

pub(in crate::commands::startup_execution) fn settle_unstarted_resume(
    controller: &crate::control_plane::change::ChangeController,
    project: &ProjectId,
    change: &ChangeId,
    original: &ActionExecution,
) -> Result<bool, ErrorInput> {
    if original.kind != ActionKey::ResumeChange {
        return Ok(false);
    }
    let command = original
        .source_command_id
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .ok_or("Original Resume command is missing; retain the plan")?;
    let revision = original
        .result_summary
        .as_ref()
        .and_then(|v| v.get("startupRequest"))
        .and_then(|v| v.get("expectedRevision"))
        .and_then(|v| v.as_u64())
        .ok_or("Original Resume revision is missing; retain the plan")?;
    controller.authority.write_owned(project, |authority| {
        let current = authority.change(project, change)?;
        let actions = authority.startup_recovery_actions(project, change)?;
        if authority
            .definition_revision_result(
                project,
                change,
                &CommandId::from(format!("{command}:resume")),
            )?
            .is_some()
        {
            return Ok(false);
        }
        if original.project_id != *project
            || original.change_id.as_ref() != Some(change)
            || original.actor != ActionActor::Human
            || original.status != ActionStatus::Failed
            || original.attempt_id.is_some()
            || original.session_id.is_some()
            || !original.outputs.is_empty()
            || original.error_code.is_none()
            || original
                .result_summary
                .as_ref()
                .is_some_and(|v| v.get("startupResult").is_some())
            || current.stage != Stage::Running
            || current.revision != revision
            || current.execution_state != sdable_core::authority::ExecutionState::Idle
            || actions.iter().find(|action| action.id == original.id) != Some(original)
            || sdable_core::action::startup::unfinished_plan(&actions, project, change)
                .map_err(ErrorInput::message)?
                .map(|a| &a.id)
                != Some(&original.id)
        {
            return Err("Original Resume basis or effect is unknown; retain the plan".into());
        }
        sdable_core::action::startup::validate_execution(&original.steps)
            .map_err(ErrorInput::message)?;
        let preflight = original
            .steps
            .iter()
            .find(|s| s.key == "preflight")
            .ok_or("Original preflight is missing")?;
        if preflight.parent_key.is_some()
            || preflight.status != ActionStepStatus::Failed
            || preflight.started_at_ms.is_none()
            || preflight.finished_at_ms.is_none()
            || preflight.diagnostic.is_none()
            || original
                .steps
                .iter()
                .filter(|s| s.key != "preflight")
                .any(|s| {
                    s.parent_key.is_some()
                        || s.status != ActionStepStatus::Pending
                        || s.started_at_ms.is_some()
                        || s.finished_at_ms.is_some()
                        || s.diagnostic.is_some()
                })
        {
            return Err(
                "Original Resume effects are not proven unexecuted; retain the plan".into(),
            );
        }
        let at = crate::control_plane::now_ms()?;
        authority.update_action(
            project,
            &original.id,
            Some(original.revision),
            at,
            |action| {
                if action != original {
                    return Err("Original Resume changed before settlement".into());
                }
                action.status = ActionStatus::Cancelled;
                action.recoverable = false;
                for step in action.steps.iter_mut().filter(|s| s.key != "preflight") {
                    step.status = ActionStepStatus::Skipped;
                    step.finished_at_ms = Some(at);
                    step.detail = Some("原启动在此步骤执行前已安全结束".into());
                }
                Ok(())
            },
        )?;
        Ok(true)
    })
}

pub(in crate::commands::startup_execution) fn compensated_attempt(
    kind: ActionKey,
    command: &str,
    current_attempt: Option<&AttemptId>,
) -> Option<AttemptId> {
    match kind {
        ActionKey::ApproveAndRun => Some(AttemptId::from(format!("attempt:{command}"))),
        ActionKey::ResumeChange => current_attempt.cloned(),
        _ => None,
    }
}

pub(in crate::commands::startup_execution) fn settle_compensated_running(
    state: &crate::RegistryState,
    project: &ProjectId,
    change: &ChangeId,
    current: &sdable_core::change_runtime::ChangeRuntime,
    original: &ActionExecution,
) -> Result<bool, ErrorInput> {
    use sdable_core::runtime::ServiceRuntimeState;
    if current.change.stage != Stage::Running {
        return Ok(false);
    }
    if !matches!(
        original.kind,
        ActionKey::ApproveAndRun | ActionKey::ResumeChange
    ) || original.actor != ActionActor::Human
        || original.status != ActionStatus::Failed
        || !original.outputs.is_empty()
        || original.error_code.is_none()
        || original
            .source_command_id
            .as_deref()
            .is_none_or(|value| value.trim().is_empty())
        || original
            .result_summary
            .as_ref()
            .is_some_and(|value| value.get("startupResult").is_some())
        || original
            .result_summary
            .as_ref()
            .is_some_and(|value| value.get("startupCompensation").is_some())
        || current.change.execution_state != sdable_core::authority::ExecutionState::Idle
    {
        return Ok(false);
    }
    let command = original
        .source_command_id
        .as_deref()
        .expect("checked above");
    let attempt = compensated_attempt(original.kind, command, current.change.attempt_id.as_ref())
        .ok_or("Original startup Attempt is missing; retain the plan")?;
    if original
        .attempt_id
        .as_ref()
        .is_some_and(|recorded| recorded != &attempt)
        || current.change.attempt_id.as_ref() != Some(&attempt)
    {
        return Ok(false);
    }
    let request = original
        .result_summary
        .as_ref()
        .and_then(|summary| summary.get("startupRequest"))
        .ok_or("Original startup request is missing; retain the plan")?;
    if request
        .get("expectedRevision")
        .and_then(serde_json::Value::as_u64)
        .is_none()
    {
        return Ok(false);
    }
    sdable_core::action::startup::validate_execution(&original.steps)
        .map_err(ErrorInput::message)?;
    if original.steps.iter().any(|step| {
        step.status == ActionStepStatus::Active
            || (step.started_at_ms.is_some() && step.finished_at_ms.is_none())
    }) {
        return Ok(false);
    }
    let turn = super::super::target::turn_id(command);
    if state
        .sessions
        .read_turn_in_project(project, &turn)?
        .is_some()
    {
        return Ok(false);
    }
    let root = state
        .project_preview_runtime(project)
        .map_err(ErrorInput::message)?;
    if crate::workspace_tilt::active_generation(&root, project, &attempt)? {
        return Ok(false);
    }
    let bindings = state
        .runtime
        .snapshot(project)?
        .bindings_for_attempt(&attempt);
    if bindings.iter().any(|binding| {
        !matches!(
            binding.state,
            ServiceRuntimeState::Stopped | ServiceRuntimeState::Failed
        )
    }) {
        return Ok(false);
    }
    let actions = state.change.authority.read_owned(project, |authority| {
        authority.startup_recovery_actions(project, change)
    })?;
    if actions.iter().find(|action| action.id == original.id) != Some(original)
        || sdable_core::action::startup::unfinished_plan(&actions, project, change)
            .map_err(ErrorInput::message)?
            .map(|action| &action.id)
            != Some(&original.id)
    {
        return Ok(false);
    }
    let at = crate::control_plane::now_ms()?;
    let compensation = serde_json::json!({
        "kind": "agentTurnNotAdmitted",
        "turnId": turn.as_str(),
        "attemptId": attempt.as_str(),
    });
    state.change.authority.write_owned(project, |authority| {
        authority.update_action(
            project,
            &original.id,
            Some(original.revision),
            at,
            |action| {
                if action != original {
                    return Err("Original startup changed before settlement".into());
                }
                settle_compensated_action(action, compensation.clone(), at)
            },
        )
    })?;
    Ok(true)
}

fn settle_compensated_action(
    action: &mut ActionExecution,
    compensation: serde_json::Value,
    at: u64,
) -> Result<(), ErrorInput> {
    action.status = ActionStatus::Cancelled;
    action.recoverable = false;
    action
        .result_summary
        .get_or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .ok_or("Original startup summary is not an object")?
        .insert("startupCompensation".into(), compensation);
    for step in action.steps.iter_mut().filter(|step| {
        matches!(
            step.status,
            ActionStepStatus::Pending | ActionStepStatus::Active
        )
    }) {
        step.status = ActionStepStatus::Skipped;
        step.finished_at_ms = Some(at);
        step.detail = Some("原启动失败后未发现外部效果或已接纳的 Agent Turn，已安全结束".into());
    }
    if !sdable_core::action::startup::is_safely_settled_compensated_startup(action) {
        return Err("Original startup cannot be safely settled".into());
    }
    Ok(())
}

pub(in crate::commands::startup_execution) fn settle_compensated_draft(
    controller: &crate::control_plane::change::ChangeController,
    git: &crate::git::GitSession,
    source: &std::path::Path,
    project: &ProjectId,
    change: &ChangeId,
    original: &ActionExecution,
) -> Result<bool, ErrorInput> {
    controller.authority.write_owned(project, |authority| {
        let current_change = authority.change(project, change)?;
        if current_change.stage != Stage::Draft {
            return Ok(false);
        }
        let command = original
            .source_command_id
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .ok_or("Original startup command is missing; retain the plan")?;
        if original.project_id != *project
            || original.change_id.as_ref() != Some(change)
            || original.kind != ActionKey::ApproveAndRun
            || original.actor != ActionActor::Human
            || original.status != ActionStatus::Failed
            || original.attempt_id.is_some()
            || original.session_id.is_some()
            || !original.outputs.is_empty()
            || original.error_code.is_none()
            || current_change.frozen_definition.is_some()
            || current_change.attempt_id.is_some()
            || current_change.workspace.state != sdable_core::authority::WorkspaceState::Planned
        {
            return Err("Original Draft startup basis is unknown; retain the plan".into());
        }
        let request = original
            .result_summary
            .as_ref()
            .and_then(|summary| summary.get("startupRequest"))
            .ok_or("Original startup request is missing; retain the plan")?;
        if original
            .result_summary
            .as_ref()
            .is_some_and(|summary| summary.get("startupResult").is_some())
        {
            return Err("Original startup records a result; retain the plan".into());
        }
        let revision = request
            .get("expectedRevision")
            .and_then(|value| value.as_u64())
            .ok_or("Original startup revision is missing; retain the plan")?;
        let commit = request
            .get("expectedCommit")
            .and_then(|value| value.as_str())
            .filter(|value| !value.trim().is_empty() && *value == value.trim())
            .ok_or("Original startup commit is missing; retain the plan")?;
        if current_change.revision != revision {
            return Err("Original Draft revision changed; retain the plan".into());
        }
        sdable_core::action::startup::validate_execution(&original.steps)
            .map_err(ErrorInput::message)?;
        let preflight = original
            .steps
            .iter()
            .find(|step| step.key == "preflight")
            .ok_or("Original preflight is missing")?;
        if preflight.parent_key.is_some()
            || preflight.status != ActionStepStatus::Failed
            || preflight.started_at_ms.is_none()
            || preflight.finished_at_ms.is_none()
            || preflight.diagnostic.is_none()
            || original
                .steps
                .iter()
                .filter(|step| step.key != "preflight")
                .any(|step| {
                    step.parent_key.is_some()
                        || step.status != ActionStepStatus::Pending
                        || step.started_at_ms.is_some()
                        || step.finished_at_ms.is_some()
                        || step.diagnostic.is_some()
                })
        {
            return Err(
                "Original startup effects are not proven unexecuted; retain the plan".into(),
            );
        }
        let actions = authority.startup_recovery_actions(project, change)?;
        if actions.iter().find(|action| action.id == original.id) != Some(original)
            || sdable_core::action::startup::unfinished_plan(&actions, project, change)
                .map_err(ErrorInput::message)?
                .map(|action| &action.id)
                != Some(&original.id)
            || authority
                .definition_revision_result(
                    project,
                    change,
                    &CommandId::from(format!("{command}:start")),
                )?
                .is_some()
            || authority
                .attempt(&AttemptId::from(format!("attempt:{command}")))?
                .is_some()
        {
            return Err(
                "Original startup action or authority result changed; retain the plan".into(),
            );
        }
        let workspace = current_change
            .workspace
            .id
            .as_ref()
            .ok_or("Original Workspace identity is missing")?;
        let basis = sdable_core::git_material::WorkspaceCleanupBasis {
            workspace_id: workspace.as_str().to_owned(),
            common_directory: git
                .git_common_directory(source)
                .map_err(ErrorInput::source)?,
            commit: commit.to_owned(),
        };
        git.verify_exact_commit(source, commit)
            .map_err(ErrorInput::source)?;
        git.verify_workspace_removed_with_basis(source, &basis)
            .map_err(ErrorInput::source)?;
        let at = crate::control_plane::now_ms()?;
        authority.update_action(
            project,
            &original.id,
            Some(original.revision),
            at,
            |action| {
                if action != original {
                    return Err("Original startup changed before settlement".into());
                }
                action.status = ActionStatus::Cancelled;
                action.recoverable = false;
                for step in &mut action.steps {
                    if step.key != "preflight" {
                        step.status = ActionStepStatus::Skipped;
                        step.finished_at_ms = Some(at);
                        step.detail = Some("原启动在此步骤执行前已安全结束".into());
                    }
                }
                if !sdable_core::action::startup::is_safely_settled_draft(action) {
                    return Err("Original startup cannot be safely settled".into());
                }
                Ok(())
            },
        )?;
        Ok(true)
    })
}

#[cfg(test)]
mod tests;
