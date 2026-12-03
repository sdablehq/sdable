#![cfg(test)]
use super::*;

pub(crate) fn sample_execution() -> ActionExecution {
    let definition = ActionDefinition::registered(ActionKey::DefineChange);
    ActionExecution {
        id: ActionExecutionId::from("action:define-change:1".to_string()),
        project_id: ProjectId::from("project-1".to_string()),
        change_id: Some(ChangeId::from("change-1".to_string())),
        attempt_id: None,
        session_id: Some(SessionId::from("session-1".to_string())),
        domain: definition.domain,
        actor: ActionActor::Human,
        kind: ActionKey::DefineChange,
        title: definition.title.to_string(),
        presentation: definition.presentation,
        status: ActionStatus::Active,
        started_at_ms: 10,
        updated_at_ms: 10,
        deadline_at_ms: 1_000,
        objective: None,
        trigger: None,
        supersedes_execution_id: None,
        material_basis: None,
        configuration_basis: None,
        result_reason: None,
        result_source_turn_id: None,
        source_command_id: None,
        confirmation_basis: None,
        steps: definition
            .steps
            .iter()
            .enumerate()
            .map(|(index, key)| ActionStep {
                key: (*key).to_string(),
                status: if index == 0 {
                    ActionStepStatus::Active
                } else {
                    ActionStepStatus::Pending
                },
                detail: None,
                ..Default::default()
            })
            .collect(),
        outputs: Vec::new(),
        blocker: None,
        next_action: None,
        error_code: None,
        recoverable: false,
        result_summary: None,
        projection_revision: None,
        revision: 0,
    }
}
