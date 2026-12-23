#![cfg(test)]
mod dispatch;
mod handoff;
use super::*;
use crate::session::{AgentTrigger, AgentTurnStatus};
use crate::work_storage::FixtureSelection;

#[test]
fn first_worker_and_round_commit_together_and_retry_the_same_identity() {
    let (directory, mut repo, draft) = super::super::tests::repo();
    let running = super::super::tests::run(&mut repo, &draft);
    let project = &running.project_id;
    let change = &running.id;
    let (previous, _scope) = crate::session::SessionStore::registered_fixture_snapshot(
        &directory.path().join("authority.sqlite3"),
        project,
    );
    let mut next = previous.clone();
    let worker = next
        .open_change_session(
            project,
            change.clone(),
            vec![],
            Stage::Running,
            running.attempt_id.clone(),
            "codex".into(),
            "first-worker:open".into(),
        )
        .unwrap();
    next.bind_intent(&worker.id, AgentTrigger::Run).unwrap();
    let path = directory.path().join("authority.sqlite3");
    let read_worker = || {
        SessionStore::read_project_scope(
            &path,
            project,
            &SessionReadScope::Admission {
                command: "first-worker:open".into(),
                requester: None,
            },
        )
        .unwrap()
    };

    repo.configure_test_writer(
        "CREATE TEMP TRIGGER refuse_round BEFORE INSERT ON work_rounds BEGIN SELECT RAISE(ABORT, 'refuse round'); END",
    )
    .unwrap();
    let error = repo
        .admit_work_round_worker(project, &previous, &next, &worker.id, true, 1)
        .unwrap_err();
    assert!(error.as_error().to_string().contains("refuse round"));
    assert!(read_worker().session(&worker.id).is_none());
    assert!(repo.current_work_round(project, change).unwrap().is_none());

    repo.configure_test_writer("DROP TRIGGER refuse_round")
        .unwrap();
    let ids = repo
        .admit_work_round_worker(project, &previous, &next, &worker.id, true, 2)
        .unwrap();
    assert_eq!(ids.len(), 1);
    let committed = read_worker();
    assert_eq!(
        committed
            .session_for_open_command("first-worker:open")
            .unwrap()
            .id,
        worker.id
    );
    assert!(committed.turns_for_session(&worker.id).is_empty());
    let summary = repo
        .read_work_round_summary(project, change, |_| false)
        .unwrap()
        .unwrap();
    assert_eq!(summary.latest_session_id.as_ref(), Some(&worker.id));
    assert_eq!(summary.worker_session_id.as_ref(), Some(&worker.id));
    assert_eq!(summary.last_active_session_id, None);
    assert_eq!(summary.bound_session_ids, vec![worker.id.clone()]);
    assert!(
        repo.admit_work_round_worker(project, &next, &next, &worker.id, true, 3)
            .unwrap()
            .is_empty()
    );
    assert_eq!(repo.round_store(project, change).unwrap().rounds.len(), 1);
}

#[test]
fn summary_projects_a_waiting_executor_without_a_pause() {
    use crate::work_round::{EXECUTOR_WAITING_REASON, WorkRoundExecutorWait};
    let mut f = fixture();
    f.repository
        .save_workflow_control(
            &f.change.project_id,
            &WorkflowControl::waiting(f.change.id.clone(), EXECUTOR_WAITING_REASON, 10),
        )
        .unwrap();
    let summary = f
        .repository
        .read_work_round_summary(&f.change.project_id, &f.change.id, |_| false)
        .unwrap()
        .unwrap();
    assert!(summary.playing);
    assert_eq!(summary.executor_wait, Some(WorkRoundExecutorWait::Waiting));
    assert_eq!(summary.pause_reason, None);

    f.repository
        .save_workflow_control(
            &f.change.project_id,
            &WorkflowControl::paused(f.change.id.clone(), "humanPaused", 11),
        )
        .unwrap();
    let summary = f
        .repository
        .read_work_round_summary(&f.change.project_id, &f.change.id, |_| false)
        .unwrap()
        .unwrap();
    assert!(!summary.playing);
    assert_eq!(summary.executor_wait, None);
    assert_eq!(summary.pause_reason.as_deref(), Some("humanPaused"));
}

