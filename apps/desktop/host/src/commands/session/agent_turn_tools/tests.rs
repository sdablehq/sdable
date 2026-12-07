#![cfg(test)]
use super::*;

#[test]
fn answer_projection_failure_retains_production_outcome_and_primary_identity() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    for mode in ["success", "refusal", "failure"] {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let primary =
            sdable_core::error::ErrorScope::named("agentToolFailed").message("original fault");
        let primary_id = primary.error_id().unwrap().to_owned();
        let outcome = agents::ToolOutcome {
            is_error: mode == "refusal",
            message: mode.into(),
            data: Some(serde_json::json!({"value":"committed"})),
            content: Some(vec![serde_json::json!({"type":"image","data":"image"})]),
            meta: Some(serde_json::json!({"original":true})),
        };
        let expected = serde_json::to_value(&outcome).unwrap();
        let mut tools = vec![agents::DynamicTool {
            name: agents::ToolName::test("projection-failure"),
            description: "fixture".into(),
            input_schema: serde_json::json!({"type":"object"}),
            effects: agents::ToolEffects::read_only(None),
            action_execution_id: None,
            handler: Arc::new(move |_| {
                counter.fetch_add(1, Ordering::SeqCst);
                if mode == "failure" {
                    Err(primary.clone().into())
                } else {
                    Ok(outcome.clone())
                }
            }),
        }];
        let controller = Arc::new(agent_runtime::SessionController::new());
        let source = sdable_core::session::SessionId::from("missing-session".to_owned());
        attach_interaction_answers(&mut tools, &controller, &source);
        let error = (tools[0].handler)(serde_json::json!({})).unwrap_err();
        assert!(!error.is_rejection());
        let diagnostic = crate::response::transport_error(
            sdable_core::error::ErrorScope::named("agentToolFailed"),
            error,
        );
        if mode == "failure" {
            assert_eq!(diagnostic.error_id(), Some(primary_id.as_str()));
            assert!(
                !diagnostic.diagnostic_data()["handlingErrors"]
                    .as_array()
                    .unwrap()
                    .is_empty()
            );
        } else {
            assert_eq!(diagnostic.context["completedToolOutcome"], expected);
            assert!(diagnostic.error_id().is_some());
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
}
use sdable_core::{
    authority::{
        AuthorityStore, CommandId, RequirementDefinition, RequirementKind, RequirementOperation,
        Stage,
    },
    session::{AgentSession, TurnId},
};

fn start_turn(
    controller: &Arc<agent_runtime::SessionController>,
    session: &AgentSession,
    id: &str,
) -> agent_runtime::SessionTurnGuard {
    let (cancel, _) = std::sync::mpsc::channel();
    let guard = controller
        .register_turn(
            id.into(),
            session.project_id.clone(),
            session.id.clone(),
            "model".into(),
            None,
            None,
            None,
            TurnId::from(id.to_owned()),
            "input".into(),
            format!("assistant:{id}"),
            cancel,
        )
        .unwrap();
    guard.mark_running().unwrap();
    guard
}

#[test]
fn captured_guide_write_rejects_expired_turn_and_new_turn_can_write() {
    let directory = tempfile::tempdir().unwrap();
    let project = ProjectId::from("project:captured-guide".to_owned());
    let mut authority = AuthorityStore::default();
    let change = authority
        .create_change_with_description(
            &project,
            CommandId::from("create".to_owned()),
            "Guide admission".into(),
            "Record a confirmed path".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    let change = authority
        .add_draft_requirement(
            &project,
            &change.id,
            CommandId::from("requirement".to_owned()),
            change.revision,
            RequirementDefinition {
                kind: RequirementKind::VisualResult,
                spec: "guide-admission".into(),
                operation: RequirementOperation::Added,
                content: "The confirmed scene is visible".into(),
                scenarios: vec!["Reach the confirmed scene".into()],
            },
        )
        .unwrap();
    let changes = Arc::new(crate::control_plane::change::make_controller(
        authority,
        directory.path().join("project.json"),
    ));
    let database = directory.path().join("project.sqlite3");
    let guides = Arc::new(crate::control_plane::guide::GuideController::new());
    guides.register(&project, database.clone()).unwrap();
    let controller = Arc::new(agent_runtime::SessionController::new());
    controller.register(&project, database.clone()).unwrap();
    let session = {
        let mut store = controller.lock(&project).unwrap();
        let mut next = store.clone();
        let session = next
            .open_change_session(
                &project,
                change.id.clone(),
                vec![],
                Stage::Draft,
                None,
                "codex".into(),
                "input".into(),
            )
            .unwrap();
        store.persist(next).unwrap();
        session
    };
    let old_turn = start_turn(&controller, &session, "old-guide-turn");
    let arguments = serde_json::json!({
        "mode":"create", "requirementKey":change.requirements[0].id,
        "title":"Confirmed scene", "body":"Open the scene and confirm the visible result."
    });
    let write_guides = Arc::clone(&guides);
    let write_changes = Arc::clone(&changes);
    let write_project = project.clone();
    let write_change = change.id.clone();
    let tool = agents::DynamicTool {
        name: RECORD_GUIDE_TOOL.into(),
        effects: agents::ToolEffects::unknown(),
        description: "Record a confirmed Guide".into(),
        input_schema: serde_json::json!({"type":"object"}),
        action_execution_id: None,
        handler: agents::tool_handler(move |arguments| {
            super::super::guide::record_guide(
                &write_changes.authority,
                &write_guides,
                &write_project,
                &write_change,
                arguments,
            )
        }),
    };
    let mut old_tools = vec![tool.clone()];
    bind_execution_admission(&mut old_tools, &controller, &session, old_turn.turn_id());
    let captured = Arc::clone(&old_tools[0].handler);
    drop(old_turn);
    let new_turn = start_turn(&controller, &session, "new-guide-turn");
    let invoke = |handler: &agents::ToolHandler, session_id: &str| {
        agents::with_tool_invocation(
            Some(agents::ToolInvocation {
                invocation_id: "guide-call".into(),
                session_id: session_id.into(),
            }),
            || handler(arguments.clone()),
        )
    };
    let error = invoke(&captured, session.id.as_str()).unwrap_err();
    assert!(error.is_rejection());
    assert!(
        error
            .as_error()
            .to_string()
            .contains("Turn is no longer active")
    );
    assert!(
        guides
            .snapshot(&project)
            .unwrap()
            .for_project(&project)
            .is_empty()
    );

    let mut new_tools = vec![tool];
    bind_execution_admission(&mut new_tools, &controller, &session, new_turn.turn_id());
    assert!(
        invoke(&new_tools[0].handler, "another-session")
            .unwrap_err()
            .is_rejection()
    );
    assert!(
        guides
            .snapshot(&project)
            .unwrap()
            .for_project(&project)
            .is_empty()
    );
    let result = invoke(&new_tools[0].handler, session.id.as_str()).unwrap();
    assert!(!result.is_error);
    let guide_id = result.data.unwrap()["id"].as_str().unwrap().to_owned();
    let readback = || {
        let database = rusqlite::Connection::open(&database).unwrap();
        let stored = sdable_core::configuration_storage::read_value(
            &database,
            &sdable_core::guide::GuideStore::storage_identity(&project),
        )
        .unwrap();
        serde_json::from_value::<sdable_core::guide::GuideStore>(stored.value)
            .unwrap()
            .for_project(&project)
    };
    let records = readback();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].id, guide_id);
    assert_eq!(records[0].created_change_id, Some(change.id));
    assert!(
        invoke(&captured, session.id.as_str())
            .unwrap_err()
            .is_rejection()
    );
    assert_eq!(readback().len(), 1);
}

