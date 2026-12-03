#![cfg(test)]
use super::*;

#[test]
fn safely_settled_resume_preflight_is_history_but_unknown_effect_is_not() {
    let mut action = super::super::test_support::sample_execution();
    action.kind = ActionKey::ResumeChange;
    action.actor = super::super::ActionActor::Human;
    action.session_id = None;
    action.attempt_id = None;
    action.status = ActionStatus::Cancelled;
    action.recoverable = false;
    action.error_code = Some(crate::action::ErrorCode::new(90003));
    action.source_command_id = Some("resume-original".into());
    action.result_summary =
        Some(serde_json::json!({"startupRequest":{"expectedRevision":3,"outputLocale":"zh-CN"}}));
    action.steps = plan(&[]).unwrap();
    action.steps[0].status = ActionStepStatus::Failed;
    action.steps[0].started_at_ms = Some(11);
    action.steps[0].finished_at_ms = Some(12);
    action.steps[0].diagnostic = Some(serde_json::json!({"message":"original failure"}));
    for step in action.steps.iter_mut().skip(1) {
        step.status = ActionStepStatus::Skipped;
        step.finished_at_ms = Some(13);
    }
    let project = action.project_id.clone();
    let change = action.change_id.clone().unwrap();
    assert!(
        unfinished_plan(&[action.clone()], &project, &change)
            .unwrap()
            .is_none()
    );
    action.steps[1].started_at_ms = Some(13);
    assert!(
        unfinished_plan(&[action], &project, &change)
            .unwrap()
            .is_some()
    );
}

#[test]
fn only_exact_compensated_draft_shape_leaves_startup_history() {
    let mut action = super::super::test_support::sample_execution();
    action.kind = ActionKey::ApproveAndRun;
    action.actor = super::super::ActionActor::Human;
    action.session_id = None;
    action.status = ActionStatus::Cancelled;
    action.recoverable = false;
    action.error_code = Some(crate::action::ErrorCode::new(90003));
    action.source_command_id = Some("original".into());
    action.result_summary =
        Some(serde_json::json!({"startupRequest":{"expectedRevision":3,"expectedCommit":"abc"}}));
    action.steps = plan(&[]).unwrap();
    action.steps[0].status = ActionStepStatus::Failed;
    action.steps[0].started_at_ms = Some(11);
    action.steps[0].finished_at_ms = Some(12);
    action.steps[0].diagnostic = Some(serde_json::json!({"message":"original error"}));
    for step in action.steps.iter_mut().skip(1) {
        step.status = ActionStepStatus::Skipped;
        step.finished_at_ms = Some(13);
    }
    let project = action.project_id.clone();
    let change = action.change_id.clone().unwrap();
    assert!(is_safely_settled_draft(&action));
    assert!(
        unfinished_plan(&[action.clone()], &project, &change)
            .unwrap()
            .is_none()
    );
    assert!(validate_execution(&action.steps).is_ok());
    for mode in 0..5 {
        let mut unknown = action.clone();
        match mode {
            0 => unknown.recoverable = true,
            1 => unknown.steps[1].started_at_ms = Some(13),
            2 => unknown.steps[1].status = ActionStepStatus::Failed,
            3 => unknown.source_command_id = None,
            _ => unknown.result_summary = Some(serde_json::json!({"startupRequest":{}})),
        }
        assert!(!is_safely_settled_draft(&unknown));
        assert!(
            unfinished_plan(&[unknown], &project, &change)
                .unwrap_or(None)
                .is_some()
                || mode == 3
        );
    }
}

#[test]
fn unfinished_startup_keeps_identity_until_startup_is_settled() {
    let mut action = super::super::test_support::sample_execution();
    action.kind = ActionKey::ApproveAndRun;
    action.status = ActionStatus::Failed;
    action.source_command_id = Some("original".into());
    action.steps = plan(&[]).unwrap();
    action.steps[0].status = ActionStepStatus::Completed;
    action.steps[1].status = ActionStepStatus::Failed;
    let project = action.project_id.clone();
    let change = action.change_id.clone().unwrap();
    assert_eq!(
        unfinished_plan(&[action.clone()], &project, &change)
            .unwrap()
            .unwrap()
            .source_command_id
            .as_deref(),
        Some("original")
    );
    assert_eq!(
        plan_activity(&[action.clone()], &project, &change),
        PlanActivity::Interrupted
    );
    let mut active = action.clone();
    active.status = ActionStatus::Active;
    assert_eq!(
        plan_activity(&[active], &project, &change),
        PlanActivity::Active
    );
    assert!(unfinished_plan(&[action.clone(), action.clone()], &project, &change).is_err());
    action.steps.last_mut().unwrap().status = ActionStepStatus::Completed;
    assert!(
        unfinished_plan(&[action.clone()], &project, &change)
            .unwrap()
            .is_some()
    );
    action.status = ActionStatus::Completed;
    assert!(
        unfinished_plan(&[action], &project, &change)
            .unwrap()
            .is_none()
    );
}