#[test]
fn summary_reports_latest_accepted_review_and_submission_ordinal() {
    let f = fixture();
    let summary = f
        .repository
        .read_work_round_summary(&f.change.project_id, &f.change.id, |_| false)
        .unwrap()
        .unwrap();
    assert_eq!(summary.worker_session_id.as_ref(), Some(&f.worker));
    assert_eq!(summary.last_active_session_id.as_ref(), Some(&f.reviewer));
    let review = summary.latest_review.expect("accepted review");
    assert_eq!(review.round_id, f.round.round_id);
    assert_eq!(review.submission_ordinal, 1);
    assert_eq!(review.approved, None);

    f.repository
        .configure_test_writer(
            r#"UPDATE work_reviews SET record_json=json_set(record_json,'$.result',json('{"codebase":{"summary":null,"approved":false,"reason":"changes"},"verdicts":[]}'))"#,
        )
        .unwrap();
    let summary = f
        .repository
        .read_work_round_summary(&f.change.project_id, &f.change.id, |_| false)
        .unwrap()
        .unwrap();
    assert_eq!(summary.latest_review.unwrap().approved, Some(false));

    f.repository
        .configure_test_writer(
            r#"UPDATE work_reviews SET record_json=json_set(record_json,'$.result',json('{"codebase":{"summary":"code ok","approved":true,"reason":"code ok"},"verdicts":[{"summary":"gap","requirementKey":"r1","approved":false,"reason":"missing scenario","evidenceFeedback":[]}]}'))"#,
        )
        .unwrap();
    let summary = f
        .repository
        .read_work_round_summary(&f.change.project_id, &f.change.id, |_| false)
        .unwrap()
        .unwrap();
    assert_eq!(
        summary.latest_review.unwrap().approved,
        Some(true),
        "requirement gaps do not turn an approved codebase verdict into a rejected review"
    );
}

#[test]
fn a_compatible_original_worker_can_continue_a_new_interval_in_order() {
    let mut f = fixture();
    let project = &f.change.project_id;
    let change = &f.change.id;
    f.repository
        .close_work_round(
            project,
            change,
            &f.round.round_id,
            WorkRoundOutcome::Rejected,
            6,
        )
        .unwrap();
    let worker = f.sessions.session(&f.worker).unwrap();
    let changed = f
        .repository
        .continue_work_round_worker(project, &worker, 7)
        .unwrap();
    assert_eq!(changed.len(), 1);
    let continued = f
        .repository
        .current_work_round(project, change)
        .unwrap()
        .unwrap();
    assert_eq!(continued.worker_session_id, f.worker);
    assert_eq!(continued.ordinal, f.round.ordinal + 1);
    assert!(
        f.repository
            .continue_work_round_worker(project, &worker, 8)
            .unwrap()
            .is_empty()
    );
    let mut ordinals: Vec<_> = f
        .repository
        .round_store(project, change)
        .unwrap()
        .rounds
        .values()
        .filter(|round| round.worker_session_id == f.worker)
        .map(|round| round.ordinal)
        .collect();
    ordinals.sort();
    assert_eq!(ordinals, vec![f.round.ordinal, f.round.ordinal + 1]);
}

#[test]
fn a_closed_worker_cannot_rebind_but_a_new_worker_can_open_the_next_round() {
    let mut f = fixture();
    let project = &f.change.project_id;
    let change = &f.change.id;
    let attempt = f.change.attempt_id.as_ref().unwrap();
    f.repository
        .close_work_round(
            project,
            change,
            &f.round.round_id,
            WorkRoundOutcome::Failed,
            5,
        )
        .unwrap();
    assert!(
        f.repository
            .current_work_round(project, change)
            .unwrap()
            .is_none()
    );
    let before = f.repository.round_store(project, change).unwrap();
    assert!(
        f.repository
            .ensure_work_round(project, change, attempt, &f.worker, 6)
            .is_err()
    );
    assert_eq!(
        serde_json::to_value(f.repository.round_store(project, change).unwrap()).unwrap(),
        serde_json::to_value(before).unwrap()
    );
    let next = f
        .repository
        .ensure_work_round(project, change, attempt, &"new-worker".to_owned().into(), 7)
        .unwrap();
    assert_eq!(next.ordinal, f.round.ordinal + 1);
    assert_eq!(
        f.repository
            .latest_work_round(project, change, attempt)
            .unwrap(),
        Some(next.clone())
    );
    assert!(
        f.repository
            .latest_work_round(project, change, &"another-attempt".to_owned().into())
            .unwrap()
            .is_none()
    );

    assert_ne!(next.worker_session_id, f.worker);
    assert_eq!(
        f.repository
            .current_work_round(project, change)
            .unwrap()
            .unwrap()
            .round_id,
        next.round_id,
    );
}

