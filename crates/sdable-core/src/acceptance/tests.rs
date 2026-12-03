#![cfg(test)]
use super::{AcceptProgress, AcceptStep, AcceptStepState, ACTION_STEP_KEYS, RECORD_DONE_KEY};
use crate::{ProjectId, authority::ChangeId};

#[test]
fn action_plan_keeps_domain_steps_then_the_done_node() {
    assert_eq!(&ACTION_STEP_KEYS[..AcceptStep::ALL.len()], AcceptStep::KEYS);
    assert_eq!(ACTION_STEP_KEYS[AcceptStep::ALL.len()], RECORD_DONE_KEY);
}

#[test]
fn accept_progress_can_mark_an_inapplicable_effect_without_a_receipt() {
    let mut progress = AcceptProgress::new(
        ProjectId::from("project-1".to_string()),
        ChangeId::from("change-1".to_string()),
        1,
        "accept-1".into(),
    );

    progress.skip_step(
        AcceptStep::ArchiveOpenSpec,
        "Change has no materialized OpenSpec Definition",
    );

    let archive = progress.step(AcceptStep::ArchiveOpenSpec).unwrap();
    assert_eq!(archive.state, AcceptStepState::Skipped);
    assert!(archive.receipt_id.is_none());
    assert_eq!(
        archive.result.as_deref(),
        Some("Change has no materialized OpenSpec Definition")
    );
}

#[test]
fn done_requires_terminal_session_step_and_legacy_progress_can_add_it() {
    let mut progress = AcceptProgress::new(
        ProjectId::from("project-1".to_string()),
        ChangeId::from("change-1".to_string()),
        1,
        "accept-1".into(),
    );
    for item in &mut progress.steps {
        item.state = AcceptStepState::Completed;
    }
    assert!(progress.external_effects_complete());
    progress
        .steps
        .retain(|item| item.step != AcceptStep::StopChangeSessions);
    assert!(progress.integration_effects_complete());
    assert!(!progress.external_effects_complete());
    progress.ensure_terminal_session_step();
    progress.ensure_terminal_session_step();
    assert_eq!(progress.steps.len(), 5);
    assert!(!progress.external_effects_complete());
    progress
        .step_mut(AcceptStep::StopChangeSessions)
        .unwrap()
        .state = AcceptStepState::Completed;
    assert!(progress.external_effects_complete());
}

#[test]
fn abandoning_an_invalidated_plan_preserves_terminal_steps_and_returns_open_receipts() {
    let mut progress = AcceptProgress::new(
        ProjectId::from("project-1".to_string()),
        ChangeId::from("change-1".to_string()),
        1,
        "accept-1".into(),
    );
    progress.skip_step(AcceptStep::ArchiveOpenSpec, "not applicable");
    let pending_receipt = crate::authority::ReceiptId::from("receipt-1".to_string());
    progress
        .step_mut(AcceptStep::CommitWorktree)
        .unwrap()
        .receipt_id = Some(pending_receipt.clone());
    progress
        .step_mut(AcceptStep::FastForwardDestination)
        .unwrap()
        .state = AcceptStepState::Completed;

    let receipt_ids = progress.abandon_unfinished_steps("destination advanced");

    assert_eq!(receipt_ids, vec![pending_receipt]);
    assert_eq!(
        progress.step(AcceptStep::ArchiveOpenSpec).unwrap().state,
        AcceptStepState::Skipped
    );
    assert_eq!(
        progress
            .step(AcceptStep::FastForwardDestination)
            .unwrap()
            .state,
        AcceptStepState::Completed
    );
    assert_eq!(
        progress.step(AcceptStep::CommitWorktree).unwrap().state,
        AcceptStepState::Failed
    );
    assert!(progress.failed);
    assert_eq!(progress.failure.as_deref(), Some("destination advanced"));
}

