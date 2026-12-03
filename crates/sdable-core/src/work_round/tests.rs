#![cfg(test)]
use super::*;
use crate::authority::AttemptId;

fn report() -> WorkReport {
    WorkReport {
        author_summary: "delivered".into(),
        verification: "cargo check".into(),
        unresolved_gaps: "none".into(),
    }
}

#[test]
fn work_report_rejects_missing_required_structures() {
    let mut value = report();
    value.verification = "  ".into();
    assert!(value.validate().is_err());
    value = report();
    value.unresolved_gaps = String::new();
    assert!(value.validate().is_err());
    assert!(report().validate().is_ok());
}

#[test]
fn round_identity_is_stable_and_one_attempt_owns_one_open_round() {
    let change = ChangeId::from("change".to_string());
    let attempt = AttemptId::from("attempt".to_string());
    let first = WorkRound::new(
        change.clone(),
        attempt.clone(),
        0,
        SessionId::from("worker:0".to_string()),
        1,
    );
    assert_eq!(first.round_id, round_identity(&attempt, 0));
    let mut rounds = RoundStore::default();
    rounds.put_round(first.clone()).unwrap();
    assert_eq!(
        rounds.put_round(first).unwrap_err(),
        "Attempt already owns an open WorkRound"
    );
    let mut second = WorkRound::new(
        change,
        attempt,
        1,
        SessionId::from("worker:1".to_string()),
        2,
    );
    second.close(WorkRoundOutcome::Rejected, 3);
    rounds.put_round(second).unwrap();
}

#[test]
fn recovered_ready_submission_keeps_its_review_identity() {
    use crate::action::{ActionExecution, ActionExecutionId, ErrorCode};

    let mut actions = ActionStore::default();
    let execution_id: ActionExecutionId = "execution:recovered".to_string().into();
    let execution: ActionExecution = serde_json::from_value(serde_json::json!({
        "id":"execution:recovered","projectId":"project","changeId":"change:recovered",
        "attemptId":"attempt","domain":"change","actor":{"kind":"hostRecovery"},
        "kind":"implementChange","title":"Implement","presentation":"inline",
        "status":"completed","startedAtMs":1,"updatedAtMs":2,"deadlineAtMs":100,
        "resultSourceTurnId":null,
        "steps":[{"key":"implement","status":"completed"}],"revision":0,
        "materialBasis":"candidate:exact","projectionRevision":0,
        "resultSummary":{"changeId":"change:recovered","stage":"Ready",
            "candidateBasis":"candidate:exact","reviewRevision":7}
    }))
    .unwrap();
    actions.executions.insert(execution_id.clone(), execution);
    let request_id = "ready:recovered".to_string();
    actions.submissions.insert(
        request_id.clone(),
        WorkRoundSubmission {
            request_id: request_id.clone(),
            round_id: None,
            execution_id,
            requester_session_id: None,
            requester_turn_id: None,
            commit_message: None,
            work_report: None,
            request_key: "ready".into(),
            status: SubmissionStatus::Working,
            created_at_ms: 1,
            updated_at_ms: 1,
            result: None,
            error: None,
        },
    );

    actions.interrupt_active(30, ErrorCode::AGENT_TURN_FAILED);

    let result = actions.submissions[&request_id].result.as_ref().unwrap();
    assert_eq!(result["status"], "ready");
    assert_eq!(result["reviewRevision"], 7);
    assert_eq!(result["revision"], 0);
}

#[test]
fn commit_message_normalization_is_lf_and_single_trailing_newline() {
    assert_eq!(
        normalize_commit_message("feat: 完成\r\n\r\n正文\r\n\r\n").unwrap(),
        "feat: 完成\n\n正文\n"
    );
    assert!(normalize_commit_message("not conventional").is_err());
    assert!(normalize_commit_message("feat: ok\n\nSdable-Accept: x").is_err());
}

