#![cfg(test)]
mod association;
mod attention;
mod preview;
use super::*;
use crate::{
    ProjectId,
    action::{
        ActionActor, ActionDefinition, ActionDomain, ActionExecutionId, ActionPresentation,
        ActionStep, ActionStepStatus,
    },
    authority::CommandId,
};

fn project() -> ProjectId {
    ProjectId::from("project:runtime".to_string())
}

fn implementation(id: &str, change: &ChangeRecord) -> ActionExecution {
    ActionExecution {
        id: ActionExecutionId::from(id.to_string()),
        project_id: change.project_id.clone(),
        change_id: Some(change.id.clone()),
        attempt_id: change.attempt_id.clone(),
        session_id: None,
        domain: ActionDomain::Change,
        actor: ActionActor::HostRecovery,
        kind: ActionKey::ImplementChange,
        title: "Implement Change".into(),
        presentation: ActionPresentation::Inline,
        status: ActionStatus::Active,
        started_at_ms: 1,
        updated_at_ms: 1,
        deadline_at_ms: 10,
        objective: None,
        trigger: None,
        supersedes_execution_id: None,
        material_basis: None,
        configuration_basis: None,
        result_reason: None,
        result_source_turn_id: None,
        source_command_id: None,
        confirmation_basis: None,
        steps: ActionDefinition::registered(ActionKey::ImplementChange)
            .steps
            .iter()
            .map(|key| ActionStep {
                key: (*key).to_string(),
                status: ActionStepStatus::Active,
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

fn build(change: ChangeRecord, authority: &AuthorityStore, actions: &ActionStore) -> ChangeRuntime {
    ChangeRuntime::build(
        change,
        authority,
        &SessionStore::default(),
        actions,
        &EvidenceStore::default(),
        &CandidateStore::default(),
        &CandidateGateStore::default(),
    )
}

fn running_change(authority: &mut AuthorityStore, suffix: &str) -> ChangeRecord {
    let draft = authority
        .create_change_with_description(
            &project(),
            CommandId::from(format!("create-{suffix}")),
            format!("Runtime {suffix}"),
            "Exercise the typed Change runtime".into(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Some("main".into()),
        )
        .expect("draft");
    let workspace_id = draft.workspace.id.clone().expect("workspace identity");
    authority
        .begin_running_with_basis(
            &project(),
            &draft.id,
            CommandId::from(format!("start-{suffix}")),
            draft.revision,
            AttemptId::from(format!("attempt:{suffix}")),
            workspace_id,
            "main".into(),
            "abc123".into(),
            "sha256:catalog".into(),
            Vec::new(),
        )
        .expect("running")
}

#[test]
fn healthy_runtime_uses_change_as_the_only_lifecycle_fact() {
    let mut authority = AuthorityStore::default();
    let change = authority
        .create_change(
            &project(),
            CommandId::from("create-runtime".to_string()),
            "Runtime".into(),
        )
        .expect("change");
    let runtime = build(change.clone(), &authority, &ActionStore::default());
    assert_eq!(runtime.change, change);
    assert!(runtime.integrity.is_healthy());
    assert!(runtime.attempt.is_none());
}

#[test]
fn multiple_active_implementations_fail_closed() {
    let mut authority = AuthorityStore::default();
    let change = authority
        .create_change(
            &project(),
            CommandId::from("create-conflict".to_string()),
            "Conflict".into(),
        )
        .expect("change");
    let mut actions = ActionStore::default();
    for id in ["implementation:1", "implementation:2"] {
        let action = implementation(id, &change);
        actions.executions.insert(action.id.clone(), action);
    }
    let runtime = build(change, &authority, &actions);
    assert!(matches!(
        runtime.integrity,
        ChangeRuntimeIntegrity::Inconsistent(ref violations)
            if matches!(violations.as_slice(), [ChangeRuntimeViolation::MultipleActiveImplementations { execution_ids }] if execution_ids.len() == 2)
    ));
    assert!(runtime.active_implementation().is_none());
}

#[test]
fn missing_attempt_is_visible_instead_of_falling_back_to_no_attempt() {
    let mut authority = AuthorityStore::default();
    let mut change = authority
        .create_change(
            &project(),
            CommandId::from("create-missing-attempt".to_string()),
            "Missing attempt".into(),
        )
        .expect("change");
    let missing = AttemptId::from("attempt:missing".to_string());
    change.attempt_id = Some(missing.clone());
    let runtime = build(change, &authority, &ActionStore::default());
    assert!(runtime.attempt.is_none());
    assert!(matches!(
        runtime.integrity,
        ChangeRuntimeIntegrity::Inconsistent(ref violations)
            if violations == &[ChangeRuntimeViolation::MissingAttempt { attempt_id: missing }]
    ));
}

#[test]
fn running_activity_uses_turns_not_historical_execution_responsibility() {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "running-state");
    let mut actions = ActionStore::default();
    actions
        .put(implementation("implementation:running", &running))
        .unwrap();

    let active = build(running.clone(), &authority, &actions);
    assert_eq!(
        active.state,
        ChangeRuntimeState::Running {
            activity: RunningRuntimeActivity::Idle,
            attention: None,
            notices: vec![],
        }
    );
    assert_eq!(active.capabilities.stop, CapabilityDecision::Satisfied);
    assert_eq!(active.capabilities.resume, CapabilityDecision::Allowed);

    let mut awaiting_run = running;
    awaiting_run.execution_state = ExecutionState::Idle;
    let idle = build(awaiting_run, &authority, &ActionStore::default());
    assert_eq!(
        idle.state,
        ChangeRuntimeState::Running {
            activity: RunningRuntimeActivity::Idle,
            attention: None,
            notices: vec![],
        }
    );
    assert_eq!(idle.capabilities.stop, CapabilityDecision::Satisfied);
    assert_eq!(idle.capabilities.resume, CapabilityDecision::Allowed);
    assert_eq!(idle.capabilities.delete, CapabilityDecision::Allowed);
    assert_eq!(idle.capabilities.remove, CapabilityDecision::NotApplicable);
}

#[test]
fn ready_state_owns_acceptance_admission_and_recovery() {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "ready-state");
    let (ready, presented_basis) = authority
        .form_ready_with_review_fixture_and_basis(
            &project(),
            &running.id,
            CommandId::from("ready-runtime".to_string()),
            running.revision,
            running.attempt_id.clone().expect("attempt"),
            "runtime candidate".into(),
        )
        .expect("reviewed Ready");

    let awaiting_human = build(ready.clone(), &authority, &ActionStore::default());
    assert_eq!(
        awaiting_human.state,
        ChangeRuntimeState::Ready {
            acceptance: ReadyRuntimeActivity::AwaitingHuman,
        }
    );
    assert_eq!(
        awaiting_human.capabilities.accept,
        CapabilityDecision::Allowed
    );
    assert_eq!(
        awaiting_human.capabilities.rework,
        CapabilityDecision::Allowed
    );

    let lease = authority
        .acquire_writer_lease(&project(), "accept-runtime")
        .expect("lease");
    let receipt = authority
        .prepare_change_effect(
            CommandId::from("accept-effect".to_string()),
            &lease,
            &ready.id,
            "accept test effect".into(),
        )
        .expect("receipt");
    let mut progress = AcceptProgress::new(
        project(),
        ready.id.clone(),
        ready.revision,
        "accept:running".into(),
    );
    progress.presented_basis = Some(presented_basis);
    progress.steps[0].receipt_id = Some(receipt.id);
    authority.set_accept_progress(progress).unwrap();
    let integrating = build(ready.clone(), &authority, &ActionStore::default());
    assert!(matches!(
        integrating.state,
        ChangeRuntimeState::Ready {
            acceptance: ReadyRuntimeActivity::Integrating { ref command_id }
        } if command_id == "accept:running"
    ));
    assert_eq!(
        integrating.capabilities.accept,
        CapabilityDecision::Busy {
            reason: ChangeRuntimeBlocker::AcceptInProgress,
        }
    );

    let mut failed = authority.accept_progress(&ready.id).expect("progress");
    failed.failed = true;
    failed.failure = Some("destination advanced".into());
    authority.set_accept_progress(failed).unwrap();
    let recoverable = build(ready, &authority, &ActionStore::default());
    assert!(matches!(
        recoverable.state,
        ChangeRuntimeState::Ready {
            acceptance: ReadyRuntimeActivity::Recoverable { ref command_id }
        } if command_id == "accept:running"
    ));
    assert_eq!(recoverable.capabilities.accept, CapabilityDecision::Allowed);
    assert_eq!(
        recoverable.capabilities.recover_accept,
        CapabilityDecision::Allowed
    );
    assert_eq!(recoverable.capabilities.rework, CapabilityDecision::Allowed);
}

#[test]
fn accept_progress_from_an_earlier_revision_does_not_govern_the_current_ready() {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "historical-accept");
    let (first_ready, presented_basis) = authority
        .form_ready_with_review_fixture_and_basis(
            &project(),
            &running.id,
            CommandId::from("ready-historical-1".to_string()),
            running.revision,
            running.attempt_id.clone().expect("attempt"),
            "historical candidate".into(),
        )
        .expect("first Ready");
    let lease = authority
        .acquire_writer_lease(&project(), "historical-accept")
        .expect("lease");
    let receipt = authority
        .prepare_change_effect(
            CommandId::from("historical-effect".to_string()),
            &lease,
            &first_ready.id,
            "historical effect".into(),
        )
        .expect("receipt");
    let mut progress = AcceptProgress::new(
        project(),
        first_ready.id.clone(),
        first_ready.revision,
        "accept:historical".into(),
    );
    progress.presented_basis = Some(presented_basis);
    let draft_candidate = progress
        .presented_basis
        .as_ref()
        .expect("presented basis")
        .candidate_basis
        .clone();
    progress.failed = true;
    progress.failure = Some("previous Ready revision".into());
    progress.steps[0].receipt_id = Some(receipt.id);
    authority.set_accept_progress(progress).unwrap();

    authority
        .save_review_draft(
            &project(),
            &first_ready.id,
            &draft_candidate,
            first_ready.review_revision,
            crate::authority::review::ReviewComments::default(),
            CommandId::from("draft-after-accept".to_string()),
        )
        .expect("review draft");
    let after_draft = authority
        .changes()
        .find(|change| change.id == first_ready.id)
        .expect("change after draft")
        .clone();
    assert_eq!(after_draft.revision, first_ready.revision);
    assert_eq!(after_draft.review_revision, first_ready.review_revision);
    let draft_revision = after_draft.revision;
    let still_bound = build(after_draft, &authority, &ActionStore::default());
    assert!(still_bound.accept_progress.is_some());
    assert!(matches!(
        still_bound.state,
        ChangeRuntimeState::Ready {
            acceptance: ReadyRuntimeActivity::Recoverable { .. }
        }
    ));

    let reworked = authority
        .commit_rework(
            &project(),
            &first_ready.id,
            CommandId::from("rework-after-accept".to_string()),
            draft_revision,
        )
        .expect("rework");
    let (second_ready, _) = authority
        .form_ready_with_review_fixture_and_basis(
            &project(),
            &reworked.id,
            CommandId::from("ready-historical-2".to_string()),
            reworked.revision,
            reworked.attempt_id.clone().expect("attempt"),
            "second candidate".into(),
        )
        .expect("second Ready");
    let runtime = build(second_ready, &authority, &ActionStore::default());
    assert!(runtime.accept_progress.is_none());
    assert_eq!(
        runtime.state,
        ChangeRuntimeState::Ready {
            acceptance: ReadyRuntimeActivity::AwaitingHuman,
        }
    );
    assert_eq!(runtime.capabilities.accept, CapabilityDecision::Allowed);
    assert_eq!(runtime.capabilities.rework, CapabilityDecision::Allowed);
}
#[test]
fn failed_accept_with_completed_effect_remains_recoverable() {
    use crate::acceptance::{AcceptStep, AcceptStepState};
    use crate::change_runtime_state::AcceptRuntimeFacts;

    let facts = AcceptRuntimeFacts::from_steps(
        "original".into(),
        false,
        true,
        &[
            (AcceptStep::ArchiveOpenSpec, AcceptStepState::Completed),
            (AcceptStep::CommitWorktree, AcceptStepState::Completed),
            (
                AcceptStep::FastForwardDestination,
                AcceptStepState::Completed,
            ),
            (AcceptStep::StopChangeSessions, AcceptStepState::Completed),
            (AcceptStep::CleanupWorktree, AcceptStepState::Failed),
        ],
    );
    assert!(facts.requires_recovery);
    assert!(!facts.effects_complete);

    let failed_effect = AcceptRuntimeFacts::from_steps(
        "unknown".into(),
        false,
        true,
        &[(AcceptStep::ArchiveOpenSpec, AcceptStepState::Failed)],
    );
    assert!(failed_effect.requires_recovery);
}

#[test]
fn abandoned_accept_requires_matching_settled_receipts() {
    use crate::acceptance::{AcceptStep, AcceptStepState};
    use crate::authority::{EffectReceipt, ReceiptState, WriterLease};
    use std::collections::HashMap;
    let mut progress = AcceptProgress::new(
        project(),
        "change:test".to_string().into(),
        7,
        "accept:test".into(),
    );
    let mut receipts = HashMap::new();
    for step in AcceptStep::ALL {
        let key = match step {
            AcceptStep::ArchiveOpenSpec => "archive-openspec",
            AcceptStep::CommitWorktree => "commit-worktree",
            AcceptStep::FastForwardDestination => "fast-forward-destination",
            AcceptStep::StopChangeSessions => "stop-change-sessions",
            AcceptStep::CleanupWorktree => "cleanup-worktree",
        };
        let id = ReceiptId::from(format!("receipt:{key}"));
        progress.step_mut(step).unwrap().receipt_id = Some(id.clone());
        receipts.insert(
            id.clone(),
            EffectReceipt {
                id,
                project_id: progress.project_id.clone(),
                change_id: Some(progress.change_id.clone()),
                lease: WriterLease {
                    project_id: progress.project_id.clone(),
                    holder: "test".into(),
                    epoch: 1,
                    fence: 1,
                },
                description: format!(
                    "accept|{}|{}|7|accept:test|{key}",
                    progress.project_id.as_str(),
                    progress.change_id.as_str()
                ),
                state: ReceiptState::Failed,
                result: Some("abandoned".into()),
            },
        );
    }
    progress.abandon_unfinished_steps("abandoned");
    let check = |p: &AcceptProgress, receipts: &HashMap<_, _>| {
        super::accept_progress_requires_recovery(p, |id| Ok(receipts.get(id).cloned())).unwrap()
    };
    assert!(!check(&progress, &receipts));
    let first = progress.steps[0].receipt_id.as_ref().unwrap();
    let mut archive = crate::acceptance::IsolatedArchiveReceipt {
        command: progress.command_id.clone(),
        original: crate::git_material::WorkspaceCleanupBasis {
            workspace_id: "original".into(),
            common_directory: std::env::current_dir().unwrap().join(".git"),
            commit: "head".into(),
        },
    };
    receipts.get_mut(first).unwrap().description = archive.description().unwrap();
    assert!(!check(&progress, &receipts));
    archive.command = "other".into();
    receipts.get_mut(first).unwrap().description = archive.description().unwrap();
    assert!(check(&progress, &receipts));
    archive.command = progress.command_id.clone();
    receipts.get_mut(first).unwrap().description = archive.description().unwrap();
    receipts.get_mut(first).unwrap().state = ReceiptState::Prepared;
    assert!(check(&progress, &receipts));
    receipts.remove(first);
    assert!(check(&progress, &receipts));
    progress.steps[0].state = AcceptStepState::Completed;
    assert!(check(&progress, &receipts));
}

#[test]
fn missing_accept_receipt_is_an_integrity_violation() {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "missing-receipt");
    let (ready, presented_basis) = authority
        .form_ready_with_review_fixture_and_basis(
            &project(),
            &running.id,
            CommandId::from("ready-missing-receipt".to_string()),
            running.revision,
            running.attempt_id.clone().expect("attempt"),
            "runtime candidate".into(),
        )
        .expect("reviewed Ready");
    let missing = ReceiptId::from("receipt:missing".to_string());
    let mut progress = AcceptProgress::new(
        project(),
        ready.id.clone(),
        ready.revision,
        "accept:missing".into(),
    );
    progress.presented_basis = Some(presented_basis);
    progress.steps[0].receipt_id = Some(missing.clone());
    authority.set_accept_progress(progress).unwrap();

    let runtime = build(ready, &authority, &ActionStore::default());
    assert!(matches!(
        runtime.integrity,
        ChangeRuntimeIntegrity::Inconsistent(ref violations)
            if violations.contains(&ChangeRuntimeViolation::MissingEffectReceipt {
                receipt_id: missing
            })
    ));
    assert_eq!(
        runtime.capabilities.accept,
        CapabilityDecision::Blocked {
            reason: ChangeRuntimeBlocker::InconsistentRuntime,
        }
    );
}

#[test]
fn active_record_without_a_turn_does_not_claim_session_activity() {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "inconsistent");
    let runtime = build(running, &authority, &ActionStore::default());

    assert_eq!(
        runtime.state,
        ChangeRuntimeState::Running {
            activity: RunningRuntimeActivity::Idle,
            attention: None,
            notices: vec![],
        }
    );
    assert!(runtime.integrity.is_healthy());
    assert_eq!(runtime.capabilities.stop, CapabilityDecision::Satisfied);
    assert_eq!(runtime.capabilities.delete, CapabilityDecision::Allowed);
    assert_eq!(
        runtime.capabilities.begin_implementation,
        CapabilityDecision::Allowed
    );
}