#[test]
fn pending_handoff_keeps_its_source_round() {
    let mut f = fixture();
    let project = &f.change.project_id;
    let change = &f.change.id;
    let handoff = RoundHandoff {
        handoff_id: crate::work_round::handoff_identity(&f.round.round_id),
        round_id: f.round.round_id.clone(),
        change_id: change.clone(),
        attempt_id: f.round.attempt_id.clone(),
        reason: "reviewRejected".into(),
        failed_items: vec![],
        review: None,
        previous_work_report: None,
        material_basis: Some("basis".into()),
        delivered: false,
        created_at_ms: 3,
        delivered_at_ms: None,
    };
    f.repository
        .reject_round_with_handoff(
            project,
            change,
            &f.round.round_id,
            WorkRoundOutcome::Rejected,
            handoff.clone(),
            None,
            3,
        )
        .unwrap();
    let next = f
        .repository
        .ensure_work_round(
            project,
            change,
            &f.round.attempt_id,
            &"new-worker".to_owned().into(),
            4,
        )
        .unwrap();
    let (source, found) = f
        .repository
        .pending_worker_handoff(project, &next)
        .unwrap()
        .unwrap();
    assert_eq!(source.round_id, f.round.round_id);
    assert_eq!(source.ordinal.checked_add(1), Some(next.ordinal));
    assert_eq!(found, handoff);
}

struct Fixture {
    directory: tempfile::TempDir,
    repository: AuthorityRepository,
    change: ChangeRecord,
    sessions: SessionStore,
    registration: crate::session::TurnProjectRegistration,
    _scope: crate::session::SessionWriteScope,
    worker: SessionId,
    reviewer: SessionId,
    round: WorkRound,
}

