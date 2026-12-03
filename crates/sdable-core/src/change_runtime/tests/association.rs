#![cfg(test)]
use super::*;
use crate::{
    acceptance::{AcceptProgress, AcceptStepState},
    action::association::{
        AcceptOwnerObservation, ActionDecision, ActionObject, for_change, without_change,
    },
};

#[test]
fn unbound_actions_keep_proven_project_and_session_scope() {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "scope");
    let mut action = implementation("project-action", &running);
    action.kind = ActionKey::StopAll;
    action.change_id = None;
    action.status = ActionStatus::Completed;
    let observed = without_change(&action);
    assert!(matches!(observed.object, ActionObject::Project { .. }));
    assert_eq!(
        observed.continuation_decision,
        ActionDecision::Known(CapabilityDecision::NotApplicable)
    );
    action.kind = ActionKey::AgentTurn;
    action.actor = ActionActor::Human;
    action.session_id = Some("session:target".to_string().into());
    assert!(matches!(
        without_change(&action).object,
        ActionObject::Session { .. }
    ));
    action.actor = ActionActor::Agent {
        session_id: "session:source".into(),
    };
    action.session_id = Some("session:source".to_string().into());
    assert!(matches!(
        without_change(&action).object,
        ActionObject::Unknown { .. }
    ));
}

#[test]
fn completed_accept_keeps_independent_old_failure_and_active_responsibility() {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "associated-accept");
    let (ready, basis) = authority
        .form_ready_with_review_fixture_and_basis(
            &project(),
            &running.id,
            CommandId::from("ready-associated".to_string()),
            running.revision,
            running.attempt_id.clone().unwrap(),
            "candidate".into(),
        )
        .unwrap();
    let mut old = implementation("accept:old", &ready);
    old.kind = ActionKey::AcceptChange;
    old.source_command_id = Some("accept:A".into());
    old.status = ActionStatus::Failed;
    old.blocker = Some("original failure".into());
    let saved = old.clone();
    let mut actions = ActionStore::default();
    actions.executions.insert(old.id.clone(), old.clone());
    let mut completed = old.clone();
    completed.id = "accept:new".to_string().into();
    completed.source_command_id = Some("accept:B".into());
    completed.status = ActionStatus::Completed;
    completed.blocker = None;
    actions
        .executions
        .insert(completed.id.clone(), completed.clone());
    let mut progress = AcceptProgress::new(
        project(),
        ready.id.clone(),
        ready.revision,
        "accept:B".into(),
    );
    progress.presented_basis = Some(basis);
    for step in &mut progress.steps {
        step.state = AcceptStepState::Completed;
    }
    authority.set_accept_progress(progress).unwrap();
    let ready_runtime = build(ready.clone(), &authority, &actions);
    assert!(matches!(
        for_change(&old, &ready_runtime, AcceptOwnerObservation::Observed).continuation_decision,
        ActionDecision::Unknown(_)
    ));
    let mut failed_b = completed.clone();
    failed_b.status = ActionStatus::Failed;
    assert_eq!(
        for_change(&failed_b, &ready_runtime, AcceptOwnerObservation::Observed)
            .continuation_decision,
        ActionDecision::Known(CapabilityDecision::Allowed)
    );
    assert!(matches!(
        for_change(
            &failed_b,
            &ready_runtime,
            AcceptOwnerObservation::Unavailable
        )
        .continuation_decision,
        ActionDecision::Unknown(_)
    ));
    let lease = authority
        .acquire_writer_lease(&project(), "accept-owner")
        .unwrap();
    authority
        .prepare_accept_finalization(&project(), &ready.id, &lease)
        .unwrap();
    authority
        .complete_accept_finalization(&project(), &ready.id, &lease)
        .unwrap();
    let done = authority
        .changes()
        .find(|change| change.id == ready.id)
        .unwrap()
        .clone();
    let mut runtime = build(done, &authority, &actions);
    let observed = for_change(&old, &runtime, AcceptOwnerObservation::Observed);
    assert_eq!(
        observed.current_decision,
        ActionDecision::Known(CapabilityDecision::NotApplicable)
    );
    assert!(matches!(
        observed.continuation_decision,
        ActionDecision::Unknown(_)
    ));
    assert_eq!(observed.responsibility.status, "unknown");
    let projection = crate::authority::ChangeListProjection {
        change: runtime.change.clone().into(),
        state: runtime.state.clone(),
        integrity: runtime.integrity.clone(),
        capabilities: runtime.capabilities.clone(),
        accept_execution: runtime.accept_execution.clone(),
        cleanup_progress: runtime.cleanup_progress.clone(),
        workspace_path: None,
        work_round: None,
    };
    assert_eq!(
        observed,
        crate::action::association::for_change_observation(
            &old,
            &projection,
            runtime.accept_progress.as_ref(),
            runtime.accept_execution.as_ref(),
            &runtime.effect_receipts,
            AcceptOwnerObservation::Observed,
            None,
            None,
        )
    );
    let encoded = serde_json::to_value(&observed).unwrap();
    assert_eq!(encoded["executionId"], old.id.as_str());
    assert_eq!(encoded["originalBasis"]["sourceCommandId"], "accept:A");
    assert_eq!(encoded["currentDecision"]["status"], "notApplicable");
    assert_eq!(encoded["responsibility"]["status"], "unknown");
    assert!(matches!(
        for_change(&completed, &runtime, AcceptOwnerObservation::Unavailable).continuation_decision,
        ActionDecision::Unknown(_)
    ));
    assert_eq!(actions.execution(&old.id), Some(&saved));
    assert_eq!(actions.execution(&completed.id), Some(&completed));
    runtime.accept_execution = Some(crate::acceptance::AcceptExecution {
        execution_id: "live-A".into(),
        stop_failure: None,
        project_id: project(),
        change_id: ready.id.clone(),
        command_id: "accept:A".into(),
        step: None,
        stopping: false,
    });
    assert_eq!(
        for_change(&old, &runtime, AcceptOwnerObservation::Observed)
            .responsibility
            .status,
        "active"
    );
    old.status = ActionStatus::Active;
    assert!(matches!(
        for_change(&old, &runtime, AcceptOwnerObservation::Observed).continuation_decision,
        ActionDecision::Unknown(_)
    ));
}

