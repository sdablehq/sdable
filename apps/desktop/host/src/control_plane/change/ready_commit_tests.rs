#![cfg(test)]
use super::tests::{database_path, make_controller, reopen_controller};
use super::*;
use sdable_core::{
    action::{
        ActionExecution, ActionStatus,
        ready_request::{ReadyRequest, ReadyRequestStatus},
    },
    authority::{AttemptId, ChangeRecord, Stage},
    candidate::CandidateId,
    evidence::review::{CodebaseVerdict, ReviewInput, ReviewResult},
    session::{SessionId, TurnId},
};

struct Fixture {
    _directory: tempfile::TempDir,
    controller: ChangeController,
    running: ChangeRecord,
    input: ReviewInput,
    candidate: CandidateId,
    request: ReadyRequest,
}

impl Fixture {
    #[expect(
        clippy::disallowed_methods,
        reason = "Test-only fixture constructs historical or faulted receipts to exercise the production owner boundary"
    )]
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let project = ProjectId::from("atomic-ready".to_string());
        let mut authority = AuthorityStore::default();
        let draft = authority
            .create_change_with_description(
                &project,
                "create".to_string().into(),
                "Atomic Ready".into(),
                "Commit all successful Ready facts together".into(),
                vec![],
                vec![],
                vec![],
                Some("main".into()),
            )
            .unwrap();
        let running = authority
            .begin_running_with_basis(
                &project,
                &draft.id,
                "run".to_string().into(),
                draft.revision,
                AttemptId::from("attempt".to_string()),
                draft.workspace.id.clone().unwrap(),
                "main".into(),
                "head".into(),
                "catalog".into(),
                vec![],
            )
            .unwrap();
        let controller = make_controller(authority, directory.path().join("project.sqlite3"));
        let (input, candidate, request) = controller
            .authority
            .write_owned(&project, |repository| {
                repository.seed_domains_for_test(
                    &project,
                    &sdable_core::work_storage::FixtureSelection::Change(running.id.clone()),
                    |work| {
                        let creator = SessionId::from("creator".to_string());
                        let caller = SessionId::from("actual-caller".to_string());
                        let reviewer = SessionId::from("reviewer".to_string());
                        let action: ActionExecution = serde_json::from_value(serde_json::json!({
                    "id":"implementation", "projectId":project,"changeId":running.id,
                    "attemptId":running.attempt_id,"sessionId":creator,"domain":"change",
                    "actor":{"kind":"agent","sessionId":creator},"kind":"implementChange",
                    "title":"Implement", "presentation":"inline","status":"active",
                    "startedAtMs":1,"updatedAtMs":1,"deadlineAtMs":100,"resultSourceTurnId":null,
                    "steps":[{"key":"implement","status":"active"}],"revision":0
                }))
                .unwrap();
                        let execution = action.id.clone();
                        work.actions.put(action).unwrap();
                        let (request, dispatch) = work
                            .actions
                            .submit_ready_request(
                                &execution,
                                "ready",
                                &caller,
                                &TurnId::from("actual-turn".to_string()),
                                "test: fixture",
                                2,
                            )
                            .unwrap();
                        assert!(dispatch);
                        work.rounds
                            .put_round(sdable_core::work_round::WorkRound::new(
                                running.id.clone(),
                                running.attempt_id.clone().unwrap(),
                                0,
                                caller.clone(),
                                2,
                            ))
                            .unwrap();
                        let mut input = work.evidence.review_input(
                            &project,
                            &running.id,
                            running.attempt_id.as_ref().unwrap(),
                            "basis",
                            vec![],
                            running.frozen_definition.as_ref().unwrap().revision,
                        );
                        input.commit_message = request.commit_message.clone();
                        work.evidence
                            .begin_review(
                                reviewer.clone(),
                                execution,
                                request.request_id.clone(),
                                input.clone(),
                            )
                            .unwrap();
                        work.evidence
                            .finish_review_result(
                                &reviewer,
                                &input,
                                ReviewResult {
                                    codebase: CodebaseVerdict {
                                        summary: Some("Scoped code review conclusion".into()),
                                        approved: true,
                                        reason: "Current codebase reviewed".into(),
                                    },
                                    verdicts: vec![],
                                },
                            )
                            .unwrap();
                        let candidate = work
                            .candidates
                            .seal_exact(
                                &project,
                                &running.id,
                                running.attempt_id.as_ref().unwrap(),
                                "basis".into(),
                                vec![],
                                &work.evidence,
                                &work.actions,
                                &request,
                                &reviewer,
                                &input,
                                "material".into(),
                                None,
                                None,
                                "seal".into(),
                            )
                            .unwrap();
                        Ok((input, candidate.id, request))
                    },
                )
            })
            .unwrap();
        Self {
            _directory: directory,
            controller,
            running,
            input,
            candidate,
            request,
        }
    }

    fn form_ready(&self) -> Result<ChangeRecord, ErrorInput> {
        self.controller
            .authority
            .write_owned(&self.running.project_id, |repository| {
                repository
                    .form_ready(
                        &self.running.project_id,
                        &self.running.id,
                        "ready".to_string().into(),
                        self.running.revision,
                        self.running.attempt_id.clone().unwrap(),
                        "basis".into(),
                        &self.candidate,
                        &self.request.request_id,
                        &self.input,
                    )
                    .map_err(ErrorInput::from)
            })
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "Test-only fixture constructs historical or faulted receipts to exercise the production owner boundary"
    )]
    fn assert_success(&self) {
        let project = &self.running.project_id;
        let (ready, work) = self
            .controller
            .authority
            .read_owned(project, |authority| {
                let ready = authority
                    .change_snapshot(project, &self.running.id)
                    .unwrap()
                    .changes()
                    .next()
                    .unwrap()
                    .clone();
                let work = authority
                    .read_fixture_domains(
                        project,
                        &sdable_core::work_storage::FixtureSelection::Change(ready.id.clone()),
                    )
                    .unwrap();
                Ok((ready, work))
            })
            .unwrap();
        assert_eq!(ready.stage, Stage::Ready);
        assert_eq!(ready.candidate_basis.as_deref(), Some("basis"));
        let execution = work.actions.execution(&self.request.execution_id).unwrap();
        assert_eq!(execution.status, ActionStatus::Completed);
        assert_eq!(execution.session_id.as_ref().unwrap().as_str(), "creator");
        assert_eq!(
            execution.result_source_turn_id,
            self.request.requester_turn_id
        );
        assert_eq!(execution.projection_revision, Some(ready.revision));
        let request = work
            .actions
            .submission_by_id(&self.request.request_id)
            .unwrap();
        assert_eq!(request.status, ReadyRequestStatus::Completed);
        assert_eq!(
            request.requester_session_id,
            self.request.requester_session_id
        );
        assert_eq!(request.requester_turn_id, self.request.requester_turn_id);
        let result = request.result.as_ref().unwrap();
        assert_eq!(result["status"], "ready");
        assert_eq!(result["revision"], ready.revision);
        assert_eq!(result["candidateBasis"], "basis");
        assert_eq!(result["review"]["readyRequestId"], request.request_id);
        assert_eq!(result["review"]["reviewSessionId"], "reviewer");
        let basis = work
            .candidates
            .applicable_accept_basis(
                project,
                &ready.id,
                ready.attempt_id.as_ref().unwrap(),
                "basis",
                &work.evidence,
                &work.actions,
                &self.input,
            )
            .unwrap()
            .unwrap();
        assert_eq!(basis.0.id, self.candidate);
        assert_eq!(basis.1.candidate_id, self.candidate);
        let mut actions = work.actions;
        let (repeated, dispatch) = actions
            .submit_ready_request(
                &request.execution_id,
                &request.request_key,
                request.requester_session_id.as_ref().unwrap(),
                request.requester_turn_id.as_ref().unwrap(),
                "test: fixture",
                100,
            )
            .unwrap();
        assert!(!dispatch);
        assert_eq!(repeated, request);
    }
}