#[test]
fn recovery_plan_requires_reconstruction_commit_before_preparation_and_agent() {
    let mut steps = recovery_plan(&[]).unwrap();
    assert_eq!(
        steps
            .iter()
            .map(|step| step.key.as_str())
            .collect::<Vec<_>>(),
        [
            "preflight",
            "workspaceUsers",
            "workspaceRebuild",
            "workspaceCommit",
            "managedTools",
            "workspacePreparation",
            "runtimeRecovery",
            "agentStartup"
        ]
    );
    assert!(
        transition(
            &mut steps,
            "managedTools",
            ActionStepStatus::Active,
            1,
            None
        )
        .is_err()
    );
    for key in ["preflight", "workspaceUsers", "workspaceRebuild"] {
        transition(&mut steps, key, ActionStepStatus::Active, 2, None).unwrap();
        transition(&mut steps, key, ActionStepStatus::Completed, 3, None).unwrap();
    }
    assert!(
        transition(
            &mut steps,
            "workspacePreparation",
            ActionStepStatus::Active,
            4,
            None
        )
        .is_err()
    );
    transition(
        &mut steps,
        "workspaceCommit",
        ActionStepStatus::Active,
        4,
        None,
    )
    .unwrap();
    transition(
        &mut steps,
        "workspaceCommit",
        ActionStepStatus::Failed,
        5,
        Some("Core commit failed".into()),
    )
    .unwrap();
    assert!(
        transition(
            &mut steps,
            "managedTools",
            ActionStepStatus::Active,
            6,
            None
        )
        .is_err()
    );
    let restored: Vec<ActionStep> =
        serde_json::from_value(serde_json::to_value(&steps).unwrap()).unwrap();
    validate_execution(&restored).unwrap();
    let mut bypass = recovery_plan(&[]).unwrap();
    bypass
        .iter_mut()
        .find(|step| step.key == "managedTools")
        .unwrap()
        .depends_on = Some(vec!["preflight".into()]);
    assert!(validate_execution(&bypass).is_err());
    let mut partial = recovery_plan(&[]).unwrap();
    partial.retain(|step| step.key != "workspaceCommit");
    assert!(validate_execution(&partial).is_err());
    let mut historical = plan(&[]).unwrap();
    historical.retain(|step| step.key != "managedTools");
    historical
        .iter_mut()
        .find(|step| step.key == "workspacePreparation")
        .unwrap()
        .depends_on = Some(vec!["preflight".into()]);
    validate_execution(&historical).unwrap();
}

