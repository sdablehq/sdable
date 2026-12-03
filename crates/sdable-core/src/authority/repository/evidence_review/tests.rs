#![cfg(test)]
use super::*;
use crate::action::ActionStatus;
use crate::work_storage::FixtureSelection;
use crate::{
    action::{
        ActionActor, ActionDefinition, ActionExecution, ActionExecutionId, ActionStep,
        ActionStepStatus,
    },
    session::{AgentSession, SessionSpace},
};

struct Fixture {
    directory: tempfile::TempDir,
    repository: AuthorityRepository,
    change: ChangeRecord,
    sessions: SessionStore,
    _scope: crate::session::SessionWriteScope,
    first: AgentSession,
    second: AgentSession,
    request: ReadyRequest,
    input: ReviewInput,
}
fn fixture() -> Fixture {
    let directory = tempfile::tempdir().unwrap();
    let project = ProjectId::from("review-project".to_string());
    let path = directory.path().join("project.sqlite3");
    let mut repository = AuthorityRepository::create_project(&path, &project).unwrap();
    let draft = repository
        .create_change(
            &project,
            CommandId::from("create".to_string()),
            CreateChangeInput {
                title: "Review source".into(),
                description: "Atomic reviewer admission".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let mut sessions = SessionStore::default();
    let first = sessions
        .open_change_session(
            &project,
            draft.id.clone(),
            vec![],
            Stage::Draft,
            None,
            "codex".into(),
            "worker:first".into(),
        )
        .unwrap();
    let second = sessions
        .open_change_session(
            &project,
            draft.id.clone(),
            vec![],
            Stage::Draft,
            None,
            "codex".into(),
            "worker:second".into(),
        )
        .unwrap();
    sessions
        .persist_project_delta(&path, &project, &SessionStore::default())
        .unwrap();
    let (sessions, scope) = crate::session::SessionStore::registered_fixture_snapshot(&path, &project);
    let change = repository
        .update_change(
            &project,
            &draft.id,
            &[CommandId::from("run".to_string())],
            &[],
            |store| {
                store
                    .begin_running_with_basis(
                        &project,
                        &draft.id,
                        CommandId::from("run".to_string()),
                        draft.revision,
                        AttemptId::from("attempt".to_string()),
                        draft.workspace.id.clone().unwrap(),
                        "main".into(),
                        "basis".into(),
                        "catalog".into(),
                        vec![],
                    )
                    .map_err(ErrorInput::from)
            },
        )
        .unwrap();
    let definition = ActionDefinition::registered(ActionKey::ImplementChange);
    let action = ActionExecution {
        id: ActionExecutionId::from("implementation".to_string()),
        project_id: project.clone(),
        change_id: Some(change.id.clone()),
        attempt_id: change.attempt_id.clone(),
        session_id: Some(first.id.clone()),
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
    let id = action.id.clone();
    let request = repository
        .seed_domains_for_test(
            &project,
            &FixtureSelection::Change(change.id.clone()),
            |work| {
                work.actions.put(action).map_err(ErrorInput::source)?;
                Ok(work
                    .actions
                    .submit_ready_request(
                        &id,
                        "first",
                        &first.id,
                        &"turn:request".to_string().into(),
                        "fix: test ready message",
                        20,
                    )
                    .map_err(crate::error::ErrorInput::message)?
                    .0)
            },
        )
        .unwrap();
    let input = ReviewInput {
        commit_message: Some("fix: test ready message\n".into()),
        human_review: None,
        preview_context: None,
        frozen_definition_revision: change.frozen_definition.as_ref().map(|f| f.revision),
        project_id: project,
        change_id: change.id.clone(),
        attempt_id: change.attempt_id.clone().unwrap(),
        material_basis: "basis".into(),
        requirements: vec![],
        evidence: vec![],
        bindings: vec![],
    };
    Fixture {
        directory,
        repository,
        change,
        sessions,
        _scope: scope,
        first,
        second,
        request,
        input,
    }
}
fn reviewer(fixture: &Fixture, request: &ReadyRequest) -> (SessionStore, SessionId) {
    let mut next = fixture.sessions.clone();
    let session = next
        .open_change_session(
            &fixture.input.project_id,
            fixture.change.id.clone(),
            vec![],
            Stage::Running,
            fixture.change.attempt_id.clone(),
            "codex".into(),
            format!("{}:evidence-review", request.request_id),
        )
        .unwrap();
    next.bind_intent(&session.id, AgentTrigger::EvidenceReview)
        .unwrap();
    (next, session.id)
}

mod continuation;
mod initial_dispatch;
mod qualification;

#[test]
fn review_admission_keeps_actual_workers_and_identities_after_retry_and_sql_reopen() {
    let mut f = fixture();
    let first_request = f.request.clone();
    let (first_sessions, first_review) = reviewer(&f, &first_request);
    let mut wrong_message = f.input.clone();
    wrong_message.commit_message = Some("fix: different\n".into());
    assert!(
        f.repository
            .admit_evidence_review_session(
                &first_request,
                &f.sessions,
                &first_sessions,
                &first_review,
                &wrong_message
            )
            .is_err()
    );
    let mut wrong_turn = first_request.clone();
    wrong_turn.requester_turn_id = Some("turn:different".to_owned().into());
    assert!(
        f.repository
            .admit_evidence_review_session(
                &wrong_turn,
                &f.sessions,
                &first_sessions,
                &first_review,
                &f.input
            )
            .is_err()
    );
    f.repository
        .admit_evidence_review_session(
            &first_request,
            &f.sessions,
            &first_sessions,
            &first_review,
            &f.input,
        )
        .unwrap();
    f.sessions = first_sessions;
    f.repository
        .admit_evidence_review_session(
            &first_request,
            &f.sessions,
            &f.sessions,
            &first_review,
            &f.input,
        )
        .unwrap();
    f.request = f
        .repository
        .seed_domains_for_test(
            &f.input.project_id,
            &FixtureSelection::Change(f.change.id.clone()),
            |work| {
                work.actions
                    .finish_submission(
                        &first_request.execution_id,
                        "first",
                        Ok(serde_json::json!({"status":"continue"})),
                        30,
                    )
                    .map_err(crate::error::ErrorInput::message)?;
                Ok(work
                    .actions
                    .submit_ready_request(
                        &first_request.execution_id,
                        "second",
                        &f.second.id,
                        &"turn:request".to_string().into(),
                        "fix: test ready message",
                        31,
                    )
                    .map_err(crate::error::ErrorInput::message)?
                    .0)
            },
        )
        .unwrap();
    let (second_sessions, second_review) = reviewer(&f, &f.request);
    f.repository
        .admit_evidence_review_session(
            &f.request,
            &f.sessions,
            &second_sessions,
            &second_review,
            &f.input,
        )
        .unwrap();
    f.sessions = second_sessions;
    assert_ne!(first_review, second_review);
    assert!(f.sessions.children_of(&f.first.id).is_empty());
    assert!(
        f.sessions
            .child_for_parent(&f.first.id, &first_review)
            .is_err()
    );
    assert!(
        f.sessions
            .child_for_parent(&f.second.id, &second_review)
            .is_err()
    );
    let mut wrong_input = f.input.clone();
    wrong_input.material_basis = "different".into();
    assert!(
        f.repository
            .admit_evidence_review_session(
                &f.request,
                &f.sessions,
                &f.sessions,
                &second_review,
                &wrong_input
            )
            .is_err()
    );
    let path = f.directory.path().join("project.sqlite3");
    drop(f.repository);
    let reopened = AuthorityRepository::open_project(&path, &f.input.project_id).unwrap();
    let work = reopened
        .read_fixture_domains(
            &f.input.project_id,
            &FixtureSelection::Change(f.change.id.clone()),
        )
        .unwrap();
    assert_eq!(
        work.actions
            .execution(&f.request.execution_id)
            .unwrap()
            .session_id,
        Some(f.first.id.clone())
    );
    assert_eq!(
        work.actions
            .submission_by_id(&first_request.request_id)
            .unwrap()
            .requester_session_id,
        Some(f.first.id)
    );
    assert_eq!(
        work.actions
            .submission_by_id(&f.request.request_id)
            .unwrap()
            .requester_session_id,
        Some(f.second.id)
    );
    assert_eq!(
        work.evidence
            .review_for_session(&first_review)
            .unwrap()
            .ready_request_id
            .as_ref(),
        Some(&first_request.request_id)
    );
    assert_eq!(
        work.evidence
            .review_for_session(&second_review)
            .unwrap()
            .ready_request_id
            .as_ref(),
        Some(&f.request.request_id)
    );
    let sessions = SessionStore::read_project_snapshot(&path, &f.input.project_id).unwrap();
    assert_eq!(sessions.sessions_for_project(&f.input.project_id).len(), 4);
    assert_eq!(
        sessions.session(&second_review).unwrap().trigger,
        Some(AgentTrigger::EvidenceReview)
    );
    assert_eq!(
        sessions.session(&second_review).unwrap().session_space,
        Some(SessionSpace::Changes)
    );
}

#[test]
fn review_admission_write_failure_rolls_back_session_and_review_before_retry() {
    let mut f = fixture();
    let (next, reviewer) = reviewer(&f, &f.request);
    let git = crate::evidence::review::ReviewGitObservation { head: Some("work-head".into()), target_head: Some("target-head".into()) };
    f.repository.configure_test_writer("CREATE TEMP TRIGGER fail_review BEFORE INSERT ON work_review_git BEGIN SELECT RAISE(ABORT,'injected review failure'); END;").unwrap();
    let error = f
        .repository
        .admit_evidence_review_with_git(&f.request, &f.sessions, &next, &reviewer, &f.input, Some(&git))
        .unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("injected review failure")
    );
    let path = f.directory.path().join("project.sqlite3");
    assert!(
        SessionStore::read_project_snapshot(&path, &f.input.project_id)
            .unwrap()
            .session(&reviewer)
            .is_none()
    );
    assert!(
        f.repository
            .read_fixture_domains(
                &f.input.project_id,
                &FixtureSelection::Change(f.change.id.clone())
            )
            .unwrap()
            .evidence
            .review_for_session(&reviewer)
            .is_none()
    );
    f.repository
        .configure_test_writer("DROP TRIGGER fail_review;")
        .unwrap();
    f.repository
        .admit_evidence_review_with_git(&f.request, &f.sessions, &next, &reviewer, &f.input, Some(&git))
        .unwrap();
    f.repository.admit_evidence_review_with_git(&f.request, &next, &next, &reviewer, &f.input, None).unwrap();
    drop(f.repository);
    let reopened = AuthorityRepository::open_project(&path, &f.input.project_id).unwrap();
    assert!(
        SessionStore::read_project_snapshot(&path, &f.input.project_id)
            .unwrap()
            .session(&reviewer)
            .is_some()
    );
    let heads:(String,String)=reopened.db.query_row("SELECT head,target_head FROM work_review_git WHERE review_id=?1",[reviewer.as_str()], |r| Ok((r.get(0)?,r.get(1)?))).unwrap();
    assert_eq!(heads, ("work-head".into(),"target-head".into()));
    assert_eq!(
        reopened
            .read_fixture_domains(&f.input.project_id, &FixtureSelection::Change(f.change.id))
            .unwrap()
            .evidence
            .review_for_session(&reviewer)
            .unwrap()
            .ready_request_id
            .as_ref(),
        Some(&f.request.request_id)
    );
}

#[test]
fn stopped_request_stays_cancelled_and_new_explicit_request_keeps_review_history() {
    let mut f = fixture();
    let (next, reviewer_id) = reviewer(&f, &f.request);
    let stopped = f
        .repository
        .stop_change(
            &f.input.project_id,
            &f.change.id,
            "stop-before-review".to_owned().into(),
            f.change.revision,
        )
        .unwrap();
    assert_eq!(stopped.stage, Stage::Running);
    assert_eq!(stopped.execution_state, ExecutionState::Idle);
    assert!(
        f.repository
            .admit_evidence_review_session(&f.request, &f.sessions, &next, &reviewer_id, &f.input)
            .is_err()
    );
    let path = f.directory.path().join("project.sqlite3");
    assert!(
        SessionStore::read_project_snapshot(&path, &f.input.project_id)
            .unwrap()
            .session(&reviewer_id)
            .is_none()
    );
    assert!(
        f.repository
            .read_fixture_domains(
                &f.input.project_id,
                &FixtureSelection::Change(f.change.id.clone())
            )
            .unwrap()
            .evidence
            .review_for_session(&reviewer_id)
            .is_none()
    );
    let prior = f.request.clone();
    f.request = f
        .repository
        .seed_domains_for_test(
            &f.input.project_id,
            &FixtureSelection::Change(f.change.id.clone()),
            |work| {
                Ok(work
                    .actions
                    .submit_ready_request(
                        &prior.execution_id,
                        "new-after-stop",
                        &f.second.id,
                        &"turn:new-request".to_owned().into(),
                        "fix: test ready message",
                        40,
                    )
                    .map_err(crate::error::ErrorInput::message)?
                    .0)
            },
        )
        .unwrap();
    let (next, reviewer_id) = reviewer(&f, &f.request);
    assert!(
        f.repository
            .admit_evidence_review_session(&prior, &f.sessions, &next, &reviewer_id, &f.input)
            .is_err()
    );
    let resumed = f
        .repository
        .change(&f.input.project_id, &f.change.id)
        .unwrap();
    f.repository
        .admit_evidence_review_session(&f.request, &f.sessions, &next, &reviewer_id, &f.input)
        .unwrap();
    f.sessions = next;
    f.repository
        .stop_change(
            &f.input.project_id,
            &f.change.id,
            "stop-after-review".to_owned().into(),
            resumed.revision,
        )
        .unwrap();
    f.repository
        .admit_evidence_review_session(&f.request, &f.sessions, &f.sessions, &reviewer_id, &f.input)
        .unwrap();
    assert_eq!(
        SessionStore::read_project_snapshot(&path, &f.input.project_id)
            .unwrap()
            .sessions_for_project(&f.input.project_id)
            .len(),
        3
    );
}

#[test]
fn admitted_work_round_waits_for_its_worker_and_survives_worker_failure() {
    use crate::session::AgentTurnStatus;
    use crate::work_round::WorkReport;

    let mut f = fixture();
    let project = f.input.project_id.clone();
    let worker = f.second.id.clone();
    let turn = TurnId::from("turn:ready-handoff".to_owned());
    f.repository
        .ensure_work_round(&project, &f.change.id, &f.input.attempt_id, &worker, 21)
        .unwrap();
    let report = WorkReport {
        author_summary: "Handoff from worker".into(),
        verification: "Fixture contract".into(),
        unresolved_gaps: "None".into(),
    };
    let (request, created) = f
        .repository
        .submit_ready_request(
            &project,
            &f.request.execution_id,
            "handoff",
            &worker,
            &turn,
            "fix: test ready message",
            &report,
            22,
        )
        .unwrap();
    assert!(created);
    let (retry, created) = f
        .repository
        .submit_ready_request(
            &project,
            &f.request.execution_id,
            "handoff",
            &worker,
            &turn,
            "fix: test ready message",
            &report,
            23,
        )
        .unwrap();
    assert!(!created);
    assert_eq!(retry, request);
    assert!(
        f.repository
            .submit_ready_request(
                &project,
                &f.request.execution_id,
                "different",
                &worker,
                &turn,
                "fix: test ready message",
                &report,
                24,
            )
            .is_err()
    );

    let path = f.directory.path().join("project.sqlite3");
    let previous = f.sessions.clone();
    f.sessions
        .begin_turn(
            turn.clone(),
            &worker,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "event".into(),
            25,
        )
        .unwrap();
    f.sessions
        .persist_project_delta(&path, &project, &previous)
        .unwrap();
    let (candidate, reviewer_id) = reviewer(&f, &request);
    assert!(
        f.repository
            .admit_evidence_review_session(
                &request,
                &f.sessions,
                &candidate,
                &reviewer_id,
                &f.input,
            )
            .is_err()
    );

    let previous = f.sessions.clone();
    f.sessions
        .finish_turn(
            &turn,
            AgentTurnStatus::Failed,
            None,
            Some("Provider disconnected".into()),
            26,
        )
        .unwrap();
    f.sessions
        .persist_project_delta(&path, &project, &previous)
        .unwrap();
    f.repository
        .seed_domains_for_test(
            &project,
            &FixtureSelection::Change(f.change.id.clone()),
            |work| {
                let execution = work.actions.execution(&request.execution_id).unwrap();
                work.actions.update(
                    &request.execution_id,
                    execution.revision,
                    27,
                    |execution| {
                        execution.status = ActionStatus::Failed;
                        execution.error_code = Some(crate::action::ErrorCode::AGENT_TURN_FAILED);
                        execution.steps[0].status = ActionStepStatus::Failed;
                    },
                )?;
                Ok(())
            },
        )
        .unwrap();
    f.repository
        .reconcile_restart_actions(&project, 28)
        .unwrap();
    let (candidate, reviewer_id) = reviewer(&f, &request);
    f.repository
        .admit_evidence_review_session(&request, &f.sessions, &candidate, &reviewer_id, &f.input)
        .unwrap();
    let (authority, work) = f
        .repository
        .read_change_fixture(&project, &f.change.id)
        .unwrap();
    let session = candidate.session(&reviewer_id).unwrap();
    assert!(
        AuthorityRepository::review_initial_dispatch_input(
            &session,
            &candidate,
            &authority,
            &work.review_facts(),
            "basis",
        )
        .is_ok()
    );
    for status in [
        ActionStatus::Active,
        ActionStatus::Completed,
        ActionStatus::Failed,
        ActionStatus::Cancelled,
    ] {
        let mut facts = work.review_facts();
        let execution = facts
            .actions
            .execution(&request.execution_id)
            .unwrap()
            .clone();
        facts
            .actions
            .update(&execution.id, execution.revision, 29, |execution| {
                execution.status = status;
                execution.error_code = (status == ActionStatus::Failed)
                    .then_some(crate::action::ErrorCode::AGENT_TURN_FAILED);
                execution.result_reason = Some("任意诊断说明，不是协议身份".into());
            })
            .unwrap();
        AuthorityRepository::review_initial_dispatch_input(
            &session, &candidate, &authority, &facts, "basis",
        )
        .unwrap();
        facts
            .actions
            .finish_submission(
                &request.execution_id,
                &request.request_key,
                Err(crate::error::ErrorScope::named("agentToolFailed")
                    .message("explicit stop")
                    .into()),
                30,
            )
            .unwrap();
        assert!(
            AuthorityRepository::review_initial_dispatch_input(
                &session, &candidate, &authority, &facts, "basis"
            )
            .is_err()
        );
    }
    assert_eq!(
        work.actions.submission_by_id(&request.request_id).unwrap(),
        request
    );
    assert_eq!(
        work.actions
            .execution(&request.execution_id)
            .unwrap()
            .status,
        ActionStatus::Failed
    );
}

#[test]
fn ready_preparation_uses_exact_scope_and_rejects_stopped_request() {
    let mut f = fixture();
    let project = &f.change.project_id;
    let (execution, change, attempt, capability) = f
        .repository
        .ready_preparation_context(project, &f.change.id, &f.request, false)
        .unwrap();
    assert_eq!(execution.id, f.request.execution_id);
    assert_eq!(change.id, f.change.id);
    assert_eq!(Some(attempt.id), f.change.attempt_id);
    assert_eq!(
        capability,
        crate::change_runtime::CapabilityDecision::Allowed
    );
    let foreign = f
        .repository
        .create_change(
            project,
            "other-change".to_owned().into(),
            CreateChangeInput {
                title: "Other".into(),
                description: "Unrelated".into(),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(
        f.repository
            .ready_preparation_context(project, &foreign.id, &f.request, false)
            .is_err()
    );
    f.repository
        .stop_change(
            project,
            &f.change.id,
            "stop-ready-source".to_owned().into(),
            f.change.revision,
        )
        .unwrap();
    assert!(
        f.repository
            .ready_preparation_context(project, &f.change.id, &f.request, false)
            .is_err()
    );
}
