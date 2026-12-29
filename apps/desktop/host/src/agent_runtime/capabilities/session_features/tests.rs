#![cfg(test)]
use super::*;
use sdable_core::{
    ProjectId,
    session::{AgentTrigger, SessionSpace, SessionStore, TurnId},
};

fn fixture() -> (AgentSession, AgentSession, AgentSession) {
    let mut store = SessionStore::default();
    let project = ProjectId::from("session-features".to_owned());
    let parent = store
        .open_change_session(
            &project,
            "change".to_owned().into(),
            vec![],
            Stage::Running,
            Some("attempt".to_owned().into()),
            "codex".into(),
            "parent".into(),
        )
        .unwrap();
    let turn = TurnId::from("turn".to_owned());
    store
        .begin_turn(
            turn.clone(),
            &parent.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "event".into(),
            1,
        )
        .unwrap();
    let child = store
        .admit_delegated_session(
            &parent.id, &turn, "delegate", "task", "codex", "model", None, None,
        )
        .unwrap()
        .session;
    let reviewer = store
        .open_change_session(
            &project,
            "change".to_owned().into(),
            vec![],
            Stage::Running,
            Some("attempt".to_owned().into()),
            "codex".into(),
            "reviewer".into(),
        )
        .unwrap();
    let reviewer = store
        .bind_intent(&reviewer.id, AgentTrigger::EvidenceReview)
        .unwrap();
    (parent, child, reviewer)
}

fn has(tools: &[ToolName], tool: SdableTool) -> bool {
    tools.contains(&tool.into())
}