#[test]
fn interrupted_draft_preparation_allows_recovery_but_blocks_editing() {
    let mut authority = AuthorityStore::default();
    let mut draft = authority
        .create_change(
            &project(),
            CommandId::from("create-prepared-draft".to_string()),
            "Prepared draft".into(),
        )
        .expect("draft");
    draft.attempt_id = Some(AttemptId::from("attempt:missing-preparation".to_string()));

    let runtime = build(draft, &authority, &ActionStore::default());
    assert_eq!(
        runtime.state,
        ChangeRuntimeState::Draft {
            activity: DraftRuntimeActivity::RecoverablePreparation,
        }
    );
    assert!(!runtime.integrity.is_healthy());
    assert_eq!(
        runtime.capabilities.approve_and_run,
        CapabilityDecision::Allowed
    );
    assert_eq!(
        runtime.capabilities.edit_draft,
        CapabilityDecision::Blocked {
            reason: ChangeRuntimeBlocker::InconsistentRuntime,
        }
    );
}

#[test]
fn human_blocker_is_a_typed_running_state() {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "needs-input");
    let actions = ActionStore::default();
    let runtime = build(running, &authority, &actions);
    assert_eq!(
        runtime.state,
        ChangeRuntimeState::Running {
            activity: RunningRuntimeActivity::Idle,
            attention: None,
            notices: vec![],
        }
    );
    assert_eq!(runtime.capabilities.stop, CapabilityDecision::Satisfied);
    assert_eq!(
        runtime.capabilities.report_blocker,
        CapabilityDecision::Allowed
    );
    assert_eq!(
        runtime.capabilities.request_ready,
        CapabilityDecision::Allowed
    );
}