#[test]
fn old_startup_attempt_does_not_inherit_new_run_qualification() {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change_with_description(
            &project(),
            CommandId::from("create-associated-startup".to_string()),
            "Startup".into(),
            "Actual attempt replacement".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    let old_attempt = AttemptId::from("attempt:previous".to_string());
    authority
        .reserve_attempt(
            &project(),
            &draft.id,
            CommandId::from("reserve-old-attempt".to_string()),
            draft.revision,
            old_attempt.clone(),
            "main".into(),
            draft.workspace.id.clone().unwrap(),
        )
        .unwrap();
    let reset = authority
        .discard_draft_preparation(&project(), &draft.id)
        .unwrap();
    let running = authority
        .begin_running_with_basis(
            &project(),
            &draft.id,
            CommandId::from("start-new-attempt".to_string()),
            reset.revision,
            AttemptId::from("attempt:new".to_string()),
            reset.workspace.id.clone().unwrap(),
            "main".into(),
            "abc".into(),
            "catalog".into(),
            vec![],
        )
        .unwrap();
    let runtime = build(running.clone(), &authority, &ActionStore::default());
    for kind in [ActionKey::ApproveAndRun, ActionKey::ResumeChange] {
        let mut old = implementation("startup:old", &running);
        old.kind = kind;
        old.status = ActionStatus::Failed;
        old.attempt_id = Some(old_attempt.clone());
        let observed = for_change(&old, &runtime, AcceptOwnerObservation::Observed);
        assert_eq!(
            observed.continuation_decision,
            ActionDecision::Known(CapabilityDecision::NotApplicable)
        );
        old.attempt_id = None;
        assert!(matches!(
            for_change(&old, &runtime, AcceptOwnerObservation::Observed).continuation_decision,
            ActionDecision::Unknown(_)
        ));
        old.status = ActionStatus::Active;
        old.attempt_id = Some(old_attempt.clone());
        assert!(matches!(
            for_change(&old, &runtime, AcceptOwnerObservation::Observed).continuation_decision,
            ActionDecision::Unknown(_)
        ));
    }
}

#[test]
fn agent_turn_uses_exact_receipt_target_instead_of_source_session() {
    use crate::action::association::for_session;
    use crate::session::{SessionSpace, TurnId};
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "agent-target");
    let mut sessions = SessionStore::default();
    let target = sessions
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "agent".into(),
            "open-target".into(),
        )
        .unwrap();
    let turn = TurnId::from("turn:target".to_string());
    sessions
        .begin_turn(
            turn.clone(),
            &target.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "event".into(),
            1,
        )
        .unwrap();
    sessions
        .bind_turn_receipt(&turn, "action:target".into())
        .unwrap();
    let mut action = implementation("action:target", &running);
    action.kind = ActionKey::AgentTurn;
    action.change_id = None;
    action.actor = ActionActor::Agent {
        session_id: "session:source".into(),
    };
    action.session_id = Some("session:source".to_string().into());
    let observation = for_session(&action, &sessions);
    assert_eq!(
        observation.object,
        ActionObject::Session {
            project_id: project(),
            session_id: target.id.clone()
        }
    );
    assert_eq!(observation.responsibility.status, "active");
    action.result_summary = Some(serde_json::json!({"turnId":"turn:other"}));
    let conflict = for_session(&action, &sessions);
    assert!(matches!(conflict.object, ActionObject::Unknown { .. }));
    assert!(matches!(
        conflict.continuation_decision,
        ActionDecision::Unknown(_)
    ));
    action.result_summary = None;
    action.id = "action:unrelated".to_string().into();
    let missing = for_session(&action, &sessions);
    assert!(matches!(missing.object, ActionObject::Unknown { .. }));
    assert_eq!(missing.responsibility.status, "unknown");
    action.session_id = Some(target.id.clone());
    assert!(
        matches!(for_session(&action, &sessions).object, ActionObject::Session { session_id, .. } if session_id == target.id)
    );
}