fn list_round(
    attempt: &AttemptId,
    ordinal: u32,
    worker: &str,
    outcome: Option<WorkRoundOutcome>,
) -> WorkRound {
    let mut round = WorkRound::new(
        ChangeId::from("change".to_string()),
        attempt.clone(),
        ordinal,
        SessionId::from(worker.to_string()),
        1,
    );
    if let Some(outcome) = outcome {
        round.close(outcome, 2);
    }
    round
}

#[test]
fn list_summary_has_no_round_until_the_change_ran() {
    let change = ChangeId::from("change".to_string());
    assert!(WorkRoundListSummary::project(&change, None, &[], None, |_| false).is_none());
}

#[test]
fn list_summary_projects_current_role_expectation_and_pause() {
    let change = ChangeId::from("change".to_string());
    let attempt = AttemptId::from("attempt".to_string());
    let mut round = list_round(&attempt, 0, "worker:0", None);
    let control = WorkflowControl::paused(change.clone(), "humanPaused", 3);
    let summary = WorkRoundListSummary::project(
        &change,
        Some(&attempt),
        &[round.clone()],
        Some(&control),
        |_| false,
    )
    .unwrap();
    assert!(!summary.playing);
    assert!(!summary.working);
    assert!(!summary.awaiting_human);
    assert_eq!(summary.pause_reason.as_deref(), Some("humanPaused"));
    let current = summary.round.as_ref().unwrap();
    assert_eq!(current.round_id, round.round_id);
    assert_eq!(current.role, WorkRoundRole::Worker);
    assert_eq!(
        current.expected_outcome,
        WorkRoundExpectedOutcome::ReadyOrBlockerCommand
    );
    assert_eq!(
        summary.latest_session_id.as_ref().map(SessionId::as_str),
        Some("worker:0")
    );
    assert_eq!(
        summary
            .bound_session_ids
            .iter()
            .map(SessionId::as_str)
            .collect::<Vec<_>>(),
        vec!["worker:0"]
    );

    round.submission_id = Some("submission".to_string());
    let summary =
        WorkRoundListSummary::project(&change, Some(&attempt), &[round.clone()], None, |_| false)
            .unwrap();
    assert!(!summary.working);
    assert!(!summary.awaiting_human);
    assert_eq!(
        summary.round.as_ref().unwrap().expected_outcome,
        WorkRoundExpectedOutcome::IndependentReview
    );

    round.review_session_id = Some(SessionId::from("reviewer:0".to_string()));
    let summary =
        WorkRoundListSummary::project(&change, Some(&attempt), &[round], None, |session| {
            session.as_str() == "reviewer:0"
        })
        .unwrap();
    assert!(summary.working);
    assert_eq!(
        summary.round.as_ref().unwrap().expected_outcome,
        WorkRoundExpectedOutcome::FormalReview
    );
    assert_eq!(
        summary.round.as_ref().unwrap().role,
        WorkRoundRole::Reviewer
    );
    assert_eq!(
        summary.latest_session_id.as_ref().map(SessionId::as_str),
        Some("reviewer:0")
    );
    assert_eq!(
        summary
            .bound_session_ids
            .iter()
            .map(SessionId::as_str)
            .collect::<Vec<_>>(),
        vec!["reviewer:0", "worker:0"]
    );
}

#[test]
fn list_summary_marks_a_human_blocker_as_awaiting_human_not_working() {
    let change = ChangeId::from("change".to_string());
    let attempt = AttemptId::from("attempt".to_string());
    let round = list_round(&attempt, 0, "worker:0", None);

    let blocked = WorkflowControl::paused(change.clone(), "humanBlocker", 3);
    let summary = WorkRoundListSummary::project(
        &change,
        Some(&attempt),
        &[round.clone()],
        Some(&blocked),
        |_| false,
    )
    .unwrap();
    assert!(!summary.working);
    assert!(
        !summary.awaiting_human,
        "a pause alone is not an unresolved blocker"
    );
    let pending = summary.with_pending_blockers(Some(PendingWorkRoundBlockers {
        count: 1,
        first_id: "blocker".into(),
        first_title: "Choose an input".into(),
        worker_session_id: round.worker_session_id.clone(),
    }));
    assert!(pending.awaiting_human);

    let paused = WorkflowControl::paused(change.clone(), "noProgress", 3);
    let summary = WorkRoundListSummary::project(
        &change,
        Some(&attempt),
        &[round.clone()],
        Some(&paused),
        |_| false,
    )
    .unwrap();
    assert!(!summary.working);
    assert!(!summary.awaiting_human);

    let settled = list_round(&attempt, 0, "worker:0", Some(WorkRoundOutcome::Blocked));
    let summary =
        WorkRoundListSummary::project(&change, Some(&attempt), &[settled], Some(&blocked), |_| {
            false
        })
        .unwrap();
    assert!(!summary.working);
    assert!(!summary.awaiting_human);
}

