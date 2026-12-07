#![cfg(test)]
use super::*;
use sdable_core::{
    ProjectId,
    authority::{
        AttemptId, AttemptRecord, AttemptState, AuthorityStore, CommandId, FrozenDefinition, Stage,
    },
    session::{SessionEventKind, SessionMessageSource, SessionSpace, SessionStore},
    session_context::{ImplementationObjective, OutputLocale},
};

fn fixture(bound: bool) -> (AgentSession, SessionContextEnvelope) {
    let project = ProjectId::from("project:tool-context".to_owned());
    let mut authority = AuthorityStore::default();
    let mut change = authority
        .create_change_with_description(
            &project,
            CommandId::from("create".to_owned()),
            "范围".into(),
            "隔离目标".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    let attempt_id = AttemptId::from("attempt:tool-context".to_owned());
    change.stage = Stage::Running;
    change.attempt_id = Some(attempt_id.clone());
    change.frozen_definition = Some(FrozenDefinition {
        revision: 2,
        destination_ref: "main".into(),
        destination_head: "abc".into(),
        semantic_fingerprint: "basis".into(),
        spec_keys: vec![],
        requirement_keys: vec![],
        principle_keys: vec![],
    });
    let mut sessions = SessionStore::default();
    let session = if bound {
        sessions
            .open_change_session(
                &project,
                change.id.clone(),
                vec![],
                Stage::Running,
                Some(attempt_id.clone()),
                "codex".into(),
                "open".into(),
            )
            .unwrap()
    } else {
        sessions
            .open_global_session(
                &project,
                SessionSpace::Changes,
                "codex".into(),
                "open".into(),
            )
            .unwrap()
    };
    let attempt = AttemptRecord {
        id: attempt_id.clone(),
        project_id: project.clone(),
        change_id: change.id.clone(),
        target_ref: "sdable/isolated".into(),
        workspace_id: None,
        legacy_worktree_path: None,
        legacy_allocation_receipt_id: None,
        state: AttemptState::Bound,
    };
    let facts = SessionContextEnvelope {
        schema_version: sdable_core::session_context::SESSION_CONTEXT_SCHEMA_VERSION,
        output_locale: OutputLocale::ZhCn,
        lifecycle: vec![],
        current_stage: bound.then_some(Stage::Running),
        current_task: "验证目标投影".into(),
        implementation_execution: bound.then(|| ImplementationObjective {
            id: "implementation:current".to_owned().into(),
            project_id: project.clone(),
            change_id: Some(change.id.clone()),
            attempt_id: Some(attempt_id),
            objective: Some("隔离实施".into()),
            trigger: Some("human".into()),
            supersedes_execution_id: None,
        }),
        session_space: SessionSpace::Changes,
        subject: session.subject.clone(),
        project_id: project,
        workspace: "/isolated/current".into(),
        change_git: None,
        rework_context: None,
        workspace_observation: None,
        workspace_material_change: None,
        preview_context: None,
        peer_sessions: vec![],
        peer_sessions_omitted: 0,
        context_changes: vec![],
        context_changes_omitted: 0,
        initiative_goal: None,
        change: bound.then_some(change),
        attempt: bound.then_some(attempt),
        change_integrity: None,
        change_state: None,
        available_services: vec![],
        semantic_documents: vec![],
        evidence: vec![],
        evidence_bindings: vec![],
        candidates: vec![],
        guide_discovery: None,
        accepted_guide: vec![],
        guide_impacts: vec![],
    };
    (session, facts)
}

fn project(session: &AgentSession, facts: &SessionContextEnvelope, turn: &str) -> ToolContext {
    ToolContext::from_current(
        session,
        &TurnId::from(turn.to_owned()),
        &format!("user:{turn}"),
        &AgentInputDisplay {
            image_offsets: Vec::new(),
            kind: SessionEventKind::UserMessage,
            source: SessionMessageSource::Composer,
            display_text: None,
            human_input: None,
            image_count: 0,
        },
        facts,
        &[],
        agents::AgentPermissionMode::RequestApproval,
    )
}

#[test]
fn current_binding_reaches_input_and_discovery_without_rewriting_request_or_schema() {
    let (session, facts) = fixture(true);
    let scope = project(&session, &facts, "first");
    let original = "只检查当前目标；不要提交另一 Change，也不要重试历史 Evidence。";
    let mut input = AgentInput {
        instructions: "已有指令".into(),
        context: json!({}),
        user_message: original.into(),
    };
    scope.apply_to_input(&mut input);
    assert_eq!(input.user_message, original);
    assert_eq!(
        input.context["toolContext"]["target"]["projectId"],
        json!(session.project_id)
    );
    assert_eq!(
        input.context["toolContext"]["target"]["changeId"],
        json!(session.change_id())
    );
    assert_eq!(
        input.context["toolContext"]["target"]["attemptId"],
        json!(session.attempt_id)
    );
    assert_eq!(
        input.context["toolContext"]["sources"]["currentInput"]["eventId"],
        "user:first"
    );
    assert_eq!(
        input.context["toolContext"]["nativeApproval"]["consumption"],
        "unproven"
    );
}

#[test]
fn unbound_discussion_and_unrelated_records_cannot_create_execution_basis() {
    let (session, mut facts) = fixture(false);
    let (_, unrelated) = fixture(true);
    facts.change = unrelated.change;
    facts.attempt = unrelated.attempt;
    facts.implementation_execution = unrelated.implementation_execution;
    let scope = project(&session, &facts, "discussion");
    assert_eq!(
        scope.projection["target"]["projectId"],
        json!(session.project_id)
    );
    for key in ["changeId", "attemptId", "stage"] {
        assert!(scope.projection["target"][key].is_null());
    }
    assert!(scope.projection["sources"]["definition"].is_null());
    assert!(scope.projection["sources"]["implementation"].is_null());
    assert_eq!(scope.projection["sources"]["humanDecisions"], json!([]));
    assert!(!scope.projection["gaps"].as_array().unwrap().is_empty());
}

#[test]
fn next_turn_rebuilds_target_and_retains_old_description_as_historical_only() {
    let (session, mut facts) = fixture(true);
    let first = project(&session, &facts, "old");
    facts.workspace = "/isolated/restored".into();
    facts.change.as_mut().unwrap().stage = Stage::Ready;
    facts.implementation_execution = None;
    let restored = project(&session, &facts, "restored");
    assert_eq!(
        restored.projection["target"]["workspace"],
        "/isolated/restored"
    );
    assert_eq!(restored.projection["target"]["stage"], json!(Stage::Ready));
    assert_eq!(restored.projection["target"]["turnId"], "restored");
    assert!(restored.projection["sources"]["implementation"].is_null());
    assert_eq!(first.projection["target"]["workspace"], "/isolated/current");
    assert_eq!(first.projection["target"]["turnId"], "old");
}

#[test]
fn decision_sources_remain_bounded_and_exclude_stale_or_foreign_authority() {
    use sdable_core::authority::decisions::{AttentionResolution, HumanDecision};
    let (session, facts) = fixture(true);
    let change = facts.change.as_ref().unwrap();
    let mut decisions: Vec<_> = (0..10)
        .map(|index| HumanDecisionRecord {
            effective: true,
            resolution: AttentionResolution {
                command_id: CommandId::from(format!("decision:{index}")),
                change: change.clone(),
                decision: HumanDecision {
                    execution_id: format!("execution:{index}"),
                    execution_revision: 1,
                    resolution: "限定在原决定范围内；正文应按需读取".into(),
                    original_reason: None,
                    original_blockers: vec![],
                },
            },
        })
        .collect();
    let mut stale = decisions[0].clone();
    stale.resolution.command_id = CommandId::from("stale".to_owned());
    stale
        .resolution
        .change
        .frozen_definition
        .as_mut()
        .unwrap()
        .revision = 1;
    let mut foreign = decisions[0].clone();
    foreign.resolution.command_id = CommandId::from("foreign".to_owned());
    foreign.resolution.change.project_id = ProjectId::from("another-project".to_owned());
    foreign.resolution.decision.resolution = "unrelated private material".into();
    let mut superseded = decisions[0].clone();
    superseded.effective = false;
    decisions.extend([stale, foreign, superseded]);
    let scope = ToolContext::from_current(
        &session,
        &TurnId::from("current".to_owned()),
        "user:current",
        &AgentInputDisplay {
            image_offsets: Vec::new(),
            kind: SessionEventKind::UserMessage,
            source: SessionMessageSource::Composer,
            display_text: None,
            human_input: None,
            image_count: 0,
        },
        &facts,
        &decisions,
        agents::AgentPermissionMode::RequestApproval,
    );
    let sources = &scope.projection["sources"];
    assert_eq!(sources["humanDecisions"].as_array().unwrap().len(), 8);
    assert_eq!(sources["omittedHumanDecisions"], 2);
    let keys: Vec<_> = sources["humanDecisions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        keys,
        [
            "decision:9",
            "decision:8",
            "decision:7",
            "decision:6",
            "decision:5",
            "decision:4",
            "decision:3",
            "decision:2"
        ]
    );
    assert!(
        !scope
            .projection
            .to_string()
            .contains("unrelated private material")
    );
    assert!(!scope.projection.to_string().contains("限定在原决定范围内"));
}