fn fixture() -> Fixture {
    let (directory, mut repository, draft) = super::super::tests::repo();
    let change = super::super::tests::run(&mut repository, &draft);
    let mut sessions = SessionStore::default();
    let mut open = |name: &str, trigger| {
        let session = sessions
            .open_change_session(
                &change.project_id,
                change.id.clone(),
                vec![],
                Stage::Running,
                change.attempt_id.clone(),
                "codex".into(),
                name.into(),
            )
            .unwrap();
        sessions.bind_intent(&session.id, trigger).unwrap();
        session.id
    };
    let worker = open("worker", AgentTrigger::Run);
    let reviewer = open("reviewer", AgentTrigger::EvidenceReview);
    sessions
        .persist_project_delta(
            &directory.path().join("authority.sqlite3"),
            &change.project_id,
            &SessionStore::default(),
        )
        .unwrap();
    let registration = crate::session::SessionTurnAuthority::default()
        .register_fixture(
            &directory.path().join("authority.sqlite3"),
            &change.project_id,
        )
        .unwrap();
    let (mut sessions, scope) = registration.read_restart().unwrap();
    let round = repository
        .ensure_work_round(
            &change.project_id,
            &change.id,
            change.attempt_id.as_ref().unwrap(),
            &worker,
            1,
        )
        .unwrap();
    repository
        .set_round_review_session(
            &change.project_id,
            &change.id,
            &round.round_id,
            &reviewer,
            2,
        )
        .unwrap();
    let previous = sessions.clone();
    sessions
        .record_model_selection(
            &reviewer,
            "review-model".into(),
            sessions.session(&reviewer).unwrap().revision,
            "model".into(),
            None,
            None,
        )
        .unwrap();
    let requester = sessions
        .open_change_session(
            &change.project_id,
            change.id.clone(),
            vec![],
            Stage::Running,
            change.attempt_id.clone(),
            "codex".into(),
            "requester".into(),
        )
        .unwrap();
    let request_turn: TurnId = "requester-turn".to_owned().into();
    sessions
        .begin_turn(
            request_turn.clone(),
            &requester.id,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "request".into(),
            "request".into(),
            1,
        )
        .unwrap();
    sessions
        .finish_turn(&request_turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    sessions
        .persist_project_delta(
            &directory.path().join("authority.sqlite3"),
            &change.project_id,
            &previous,
        )
        .unwrap();
    let request = repository.seed_domains_for_test(&change.project_id, &FixtureSelection::Change(change.id.clone()), |work| {
        work.actions.put(serde_json::from_value(serde_json::json!({
            "id":"review-implementation","projectId":change.project_id,"changeId":change.id,
            "attemptId":change.attempt_id,"domain":"change","actor":{"kind":"human"},
            "kind":"implementChange","title":"Review source","presentation":"inline","status":"active",
            "startedAtMs":1,"updatedAtMs":1,"deadlineAtMs":1000,"revision":0,"resultSourceTurnId":null,
            "steps":[{"key":"implement","status":"active"}]
        })).unwrap()).map_err(ErrorInput::source)?;
        Ok(work.actions.submit_ready_request(&"review-implementation".to_owned().into(), "review-source",
            &requester.id, &request_turn, "test: review resume", 3).map_err(ErrorInput::message)?.0)
    }).unwrap();
    let work = repository
        .read_fixture_domains(
            &change.project_id,
            &FixtureSelection::Change(change.id.clone()),
        )
        .unwrap();
    let mut input = work.evidence.review_input(
        &change.project_id,
        &change.id,
        change.attempt_id.as_ref().unwrap(),
        "basis",
        change.requirements.clone(),
        change.frozen_definition.as_ref().unwrap().revision,
    );
    input.commit_message = request.commit_message.clone();
    repository
        .admit_evidence_review_session(&request, &sessions, &sessions, &reviewer, &input)
        .unwrap();
    let previous = sessions.clone();
    let original: TurnId = "review-original".to_owned().into();
    sessions
        .begin_turn(
            original.clone(),
            &reviewer,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "review".into(),
            "review".into(),
            4,
        )
        .unwrap();
    sessions
        .bind_turn_intent(
            &original,
            crate::session::IntentPromptSnapshot {
                intent: crate::session::AgentIntent::Review,
                configuration_revision: 1,
                prompt: crate::evidence::review::POLICY.into(),
                subagent_model_preference: None,
            },
        )
        .unwrap();
    sessions
        .finish_turn(
            &"review-original".to_owned().into(),
            AgentTurnStatus::Completed,
            None,
            None,
            5,
        )
        .unwrap();
    sessions
        .persist_project_delta(
            &directory.path().join("authority.sqlite3"),
            &change.project_id,
            &previous,
        )
        .unwrap();
    let mut missing = crate::error::ErrorScope::named("evidenceReviewResultMissing")
        .rejection("Original reviewer submitted no result");
    missing.context["ordinaryRejection"] = serde_json::json!(true);
    repository
        .fail_evidence_review_for_turn(
            &change.project_id,
            &change.id,
            &reviewer,
            &original,
            &sessions,
            &missing,
        )
        .unwrap();
    Fixture {
        directory,
        repository,
        change,
        sessions,
        registration,
        _scope: scope,
        worker,
        reviewer,
        round,
    }
}

fn proposed(previous: &SessionStore, session: &SessionId, id: &str) -> (SessionStore, TurnId) {
    let mut next = previous.clone();
    let turn = TurnId::from(id.to_owned());
    next.begin_turn(
        turn.clone(),
        session,
        "model".into(),
        None,
        None,
        Some("requestApproval".into()),
        id.into(),
        format!("event:{id}"),
        10,
    )
    .unwrap();
    (next, turn)
}

fn read_sessions(f: &Fixture) -> SessionStore {
    SessionStore::read_project_snapshot(
        &f.directory.path().join("authority.sqlite3"),
        &f.change.project_id,
    )
    .unwrap()
}

fn counts(f: &Fixture) -> (u32, u32) {
    let store = f
        .repository
        .round_store(&f.change.project_id, &f.change.id)
        .unwrap();
    let round = &store.rounds[&f.round.round_id];
    (round.worker_resume_count, round.reviewer_resume_count)
}

#[test]
fn first_automatic_turn_commits_session_delta_without_spending_resume() {
    let mut f = fixture();
    let (next, turn) = proposed(&f.sessions, &f.worker, "first");
    f.repository
        .admit_work_round_turn(&f.sessions, &next, &f.worker, &turn, None, None)
        .unwrap();
    assert_eq!(read_sessions(&f).turn(&turn), next.turn(&turn));
    assert_eq!(counts(&f), (0, 0));
}

#[test]
fn pending_definition_rejects_automatic_turn_at_commit_without_spending_resume() {
    let mut f = fixture();
    let (next, turn) = proposed(&f.sessions, &f.worker, "prepared-before-proposal");
    super::super::human_decisions::tests::propose(&mut f.repository, &f.change);
    let error = f
        .repository
        .admit_work_round_turn(
            &f.sessions,
            &next,
            &f.worker,
            &turn,
            Some(&f.round.round_id),
            None,
        )
        .unwrap_err();
    assert!(
        error
            .find_source::<crate::authority::HumanDecisionPending>()
            .is_some()
    );
    assert!(read_sessions(&f).turn(&turn).is_none());
    assert_eq!(counts(&f), (0, 0));
}

#[test]
fn worker_turn_rejects_a_definition_changed_after_material_preparation() {
    let mut f = fixture();
    let old = f.change.frozen_definition.as_ref().unwrap().revision;
    let pending = super::super::human_decisions::tests::propose(&mut f.repository, &f.change);
    let proposal = pending.definition_revision.unwrap().revision;
    let command: CommandId = "accept-new-worker-definition".to_owned().into();
    let confirmed = f
        .repository
        .update_change(
            &f.change.project_id,
            &f.change.id,
            std::slice::from_ref(&command),
            &[],
            |store| {
                store.approve_definition_revision(
                    &f.change.project_id,
                    &f.change.id,
                    proposal,
                    command.clone(),
                )
            },
        )
        .unwrap();
    let (next, turn) = proposed(&f.sessions, &f.worker, "prepared-before-confirmation");
    let error = f
        .repository
        .admit_work_round_turn(
            &f.sessions,
            &next,
            &f.worker,
            &turn,
            None,
            Some(crate::work_round::WorkerTurnBasis {
                definition_revision: old,
                handoff_id: None,
            }),
        )
        .unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("frozen Definition changed")
    );
    assert!(read_sessions(&f).turn(&turn).is_none());

    let revision = confirmed.frozen_definition.unwrap().revision;
    f.repository
        .admit_work_round_turn(
            &f.sessions,
            &next,
            &f.worker,
            &turn,
            None,
            Some(crate::work_round::WorkerTurnBasis {
                definition_revision: revision,
                handoff_id: None,
            }),
        )
        .unwrap();
    assert_eq!(read_sessions(&f).turn(&turn), next.turn(&turn));
}