#[test]
fn list_summary_distinguishes_executor_wait_from_a_pause() {
    let change = ChangeId::from("change".to_string());
    let attempt = AttemptId::from("attempt".to_string());
    let round = list_round(&attempt, 0, "worker:0", Some(WorkRoundOutcome::Rejected));

    for (wait, reason) in [
        (WorkRoundExecutorWait::Waiting, "executorWaiting"),
        (WorkRoundExecutorWait::NeedsAction, "executorNeedsAction"),
    ] {
        let control = WorkflowControl::waiting(change.clone(), reason, 3);
        let summary = WorkRoundListSummary::project(
            &change,
            Some(&attempt),
            &[round.clone()],
            Some(&control),
            |_| false,
        )
        .unwrap();
        assert!(summary.playing);
        assert_eq!(summary.executor_wait, Some(wait));
        assert_eq!(
            summary.pause_reason, None,
            "a waiting step is not a pause and must not expose a pause reason"
        );
    }

    let paused = WorkflowControl::paused(change.clone(), "humanPaused", 3);
    let summary =
        WorkRoundListSummary::project(&change, Some(&attempt), &[round], Some(&paused), |_| false)
            .unwrap();
    assert!(!summary.playing);
    assert_eq!(summary.executor_wait, None);
    assert_eq!(summary.pause_reason.as_deref(), Some("humanPaused"));
}

#[test]
fn list_summary_flattens_bound_sessions_and_keeps_settled_result() {
    let change = ChangeId::from("change".to_string());
    let attempt = AttemptId::from("attempt".to_string());
    let first = list_round(&attempt, 0, "worker:0", Some(WorkRoundOutcome::Incomplete));
    let second = list_round(&attempt, 1, "worker:1", None);
    let summary = WorkRoundListSummary::project(
        &change,
        Some(&attempt),
        &[second.clone(), first.clone()],
        None,
        |session| session.as_str() == "worker:1",
    )
    .unwrap();
    assert_eq!(summary.round.as_ref().unwrap().round_id, second.round_id);
    assert!(summary.working);
    assert_eq!(
        summary.latest_session_id.as_ref().map(SessionId::as_str),
        Some("worker:1")
    );
    assert_eq!(
        summary
            .bound_session_ids
            .iter()
            .map(SessionId::as_str)
            .collect::<Vec<_>>(),
        vec!["worker:0", "worker:1"]
    );

    let summary =
        WorkRoundListSummary::project(&change, Some(&attempt), &[first], None, |_| false).unwrap();
    let settled = summary.round.as_ref().unwrap();
    assert_eq!(settled.role, WorkRoundRole::Closed);
    assert_eq!(settled.outcome, Some(WorkRoundOutcome::Incomplete));
    assert!(!summary.working);
    assert!(!summary.awaiting_human);
    assert_eq!(
        summary
            .bound_session_ids
            .iter()
            .map(SessionId::as_str)
            .collect::<Vec<_>>(),
        vec!["worker:0"]
    );
}

