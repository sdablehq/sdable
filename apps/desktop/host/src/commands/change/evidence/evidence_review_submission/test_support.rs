#![cfg(test)]
use super::*;
use sdable_core::{
    action::{ActionActor, ActionDefinition, ActionExecution, ActionStep, ActionStepStatus},
    authority::{
        AttemptId, CommandId, CreateChangeInput, RequirementDefinition, RequirementKind,
        RequirementOperation,
    },
    evidence::{
        EvidenceBindingInput, EvidenceInput, EvidenceKind, EvidenceProvenance, EvidenceSource,
    },
    session::{AgentTrigger, SessionStore},
    work_storage::FixtureDomains,
};

pub(crate) struct Fixture {
    pub(crate) directory: tempfile::TempDir,
    pub(crate) repository: AuthorityRepository,
    pub(crate) reviewer: AgentSession,
    pub(crate) worker: AgentSession,
    pub(crate) sessions: SessionStore,
    pub(crate) turn: TurnId,
    pub(crate) input: ReviewInput,
}
impl Fixture {
    pub(crate) fn revision(&self) -> u64 {
        self.repository
            .change(&self.input.project_id, &self.input.change_id)
            .unwrap()
            .revision
    }
    pub(crate) fn scope(&self) -> ActionReadScope {
        ActionReadScope::Change(self.input.change_id.clone())
    }
    pub(crate) fn work(&self) -> FixtureDomains {
        self.repository
            .read_fixture_domains(&self.input.project_id, &self.scope().fixture_selection())
            .unwrap()
    }
    pub(crate) fn verdicts(&self, approved: bool) -> Vec<RequirementVerdict> {
        vec![RequirementVerdict {
            summary: Some("Scoped Requirement review conclusion".into()),
            requirement_key: self.input.requirements[0].id.as_str().into(),
            approved,
            reason: "The observed result demonstrates the selected promise".into(),
            evidence_feedback: vec![],
        }]
    }
    pub(crate) fn result(&self, approved: bool) -> ReviewResult {
        ReviewResult {
            codebase: CodebaseVerdict {
                summary: Some("Scoped code review conclusion".into()),
                approved,
                reason: if approved {
                    "The implementation matches the scoped change"
                } else {
                    "The implementation has a scoped defect"
                }
                .into(),
            },
            verdicts: self.verdicts(approved),
        }
    }
}
pub(crate) fn fixture() -> Fixture {
    fixture_with(
        tempfile::tempdir().unwrap(),
        vec![RequirementDefinition {
            kind: RequirementKind::VisualResult,
            spec: "result".into(),
            operation: RequirementOperation::Added,
            content: "The result presents the requested state".into(),
            scenarios: vec!["Observed state".into()],
        }],
        true,
    )
}

pub(crate) fn fixture_with(
    directory: tempfile::TempDir,
    requirements: Vec<RequirementDefinition>,
    synthetic_observation: bool,
) -> Fixture {
    fixture_with_basis(directory, requirements, synthetic_observation, "basis")
}

pub(crate) fn fixture_with_basis(
    directory: tempfile::TempDir,
    requirements: Vec<RequirementDefinition>,
    synthetic_observation: bool,
    basis: &str,
) -> Fixture {
    fixture_with_submission(
        directory,
        requirements,
        synthetic_observation,
        basis,
        "test: fixture",
    )
}