#[test]
fn split_ready_descriptions_describe_only_their_actual_inputs() {
    assert!(!REQUEST_READY_SUBMIT_DESCRIPTION.contains("Submit or query"));
    assert!(!REQUEST_READY_SUBMIT_DESCRIPTION.contains("operation"));
    assert!(REQUEST_READY_SUBMIT_DESCRIPTION.contains("sdable_read_ready_receipt"));
    assert!(REQUEST_READY_SUBMIT_DESCRIPTION.contains("requestKey"));
    assert!(REQUEST_READY_SUBMIT_DESCRIPTION.contains("objectiveExecutionId"));
    assert!(READ_READY_RECEIPT_DESCRIPTION.contains("requestKey"));
    assert!(READ_READY_RECEIPT_DESCRIPTION.contains("objectiveExecutionId"));
    assert!(!READ_READY_RECEIPT_DESCRIPTION.contains("operation"));
}

#[test]
fn revision_tool_follows_the_change_fixed_workflow_not_the_current_project() {
    use command_support::DocumentsWorkflow;
    // An official Change stays official after the Project switches to an
    // external workflow, so the tool must not advertise documents.files.
    assert_eq!(
        revision_documents_workflow(false, Some("spec-driven"), false, true, Some("workflow-a")),
        DocumentsWorkflow::Official
    );
    // Two external workflows keep the same files shape, while the fixed
    // schema still decides which workflow's guidance applies.
    assert_eq!(
        revision_documents_workflow(false, Some("workflow-a"), false, true, Some("workflow-b")),
        DocumentsWorkflow::External
    );
    assert_eq!(
        revision_documents_workflow(
            false,
            Some("sdable-schema-v1"),
            false,
            true,
            Some("workflow-a")
        ),
        DocumentsWorkflow::Sdable
    );
    // A saved internal Definition stays official when its projection
    // workspace is unavailable and the Project now selects external.
    assert_eq!(
        revision_documents_workflow(false, None, false, true, Some("workflow-a")),
        DocumentsWorkflow::Official
    );
    // Only a Draft with no saved Definition and no OpenSpec change yet is
    // prepared under the Project's current selection.
    assert_eq!(
        revision_documents_workflow(false, None, false, false, Some("workflow-a")),
        DocumentsWorkflow::External
    );
    assert_eq!(
        revision_documents_workflow(false, None, false, false, Some("spec-driven")),
        DocumentsWorkflow::Official
    );
    // Read failures fall back to the recorded shape, formal pin and current
    // selection.
    assert_eq!(
        revision_documents_workflow(false, None, false, false, None),
        DocumentsWorkflow::Official
    );
    assert_eq!(
        revision_documents_workflow(true, None, false, false, Some("spec-driven")),
        DocumentsWorkflow::External
    );
    assert_eq!(
        revision_documents_workflow(false, None, true, false, Some("workflow-a")),
        DocumentsWorkflow::Sdable
    );
}