#[test]
fn list_summary_ignores_an_open_round_from_an_older_attempt() {
    let change = ChangeId::from("change".to_string());
    let old_attempt = AttemptId::from("attempt:old".to_string());
    let current_attempt = AttemptId::from("attempt:current".to_string());
    let old = list_round(&old_attempt, 0, "worker:old", None);
    let older_closed = list_round(
        &current_attempt,
        0,
        "worker:older",
        Some(WorkRoundOutcome::Rejected),
    );
    let summary = WorkRoundListSummary::project(
        &change,
        Some(&current_attempt),
        &[old, older_closed],
        None,
        |_| false,
    )
    .unwrap();
    assert_eq!(
        summary.round.as_ref().unwrap().outcome,
        Some(WorkRoundOutcome::Rejected)
    );
    assert!(!summary.working);
    assert!(!summary.awaiting_human);
    assert_eq!(
        summary.latest_session_id.as_ref().map(SessionId::as_str),
        Some("worker:older")
    );
    assert_eq!(
        summary
            .bound_session_ids
            .iter()
            .map(SessionId::as_str)
            .collect::<Vec<_>>(),
        vec!["worker:old", "worker:older"]
    );
}

fn implementation(store: &mut ActionStore, id: &str) -> crate::action::ActionExecution {
    let execution: crate::action::ActionExecution = serde_json::from_value(serde_json::json!({
        "id":id, "projectId":"project", "changeId":"change", "attemptId":"attempt",
        "domain":"change", "actor":{"kind":"human"}, "kind":"implementChange", "title":"Implement",
        "presentation":"inline", "status":"active", "startedAtMs":1, "updatedAtMs":1,
        "deadlineAtMs":100, "revision":0, "resultSourceTurnId":null,
        "steps":[{"key":"implement","status":"active"}]
    }))
    .unwrap();
    store.put(execution.clone()).unwrap();
    execution
}

#[test]
fn a_settled_interval_accepts_an_independent_ready_receipt_for_the_same_worker_and_key() {
    let mut store = ActionStore::default();
    let first = implementation(&mut store, "implementation:first");
    let worker = SessionId::from("worker:same".to_string());
    let turn = "turn:first".to_string().into();
    let report = WorkReport {
        author_summary: "交付本次区间".into(),
        verification: "执行边界测试".into(),
        unresolved_gaps: "仅 Core 状态".into(),
    };
    let mut rounds = RoundStore::default();
    let change = first.change_id.clone().unwrap();
    let attempt = first.attempt_id.clone().unwrap();

    let first_round = WorkRound::new(change.clone(), attempt.clone(), 0, worker.clone(), 1);
    rounds.put_round(first_round.clone()).unwrap();
    let (original, created) = store
        .submit_work_round_submission(
            &mut rounds,
            &first.id,
            "same-key",
            &worker,
            &turn,
            "fix: 同一区间",
            &report,
            2,
        )
        .unwrap();
    assert!(created);
    assert_eq!(
        original.round_id.as_deref(),
        Some(first_round.round_id.as_str())
    );
    rounds
        .rounds
        .get_mut(&first_round.round_id)
        .unwrap()
        .close(WorkRoundOutcome::Rejected, 3);
    store
        .update(&first.id, 0, 4, |goal| {
            goal.status = crate::action::ActionStatus::Completed;
            if let Some(step) = goal.steps.first_mut() {
                step.status = crate::action::ActionStepStatus::Completed;
            }
        })
        .unwrap();
    let second = implementation(&mut store, "implementation:second");

    let second_round = WorkRound::new(change.clone(), attempt.clone(), 1, worker.clone(), 4);
    rounds.put_round(second_round.clone()).unwrap();
    let (independent, created) = store
        .submit_work_round_submission(
            &mut rounds,
            &second.id,
            "same-key",
            &worker,
            &turn,
            "fix: 同一区间",
            &report,
            5,
        )
        .unwrap();
    assert!(created);
    assert_ne!(independent.request_id, original.request_id);
    assert_eq!(
        independent.round_id.as_deref(),
        Some(second_round.round_id.as_str())
    );
    assert_eq!(
        rounds
            .rounds
            .get(&second_round.round_id)
            .unwrap()
            .submission_id
            .as_deref(),
        Some(independent.request_id.as_str())
    );
    assert_eq!(
        store
            .submission_by_id(&original.request_id)
            .unwrap()
            .round_id
            .as_deref(),
        Some(first_round.round_id.as_str())
    );
    assert_eq!(
        store
            .submit_work_round_submission(
                &mut rounds,
                &second.id,
                "same-key",
                &worker,
                &turn,
                "fix: 同一区间",
                &report,
                6,
            )
            .unwrap(),
        (independent.clone(), false)
    );
    store
        .finish_submission(
            &first.id,
            "same-key",
            Ok(serde_json::json!({"status":"continue","reason":"reviewRejected"})),
            7,
        )
        .unwrap();
    assert_eq!(
        store.submission_by_id(&original.request_id).unwrap().status,
        SubmissionStatus::Completed
    );
    assert_eq!(
        store
            .submission_by_id(&independent.request_id)
            .unwrap()
            .status,
        SubmissionStatus::Working
    );
    assert_eq!(
        rounds
            .rounds
            .get(&second_round.round_id)
            .unwrap()
            .submission_id
            .as_deref(),
        Some(independent.request_id.as_str())
    );
    let before = serde_json::to_value(&rounds).unwrap();
    assert!(
        store
            .submit_work_round_submission(
                &mut rounds,
                &second.id,
                "other-key",
                &worker,
                &turn,
                "fix: 同一区间",
                &report,
                8,
            )
            .is_err()
    );
    assert_eq!(serde_json::to_value(&rounds).unwrap(), before);
}