#[test]
fn views_follow_tool_applicability_without_material() {
    let (parent, child, reviewer) = fixture();
    assert_eq!(
        resolve_views(&parent).unwrap(),
        [SessionViewId::DefinitionPlan, SessionViewId::Subsessions]
    );
    assert_eq!(
        resolve_views(&child).unwrap(),
        [SessionViewId::DefinitionPlan, SessionViewId::Subsessions]
    );
    assert!(resolve_views(&reviewer).unwrap().is_empty());
    let mut unknown = parent.clone();
    unknown.adapter = "probe-unknown".into();
    assert_eq!(
        resolve_views(&unknown).unwrap(),
        [SessionViewId::DefinitionPlan]
    );
    let mut legacy = parent;
    legacy.session_space = None;
    legacy.subject = None;
    assert!(resolve_views(&legacy).unwrap().is_empty());
    assert!(
        resolve_tools(&legacy, None, ToolFacts::default())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn role_and_stage_select_tool_operations() {
    let (parent, child, reviewer) = fixture();
    let facts = ToolFacts::default();
    let running = Some(Stage::Running);
    let root = resolve_tools(&parent, running, facts).unwrap();
    assert!(has(&root, SdableTool::CreateSubagent));
    assert!(has(&root, SdableTool::ReadReadyReceipt));
    assert!(has(&root, SdableTool::SubmitReadyRequest));
    assert!(has(&root, SdableTool::CreateDefinitionPlan));
    let delegated = resolve_tools(&child, running, facts).unwrap();
    assert!(has(&delegated, SdableTool::MessageParent));
    assert!(!has(&delegated, SdableTool::CreateSubagent));
    assert!(has(&delegated, SdableTool::ReadReadyReceipt));
    assert!(!has(&delegated, SdableTool::SubmitReadyRequest));
    assert!(has(&delegated, SdableTool::CreateDefinitionPlan));
    assert_eq!(
        resolve_tools(&reviewer, running, facts).unwrap(),
        [
            ToolName::from(SdableTool::ListCapabilities),
            SdableTool::SubmitEvidenceReview.into(),
        ]
    );
    let draft = resolve_tools(&parent, Some(Stage::Draft), facts).unwrap();
    assert!(has(&draft, SdableTool::ProposeDefinitionRevision));
    assert!(!has(&draft, SdableTool::CreateChange));
    assert!(!has(&draft, SdableTool::ReadPreviewServices));
    assert!(resolve_tools(&parent, None, facts).is_err());
}

#[test]
fn incomplete_or_conflicting_feature_declarations_are_rejected() {
    let mut entries = FEATURES.to_vec();
    entries.retain(|entry| entry.name != "Change");
    assert!(
        validate(&entries)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("sdable_create_change")
    );
    let mut entries = FEATURES.to_vec();
    entries
        .iter_mut()
        .find(|entry| entry.name == "Plan")
        .unwrap()
        .views = &[];
    assert!(
        validate(&entries)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("DefinitionPlan")
    );
    let mut entries = FEATURES.to_vec();
    entries
        .iter_mut()
        .find(|entry| entry.name == "Preview")
        .unwrap()
        .forwarded_preview = None;
    assert!(validate(&entries).is_err());
    let mut entries = FEATURES.to_vec();
    entries.push(feature(
        "Other",
        &[(SdableTool::ListProjectServices, ToolRule::Settings)],
        &[],
    ));
    assert!(validate(&entries).is_err());
    let mut entries = FEATURES.to_vec();
    entries.push(feature("ContextAccess", &[], &[]));
    assert!(
        validate(&entries)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("ContextAccess")
    );
    let mut entries = FEATURES.to_vec();
    entries.push(feature(
        "Other",
        &[(SdableTool::ReadContext, ToolRule::Review)],
        &[],
    ));
    assert!(
        validate(&entries)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("sdable_read_context")
    );
}

#[test]
fn repeated_tool_identity_is_published_once() {
    let mut entries = FEATURES.to_vec();
    entries.push(feature(
        "Other",
        &[(SdableTool::ReadContext, ToolRule::Ordinary)],
        &[],
    ));
    validate(&entries).unwrap();
    let (parent, _, _) = fixture();
    let environment = Environment {
        session: &parent,
        stage: Some(Stage::Running),
        facts: ToolFacts::default(),
        profile: for_session(&parent),
    };
    let tools = select_tools(&entries, &environment).unwrap();
    assert_eq!(
        tools
            .iter()
            .filter(|t| t.as_str() == SdableTool::ReadContext.as_str())
            .count(),
        1
    );
}

#[test]
fn create_change_has_its_own_feature_and_no_view() {
    let change = FEATURES
        .iter()
        .find(|feature| feature.name == "Change")
        .unwrap();
    let members: Vec<_> = change.tools.iter().map(|(tool, _)| *tool).collect();
    assert_eq!(members, [SdableTool::CreateChange]);
    assert!(change.views.is_empty());
    let project = ProjectId::from("unbound".to_owned());
    let mut store = SessionStore::default();
    let overview = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    let tools = resolve_tools(&overview, None, ToolFacts::default()).unwrap();
    for tool in [
        SdableTool::CreateChange,
        SdableTool::CreateDefinitionPlan,
        SdableTool::EditDefinitionPlan,
        SdableTool::ListDefinitionPlans,
    ] {
        assert!(has(&tools, tool));
    }
    assert!(!has(&tools, SdableTool::GetOpenspecDefinitionInstructions));
    assert!(
        resolve_views(&overview)
            .unwrap()
            .contains(&SessionViewId::DefinitionPlan)
    );
    assert!(resolve_tools(&overview, Some(Stage::Draft), ToolFacts::default()).is_err());
}

#[test]
fn initiative_tools_follow_the_sdable_workflow() {
    let (parent, _, _) = fixture();
    let stage = Some(Stage::Running);
    let sdable = ToolFacts {
        sdable_workflow: true,
        ..ToolFacts::default()
    };
    let tools = resolve_tools(&parent, stage, sdable).unwrap();
    for tool in [
        SdableTool::CreateInitiativePlan,
        SdableTool::LinkInitiativePlanMember,
        SdableTool::SubmitInitiativePlan,
    ] {
        assert!(has(&tools, tool));
    }
    let official = resolve_tools(&parent, stage, ToolFacts::default()).unwrap();
    for tool in [
        SdableTool::CreateInitiativePlan,
        SdableTool::LinkInitiativePlanMember,
        SdableTool::SubmitInitiativePlan,
    ] {
        assert!(!has(&official, tool));
    }
    let feature = FEATURES
        .iter()
        .find(|feature| feature.name == "Initiative")
        .unwrap();
    let members: Vec<_> = feature.tools.iter().map(|(tool, _)| *tool).collect();
    assert_eq!(members.len(), 3);
    assert!(feature.views.is_empty());
}

#[test]
fn resolved_features_follow_the_published_tool_surface() {
    let (parent, child, reviewer) = fixture();
    let stage = Some(Stage::Running);
    let sdable = ToolFacts {
        sdable_workflow: true,
        ..ToolFacts::default()
    };
    let surface = resolve_surface(&parent, stage, sdable).unwrap();
    assert!(surface.features.contains(&"Plan"));
    assert!(surface.features.contains(&"Initiative"));

    let official = resolve_surface(&parent, stage, ToolFacts::default()).unwrap();
    assert!(official.features.contains(&"Plan"));
    assert!(!official.features.contains(&"Initiative"));

    let delegated = resolve_surface(&child, stage, sdable).unwrap();
    assert!(delegated.features.contains(&"Plan"));
    assert!(delegated.features.contains(&"Initiative"));

    let review = resolve_surface(&reviewer, stage, sdable).unwrap();
    assert!(!review.features.contains(&"Plan"));
    assert!(!review.features.contains(&"Initiative"));
    assert!(review.features.contains(&"EvidenceReview"));

    let mut store = SessionStore::default();
    let overview = store
        .open_global_session(
            &parent.project_id,
            SessionSpace::Changes,
            "codex".into(),
            "overview".into(),
        )
        .unwrap();
    let overview = resolve_surface(&overview, None, sdable).unwrap();
    assert!(overview.features.contains(&"Plan"));
    assert!(overview.features.contains(&"Initiative"));
}

#[test]
fn resolved_features_produce_matching_turn_guidance() {
    use sdable_core::session_context::{
        InternalPromptConfiguration, SessionContextEnvelope, assemble_agent_input,
    };
    let (parent, _, reviewer) = fixture();
    let stage = Some(Stage::Running);
    let sdable = ToolFacts {
        sdable_workflow: true,
        ..ToolFacts::default()
    };
    let envelope: SessionContextEnvelope = serde_json::from_value(serde_json::json!({
        "schemaVersion": sdable_core::session_context::SESSION_CONTEXT_SCHEMA_VERSION,
        "lifecycle": [], "currentStage": "Running", "currentTask": "task",
        "sessionSpace": "changes", "subject": null,
        "projectId": parent.project_id, "workspace": "/managed",
        "change": null, "attempt": null,
        "semanticDocuments": [], "evidence": [], "evidenceBindings": [], "candidates": []
    }))
    .unwrap();
    let prompts = InternalPromptConfiguration::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../resources/prompts/manifest.json"),
    )
    .unwrap();
    let count = |features: &[&str], marker: &str| {
        assemble_agent_input(
            &envelope,
            sdable_core::session::AgentIntent::Discuss,
            &prompts,
            features,
            "",
            "hello",
        )
        .unwrap()
        .instructions
        .matches(marker)
        .count()
    };

    let combined = resolve_surface(&parent, stage, sdable).unwrap();
    assert_eq!(count(&combined.features, "fewest plans"), 1);
    assert_eq!(count(&combined.features, "whole group together"), 1);
    assert_eq!(count(&combined.features, "Name the concrete scenarios"), 1);
    let rebuilt = resolve_surface(&parent, stage, sdable).unwrap();
    assert_eq!(count(&rebuilt.features, "Name the concrete scenarios"), 1);

    let official = resolve_surface(&parent, stage, ToolFacts::default()).unwrap();
    assert_eq!(count(&official.features, "fewest plans"), 1);
    assert_eq!(count(&official.features, "whole group together"), 0);

    let review = resolve_surface(&reviewer, stage, sdable).unwrap();
    assert_eq!(count(&review.features, "fewest plans"), 0);
    assert_eq!(count(&review.features, "whole group together"), 0);
}

#[test]
fn deferred_preview_gates_services_and_preview_together() {
    let (running, _, _) = fixture();
    let enabled = ToolFacts {
        preview_enabled: true,
        ..ToolFacts::default()
    };
    let disabled = ToolFacts::default();
    let stage = Some(Stage::Running);
    let tools = resolve_tools(&running, stage, disabled).unwrap();
    assert!(!has(&tools, SdableTool::ReadPreviewRuntime));
    assert!(has(&tools, SdableTool::ReadReadyReceipt));
    assert!(has(&tools, SdableTool::SubmitReadyRequest));
    assert!(has(&tools, SdableTool::SubmitEvidence));
    let tools = resolve_tools(&running, stage, enabled).unwrap();
    assert!(has(&tools, SdableTool::ReadPreviewRuntime));
    assert!(has(&tools, SdableTool::StartPreviewRuntime));
    assert!(has(&tools, SdableTool::StopPreviewRuntime));
    for name in forwarded_tools().unwrap() {
        assert!(tools.contains(name));
    }
    let mut store = SessionStore::default();
    let settings = store
        .open_global_session(
            &running.project_id,
            SessionSpace::Settings,
            "codex".into(),
            "settings".into(),
        )
        .unwrap();
    let tools = resolve_tools(&settings, None, disabled).unwrap();
    assert!(!has(&tools, SdableTool::ListProjectServices));
    assert!(has(&tools, SdableTool::ReadAgentSettings));
    let tools = resolve_tools(&settings, None, enabled).unwrap();
    assert!(has(&tools, SdableTool::ListProjectServices));
    assert!(!has(&tools, SdableTool::ReadPreviewRuntime));
    assert!(!has(&tools, SdableTool::CreateChange));
}

#[test]
fn exploration_is_scoped_to_project_discussion() {
    let (parent, child, review) = fixture();
    let mut store = SessionStore::default();
    let initial = store
        .open_global_session(
            &parent.project_id,
            SessionSpace::Changes,
            "codex".into(),
            "project".into(),
        )
        .unwrap();
    let discussion = store
        .bind_intent(&initial.id, AgentTrigger::ChangesNewSession)
        .unwrap();
    for (session, expected) in [
        (&discussion, true),
        (&parent, false),
        (&child, false),
        (&review, false),
    ] {
        let surface = resolve_surface(
            session,
            session.change_id().map(|_| Stage::Running),
            ToolFacts::default(),
        )
        .unwrap();
        assert_eq!(surface.features.contains(&"SessionWorkspace"), expected);
        assert_eq!(has(&surface.tools, SdableTool::CreateWorkspace), expected);
        assert_eq!(has(&surface.tools, SdableTool::ReadWorkspace), expected);
        assert_eq!(surface.features.contains(&"Ideas"), expected);
        assert_eq!(has(&surface.tools, SdableTool::CapturePoints), expected);
        assert_eq!(
            resolve_views(session)
                .unwrap()
                .contains(&SessionViewId::Ideas),
            expected
        );
        assert_eq!(surface.features.contains(&"Exploration"), expected);
        for tool in [
            SdableTool::CreateSpace,
            SdableTool::RecordInsight,
            SdableTool::ReadExploration,
            SdableTool::SetWorkRelation,
            SdableTool::ExperimentStart,
            SdableTool::ExperimentUpdate,
            SdableTool::ArtifactExtract,
            SdableTool::ExperimentFinish,
            SdableTool::ConsultProfile,
            SdableTool::AnswerConsultation,
            SdableTool::OpenSpace,
            SdableTool::ContinueSpace,
        ] {
            assert_eq!(has(&surface.tools, tool), expected);
        }
    }
}
