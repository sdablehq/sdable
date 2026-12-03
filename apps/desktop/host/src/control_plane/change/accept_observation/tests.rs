#![cfg(test)]
use super::*;
use sdable_core::{
    acceptance::AcceptStepState,
    action::{ActionDefinition, ActionStatus},
};

fn fixture(request: &str) -> (AcceptProgress, ActionStore) {
    let project = ProjectId::from("observation-project".to_owned());
    let change = ChangeId::from("observation-change".to_owned());
    let progress = AcceptProgress::new(
        project.clone(),
        change.clone(),
        1,
        "original-receipt".into(),
    );
    let definition = ActionDefinition::registered(ActionKey::AcceptChange);
    let action: ActionExecution = serde_json::from_value(serde_json::json!({
        "id":"action:observation", "projectId":project,"changeId":change,
        "domain":definition.domain,"actor":{"kind":"human"},"kind":"acceptChange",
        "title":definition.title,"presentation":definition.presentation,"status":"active",
        "startedAtMs":1,"updatedAtMs":1,"deadlineAtMs":1000,"resultSourceTurnId":null,
        "sourceCommandId":request,"resultSummary":{"acceptCommandId":"original-receipt"},
        "steps":definition.steps.iter().map(|key| serde_json::json!({"key":key,"status":"pending"})).collect::<Vec<_>>(),"revision":0
    })).unwrap();
    let mut actions = ActionStore::default();
    actions.put(action).unwrap();
    (progress, actions)
}

#[test]
fn interrupted_original_action_survives_exact_receipt_and_recovery_is_isolated() {
    use sdable_core::acceptance::AcceptStep;
    let (mut progress, mut actions) = fixture("original-receipt");
    progress
        .step_mut(AcceptStep::StopChangeSessions)
        .unwrap()
        .state = AcceptStepState::Completed;
    let interrupted = actions
        .interrupt_active(30, sdable_core::action::ErrorCode::new(90003))
        .pop()
        .unwrap();
    let view = assemble(progress.clone(), "original-receipt", Some(&actions), 1).unwrap();
    assert_eq!(view.action_execution, Some(interrupted.clone()));
    assert_eq!(interrupted.status, ActionStatus::Failed);
    assert_eq!(
        interrupted.blocker.as_deref(),
        Some("actionExecution.interrupted")
    );
    assert!(interrupted.recoverable);
    let (_, recovery) = fixture("recovery-request");
    let mut new_action = recovery
        .executions_for_project(&progress.project_id)
        .pop()
        .unwrap();
    new_action.id = serde_json::from_value(serde_json::json!("action:recovery")).unwrap();
    actions.put(new_action.clone()).unwrap();
    let recovery_view = assemble(progress.clone(), "recovery-request", Some(&actions), 2).unwrap();
    assert_eq!(
        recovery_view
            .action_execution
            .unwrap()
            .source_command_id
            .as_deref(),
        Some("recovery-request")
    );
    assert!(
        actions
            .executions_for_project(&progress.project_id)
            .contains(&interrupted)
    );
    assert_eq!(
        assemble(progress, "original-receipt", Some(&actions), 3)
            .unwrap()
            .action_execution,
        Some(interrupted)
    );
}

#[test]
fn latest_receipt_and_old_active_action_form_one_coherent_view_without_writing() {
    let (mut progress, actions) = fixture("recovery-request");
    let before = actions.executions_for_project(&progress.project_id);
    for step in &mut progress.steps {
        step.state = AcceptStepState::Completed;
    }
    progress.done = true;
    let observation = assemble(progress, "recovery-request", Some(&actions), 17).unwrap();
    assert!(observation.progress.done);
    assert_eq!(
        observation.action_execution.unwrap().status,
        ActionStatus::Completed
    );
    assert_eq!(observation.observation_revision, 17);
    assert_eq!(
        actions.executions_for_project(&observation.progress.project_id),
        before
    );
}

#[test]
fn receipt_remains_readable_without_action_and_unlinked_recovery_is_not_guessed() {
    let (progress, actions) = fixture("recovery-request");
    assert!(assemble(progress.clone(), "unrelated-request", Some(&actions), 2).is_none());
    let original = assemble(progress.clone(), &progress.command_id, None, 3).unwrap();
    assert!(original.action_execution.is_none());
    assert_eq!(original.progress, progress);
}

#[test]
fn historical_terminal_action_is_not_rewritten_to_later_receipt() {
    let (mut progress, actions) = fixture("original-receipt");
    let mut historical = actions
        .executions_for_project(&progress.project_id)
        .pop()
        .unwrap();
    historical.status = ActionStatus::Failed;
    historical.error_code = Some(sdable_core::action::ErrorCode::AGENT_TURN_FAILED);
    let mut stored = ActionStore::default();
    stored.put(historical.clone()).unwrap();
    for step in &mut progress.steps {
        step.state = AcceptStepState::Completed;
    }
    progress.done = true;
    let observation = assemble(progress.clone(), "original-receipt", Some(&stored), 5).unwrap();
    assert!(observation.action_execution.is_none());
    assert!(observation.progress.done);
    assert_eq!(
        stored.executions_for_project(&progress.project_id),
        vec![historical]
    );
}

#[test]
fn initial_scope_without_execution_owner_requires_explicit_recovery_only() {
    use sdable_core::acceptance::{AcceptClosing, AcceptClosingState, AcceptStep};
    let (mut progress, actions) = fixture("original-receipt");
    progress.closing = Some(AcceptClosing {
        remaining: vec![],
        observed_at_ms: 1,
    });
    progress
        .step_mut(AcceptStep::StopChangeSessions)
        .unwrap()
        .state = AcceptStepState::Active;
    let persisted = progress.clone();
    let historical = actions.executions_for_project(&progress.project_id);
    let mut active = assemble(progress.clone(), "original-receipt", Some(&actions), 1).unwrap();
    project_execution_owner(&mut active, true);
    assert_eq!(active.closing_state, AcceptClosingState::Observing);
    assert_eq!(
        active.action_execution.as_ref().unwrap().status,
        ActionStatus::Active
    );
    let mut interrupted =
        assemble(progress.clone(), "original-receipt", Some(&actions), 2).unwrap();
    project_execution_owner(&mut interrupted, false);
    assert_eq!(
        interrupted.closing_state,
        AcceptClosingState::AwaitingDecision
    );
    assert!(interrupted.action_execution.is_none());
    assert_eq!(interrupted.progress, persisted);
    assert_eq!(
        actions.executions_for_project(&progress.project_id),
        historical
    );
    progress.done = true;
    for step in &mut progress.steps {
        step.state = AcceptStepState::Completed;
    }
    let mut done = assemble(progress, "original-receipt", Some(&actions), 3).unwrap();
    project_execution_owner(&mut done, false);
    assert_eq!(done.closing_state, AcceptClosingState::Closed);
    assert_eq!(
        done.action_execution.as_ref().unwrap().status,
        ActionStatus::Completed
    );
}