#[test]
fn submission_cannot_create_a_round_after_the_coordinator_closed_it() {
    let mut store = ActionStore::default();
    let execution: crate::action::ActionExecution = serde_json::from_value(serde_json::json!({
        "id":"implementation", "projectId":"project", "changeId":"change", "attemptId":"attempt",
        "domain":"change", "actor":{"kind":"human"}, "kind":"implementChange", "title":"Implement",
        "presentation":"inline", "status":"active", "startedAtMs":1, "updatedAtMs":1,
        "deadlineAtMs":100, "revision":0, "resultSourceTurnId":null,
        "steps":[{"key":"implement","status":"active"}]
    }))
    .unwrap();
    let id = execution.id.clone();
    store.put(execution).unwrap();
    let goal = store.execution(&id).unwrap().clone();
    let worker = "worker:request".to_string().into();
    let turn = "turn:request".to_string().into();
    let report = WorkReport {
        author_summary: "验证轮次归属".into(),
        verification: "执行原提交边界".into(),
        unresolved_gaps: "仅 Core 状态，不是 Agent 执行".into(),
    };
    let mut rounds = RoundStore::default();
    let submit = |store: &mut ActionStore, rounds: &mut RoundStore, key: &str| {
        store.submit_work_round_submission(
            rounds,
            &id,
            key,
            &worker,
            &turn,
            "fix: 保留轮次",
            &report,
            3,
        )
    };
    assert!(submit(&mut store, &mut rounds, "absent").is_err());
    assert!(rounds.rounds.is_empty());
    assert!(
        store
            .submissions_for_change(goal.change_id.as_ref().unwrap())
            .is_empty()
    );
    let round = WorkRound::new(
        goal.change_id.unwrap(),
        goal.attempt_id.unwrap(),
        0,
        worker.clone(),
        1,
    );
    rounds.put_round(round.clone()).unwrap();
    let original = submit(&mut store, &mut rounds, "original").unwrap().0;
    rounds
        .rounds
        .get_mut(&round.round_id)
        .unwrap()
        .close(WorkRoundOutcome::Failed, 4);
    let before = serde_json::to_value(&rounds).unwrap();
    assert!(submit(&mut store, &mut rounds, "new-key").is_err());
    assert_eq!(serde_json::to_value(&rounds).unwrap(), before);
    assert_eq!(
        submit(&mut store, &mut rounds, "original").unwrap(),
        (original, false)
    );
}