#[test]
fn click_basis_binds_exact_presentation_scope_and_recovery_plan() {
    use super::{AcceptPreflightOperation as Operation, AcceptPresentedBasis, acceptance_basis};
    let project = ProjectId::from("p".to_owned());
    let change = ChangeId::from("c".to_owned());
    let mut presented: AcceptPresentedBasis = serde_json::from_value(serde_json::json!({
        "candidateId":"candidate:1", "candidateBasis":"material:1", "finalCommitMessage":null,
        "reviewBasis": {
            "readyRequestId":"ready:1", "reviewSessionId":"review:1",
            "policyDigest":"policy:1", "semanticInputDigest":"input:1",
            "result":{"codebase":{"approved":true,"summary":"Reviewed exact candidate","reason":"reviewed"}, "verdicts":[]}
        },
        "limitations":[], "integration":null
    }))
    .unwrap();
    let original = acceptance_basis(
        &project,
        &change,
        2,
        Operation::Accept,
        Some(&presented),
        None,
    )
    .unwrap();
    assert!(original.is_some());
    assert_eq!(
        original,
        acceptance_basis(
            &project,
            &change,
            2,
            Operation::Accept,
            Some(&presented),
            None
        )
        .unwrap()
    );
    for (p, c, revision) in [
        (ProjectId::from("other".to_owned()), change.clone(), 2),
        (project.clone(), ChangeId::from("other".to_owned()), 2),
        (project.clone(), change.clone(), 3),
    ] {
        assert_ne!(
            original,
            acceptance_basis(&p, &c, revision, Operation::Accept, Some(&presented), None).unwrap()
        );
    }
    presented
        .review_basis
        .result
        .codebase
        .reason
        .push_str(" changed");
    assert_ne!(
        original,
        acceptance_basis(
            &project,
            &change,
            2,
            Operation::Accept,
            Some(&presented),
            None
        )
        .unwrap()
    );
    assert_eq!(
        None,
        acceptance_basis(&project, &change, 2, Operation::Accept, None, None).unwrap()
    );
    let recovery = acceptance_basis(
        &project,
        &change,
        2,
        Operation::Recover,
        None,
        Some("old-plan"),
    )
    .unwrap();
    assert!(recovery.is_some());
    assert_ne!(
        recovery,
        acceptance_basis(
            &project,
            &change,
            2,
            Operation::Recover,
            None,
            Some("replacement-plan")
        )
        .unwrap()
    );
    assert_ne!(
        original,
        acceptance_basis(
            &project,
            &change,
            2,
            Operation::Recover,
            Some(&presented),
            Some("old-plan")
        )
        .unwrap()
    );
}

#[test]
fn close_observation_round_trip_preserves_identity_and_original_diagnostic() {
    let diagnostic = serde_json::json!({
        "code": 50103,
        "message": "original close failure",
        "data": { "errorId": "original-error", "handlingErrors": [] }
    });
    let closing = super::AcceptClosing {
        observed_at_ms: 42,
        remaining: vec![super::AcceptClosingRemaining {
            session_id: "session:original".into(),
            instance_id: "connection:original".into(),
            observation_id: "close:normal-attempt".into(),
            phase: super::AcceptClosingPhase::OwnershipUnknown,
            reason: "Original owner unavailable after Host restart".into(),
            diagnostic: Some(diagnostic.clone()),
        }],
    };
    let encoded = serde_json::to_value(&closing).unwrap();
    let decoded: super::AcceptClosing = serde_json::from_value(encoded).unwrap();
    assert_eq!(decoded, closing);
    assert_eq!(decoded.remaining[0].diagnostic.as_ref(), Some(&diagnostic));
    assert_eq!(decoded.remaining[0].observation_id, "close:normal-attempt");
}

#[test]
fn historical_accept_without_close_observation_stays_unknown() {
    let progress = AcceptProgress::new(
        ProjectId::from("project:historical".to_owned()),
        ChangeId::from("change:historical".to_owned()),
        1,
        "accept:historical".into(),
    );
    let mut original = serde_json::to_value(&progress).unwrap();
    original.as_object_mut().unwrap().remove("closing");
    let decoded: AcceptProgress = serde_json::from_value(original.clone()).unwrap();
    assert!(decoded.closing.is_none());
    assert!(!decoded.external_effects_complete());
    assert!(decoded.steps.iter().all(|step| step.diagnostic.is_none()));
    let encoded = serde_json::to_value(decoded).unwrap();
    assert_eq!(encoded["steps"], original["steps"]);
}

#[test]
fn cleanup_requires_all_close_postconditions_and_preserves_historical_receipts() {
    let mut progress = AcceptProgress::new(
        ProjectId::from("project:gate".to_owned()),
        ChangeId::from("change:gate".to_owned()),
        1,
        "accept:gate".into(),
    );
    progress.closing = Some(super::AcceptClosing {
        remaining: vec![],
        observed_at_ms: 1,
    });
    let stop = progress.step_mut(AcceptStep::StopChangeSessions).unwrap();
    stop.state = AcceptStepState::Active;
    stop.result = Some("Waiting for original Turns".into());
    assert!(!progress.workspace_cleanup_admissible());
    let stop = progress.step_mut(AcceptStep::StopChangeSessions).unwrap();
    stop.result = None;
    stop.diagnostic = Some(
        serde_json::json!({"code":50103,"data":{"errorId":"attempt-close-failed"},"message":"Attempt close failed"}),
    );
    assert!(!progress.workspace_cleanup_admissible());
    progress
        .step_mut(AcceptStep::CleanupWorktree)
        .unwrap()
        .state = AcceptStepState::Completed;
    let historical = progress.step(AcceptStep::CleanupWorktree).unwrap().clone();
    assert!(!progress.workspace_cleanup_admissible());
    progress
        .step_mut(AcceptStep::StopChangeSessions)
        .unwrap()
        .state = AcceptStepState::Completed;
    assert!(progress.workspace_cleanup_admissible());
    assert_eq!(
        progress.step(AcceptStep::CleanupWorktree).unwrap(),
        &historical
    );
}

