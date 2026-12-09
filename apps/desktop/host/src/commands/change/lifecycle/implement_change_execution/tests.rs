#![cfg(test)]
use super::*;
use sdable_core::{
    action::ActionStatus,
    authority::{AttemptId, CommandId, CreateChangeInput, Stage},
    authority_storage::AuthorityRepository,
    candidate::CandidateStore,
    candidate_gate::CandidateGateStore,
    change_runtime::ChangeRuntime,
    evidence::EvidenceStore,
    session::{AgentSession, SessionStore, TurnId},
    work_round::HumanBlockerInput as HumanBlocker,
};

struct Fixture {
    _directory: tempfile::TempDir,
    path: std::path::PathBuf,
    controller: ChangeController,
    running: ChangeRecord,
    sessions: SessionStore,
    creator: AgentSession,
    reporter: AgentSession,
    turn: TurnId,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("project.sqlite3");
        let project = ProjectId::from("blocker-report".to_string());
        let mut repository = AuthorityRepository::create_project(&path, &project).unwrap();
        let draft = repository
            .create_change(
                &project,
                CommandId::from("create".to_string()),
                CreateChangeInput {
                    title: "Blocker report".into(),
                    description: "Report a Human-only blocker".into(),
                    destination_ref: Some("main".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        let running = repository
            .begin_running_with_basis(
                &project,
                &draft.id,
                CommandId::from("run".to_string()),
                draft.revision,
                AttemptId::from("attempt".to_string()),
                draft.workspace.id.unwrap(),
                "main".into(),
                "basis".into(),
                "catalog".into(),
                vec![],
            )
            .unwrap();
        let principles = directory.path().join("principles.json");
        let controller = ChangeController::new(BehaviorController::new(
            crate::config_store::principle_fixture(&principles),
            principles,
            None,
        ));
        let resources = directory.path().join("resources");
        std::fs::create_dir(&resources).unwrap();
        controller
            .register(project.clone(), repository, resources)
            .unwrap();
        let mut sessions = SessionStore::default();
        let creator = sessions
            .open_change_session(
                &project,
                running.id.clone(),
                vec![],
                Stage::Running,
                running.attempt_id.clone(),
                "codex".into(),
                "creator".into(),
            )
            .unwrap();
        let reporter = sessions
            .open_change_session(
                &project,
                running.id.clone(),
                vec![],
                Stage::Running,
                running.attempt_id.clone(),
                "codex".into(),
                "reporter".into(),
            )
            .unwrap();
        let turn = TurnId::from("report-turn".to_string());
        sessions
            .begin_turn(
                turn.clone(),
                &reporter.id,
                "model".into(),
                None,
                None,
                None,
                "input".into(),
                "event".into(),
                1,
            )
            .unwrap();
        Self {
            _directory: directory,
            path,
            controller,
            running,
            sessions,
            creator,
            reporter,
            turn,
        }
    }

    fn reopened_actions(&self) -> Vec<sdable_core::action::ActionExecution> {
        AuthorityRepository::open_project(&self.path, &self.running.project_id)
            .unwrap()
            .actions_for_change(&self.running.project_id, &self.running.id)
            .unwrap()
            .executions_for_project(&self.running.project_id)
    }

    fn runtime(&self) -> ChangeRuntime {
        let repository =
            AuthorityRepository::open_project(&self.path, &self.running.project_id).unwrap();
        let authority = repository
            .change_snapshot(&self.running.project_id, &self.running.id)
            .unwrap();
        let change = repository
            .change(&self.running.project_id, &self.running.id)
            .unwrap();
        let work = repository
            .read_fixture_domains(
                &self.running.project_id,
                &sdable_core::work_storage::FixtureSelection::Change(self.running.id.clone()),
            )
            .unwrap();
        let sessions =
            SessionStore::read_project_snapshot(&self.path, &self.running.project_id).unwrap();
        ChangeRuntime::build(
            change,
            &authority,
            &sessions,
            &work.actions,
            &EvidenceStore::default(),
            &CandidateStore::default(),
            &CandidateGateStore::default(),
        )
    }
}

fn encoded_objective_context(fixture: &Fixture, session: &AgentSession) -> serde_json::Value {
    use sdable_core::session_context::{
        InternalPromptConfiguration, SessionContextEnvelope, assemble_agent_input,
    };
    let runtime = fixture.runtime();
    let execution =
        super::super::session_context_materials::implementation_for_session(session, &runtime);
    let context: SessionContextEnvelope = serde_json::from_value(serde_json::json!({
        "schemaVersion": sdable_core::session_context::SESSION_CONTEXT_SCHEMA_VERSION,
        "lifecycle": [], "currentStage": runtime.change.stage,
        "currentTask": "Generic Stage task", "implementationExecution": execution,
        "sessionSpace": session.session_space, "subject": session.subject,
        "projectId": session.project_id, "workspace": "/managed",
        "change": runtime.change, "attempt": runtime.attempt,
        "semanticDocuments": [], "evidence": [], "evidenceBindings": [], "candidates": [],
    }))
    .unwrap();
    let prompts = InternalPromptConfiguration::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../resources/prompts/manifest.json"),
    )
    .unwrap();
    let input = assemble_agent_input(
        &context,
        sdable_core::session::AgentIntent::Execute,
        &prompts,
        &[],
        "",
        "Continue the current task",
    )
    .unwrap();
    let prepared = crate::agent_runtime::PreparedAgentInput::new(
        input,
        crate::agent_runtime::AgentInputBinding {
            session_id: session.id.as_str().into(),
            turn_id: fixture.turn.as_str().into(),
            user_event_id: "user:objective".into(),
        },
        crate::agent_runtime::AgentInputDisplay {
            image_offsets: Vec::new(),
            kind: sdable_core::session::SessionEventKind::HumanCommand,
            source: sdable_core::session::SessionMessageSource::Sdable,
            display_text: Some("Continue".into()),
            human_input: None,
            image_count: 0,
        },
    )
    .unwrap();
    prepared.supplement_meta()["sdable.com/turn-supplement"]["context"].clone()
}

#[test]
fn current_objective_reaches_encoded_input_and_refreshes_after_interruption() {
    let fixture = Fixture::new();
    fixture
        .sessions
        .persist_project_delta(
            &fixture.path,
            &fixture.running.project_id,
            &SessionStore::default(),
        )
        .unwrap();
    let empty = encoded_objective_context(&fixture, &fixture.reporter);
    assert_eq!(
        empty["task"],
        serde_json::json!({"objective": "Generic Stage task"})
    );
    let first = fixture
        .controller
        .register_implementation_objective(
            &fixture.running,
            &fixture.creator,
            "Human started work",
            None,
            10,
        )
        .unwrap();
    let initial = encoded_objective_context(&fixture, &fixture.reporter);
    let task = &initial["task"];
    assert_eq!(task["actionExecutionId"], first.id.as_str());
    assert_eq!(task["objective"], serde_json::json!(first.objective));
    assert_eq!(task["stageGuidance"], "Generic Stage task");
    assert_eq!(task["trigger"], serde_json::json!(first.trigger));
    assert!(task["supersedes"].is_null());
    assert_eq!(
        task["allowedScope"],
        serde_json::json!({
            "projectId": first.project_id, "changeId": first.change_id,
            "attemptId": first.attempt_id, "workspace": "/managed",
        })
    );
    assert!(!task["forbiddenActions"].as_array().unwrap().is_empty());
    assert!(!task["successCondition"].as_str().unwrap().is_empty());
    assert!(!task["humanBlockConditions"].as_array().unwrap().is_empty());
    assert_ne!(first.session_id.as_ref(), Some(&fixture.reporter.id));
    record_interrupted_goal(
        &fixture.controller,
        first.id.as_str(),
        "dispatch failed",
        None,
    )
    .unwrap();
    assert!(
        encoded_objective_context(&fixture, &fixture.reporter)["task"]
            .get("actionExecutionId")
            .is_none()
    );
    let previous = fixture
        .reopened_actions()
        .into_iter()
        .find(|item| item.id == first.id)
        .unwrap();
    let resumed = fixture
        .controller
        .register_implementation_objective(
            &fixture.runtime().change,
            &fixture.reporter,
            "Human explicitly resumed",
            Some(previous),
            20,
        )
        .unwrap();
    let recovered = encoded_objective_context(&fixture, &fixture.reporter);
    assert_eq!(recovered["task"]["actionExecutionId"], resumed.id.as_str());
    assert_eq!(recovered["task"]["supersedes"], first.id.as_str());
    assert_eq!(
        recovered["task"]["trigger"],
        serde_json::json!(resumed.trigger)
    );
    assert_ne!(
        recovered["task"]["actionExecutionId"],
        initial["task"]["actionExecutionId"]
    );
}

#[test]
fn current_objective_is_not_injected_into_reviewers_children_or_another_attempt() {
    let fixture = Fixture::new();
    fixture
        .controller
        .register_implementation_objective(
            &fixture.running,
            &fixture.creator,
            "Human Rework",
            None,
            10,
        )
        .unwrap();
    let runtime = fixture.runtime();
    let mut reviewer = fixture.reporter.clone();
    reviewer.trigger = Some(sdable_core::session::AgentTrigger::EvidenceReview);
    let mut child = fixture.reporter.clone();
    child.parent_session_id = Some(fixture.creator.id.clone());
    let mut old_attempt = fixture.reporter.clone();
    old_attempt.attempt_id = Some(AttemptId::from("previous-attempt".to_string()));
    for session in [&reviewer, &child, &old_attempt] {
        assert!(
            super::super::session_context_materials::implementation_for_session(session, &runtime)
                .is_none()
        );
    }
    assert!(
        super::super::session_context_materials::implementation_for_session(
            &fixture.reporter,
            &runtime
        )
        .is_some()
    );
}

#[test]
fn human_blockers_require_specific_bounded_items() {
    let blocker = HumanBlocker {
        title: "Native session rename".into(),
        explanation: "The current ACP session has no supported rename control.".into(),
        human_action: "Provide a supported control and session ID mapping.".into(),
    };
    assert!(validate_human_blockers(&[blocker.clone(), blocker.clone()]).is_ok());
    assert!(validate_human_blockers(&[]).is_err());
    assert!(validate_human_blockers(&vec![blocker.clone(); 9]).is_err());
    let mut invalid = blocker.clone();
    invalid.human_action = "  ".into();
    assert!(validate_human_blockers(&[invalid]).is_err());
    for (field, limit) in [("title", 120), ("explanation", 1200), ("humanAction", 600)] {
        let mut invalid = blocker.clone();
        match field {
            "title" => invalid.title = "x".repeat(limit + 1),
            "explanation" => invalid.explanation = "x".repeat(limit + 1),
            _ => invalid.human_action = "x".repeat(limit + 1),
        }
        assert!(validate_human_blockers(&[invalid]).is_err());
    }
}

#[test]
fn interrupted_goal_owner_persists_panic_and_preserves_already_committed_result() {
    for completed in [false, true] {
        let fixture = Fixture::new();
        let mut execution =
            new_implementation_receipt(&fixture.running, &fixture.creator, "Human run", None, 10)
                .unwrap();
        if completed {
            execution.complete();
        }
        let before = fixture.controller.fixture_put_action(execution).unwrap();
        let primary =
            crate::response::unwind::sync("goal-test", || panic!("goal continuation unwound"))
                .unwrap_err();
        record_interrupted_goal(
            &fixture.controller,
            before.id.as_str(),
            &primary.technical_detail,
            Some(&primary),
        )
        .unwrap();
        let stored = fixture
            .reopened_actions()
            .into_iter()
            .find(|action| action.id == before.id)
            .unwrap();
        if completed {
            assert_eq!(
                serde_json::to_value(stored).unwrap(),
                serde_json::to_value(before).unwrap()
            );
        } else {
            assert_eq!(stored.status, ActionStatus::Cancelled);
            assert_eq!(stored.error_code, Some(primary.code));
            assert_eq!(
                stored.result_summary.unwrap()["data"]["errorId"],
                primary.error_id().unwrap()
            );
            assert_eq!(
                stored.steps[0].status,
                sdable_core::action::ActionStepStatus::Failed
            );
        }
    }
}

#[test]
fn interrupted_goal_save_failure_leaves_the_original_work_receipt_unmodified() {
    let fixture = Fixture::new();
    let execution =
        new_implementation_receipt(&fixture.running, &fixture.creator, "Human run", None, 10)
            .unwrap();
    let before = fixture.controller.fixture_put_action(execution).unwrap();
    let db = rusqlite::Connection::open(&fixture.path).unwrap();
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let primary = ErrorScope::named("hostTaskPanicked").message("goal continuation unwound");
    let returned = record_interrupted_goal(
        &fixture.controller,
        before.id.as_str(),
        &primary.technical_detail,
        Some(&primary),
    )
    .unwrap_err();
    assert!(
        returned
            .as_error()
            .to_string()
            .contains("database is locked")
    );
    db.execute_batch("ROLLBACK").unwrap();
    let stored = fixture
        .reopened_actions()
        .into_iter()
        .find(|action| action.id == before.id)
        .unwrap();
    assert_eq!(
        serde_json::to_value(stored).unwrap(),
        serde_json::to_value(before).unwrap()
    );
}

#[test]
fn committed_goal_admission_survives_projection_failure_and_keeps_settlement_identity() {
    for unwind in [false, true] {
        let fixture = Fixture::new();
        let proposed = fixture
            .controller
            .register_implementation_objective(
                &fixture.running,
                &fixture.creator,
                "Human run",
                None,
                10,
            )
            .unwrap();
        let id = proposed.id.clone();
        let mut diagnostic = None;
        let accepted = publish_implementation_admission(
            proposed,
            |_| {
                if unwind {
                    panic!("admission projection unwound");
                }
                Err("admission projection unavailable".into())
            },
            |error| diagnostic = Some(error),
        )
        .unwrap();
        assert_eq!(accepted.id, id);
        assert_eq!(accepted.status, ActionStatus::Active);
        let diagnostic = diagnostic.unwrap();
        assert_eq!(diagnostic.context["actionExecutionId"], id.as_str());
        assert!(diagnostic.technical_detail.contains("admission projection"));
        assert_eq!(fixture.reopened_actions(), vec![accepted]);
        let primary = ErrorScope::named("hostTaskAdmissionFailed").message("receiver unavailable");
        record_interrupted_goal(
            &fixture.controller,
            id.as_str(),
            &primary.technical_detail,
            Some(&primary),
        )
        .unwrap();
        let actions = fixture.reopened_actions();
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].id, id);
        assert_eq!(actions[0].status, ActionStatus::Cancelled);
        assert_eq!(
            actions[0].result_summary.as_ref().unwrap()["data"]["errorId"],
            primary.error_id().unwrap()
        );
    }
}