#[test]
fn recovery_services_retain_existing_dependency_edges_and_gate_agent_dispatch() {
    use crate::runtime::{ProjectServiceConfiguration, ServiceBundleReference, ServiceId};
    let service = |id: &str, dependencies: Vec<ServiceId>| {
        ProjectServiceDefinition::new(
            ServiceId::parse(id).unwrap(),
            ProjectServiceConfiguration {
                format_version: 1,
                name: id.into(),
                bundle: ServiceBundleReference {
                    id: "test".into(),
                    version: "1".into(),
                    digest: "a".repeat(64),
                },
                configuration: serde_json::json!({}),
                depends_on_service_ids: dependencies,
                presentation: None,
                timeout_seconds: 30,
            },
        )
    };
    let mut steps = recovery_plan(&[
        service("api", vec![]),
        service("web", vec![ServiceId::parse("api").unwrap()]),
    ])
    .unwrap();
    for key in [
        "preflight",
        "workspaceUsers",
        "workspaceRebuild",
        "workspaceCommit",
        "managedTools",
        "workspacePreparation",
        "runtimeRecovery",
        "tiltStartup",
    ] {
        transition(&mut steps, key, ActionStepStatus::Active, 1, None).unwrap();
        transition(&mut steps, key, ActionStepStatus::Completed, 2, None).unwrap();
    }
    assert!(transition(&mut steps, "service:web", ActionStepStatus::Active, 3, None).is_err());
    transition(&mut steps, "service:api", ActionStepStatus::Active, 3, None).unwrap();
    transition(
        &mut steps,
        "service:api",
        ActionStepStatus::Completed,
        4,
        None,
    )
    .unwrap();
    assert!(
        transition(
            &mut steps,
            "agentStartup",
            ActionStepStatus::Active,
            5,
            None
        )
        .is_err()
    );
    transition(&mut steps, "service:web", ActionStepStatus::Active, 5, None).unwrap();
    transition(
        &mut steps,
        "service:web",
        ActionStepStatus::Completed,
        6,
        None,
    )
    .unwrap();
    transition(
        &mut steps,
        "agentStartup",
        ActionStepStatus::Active,
        7,
        None,
    )
    .unwrap();
    validate_execution(&steps).unwrap();
}
#[test]
fn action_store_accepts_dependency_plan_and_rejects_bypassed_prerequisites() {
    let mut execution = super::super::test_support::sample_execution();
    execution.kind = super::super::ActionKey::ResumeChange;
    execution.presentation = super::super::ActionPresentation::Dialog;
    execution.steps = plan(&[]).unwrap();
    assert_eq!(
        execution
            .steps
            .iter()
            .find(|step| step.key == "workspacePreparation")
            .unwrap()
            .timeout_seconds,
        Some(WORKSPACE_PREPARATION_TIMEOUT_SECONDS)
    );
    let mut store = super::super::ActionStore::default();
    assert!(execution.validate().is_ok());
    execution.steps[3].status = ActionStepStatus::Active;
    assert!(execution.validate().is_err());
    execution.steps[3].status = ActionStepStatus::Pending;
    store.executions.insert(execution.id.clone(), execution);
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("actions.json");
    std::fs::write(&path, serde_json::to_vec(&store).unwrap()).unwrap();
    super::super::ActionStore::load(&path).unwrap();
    let mut parallel = super::super::test_support::sample_execution();
    parallel.kind = super::super::ActionKey::ResumeChange;
    parallel.presentation = super::super::ActionPresentation::Dialog;
    parallel.steps = plan(&[]).unwrap();
    for step in &mut parallel.steps[..4] {
        step.status = ActionStepStatus::Completed;
    }
    parallel.steps.insert(
        4,
        ActionStep {
            key: "tiltStartup".into(),
            depends_on: Some(vec!["runtimeRecovery".into()]),
            status: ActionStepStatus::Completed,
            ..Default::default()
        },
    );
    for key in ["service:a", "service:b"] {
        parallel.steps.insert(
            5,
            ActionStep {
                key: key.into(),
                depends_on: Some(vec!["tiltStartup".into()]),
                status: ActionStepStatus::Active,
                ..Default::default()
            },
        );
    }
    parallel.steps.last_mut().unwrap().depends_on =
        Some(vec!["service:a".into(), "service:b".into()]);
    assert!(parallel.validate().is_ok());
    parallel.steps.last_mut().unwrap().status = ActionStepStatus::Active;
    assert!(parallel.validate().is_err());
}
#[test]
fn prerequisites_gate_effects_and_preserve_failure_and_timing() {
    let mut steps = plan(&[]).unwrap();
    assert!(
        transition(
            &mut steps,
            "agentStartup",
            ActionStepStatus::Active,
            1,
            None
        )
        .is_err()
    );
    transition(&mut steps, "preflight", ActionStepStatus::Active, 2, None).unwrap();
    transition(
        &mut steps,
        "preflight",
        ActionStepStatus::Completed,
        3,
        None,
    )
    .unwrap();
    transition(
        &mut steps,
        "managedTools",
        ActionStepStatus::Active,
        3,
        None,
    )
    .unwrap();
    transition(
        &mut steps,
        "managedTools",
        ActionStepStatus::Completed,
        4,
        None,
    )
    .unwrap();
    transition(
        &mut steps,
        "workspacePreparation",
        ActionStepStatus::Skipped,
        4,
        Some("Existing verified receipt".into()),
    )
    .unwrap();
    transition(
        &mut steps,
        "runtimeRecovery",
        ActionStepStatus::Active,
        5,
        None,
    )
    .unwrap();
    transition(
        &mut steps,
        "runtimeRecovery",
        ActionStepStatus::Failed,
        6,
        Some("Identity mismatch".into()),
    )
    .unwrap();
    assert!(
        transition(
            &mut steps,
            "agentStartup",
            ActionStepStatus::Active,
            7,
            None
        )
        .is_err()
    );
    assert_eq!(steps[3].started_at_ms, Some(5));
    assert_eq!(steps[3].finished_at_ms, Some(6));
    assert_eq!(steps[4].status, ActionStepStatus::Pending);
    let restored: Vec<ActionStep> =
        serde_json::from_slice(&serde_json::to_vec(&steps).unwrap()).unwrap();
    assert_eq!(restored, steps);
}
#[test]
fn cycle_and_unknown_prerequisite_are_rejected() {
    let mut steps = plan(&[]).unwrap();
    steps[0].depends_on = Some(vec!["agentStartup".into()]);
    assert!(validate(&steps).is_err());
    steps[0].depends_on = Some(vec!["missing".into()]);
    assert!(validate(&steps).is_err());
}

