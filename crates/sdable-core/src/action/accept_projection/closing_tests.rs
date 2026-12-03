#![cfg(test)]
use super::*;
use crate::acceptance::{AcceptClosing, AcceptClosingPhase, AcceptClosingRemaining, AcceptStep};
use serde_json::json;

fn mixed_close() -> (ActionExecution, AcceptProgress) {
    let mut action = test_support::sample_execution();
    let definition = ActionDefinition::registered(ActionKey::AcceptChange);
    action.kind = definition.key;
    action.domain = definition.domain;
    action.presentation = definition.presentation;
    action.source_command_id = Some("accept:mixed".into());
    action.steps = definition.initial_steps();
    let mut progress = AcceptProgress::new(
        action.project_id.clone(),
        action.change_id.clone().unwrap(),
        1,
        "accept:mixed".into(),
    );
    for step in &mut progress.steps {
        step.state = if step.step == AcceptStep::StopChangeSessions {
            AcceptStepState::Active
        } else if step.step == AcceptStep::CleanupWorktree {
            AcceptStepState::Pending
        } else {
            AcceptStepState::Completed
        };
    }
    progress.failed = true;
    progress.failure = Some("Attempt resource close failed".into());
    progress
        .step_mut(AcceptStep::StopChangeSessions)
        .unwrap()
        .diagnostic = Some(json!({
        "code":50103,"data":{"errorId":"resource-error"},"message":"Attempt resource close failed"
    }));
    progress.closing = Some(AcceptClosing {
        remaining: vec![AcceptClosingRemaining {
            session_id: "session:slow".into(),
            instance_id: "instance:slow".into(),
            observation_id: "observation:slow".into(),
            phase: AcceptClosingPhase::ChildReap,
            reason: "Original connection owner is still closing".into(),
            diagnostic: None,
        }],
        observed_at_ms: 2,
    });
    for (key, status, diagnostic) in [
        ("closed", ActionStepStatus::Completed, None),
        (
            "resource",
            ActionStepStatus::Failed,
            progress
                .step(AcceptStep::StopChangeSessions)
                .unwrap()
                .diagnostic
                .clone(),
        ),
        ("connection", ActionStepStatus::Active, None),
    ] {
        action.steps.push(ActionStep {
            key: key.into(),
            parent_key: Some("stopChangeSessions".into()),
            status,
            diagnostic,
            started_at_ms: Some(1),
            finished_at_ms: (status != ActionStepStatus::Active).then_some(2),
            ..Default::default()
        });
    }
    (action, progress)
}

#[test]
fn aggregate_failure_preserves_success_failed_and_active_close_owners() {
    let (action, progress) = mixed_close();
    let observed = action.observe_accept_progress(&progress).unwrap();
    assert_eq!(observed.status, ActionStatus::NeedsInput);
    assert_eq!(observed.error_code, Some(ErrorCode::new(50103)));
    assert_eq!(
        observed
            .steps
            .iter()
            .filter(|step| step.parent_key.is_some())
            .cloned()
            .collect::<Vec<_>>(),
        action
            .steps
            .iter()
            .filter(|step| step.parent_key.is_some())
            .cloned()
            .collect::<Vec<_>>()
    );
    assert!(observed.blocker.as_ref().unwrap().contains("still closing"));
    assert!(!progress.workspace_cleanup_admissible());
    observed.validate().unwrap();
    let mut falsely_terminal = observed.clone();
    falsely_terminal.status = ActionStatus::Failed;
    assert!(
        falsely_terminal
            .validate()
            .unwrap_err()
            .contains("terminal action")
    );
    let mut without_scope = progress.clone();
    without_scope.closing = None;
    let unknown = action.observe_accept_progress(&without_scope).unwrap();
    assert_eq!(unknown.status, ActionStatus::NeedsInput);
    assert_eq!(
        unknown.steps.last().unwrap().status,
        ActionStepStatus::Active
    );
    unknown.validate().unwrap();
}

#[test]
fn unknown_remaining_scope_does_not_become_terminal_failure_without_child_observations() {
    let (mut action, mut progress) = mixed_close();
    action.steps.retain(|step| step.parent_key.is_none());
    progress.closing.as_mut().unwrap().remaining[0].phase = AcceptClosingPhase::OwnershipUnknown;
    let unknown = action.observe_accept_progress(&progress).unwrap();
    assert_eq!(unknown.status, ActionStatus::NeedsInput);
    unknown.validate().unwrap();
    progress.closing.as_mut().unwrap().remaining.clear();
    let failed = action.observe_accept_progress(&progress).unwrap();
    assert_eq!(failed.status, ActionStatus::Failed);
    assert_eq!(
        failed
            .steps
            .iter()
            .find(|step| step.key == "stopChangeSessions")
            .unwrap()
            .status,
        ActionStepStatus::Failed
    );
    failed.validate().unwrap();
}

#[test]
fn explicit_recovery_keeps_prior_result_and_waits_for_owner_then_domain_commit() {
    let (action, mut progress) = mixed_close();
    let pending = action.observe_accept_progress(&progress).unwrap();
    let mut recovery = pending.clone();
    recovery.id = ActionExecutionId::from("action:recovery".to_owned());
    recovery.source_command_id = Some("recover:mixed".into());
    recovery.result_summary = Some(json!({"acceptCommandId":"accept:mixed"}));
    progress.begin_closing_observation();
    let observing = recovery.observe_accept_progress(&progress).unwrap();
    assert_eq!(observing.status, ActionStatus::Active);
    assert_eq!(
        observing.steps.last().unwrap().status,
        ActionStepStatus::Active
    );
    assert!(!progress.workspace_cleanup_admissible());
    recovery = observing;
    let connection = recovery
        .steps
        .iter_mut()
        .find(|step| step.key == "connection")
        .unwrap();
    connection.status = ActionStepStatus::Completed;
    connection.finished_at_ms = Some(5);
    progress.closing.as_mut().unwrap().remaining.clear();
    progress
        .step_mut(AcceptStep::StopChangeSessions)
        .unwrap()
        .state = AcceptStepState::Completed;
    let closing_done = recovery.observe_accept_progress(&progress).unwrap();
    assert_eq!(closing_done.status, ActionStatus::Active);
    assert!(progress.workspace_cleanup_admissible());
    assert_eq!(
        closing_done
            .steps
            .iter()
            .find(|step| step.key == "resource")
            .unwrap()
            .status,
        ActionStepStatus::Failed
    );
    for step in &mut progress.steps {
        step.state = AcceptStepState::Completed;
    }
    progress.done = true;
    let done = closing_done.observe_accept_progress(&progress).unwrap();
    assert_eq!(done.status, ActionStatus::Completed);
    done.validate().unwrap();
    assert_eq!(pending.status, ActionStatus::NeedsInput);
    assert_eq!(
        pending.steps.last().unwrap().status,
        ActionStepStatus::Active
    );
}