#[test]
fn work_round_advance_keeps_sdable_provenance_and_trigger_identity() {
    let command =
        crate::i18n::advance_change_command(sdable_core::session_context::OutputLocale::ZhCn);
    let (kind, source, title, actor) = implementation_event(
        true,
        sdable_core::session_context::OutputLocale::ZhCn,
        "原任务",
        "session-original",
        command.clone(),
    );
    assert_eq!(kind, sdable_core::session::SessionEventKind::SystemNotice);
    assert_eq!(
        source,
        Some(sdable_core::session::SessionMessageSource::Sdable)
    );
    assert!(title.starts_with("工作轮次自动推进"));
    assert_eq!(
        actor,
        sdable_core::action::ActionActor::Agent {
            session_id: "session-original".into()
        }
    );
    let (kind, source, title, actor) = implementation_event(
        false,
        sdable_core::session_context::OutputLocale::ZhCn,
        "原任务",
        "session-original",
        command,
    );
    assert_eq!(kind, sdable_core::session::SessionEventKind::HumanCommand);
    assert!(source.is_none());
    assert!(title.contains("原任务"));
    assert_eq!(actor, sdable_core::action::ActionActor::Human);
}

#[test]
fn work_round_receipt_preserves_actual_trigger_after_previous_outcomes() {
    let fixture = Fixture::new();
    for status in [
        ActionStatus::Completed,
        ActionStatus::Failed,
        ActionStatus::Cancelled,
        ActionStatus::NeedsInput,
    ] {
        let mut previous =
            new_implementation_receipt(&fixture.running, &fixture.creator, "Human run", None, 1)
                .unwrap();
        previous.status = status;
        previous.result_reason = Some("the original Turn settled".into());
        for trigger in [crate::commands::work_round::WORK_ROUND_TRIGGER, "Human run"] {
            let next = new_implementation_receipt(
                &fixture.running,
                &fixture.reporter,
                trigger,
                Some(previous.clone()),
                2,
            )
            .unwrap();
            assert_eq!(next.trigger.as_deref(), Some(trigger));
            assert_eq!(next.session_id.as_ref(), Some(&fixture.reporter.id));
            assert_eq!(next.supersedes_execution_id.as_ref(), Some(&previous.id));
        }
    }
}

#[test]
fn declared_managed_permission_is_never_downgraded() {
    use agents::AgentPermissionMode;
    let supported = [
        AgentPermissionMode::ApproveForMe,
        AgentPermissionMode::FullAccess,
    ];
    assert!(
        require_declared_permission(
            "fixture-agent",
            AgentPermissionMode::ApproveForMe,
            &supported
        )
        .is_ok()
    );
    let error = require_declared_permission(
        "fixture-agent",
        AgentPermissionMode::RequestApproval,
        &supported,
    )
    .expect_err("an unsupported declaration must fail closed");
    assert!(
        format!("{error:?}").contains("not supported"),
        "the mismatch keeps its own diagnostic: {error:?}"
    );
}
