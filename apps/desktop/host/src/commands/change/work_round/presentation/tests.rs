#![cfg(test)]
use super::*;
use sdable_core::{
    authority::{AttemptId, CommandId, CreateChangeInput},
    authority_storage::AuthorityRepository,
    work_round::{RoundHandoff, handoff_identity},
};

#[test]
fn history_stop_reason_is_not_outcome_or_later_change_control() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    let project = ProjectId::from("history-reasons".to_owned());
    let mut repository = AuthorityRepository::create_project(&path, &project).unwrap();
    let change = repository
        .create_change(
            &project,
            CommandId::from("create".to_owned()),
            CreateChangeInput {
                title: "Historical reasons".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let attempt = AttemptId::from("attempt:history-reasons".to_owned());
    let outcomes = [
        WorkRoundOutcome::Ready,
        WorkRoundOutcome::Failed,
        WorkRoundOutcome::Stopped,
    ];
    let mut rounds = Vec::new();
    for (ordinal, outcome) in outcomes.into_iter().enumerate() {
        let at = ordinal as u64 * 10 + 1;
        let round = repository
            .ensure_work_round(
                &project,
                &change.id,
                &attempt,
                &SessionId::from(format!("worker:{ordinal}")),
                at,
            )
            .unwrap();
        if outcome == WorkRoundOutcome::Failed {
            repository
                .reject_round_with_handoff(
                    &project,
                    &change.id,
                    &round.round_id,
                    outcome,
                    RoundHandoff {
                        handoff_id: handoff_identity(&round.round_id),
                        round_id: round.round_id.clone(),
                        change_id: change.id.clone(),
                        attempt_id: attempt.clone(),
                        reason: "readyCommandFailed".into(),
                        failed_items: vec![],
                        review: None,
                        previous_work_report: None,
                        material_basis: None,
                        delivered: false,
                        created_at_ms: at + 1,
                        delivered_at_ms: None,
                    },
                    None,
                    at + 1,
                )
                .unwrap();
        } else {
            repository
                .close_work_round(&project, &change.id, &round.round_id, outcome, at + 1)
                .unwrap();
        }
        rounds.push(round);
    }

    let history = projection_in(&repository, &project, &change.id, None).unwrap();
    for (index, outcome) in outcomes.into_iter().enumerate() {
        let item = &history["history"][index];
        assert_eq!(item["roundId"], rounds[index].round_id);
        assert_eq!(item["outcome"], outcome.as_str());
        assert_eq!(
            item["stopReason"],
            serde_json::Value::Null,
            "a round outcome is not a persisted stop reason"
        );
    }
    assert_eq!(
        history["history"][0]["handoffReason"],
        serde_json::Value::Null
    );
    assert_eq!(history["history"][1]["handoffReason"], "readyCommandFailed");
    assert_eq!(
        history["history"][2]["handoffReason"],
        serde_json::Value::Null
    );

    for control in [
        WorkflowControl::paused(change.id.clone(), "humanStopped", 40),
        WorkflowControl::paused(change.id.clone(), "hostRestart", 41),
        WorkflowControl::playing(change.id.clone(), 42),
    ] {
        repository
            .save_workflow_control(&project, &control)
            .unwrap();
        let current = repository
            .read_workflow_control(&project, &change.id)
            .unwrap()
            .unwrap();
        assert_eq!(current.playing, control.playing);
        assert_eq!(current.reason, control.reason);
        assert_eq!(
            projection_in(&repository, &project, &change.id, None).unwrap(),
            history,
            "later Change controls cannot rewrite round history"
        );
    }

    drop(repository);
    let repository = AuthorityRepository::open_project(&path, &project).unwrap();
    assert_eq!(
        projection_in(&repository, &project, &change.id, None).unwrap(),
        history
    );
    let selected = projection_in(
        &repository,
        &project,
        &change.id,
        Some(std::slice::from_ref(&rounds[1].round_id)),
    )
    .unwrap();
    assert_eq!(
        selected["history"],
        serde_json::json!([history["history"][1]])
    );
}

#[test]
fn history_review_conclusion_follows_the_codebase_verdict() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    let project = ProjectId::from("review-conclusion".to_owned());
    let mut repository = AuthorityRepository::create_project(&path, &project).unwrap();
    let change = repository
        .create_change(
            &project,
            CommandId::from("create".to_owned()),
            CreateChangeInput {
                title: "Review conclusion".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let attempt = AttemptId::from("attempt:review-conclusion".to_owned());
    let reviewer = SessionId::from("reviewer:review-conclusion".to_owned());
    let round = repository
        .ensure_work_round(
            &project,
            &change.id,
            &attempt,
            &SessionId::from("worker:review-conclusion".to_owned()),
            1,
        )
        .unwrap();
    repository
        .set_round_review_session(&project, &change.id, &round.round_id, &reviewer, 2)
        .unwrap();
    let record = serde_json::json!({
        "result": {
            "codebase": {"summary": "code ok", "approved": true, "reason": "code ok"},
            "verdicts": [{
                "summary": "gap",
                "requirementKey": "r1",
                "approved": false,
                "reason": "missing scenario",
                "evidenceFeedback": [],
            }],
        },
    })
    .to_string();
    repository
        .configure_test_writer(&format!(
            "INSERT INTO work_reviews(id,change_id,session_id,record_json) \
             VALUES('{}','{}','{}','{}')",
            reviewer.as_str(),
            change.id.as_str(),
            reviewer.as_str(),
            record.replace('\'', "''"),
        ))
        .unwrap();

    let history = projection_in(&repository, &project, &change.id, None).unwrap();
    assert_eq!(
        history["history"][0]["reviewApproved"], true,
        "requirement gaps do not turn an approved codebase verdict into a rejected review"
    );
}