#[test]
fn workspace_recovery_plan_remains_with_its_own_owner() {
    let mut ordinary = super::super::test_support::sample_execution();
    ordinary.kind = ActionKey::ResumeChange;
    ordinary.status = ActionStatus::Failed;
    ordinary.attempt_id = Some(crate::authority::AttemptId::from("attempt-1".to_string()));
    ordinary.source_command_id = Some("resume-command".into());
    ordinary.steps = plan(&[]).unwrap();
    ordinary.steps[0].status = ActionStepStatus::Failed;
    ordinary.steps[0].started_at_ms = Some(20);
    ordinary.steps[0].finished_at_ms = Some(21);
    ordinary.steps[0].diagnostic = Some(serde_json::json!({"message": "original startup failed"}));
    let project = ordinary.project_id.clone();
    let change = ordinary.change_id.clone().unwrap();
    assert!(
        unfinished_plan(&[ordinary.clone()], &project, &change)
            .unwrap()
            .is_some()
    );

    let mut recovery = ordinary;
    recovery.steps = recovery_plan(&[]).unwrap();
    assert!(
        recovery
            .steps
            .iter()
            .any(|step| step.key == "workspaceRebuild")
    );
    assert!(
        unfinished_plan(&[recovery], &project, &change)
            .unwrap()
            .is_none()
    );
}