#[test]
fn worker_and_reviewer_resumes_commit_once_and_reject_a_second_turn() {
    let mut f = fixture();
    for session in [f.worker.clone(), f.reviewer.clone()] {
        let (previous, _scope) = f.registration.read_restart().unwrap();
        let (next, turn) = proposed(&previous, &session, session.as_str());
        for before in [&previous, &next] {
            f.repository
                .admit_work_round_turn(
                    before,
                    &next,
                    &session,
                    &turn,
                    Some(&f.round.round_id),
                    None,
                )
                .unwrap();
        }
        f.repository
            .admit_work_round_turn(
                &previous,
                &next,
                &session,
                &turn,
                Some(&f.round.round_id),
                None,
            )
            .unwrap();
        assert_eq!(read_sessions(&f).turn(&turn), next.turn(&turn));
        let mut settled = next.clone();
        settled
            .finish_turn(&turn, AgentTurnStatus::Completed, None, None, 20)
            .unwrap();
        settled
            .persist_project_delta(
                &f.directory.path().join("authority.sqlite3"),
                &f.change.project_id,
                &next,
            )
            .unwrap();
        let (again, second) = proposed(&settled, &session, &format!("second:{}", session.as_str()));
        assert!(
            f.repository
                .admit_work_round_turn(
                    &settled,
                    &again,
                    &session,
                    &second,
                    Some(&f.round.round_id),
                    None
                )
                .is_err()
        );
        assert!(read_sessions(&f).turn(&second).is_none());
    }
    assert_eq!(counts(&f), (1, 1));
}