#[test]
fn definition_qualification_comes_from_current_change_runtime() {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "definition-capability");
    let runtime = build(running.clone(), &authority, &ActionStore::default());
    let mut action = implementation("definition", &running);
    action.kind = ActionKey::DefineChange;
    assert_eq!(
        for_change(&action, &runtime, AcceptOwnerObservation::Unavailable).current_decision,
        ActionDecision::Known(runtime.capabilities.materialize_definition)
    );
}

#[test]
fn capture_for_an_old_attempt_is_not_current_but_responsibility_remains_unknown() {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "capture-basis");
    let runtime = build(running.clone(), &authority, &ActionStore::default());
    let mut action = implementation("capture:old", &running);
    action.kind = ActionKey::PreviewCapture;
    action.attempt_id = Some("attempt:old".to_string().into());
    let observed = for_change(&action, &runtime, AcceptOwnerObservation::Unavailable);
    assert_eq!(
        observed.current_decision,
        ActionDecision::Known(CapabilityDecision::NotApplicable)
    );
    assert_eq!(observed.responsibility.status, "unknown");
    assert!(matches!(
        observed.continuation_decision,
        ActionDecision::Unknown(_)
    ));
}

#[test]
fn project_stop_and_file_commit_keep_scope_and_exact_responsibility() {
    use crate::action::association::{for_project_files, for_project_stop};
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "project-actions");
    let mut action = implementation("project:stop", &running);
    action.change_id = None;
    action.kind = ActionKey::StopAll;
    assert_eq!(
        for_project_stop(&action, true).current_decision,
        ActionDecision::Known(CapabilityDecision::Allowed)
    );
    assert!(matches!(
        for_project_stop(&action, false).current_decision,
        ActionDecision::Known(CapabilityDecision::Busy { .. })
    ));
    action.result_summary = Some(
        serde_json::json!({"pending": [{"target": "agentSessions", "resourceId": project()}]}),
    );
    let pending = for_project_stop(&action, true);
    assert_eq!(pending.responsibility.status, "unknown");
    assert!(pending.responsibility.reason.contains("原 Turn"));
    action.result_summary = None;
    action.kind = ActionKey::IntegratePreview;
    action.status = ActionStatus::Completed;
    let pending = for_project_files(&action, true, false);
    assert_eq!(pending.responsibility.status, "unresolved");
    assert!(matches!(
        pending.continuation_decision,
        ActionDecision::Unknown(_)
    ));
    let ready = for_project_files(&action, true, true);
    assert_eq!(
        ready.continuation_decision,
        ActionDecision::Known(CapabilityDecision::Allowed)
    );
    let done = for_project_files(&action, false, true);
    assert_eq!(done.responsibility.status, "settled");
    assert_eq!(
        done.continuation_decision,
        ActionDecision::Known(CapabilityDecision::NotApplicable)
    );
}