#[test]
fn compensated_running_settlement_is_history_only_for_its_exact_shape() {
    let mut action = super::super::test_support::sample_execution();
    action.kind = ActionKey::ApproveAndRun;
    action.actor = super::super::ActionActor::Human;
    action.attempt_id = Some(crate::authority::AttemptId::from("attempt-1".to_string()));
    action.session_id = None;
    action.status = ActionStatus::Cancelled;
    action.recoverable = false;
    action.error_code = Some(crate::action::ErrorCode::new(90003));
    action.source_command_id = Some("start-command".into());
    action.result_summary = Some(serde_json::json!({
        "startupRequest": {"expectedRevision": 1, "expectedCommit": "abc"},
        "startupCompensation": {
            "kind": "agentTurnNotAdmitted",
            "turnId": "turn:start-command:session-turn",
            "attemptId": "attempt-1"
        }
    }));
    action.steps = plan(&[]).unwrap();
    action.steps[0].status = ActionStepStatus::Failed;
    action.steps[0].started_at_ms = Some(10);
    action.steps[0].finished_at_ms = Some(11);
    action.steps[0].diagnostic = Some(serde_json::json!({"message": "start failed"}));
    for step in action.steps.iter_mut().skip(1) {
        step.status = ActionStepStatus::Skipped;
        step.finished_at_ms = Some(12);
        step.detail = Some("no external effect".into());
    }
    let project = action.project_id.clone();
    let change = action.change_id.clone().unwrap();
    assert!(!is_safely_settled_draft(&action));
    assert!(
        unfinished_plan(&[action.clone()], &project, &change)
            .unwrap()
            .is_none()
    );

    let mut unknown = action;
    unknown
        .steps
        .iter_mut()
        .find(|step| step.key == "agentStartup")
        .unwrap()
        .status = ActionStepStatus::Failed;
    unknown
        .steps
        .iter_mut()
        .find(|step| step.key == "agentStartup")
        .unwrap()
        .finished_at_ms = Some(13);
    assert!(
        unfinished_plan(&[unknown.clone()], &project, &change)
            .unwrap()
            .is_some()
    );

    let mut compensated = unknown.clone();
    let preflight = compensated
        .steps
        .iter_mut()
        .find(|step| step.key == "preflight")
        .unwrap();
    preflight.status = ActionStepStatus::Completed;
    preflight.diagnostic = None;
    let agent = compensated
        .steps
        .iter_mut()
        .find(|step| step.key == "agentStartup")
        .unwrap();
    agent.started_at_ms = Some(12);
    agent.diagnostic = Some(serde_json::json!({"message": "permission rejected"}));
    let mut without_turn = compensated.clone();
    without_turn.result_summary = Some(serde_json::json!({
        "startupRequest": {"expectedRevision": 1, "expectedCommit": "abc"},
        "startupCompensation": {"kind": "agentTurnNotAdmitted"}
    }));
    assert!(
        unfinished_plan(&[without_turn], &project, &change)
            .unwrap()
            .is_some()
    );
    compensated.result_summary = Some(serde_json::json!({
        "startupRequest": {"expectedRevision": 1, "expectedCommit": "abc"},
        "startupCompensation": {
            "kind": "agentTurnNotAdmitted",
            "turnId": "turn:start-command:session-turn",
            "attemptId": "attempt-1"
        }
    }));
    assert!(is_safely_settled_compensated_startup(&compensated));
    let mut without_attempt = compensated.clone();
    without_attempt.result_summary = Some(serde_json::json!({
        "startupRequest": {"expectedRevision": 1, "expectedCommit": "abc"},
        "startupCompensation": {
            "kind": "agentTurnNotAdmitted",
            "turnId": "turn:start-command:session-turn"
        }
    }));
    assert!(!is_safely_settled_compensated_startup(&without_attempt));
    let mut bound_session = compensated.clone();
    bound_session.session_id = Some(crate::session::SessionId::from(
        "session:original".to_string(),
    ));
    assert!(is_safely_settled_compensated_startup(&bound_session));
    assert!(
        unfinished_plan(&[compensated], &project, &change)
            .unwrap()
            .is_none()
    );
}

#[test]
fn compensated_running_settles_a_failure_before_agent_startup() {
    let mut action = super::super::test_support::sample_execution();
    action.kind = ActionKey::ApproveAndRun;
    action.actor = super::super::ActionActor::Human;
    action.attempt_id = None;
    action.session_id = None;
    action.status = ActionStatus::Cancelled;
    action.recoverable = false;
    action.error_code = Some(crate::action::ErrorCode::new(90003));
    action.source_command_id = Some("start-command".into());
    action.result_summary = Some(serde_json::json!({
        "startupRequest": {"expectedRevision": 1, "expectedCommit": "abc"},
        "startupCompensation": {
            "kind": "agentTurnNotAdmitted",
            "turnId": "turn:start-command:session-turn",
            "attemptId": "attempt:start-command"
        }
    }));
    action.steps = plan(&[]).unwrap();
    let failure = action
        .steps
        .iter_mut()
        .find(|step| step.key == "managedTools")
        .unwrap();
    failure.status = ActionStepStatus::Failed;
    failure.started_at_ms = Some(12);
    failure.finished_at_ms = Some(13);
    failure.diagnostic = Some(serde_json::json!({"message": "preparation failed"}));
    for step in action
        .steps
        .iter_mut()
        .filter(|step| step.key != "managedTools")
    {
        if step.key == "preflight" {
            step.status = ActionStepStatus::Completed;
            step.started_at_ms = Some(10);
            step.finished_at_ms = Some(11);
        } else {
            step.status = ActionStepStatus::Skipped;
            step.started_at_ms = None;
            step.finished_at_ms = Some(14);
        }
    }
    let project = action.project_id.clone();
    let change = action.change_id.clone().unwrap();
    assert!(is_safely_settled_compensated_startup(&action));
    assert!(
        unfinished_plan(&[action], &project, &change)
            .unwrap()
            .is_none()
    );
}