#[expect(
    clippy::disallowed_methods,
    reason = "Isolated test initialization uses the existing test-only admission boundary"
)]
pub(crate) fn fixture_with_submission(
    directory: tempfile::TempDir,
    requirements: Vec<RequirementDefinition>,
    synthetic_observation: bool,
    basis: &str,
    commit_message: &str,
) -> Fixture {
    let project = ProjectId::from("review-submit".to_string());
    let path = directory.path().join("project.sqlite3");
    let mut repository = AuthorityRepository::create_project(&path, &project).unwrap();
    let mut draft = repository
        .create_change(
            &project,
            CommandId::from("create".to_string()),
            CreateChangeInput {
                title: "Submission".into(),
                description: "Assess the supplied result".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    for (index, requirement) in requirements.into_iter().enumerate() {
        draft = repository
            .add_draft_requirement(
                &project,
                &draft.id,
                CommandId::from(if index == 0 {
                    "requirement".into()
                } else {
                    format!("requirement-{index}")
                }),
                draft.revision,
                requirement,
            )
            .unwrap();
    }
    let change = repository
        .begin_running_with_basis(
            &project,
            &draft.id,
            CommandId::from("run".to_string()),
            draft.revision,
            AttemptId::from("attempt".to_string()),
            draft.workspace.id.unwrap(),
            "main".into(),
            basis.into(),
            "catalog".into(),
            vec![],
        )
        .unwrap();
    let mut sessions = SessionStore::default();
    let worker = sessions
        .open_change_session(
            &project,
            change.id.clone(),
            vec![],
            Stage::Running,
            change.attempt_id.clone(),
            "codex".into(),
            "worker".into(),
        )
        .unwrap();
    let worker_turn = TurnId::from("worker-turn".to_string());
    sessions
        .begin_turn(
            worker_turn.clone(),
            &worker.id,
            "model".into(),
            None,
            None,
            None,
            "Request Ready".into(),
            "worker-event".into(),
            11,
        )
        .unwrap();
    sessions
        .persist_project_delta(&path, &project, &SessionStore::default())
        .unwrap();
    let registration = sdable_core::session::SessionTurnAuthority::default().register_fixture(&path, &project).unwrap();
    let (sessions, scope) = registration.read_restart().unwrap();
    let mut next = sessions.clone();
    let reviewer = next
        .open_change_session(
            &project,
            change.id.clone(),
            vec![],
            Stage::Running,
            change.attempt_id.clone(),
            "codex".into(),
            "reviewer".into(),
        )
        .unwrap();
    let reviewer = next
        .bind_intent(&reviewer.id, AgentTrigger::EvidenceReview)
        .unwrap();
    let definition = ActionDefinition::registered(ActionKey::ImplementChange);
    let execution = ActionExecution {
        id: "implementation".to_string().into(),
        project_id: project.clone(),
        change_id: Some(change.id.clone()),
        attempt_id: change.attempt_id.clone(),
        session_id: Some(worker.id.clone()),
        domain: definition.domain,
        actor: ActionActor::Human,
        kind: ActionKey::ImplementChange,
        title: "Implementation".into(),
        presentation: definition.presentation,
        status: ActionStatus::Active,
        started_at_ms: 10,
        updated_at_ms: 10,
        deadline_at_ms: 1000,
        objective: None,
        trigger: None,
        supersedes_execution_id: None,
        material_basis: None,
        configuration_basis: None,
        result_reason: None,
        result_source_turn_id: None,
        source_command_id: None,
        confirmation_basis: None,
        steps: definition
            .steps
            .iter()
            .map(|key| ActionStep {
                key: (*key).into(),
                status: ActionStepStatus::Active,
                ..Default::default()
            })
            .collect(),
        outputs: vec![],
        blocker: None,
        next_action: None,
        error_code: None,
        recoverable: false,
        result_summary: None,
        projection_revision: None,
        revision: 0,
    };
    let (request, input) = repository
        .seed_domains_for_test(
            &project,
            &sdable_core::work_storage::FixtureSelection::Change(change.id.clone()),
            |work| {
                let id = execution.id.clone();
                work.actions.put(execution).map_err(ErrorInput::source)?;
                let request = work
                    .actions
                    .submit_ready_request(
                        &id,
                        "ready",
                        &worker.id,
                        &worker_turn,
                        commit_message,
                        20,
                    )
                    .map_err(ErrorInput::message)?
                    .0;
                if synthetic_observation {
                    work.evidence
                        .submit_evidence(
                            &project,
                            &change.id,
                            change.attempt_id.as_ref().unwrap(),
                            Some(worker.id.clone()),
                            EvidenceInput {
                                summary:
                                    "Observed result; native and live Agent scope remains explicit"
                                        .into(),
                                kind: EvidenceKind::Terminal,
                                content: "Observed result".into(),
                            },
                            vec![EvidenceBindingInput {
                                requirement_key: change.requirements[0].id.as_str().into(),
                                applicability_rationale: "Promise, actual observation, and result"
                                    .into(),
                                limitations: vec![],
                            }],
                            basis.into(),
                            EvidenceProvenance {
                                source: EvidenceSource::AgentReport,
                                source_action_execution: None,
                            },
                            "observation".into(),
                        )
                        .map_err(ErrorInput::source)?;
                }
                let mut input = work.evidence.review_input(
                    &project,
                    &change.id,
                    change.attempt_id.as_ref().unwrap(),
                    basis,
                    change.requirements.clone(),
                    change.frozen_definition.as_ref().unwrap().revision,
                );
                input.commit_message = request.commit_message.clone();
                Ok((request, input))
            },
        )
        .unwrap();
    repository
        .admit_evidence_review_session(&request, &sessions, &next, &reviewer.id, &input)
        .unwrap();
    drop(scope);
    drop(registration);
    let mut next = SessionStore::read_project_snapshot(&path, &project).unwrap();
    let turn = TurnId::from("review-turn".to_string());
    next.begin_turn(
        turn.clone(),
        &reviewer.id,
        "model".into(),
        None,
        None,
        Some("requestApproval".into()),
        "review-fingerprint".into(),
        "review-event".into(),
        100,
    )
    .unwrap();
    next.mark_turn_running(&turn).unwrap();
    Fixture {
        directory,
        repository,
        reviewer,
        worker,
        sessions: next,
        turn,
        input,
    }
}

#[derive(Clone)]
pub(crate) struct AcceptedCall {
    pub invocation: agents::ToolInvocation,
    pub receipt: Value,
}

pub(crate) fn live_tool(
    fixture: Arc<Mutex<Fixture>>,
    calls: Arc<Mutex<Vec<AcceptedCall>>>,
) -> agents::DynamicTool {
    let revision = fixture.lock().expect("fixture lock").revision();
    tool_contract(move |arguments| {
        let mut fixture = fixture.lock().map_err(|_| "Review fixture lock poisoned")?;
        let reviewer = fixture.reviewer.clone();
        require_invocation(&reviewer.id)?;
        let Submission { codebase, verdicts } =
            serde_json::from_value(arguments).map_err(ErrorInput::from)?;
        let basis = fixture.input.material_basis.clone();
        let sessions = fixture.sessions.clone();
        let turn = fixture.turn.clone();
        let receipt = submit(
            &mut fixture.repository,
            &reviewer,
            &sessions,
            &turn,
            |_| Ok(basis),
            revision,
            ReviewResult { codebase, verdicts },
        )?;
        calls
            .lock()
            .map_err(|_| "Review observation lock poisoned")?
            .push(AcceptedCall {
                invocation: agents::current_tool_invocation().expect("authenticated above"),
                receipt: receipt.clone(),
            });
        Ok(receipt)
    })
}

pub(crate) fn assert_reopened_consumption(fixture: &Fixture) -> ReviewResult {
    let path = fixture.directory.path().join("project.sqlite3");
    let repository = AuthorityRepository::open_project(&path, &fixture.input.project_id).unwrap();
    let (authority, work) = repository
        .read_change_fixture(&fixture.input.project_id, &fixture.input.change_id)
        .unwrap();
    let input = bound_input(
        &fixture.reviewer,
        &authority,
        &work.review_facts(),
        &fixture.input.material_basis,
    )
    .unwrap();
    let change = authority
        .changes()
        .find(|change| change.id == input.change_id)
        .unwrap();
    let accepted = sdable_core::work_storage::ReviewSelection::new(
        &work.actions,
        &work.evidence,
        &work.candidates,
    )
    .completed_review_for_input(change, &input)
    .unwrap()
    .unwrap();
    assert_eq!(accepted.session_id, fixture.reviewer.id);
    let result = accepted
        .result
        .as_ref()
        .expect("the real tool must persist its complete result")
        .clone();
    assert!(accepted.failure.is_none());
    let outcome = crate::commands::evidence_review::settle_result(
        &work.evidence,
        &fixture.reviewer.id,
        &input,
        Err("simulated later transport interruption".into()),
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(&outcome.codebase).unwrap(),
        serde_json::to_value(&result.codebase).unwrap()
    );
    let receipt = serde_json::to_value(&outcome.review).unwrap();
    assert_eq!(
        receipt["codebase"],
        serde_json::to_value(&result.codebase).unwrap()
    );
    assert_eq!(
        receipt["verdicts"],
        serde_json::to_value(&result.verdicts).unwrap()
    );
    result
}