#[test]
fn historical_execution_does_not_block_an_idle_session_run() {
    let mut authority = AuthorityStore::default();
    let mut awaiting = running_change(&mut authority, "historical-execution");
    awaiting.execution_state = ExecutionState::Idle;
    let mut actions = ActionStore::default();
    actions
        .put(implementation("implementation:historical", &awaiting))
        .unwrap();
    let runtime = build(awaiting, &authority, &actions);
    assert!(runtime.integrity.is_healthy());
    assert_eq!(runtime.capabilities.resume, CapabilityDecision::Allowed);
    assert_eq!(runtime.capabilities.stop, CapabilityDecision::Satisfied);
}

#[test]
fn runtime_state_serialization_is_an_exhaustive_frontend_contract() {
    assert_eq!(
        serde_json::to_value(ChangeRuntimeState::Draft {
            activity: DraftRuntimeActivity::Editable,
        })
        .expect("serialize"),
        serde_json::json!({ "stage": "draft", "activity": "editable" })
    );
    assert_eq!(
        serde_json::to_value(ChangeRuntimeState::Running {
            activity: RunningRuntimeActivity::Idle,
            attention: None,
            notices: vec![],
        })
        .expect("serialize"),
        serde_json::json!({
            "stage": "running",
            "activity": { "kind": "idle" },
            "attention": null,
            "notices": []
        })
    );
    assert_eq!(
        serde_json::to_value(ChangeRuntimeState::Ready {
            acceptance: ReadyRuntimeActivity::Finalizing {
                command_id: "accept:1".into(),
            },
        })
        .expect("serialize"),
        serde_json::json!({
            "stage": "ready",
            "acceptance": { "kind": "finalizing", "commandId": "accept:1" }
        })
    );
    assert_eq!(
        serde_json::to_value(CapabilityDecision::Blocked {
            reason: ChangeRuntimeBlocker::AcceptRecoveryRequired,
        })
        .expect("serialize"),
        serde_json::json!({
            "status": "blocked",
            "reason": "acceptRecoveryRequired"
        })
    );
}

#[test]
fn workspace_recovery_plan_does_not_claim_ordinary_startup_activity() {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "workspace-recovery-plan");
    for status in [ActionStatus::Active, ActionStatus::Failed] {
        let mut action = implementation("resume:workspace-recovery", &running);
        action.kind = ActionKey::ResumeChange;
        action.actor = ActionActor::Human;
        action.source_command_id = Some("recover-command".into());
        action.status = status;
        action.steps = crate::action::startup::recovery_plan(&[]).unwrap();
        let mut actions = ActionStore::default();
        actions.executions.insert(action.id.clone(), action);
        let runtime = build(running.clone(), &authority, &actions);
        assert_eq!(
            runtime.state,
            ChangeRuntimeState::Running {
                activity: RunningRuntimeActivity::Idle,
                attention: None,
                notices: vec![],
            }
        );
        assert_eq!(
            runtime.workspace_recovery_admission(),
            CapabilityDecision::Allowed
        );
    }
}