#[test]
fn closing_state_distinguishes_scope_observation_decision_retry_and_done() {
    use super::{AcceptClosing, AcceptClosingPhase, AcceptClosingRemaining, AcceptClosingState};
    let mut progress = AcceptProgress::new(
        ProjectId::from("project:state".to_owned()),
        ChangeId::from("change:state".to_owned()),
        1,
        "accept:state".into(),
    );
    assert_eq!(progress.closing_state(), AcceptClosingState::NotClosing);
    progress.closing = Some(AcceptClosing {
        remaining: vec![AcceptClosingRemaining {
            session_id: "session:scope".into(),
            instance_id: "instance:scope".into(),
            observation_id: "observation:scope".into(),
            phase: AcceptClosingPhase::ProtocolNotification,
            reason: "Notified owner scope".into(),
            diagnostic: None,
        }],
        observed_at_ms: 1,
    });
    progress
        .step_mut(AcceptStep::StopChangeSessions)
        .unwrap()
        .state = AcceptStepState::Active;
    assert_eq!(progress.closing_state(), AcceptClosingState::Observing);
    progress
        .step_mut(AcceptStep::StopChangeSessions)
        .unwrap()
        .result = Some("Bounded observation ended; owner still pending".into());
    assert_eq!(
        progress.closing_state(),
        AcceptClosingState::AwaitingDecision
    );
    progress.closing.as_mut().unwrap().remaining.clear();
    progress
        .step_mut(AcceptStep::StopChangeSessions)
        .unwrap()
        .result = Some("Turn remains active".into());
    assert_eq!(
        progress.closing_state(),
        AcceptClosingState::AwaitingDecision
    );
    let diagnostic = serde_json::json!({"code":50103,"data":{"errorId":"historical-close-failure"},"message":"Original failure"});
    progress
        .step_mut(AcceptStep::StopChangeSessions)
        .unwrap()
        .diagnostic = Some(diagnostic.clone());
    progress.failed = true;
    assert_eq!(progress.closing_state(), AcceptClosingState::Failed);
    progress.begin_closing_observation();
    assert_eq!(progress.closing_state(), AcceptClosingState::Observing);
    assert_eq!(
        progress
            .step(AcceptStep::StopChangeSessions)
            .unwrap()
            .diagnostic,
        Some(diagnostic)
    );
    assert!(
        progress
            .step(AcceptStep::StopChangeSessions)
            .unwrap()
            .result
            .is_none()
    );
    progress
        .step_mut(AcceptStep::StopChangeSessions)
        .unwrap()
        .state = AcceptStepState::Completed;
    assert_eq!(progress.closing_state(), AcceptClosingState::Closed);
    progress.done = true;
    assert!(progress.closing.is_some());
    assert_eq!(progress.closing_state(), AcceptClosingState::Closed);
}

#[test]
fn current_plan_dependency_is_stable_and_historical_plan_keeps_its_effects() {
    let mut progress = AcceptProgress::new(
        ProjectId::from("p".to_string()),
        ChangeId::from("c".to_string()),
        1,
        "accept".into(),
    );
    assert_eq!(
        progress
            .steps
            .iter()
            .map(|item| item.step.key())
            .collect::<Vec<_>>(),
        AcceptStep::KEYS
    );
    for state in [
        AcceptStepState::Pending,
        AcceptStepState::Active,
        AcceptStepState::Failed,
        AcceptStepState::Completed,
    ] {
        progress
            .step_mut(AcceptStep::CleanupWorktree)
            .unwrap()
            .state = state;
        assert_eq!(
            progress.step_dependencies(AcceptStep::CleanupWorktree),
            &[AcceptStep::StopChangeSessions]
        );
    }
    progress.steps.swap(3, 4);
    progress
        .step_mut(AcceptStep::CleanupWorktree)
        .unwrap()
        .result = Some("original removed path".into());
    let history = serde_json::to_value(&progress).unwrap();
    let restored: AcceptProgress = serde_json::from_value(history.clone()).unwrap();
    assert!(
        restored
            .step_dependencies(AcceptStep::CleanupWorktree)
            .is_empty()
    );
    assert_eq!(serde_json::to_value(&restored).unwrap(), history);
    assert_eq!(
        restored.step(AcceptStep::CleanupWorktree).unwrap().state,
        AcceptStepState::Completed
    );
    assert!(!restored.external_effects_complete());
}