#[test]
fn each_action_kind_keeps_its_domain_object_scope() {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "all-action-objects");
    for kind in [
        ActionKey::DefineChange,
        ActionKey::ImplementChange,
        ActionKey::VerifyCandidate,
        ActionKey::ApproveAndRun,
        ActionKey::ResumeChange,
        ActionKey::AcceptChange,
        ActionKey::AdmitEvidence,
    ] {
        let mut action = implementation("object", &running);
        action.kind = kind;
        assert!(
            matches!(without_change(&action).object, ActionObject::Change { .. }),
            "{kind:?}"
        );
    }
    let mut action = implementation("object", &running);
    for kind in [
        ActionKey::PreviewCapture,
        ActionKey::StartPreview,
        ActionKey::StopPreview,
    ] {
        action.kind = kind;
        assert!(
            matches!(without_change(&action).object, ActionObject::Attempt { .. }),
            "{kind:?}"
        );
    }
    action.change_id = None;
    for kind in [ActionKey::StopAll, ActionKey::IntegratePreview] {
        action.kind = kind;
        assert!(
            matches!(without_change(&action).object, ActionObject::Project { .. }),
            "{kind:?}"
        );
    }
    action.kind = ActionKey::AgentTurn;
    action.actor = ActionActor::Human;
    action.session_id = Some("session:target".to_string().into());
    assert!(matches!(
        without_change(&action).object,
        ActionObject::Session { .. }
    ));
}

#[test]
fn evidence_and_verification_keep_original_receipt_and_request_basis() {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "evidence-basis");
    let runtime = build(running.clone(), &authority, &ActionStore::default());
    let mut evidence = implementation("evidence", &running);
    evidence.kind = ActionKey::AdmitEvidence;
    evidence.status = ActionStatus::Completed;
    let observed = for_change(&evidence, &runtime, AcceptOwnerObservation::Unavailable);
    assert_eq!(observed.responsibility.status, "unknown");
    assert_eq!(
        observed.continuation_decision,
        ActionDecision::Known(CapabilityDecision::NotApplicable)
    );
    assert_eq!(
        crate::action::association::with_committed_results(&evidence, observed, false, true)
            .responsibility
            .status,
        "settled"
    );
    let mut verify = implementation("verify", &running);
    verify.kind = ActionKey::VerifyCandidate;
    verify.status = ActionStatus::Failed;
    verify.source_command_id = Some("verify:original".into());
    let observed = for_change(&verify, &runtime, AcceptOwnerObservation::Unavailable);
    assert_eq!(
        observed.continuation_decision,
        ActionDecision::Known(CapabilityDecision::NotApplicable)
    );
    assert_eq!(observed.responsibility.status, "unknown");
    verify.status = ActionStatus::Active;
    verify.attempt_id = Some("attempt:old".to_string().into());
    assert!(matches!(
        for_change(&verify, &runtime, AcceptOwnerObservation::Unavailable).continuation_decision,
        ActionDecision::Unknown(_)
    ));
}

#[test]
fn historical_turn_summary_resolves_original_target_without_pending_receipt() {
    use crate::action::association::for_session;
    use crate::session::{AgentTurnStatus, SessionSpace, TurnId};
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "turn-history");
    let mut sessions = SessionStore::default();
    let target = sessions
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "agent".into(),
            "open-history".into(),
        )
        .unwrap();
    let turn = TurnId::from("turn:history".to_string());
    sessions
        .begin_turn(
            turn.clone(),
            &target.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "event".into(),
            1,
        )
        .unwrap();
    sessions
        .finish_turn(&turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    let mut action = implementation("action:history", &running);
    action.kind = ActionKey::AgentTurn;
    action.change_id = None;
    action.status = ActionStatus::Completed;
    action.actor = ActionActor::Agent {
        session_id: "session:source".into(),
    };
    action.session_id = Some("session:source".to_string().into());
    action.result_summary = Some(serde_json::json!({"turnId": turn, "outcome": "completed"}));
    let result = for_session(&action, &sessions);
    assert!(
        matches!(result.object, ActionObject::Session { session_id, .. } if session_id == target.id)
    );
    assert_eq!(result.responsibility.status, "settled");
    assert_eq!(
        result.continuation_decision,
        ActionDecision::Known(CapabilityDecision::NotApplicable)
    );
}

