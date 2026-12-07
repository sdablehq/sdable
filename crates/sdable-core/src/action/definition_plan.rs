use super::{
    ActionActor, ActionDefinition, ActionDomain, ActionExecution, ActionExecutionId, ActionKey,
    ActionPresentation, ActionStatus, ActionStep, ActionStepStatus,
};
use crate::ProjectId;
use crate::authority::ChangeId;
use crate::session::SessionId;

pub fn initial_execution(
    project: &ProjectId,
    session: Option<&SessionId>,
    change: Option<&ChangeId>,
    id: ActionExecutionId,
    material_basis: Option<String>,
    confirmation_basis: Option<String>,
    now: u64,
) -> ActionExecution {
    ActionExecution {
        id,
        project_id: project.clone(),
        change_id: change.cloned(),
        attempt_id: None,
        session_id: session.cloned(),
        domain: ActionDomain::Change,
        actor: ActionActor::Human,
        kind: ActionKey::DefineChange,
        title: "Define Change".into(),
        presentation: ActionPresentation::Inline,
        status: ActionStatus::Active,
        started_at_ms: now,
        updated_at_ms: now,
        deadline_at_ms: now.saturating_add(30 * 60 * 1000),
        objective: None,
        trigger: None,
        supersedes_execution_id: None,
        material_basis,
        configuration_basis: None,
        result_reason: None,
        result_source_turn_id: None,
        source_command_id: None,
        confirmation_basis,
        steps: ActionDefinition::registered(ActionKey::DefineChange).initial_steps(),
        outputs: vec![],
        blocker: None,
        next_action: None,
        error_code: None,
        recoverable: false,
        result_summary: None,
        projection_revision: None,
        revision: 0,
    }
}

pub fn creation_preview(
    project: &ProjectId,
    id: ActionExecutionId,
    command: &str,
    confirmation_basis: &str,
    material_basis: &str,
    at: u64,
) -> ActionExecution {
    let mut action = initial_execution(
        project,
        None,
        None,
        id,
        Some(material_basis.to_owned()),
        Some(confirmation_basis.to_owned()),
        at,
    );
    action.source_command_id = Some(command.to_owned());
    if let Some(step) = action
        .steps
        .iter_mut()
        .find(|step| step.key == "createDraft")
    {
        step.status = ActionStepStatus::Active;
        step.started_at_ms = Some(at);
    }
    action
}

pub fn requires_material_restart(action: &ActionExecution) -> bool {
    action.status != ActionStatus::Active
        || action.steps.iter().any(|step| {
            !matches!(step.key.as_str(), "createDraft" | "recordDescription")
                && (step.status != ActionStepStatus::Pending
                    || step.started_at_ms.is_some()
                    || step.finished_at_ms.is_some())
        })
}

pub fn restart_materialization(action: &mut ActionExecution) {
    let governance_binding = action
        .result_summary
        .as_ref()
        .and_then(serde_json::Value::as_object)
        .and_then(|summary| summary.get(super::GOVERNANCE_BINDING_KEY))
        .cloned();
    action.status = ActionStatus::Active;
    action.error_code = None;
    action.result_reason = None;
    action.result_summary = governance_binding.map(|binding| {
        serde_json::json!({
            super::GOVERNANCE_BINDING_KEY: binding,
        })
    });
    action.blocker = None;
    action.next_action = None;
    for step in &mut action.steps {
        if matches!(step.key.as_str(), "createDraft" | "recordDescription")
            && matches!(
                step.status,
                ActionStepStatus::Completed | ActionStepStatus::Skipped
            )
        {
            continue;
        }
        step.status = ActionStepStatus::Pending;
        step.detail = None;
        step.diagnostic = None;
        step.started_at_ms = None;
        step.finished_at_ms = None;
    }
}

pub const ROOTS: &[&str] = &[
    "createDraft",
    "recordDescription",
    "prepareWorkspace",
    "writeDocuments",
    "validate",
    "projectRequirements",
    "finish",
];
pub const PREVIOUS_ROOTS: &[&str] = &[
    "recordDescription",
    "prepareWorkspace",
    "writeDocuments",
    "validate",
    "projectRequirements",
    "finish",
];
pub const DOCUMENTS: &[&str] = &[
    "createChange",
    "writeProposal",
    "writeSpecs",
    "writeDesign",
    "writeTasks",
];
pub const LEGACY_ROOTS: &[&str] = &[
    "recordDescription",
    "prepareWorkspace",
    "createChange",
    "writeProposal",
    "writeSpecs",
    "writeDesign",
    "writeTasks",
    "validate",
    "projectRequirements",
    "finish",
];

pub fn is_legacy(steps: &[ActionStep]) -> bool {
    steps.iter().all(|step| step.parent_key.is_none())
        && steps
            .iter()
            .map(|step| step.key.as_str())
            .eq(LEGACY_ROOTS.iter().copied())
}

pub fn valid_capability_path(value: &str) -> bool {
    value.split('/').all(|segment| {
        !segment.is_empty()
            && segment
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    })
}

pub fn validate(steps: &[ActionStep]) -> Result<(), String> {
    if is_legacy(steps) {
        return Ok(());
    }
    let roots = steps
        .iter()
        .filter(|step| step.parent_key.is_none())
        .map(|step| step.key.as_str())
        .collect::<Vec<_>>();
    if roots.as_slice() != ROOTS && roots.as_slice() != PREVIOUS_ROOTS {
        return Err("Unknown Definition producer plan; original material retained".into());
    }
    for step in steps.iter().filter(|step| step.parent_key.is_some()) {
        let valid = if DOCUMENTS.contains(&step.key.as_str()) || step.key == "writeFiles" {
            step.parent_key.as_deref() == Some("writeDocuments")
        } else if let Some(index) = step.key.strip_prefix("writeFile:") {
            step.parent_key.as_deref() == Some("writeFiles") && index.parse::<usize>().is_ok()
        } else {
            step.parent_key.as_deref() == Some("writeSpecs")
                && step
                    .key
                    .strip_prefix("writeSpec:")
                    .is_some_and(valid_capability_path)
        };
        if !valid {
            return Err(format!("Unknown Definition document step: {}", step.key));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