#[test]
fn formed_ready_commits_request_execution_and_candidate_together_and_replays_without_rebinding() {
    let f = Fixture::new();
    let ready = f.form_ready().unwrap();
    f.assert_success();
    let before = f
        .controller
        .persisted_action_snapshot(&f.running.project_id, &crate::control_plane::change::ActionReadScope::Change(f.running.id.clone()))
        .unwrap()
        .submission_by_id(&f.request.request_id)
        .unwrap();
    assert_eq!(f.form_ready().unwrap(), ready);
    let after = f
        .controller
        .persisted_action_snapshot(&f.running.project_id, &crate::control_plane::change::ActionReadScope::Change(f.running.id.clone()))
        .unwrap()
        .submission_by_id(&f.request.request_id)
        .unwrap();
    assert_eq!(after, before);
    f.assert_success();
}

#[test]
fn every_success_write_failure_rolls_back_ready_execution_request_and_history() {
    for (table, event) in [
        ("changes", "UPDATE"),
        ("work_actions", "INSERT"),
        ("work_round_submissions", "UPDATE"),
        ("work_rounds", "UPDATE"),
    ] {
        let f = Fixture::new();
        let connection =
            rusqlite::Connection::open(database_path(&f.controller, &f.running.project_id))
                .unwrap();
        let history = || {
            connection
                .query_row("SELECT COUNT(*) FROM change_history_events", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap()
        };
        let before_history = history();
        f.controller.authority.write_owned(&f.running.project_id, |repo| {
            repo.configure_test_writer(&format!("CREATE TEMP TRIGGER reject_ready BEFORE {event} ON {table} BEGIN SELECT RAISE(ABORT,'atomic ready write failure'); END;"))
        }).unwrap();
        assert!(f.form_ready().is_err(), "{table}");
        let (change, work) = f
            .controller
            .authority
            .read_owned(&f.running.project_id, |authority| {
                let change = authority
                    .change_snapshot(&f.running.project_id, &f.running.id)
                    .unwrap()
                    .changes()
                    .next()
                    .unwrap()
                    .clone();
                let work = authority
                    .read_fixture_domains(
                        &f.running.project_id,
                        &sdable_core::work_storage::FixtureSelection::Change(change.id.clone()),
                    )
                    .unwrap();
                Ok((change, work))
            })
            .unwrap();
        assert_eq!(change, f.running, "{table}");
        assert_eq!(
            work.actions
                .execution(&f.request.execution_id)
                .unwrap()
                .status,
            ActionStatus::Active
        );
        assert_eq!(
            work.actions.submission_by_id(&f.request.request_id),
            Some(f.request.clone())
        );
        assert_eq!(history(), before_history);
        f.controller
            .authority
            .write_owned(&f.running.project_id, |repo| repo.configure_test_writer("DROP TRIGGER reject_ready"))
            .unwrap();
        f.form_ready().unwrap();
        f.assert_success();
    }
}

#[test]
fn committed_ready_without_host_response_survives_production_restart_reconciliation() {
    let mut f = Fixture::new();
    drop(f.form_ready().unwrap());
    let path = database_path(&f.controller, &f.running.project_id);
    drop(f.controller);
    f.controller = reopen_controller(path);
    f.controller
        .reconcile_restart_actions_with_runtime(&f.running.project_id, 100, None)
        .unwrap();
    f.assert_success();
}
