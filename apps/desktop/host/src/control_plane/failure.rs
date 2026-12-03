use crate::response::AppResponse;
use sdable_core::error::ErrorInput;
use sdable_core::session_context::OutputLocale;
use sdable_core::{
    action::{ActionExecution, ActionStatus, ActionStepStatus},
    error::{ErrorScope, ScopedError},
};

pub(super) fn observe(
    error: &mut ScopedError,
    record: impl FnOnce(&ScopedError) -> Result<(), ErrorInput>,
) -> bool {
    match record(error) {
        Ok(()) => true,
        Err(handling) => {
            error.handling_failed(ErrorScope::named("errorHandlingFailed").capture(handling));
            false
        }
    }
}

pub(crate) fn project(
    execution: &mut ActionExecution,
    error: &ScopedError,
    recoverable: bool,
    finished_at_ms: u64,
) {
    project_with_accept_progress(execution, error, recoverable, finished_at_ms, None);
}

pub(super) fn project_with_accept_progress(
    execution: &mut ActionExecution,
    error: &ScopedError,
    recoverable: bool,
    finished_at_ms: u64,
    progress: Option<&sdable_core::acceptance::AcceptProgress>,
) {
    let accept = progress.and_then(|progress| execution.observe_accept_progress(progress));
    let unresolved_accept = match (&accept, progress) {
        (Some(observed), Some(progress)) => observed.has_unresolved_accept_owners(progress),
        _ => {
            execution.kind == sdable_core::action::ActionKey::AcceptChange
                && execution.steps.iter().any(|step| {
                    step.parent_key.is_some() && step.status == ActionStepStatus::Active
                })
        }
    };
    if let Some(observed) = &accept
        && observed.status == ActionStatus::Completed
    {
        *execution = observed.clone();
        return;
    }
    if matches!(execution.actor, sdable_core::action::ActionActor::Human)
        && let Some(change) = crate::response::GitMaterialChange::from_input(&ErrorInput::from(error.clone()))
    {
        let has_accept_progress = accept.is_some();
        if let Some(observed) = accept {
            execution.steps = observed.steps;
        }
        let named_step = error.context.get("gitMaterialStep").and_then(serde_json::Value::as_str);
        let affected = execution.steps.iter().position(|step|
            step.diagnostic.as_ref().and_then(|value| value.get("kind")).and_then(serde_json::Value::as_str)
                == Some("gitMaterialChanged")
        ).or_else(|| named_step.and_then(|key| execution.steps.iter().position(|step| step.key == key)))
            .or_else(|| execution.steps.iter().rposition(|step| step.status == ActionStepStatus::Active));
        let mut summary = serde_json::json!({
            "status": "continue",
            "reason": "basisChanged",
            "detail": change.detail,
        });
        if let Some(command) = execution.accept_command_id() {
            summary["acceptCommandId"] = command.into();
        }
        if let Some(step) = affected.map(|index| &mut execution.steps[index]) {
            summary["step"] = step.key.clone().into();
            if !has_accept_progress || step.diagnostic.is_some() {
                step.diagnostic = Some(serde_json::to_value(change).expect("serializable Git result"));
            }
            if !has_accept_progress {
                step.detail = None;
            }
            if !has_accept_progress && step.status == ActionStepStatus::Active {
                step.status = ActionStepStatus::Skipped;
                step.finished_at_ms = Some(finished_at_ms);
            }
        }
        retain_startup_facts(execution.result_summary.as_ref(), &mut summary);
        execution.result_summary = Some(summary);
        execution.result_reason = None;
        if unresolved_accept {
            execution.status = ActionStatus::NeedsInput;
            execution.error_code = None;
            execution.blocker = None;
            execution.recoverable = true;
        } else if has_accept_progress && !execution.steps.iter().any(|step| step.status == ActionStepStatus::Active) {
            execution.status = ActionStatus::Cancelled;
            execution.error_code = None;
            execution.blocker = None;
            execution.next_action = None;
            execution.recoverable = false;
        } else {
            execution.cancel();
        }
        return;
    }
    execution.status = ActionStatus::Failed;
    execution.error_code = Some(error.code);
    let accept_command = (execution.kind == sdable_core::action::ActionKey::AcceptChange)
        .then(|| execution.accept_command_id().map(str::to_owned))
        .flatten();
    let mut diagnostic = serde_json::json!(AppResponse::failure(OutputLocale::EnUs, error.clone()));
    if let Some(command) = accept_command {
        diagnostic["acceptCommandId"] = command.into();
    }
    retain_startup_facts(execution.result_summary.as_ref(), &mut diagnostic);
    retain_governance_binding(execution.result_summary.as_ref(), &mut diagnostic);
    execution.result_summary = Some(diagnostic);
    execution.result_reason = Some(error.technical_detail.clone());
    execution.blocker = Some("actionExecution.failed".into());
    execution.recoverable = recoverable;
    if let Some(observed) = accept {
        execution.steps = observed.steps;
        execution.blocker = observed.blocker.or(execution.blocker.take());
    }
    if unresolved_accept {
        execution.status = ActionStatus::NeedsInput;
        return;
    }
    for step in &mut execution.steps {
        if step.status == ActionStepStatus::Active {
            step.status = ActionStepStatus::Failed;
            step.finished_at_ms = Some(finished_at_ms);
            step.detail = Some(error.technical_detail.clone());
        }
    }
}

pub(super) fn retain_startup_facts(
    previous: Option<&serde_json::Value>,
    target: &mut serde_json::Value,
) {
    for key in [
        "startupRequest",
        "workspaceUsers",
        sdable_core::action::startup::DRAFT_OPENSPEC_CHECK,
    ] {
        if let Some(value) = previous.and_then(|summary| summary.get(key)) {
            target[key] = value.clone();
        }
    }
}

pub(crate) fn retain_governance_binding(
    previous: Option<&serde_json::Value>,
    target: &mut serde_json::Value,
) {
    if let Some(value) = previous
        .and_then(serde_json::Value::as_object)
        .and_then(|summary| summary.get(sdable_core::action::GOVERNANCE_BINDING_KEY))
    {
        target[sdable_core::action::GOVERNANCE_BINDING_KEY] = value.clone();
    }
}

#[cfg(test)]
mod tests;