#[test]
fn old_preview_attempt_cannot_continue_but_active_owner_is_not_declared_stopped() {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "preview-prior-attempt");
    let runtime = build(running.clone(), &authority, &ActionStore::default());
    for kind in [ActionKey::StartPreview, ActionKey::StopPreview] {
        let mut action = implementation("preview:old", &running);
        action.kind = kind;
        action.attempt_id = Some("attempt:old".to_string().into());
        action.status = ActionStatus::Failed;
        let prior = for_change(&action, &runtime, AcceptOwnerObservation::Unavailable);
        assert_eq!(
            prior.current_decision,
            ActionDecision::Known(CapabilityDecision::NotApplicable)
        );
        assert_eq!(
            prior.continuation_decision,
            ActionDecision::Known(CapabilityDecision::NotApplicable)
        );
        action.status = ActionStatus::Active;
        let live = for_change(&action, &runtime, AcceptOwnerObservation::Unavailable);
        assert!(matches!(
            live.continuation_decision,
            ActionDecision::Unknown(_)
        ));
        assert_eq!(live.responsibility.status, "unknown");
    }
}

#[test]
fn verification_result_requires_exact_original_material_and_configuration() {
    use crate::action::association::gate_result_matches;
    use crate::candidate_gate::{CandidateGateOutcome, CandidateGateResult};
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "gate-original-basis");
    let mut action = implementation("gate:original", &running);
    action.kind = ActionKey::VerifyCandidate;
    action.material_basis = Some("material:A".into());
    action.configuration_basis = Some("config:A".into());
    let mut gate = CandidateGateResult {
        project_id: project(),
        change_id: running.id.clone(),
        attempt_id: running.attempt_id.clone().unwrap(),
        action_execution_id: action.id.clone(),
        material_basis: "material:A".into(),
        configuration_basis: "config:A".into(),
        outcome: CandidateGateOutcome::Succeeded,
        reason: None,
    };
    assert!(gate_result_matches(&action, &gate));
    gate.material_basis = "material:B".into();
    assert!(!gate_result_matches(&action, &gate));
    gate.material_basis = "material:A".into();
    gate.configuration_basis = "config:B".into();
    assert!(!gate_result_matches(&action, &gate));
}

#[test]
fn unreadable_facts_keep_object_and_unknown_continuation() {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "unreadable");
    let mut action = implementation("start:read", &running);
    action.kind = ActionKey::StartPreview;
    action.status = ActionStatus::Completed;
    let observed = crate::action::association::unreadable(&action, "read failed");
    assert!(matches!(observed.object, ActionObject::Attempt { .. }));
    assert!(matches!(
        observed.continuation_decision,
        ActionDecision::Unknown(_)
    ));
    assert_eq!(observed.responsibility.status, "unknown");
}

#[test]
fn historical_verification_uses_observed_session_eligibility() {
    use crate::action::association::for_change_observation;
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "verify-consistency");
    let runtime = build(running.clone(), &authority, &ActionStore::default());
    let mut action = implementation("verify:consistency", &running);
    action.kind = ActionKey::VerifyCandidate;
    action.status = ActionStatus::Completed;
    action.source_command_id = Some("verify:request".into());
    let projection = crate::authority::ChangeListProjection {
        change: running.into(),
        state: runtime.state.clone(),
        integrity: runtime.integrity.clone(),
        capabilities: runtime.capabilities.clone(),
        accept_execution: None,
        cleanup_progress: runtime.cleanup_progress.clone(),
        workspace_path: None,
        work_round: None,
    };
    let observation = for_change_observation(
        &action,
        &projection,
        runtime.accept_progress.as_ref(),
        runtime.accept_execution.as_ref(),
        &runtime.effect_receipts,
        AcceptOwnerObservation::Observed,
        runtime
            .attempt
            .as_ref()
            .map(|attempt| attempt.state == crate::authority::AttemptState::Bound),
        Some(!runtime.sessions.is_empty()),
    );
    assert_eq!(
        observation.current_decision,
        for_change(&action, &runtime, AcceptOwnerObservation::Observed).current_decision
    );
    assert_eq!(
        observation.continuation_decision,
        ActionDecision::Known(CapabilityDecision::NotApplicable)
    );
}