#[test]
fn work_round_write_failure_rolls_back_turn_and_resume_count_before_retry() {
    for reviewer in [false, true] {
        let mut f = fixture();
        let session = if reviewer { &f.reviewer } else { &f.worker }.clone();
        let (next, turn) = proposed(&f.sessions, &session, "resume");
        f.repository.configure_test_writer(
            "CREATE TEMP TRIGGER fail_round BEFORE UPDATE ON work_rounds BEGIN SELECT RAISE(ABORT,'injected round failure'); END;",
        ).unwrap();
        let error = f
            .repository
            .admit_work_round_turn(
                &f.sessions,
                &next,
                &session,
                &turn,
                Some(&f.round.round_id),
                None,
            )
            .unwrap_err();
        assert!(
            error
                .as_error()
                .to_string()
                .contains("injected round failure")
        );
        assert!(read_sessions(&f).turn(&turn).is_none());
        assert_eq!(counts(&f), (0, 0));
        if reviewer {
            assert!(
                f.repository
                    .read_fixture_domains(
                        &f.change.project_id,
                        &FixtureSelection::Change(f.change.id.clone())
                    )
                    .unwrap()
                    .evidence
                    .review_for_session(&session)
                    .unwrap()
                    .failure
                    .is_some()
            );
        }
        f.repository
            .configure_test_writer("DROP TRIGGER fail_round;")
            .unwrap();
        f.repository
            .admit_work_round_turn(
                &f.sessions,
                &next,
                &session,
                &turn,
                Some(&f.round.round_id),
                None,
            )
            .unwrap();
        assert_eq!(read_sessions(&f).turn(&turn), next.turn(&turn));
        assert_eq!(counts(&f), if reviewer { (0, 1) } else { (1, 0) });
        if reviewer {
            assert!(
                f.repository
                    .read_fixture_domains(
                        &f.change.project_id,
                        &FixtureSelection::Change(f.change.id.clone())
                    )
                    .unwrap()
                    .evidence
                    .review_for_session(&session)
                    .unwrap()
                    .failure
                    .is_none()
            );
        }
    }
}

#[test]
fn turn_write_failure_leaves_session_and_resume_count_unchanged() {
    let mut f = fixture();
    let (next, turn) = proposed(&f.sessions, &f.worker, "resume");
    f.repository.configure_test_writer(
        "CREATE TEMP TRIGGER fail_turn BEFORE INSERT ON turns BEGIN SELECT RAISE(ABORT,'injected turn failure'); END;",
    ).unwrap();
    let error = f
        .repository
        .admit_work_round_turn(
            &f.sessions,
            &next,
            &f.worker,
            &turn,
            Some(&f.round.round_id),
            None,
        )
        .unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("injected turn failure")
    );
    assert!(read_sessions(&f).turn(&turn).is_none());
    assert_eq!(counts(&f), (0, 0));
}

#[test]
fn admission_rejects_missing_different_and_nonactive_turns() {
    let mut f = fixture();
    let (mut next, turn) = proposed(&f.sessions, &f.worker, "resume");
    let absent = TurnId::from("absent".to_owned());
    assert!(
        f.repository
            .admit_work_round_turn(&f.sessions, &next, &f.worker, &absent, None, None)
            .is_err()
    );
    assert!(
        f.repository
            .admit_work_round_turn(&f.sessions, &next, &f.reviewer, &turn, None, None)
            .is_err()
    );
    next.finish_turn(&turn, AgentTurnStatus::Completed, None, None, 20)
        .unwrap();
    assert!(
        f.repository
            .admit_work_round_turn(&f.sessions, &next, &f.worker, &turn, None, None)
            .is_err()
    );
    assert!(read_sessions(&f).turn(&turn).is_none());
    assert_eq!(counts(&f), (0, 0));
}

#[test]
fn resume_rejects_wrong_round_owner_and_closed_round() {
    let mut f = fixture();
    let (next, turn) = proposed(&f.sessions, &f.worker, "resume");
    assert!(
        f.repository
            .admit_work_round_turn(
                &f.sessions,
                &next,
                &f.worker,
                &turn,
                Some("other-round"),
                None
            )
            .is_err()
    );
    f.repository
        .set_round_review_session(
            &f.change.project_id,
            &f.change.id,
            &f.round.round_id,
            &f.reviewer,
            3,
        )
        .unwrap();
    let other = SessionId::from("other".to_owned());
    f.repository
        .seed_domains_for_test(
            &f.change.project_id,
            &FixtureSelection::Change(f.change.id.clone()),
            |work| {
                work.rounds
                    .rounds
                    .get_mut(&f.round.round_id)
                    .unwrap()
                    .worker_session_id = other;
                Ok(())
            },
        )
        .unwrap();
    assert!(
        f.repository
            .admit_work_round_turn(
                &f.sessions,
                &next,
                &f.worker,
                &turn,
                Some(&f.round.round_id),
                None,
            )
            .is_err()
    );
    f.repository
        .close_work_round(
            &f.change.project_id,
            &f.change.id,
            &f.round.round_id,
            WorkRoundOutcome::Stopped,
            4,
        )
        .unwrap();
    assert!(
        f.repository
            .admit_work_round_turn(
                &f.sessions,
                &next,
                &f.worker,
                &turn,
                Some(&f.round.round_id),
                None,
            )
            .is_err()
    );
    assert!(read_sessions(&f).turn(&turn).is_none());
    assert_eq!(counts(&f), (0, 0));
}
