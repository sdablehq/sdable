#![cfg(test)]
use super::*;
use crate::work_round::{HumanBlockerInput, WorkRoundBlockerDecision};
use rusqlite::params;
use serde_json::json;

#[test]
fn round_dispatch_repeats_saved_decisions_for_both_roles_after_an_interruption() {
    let mut f = fixture();
    let project = &f.change.project_id;
    let change = &f.change.id;
    let attempt = &f.round.attempt_id;
    let context = |repo: &AuthorityRepository, session: &SessionId, reviewer: bool| {
        repo.round_dispatch_context(project, change, attempt, session, reviewer)
            .unwrap()
    };
    let first = context(&f.repository, &f.worker, false).unwrap();
    assert!(first["blockerDecisions"].as_array().unwrap().is_empty());
    assert!(first.get("previousReview").is_none());
    assert!(first.get("definitionChange").is_none());
    assert_eq!(context(&f.repository, &f.reviewer, true), Some(first));
    assert!(context(&f.repository, &f.worker, true).is_none());
    assert!(context(&f.repository, &f.reviewer, false).is_none());
    let reports: Vec<_> = ["format", "optional", "pending"]
        .iter()
        .map(|title| HumanBlockerInput {
            title: title.to_string(),
            explanation: "Choose how to proceed".into(),
            human_action: "Decide".into(),
        })
        .collect();
    let scope = (&f.round).into();
    let items = f
        .repository
        .report_round_blockers(
            project,
            &scope,
            &f.worker,
            &"origin".to_owned().into(),
            "report",
            &reports,
        )
        .unwrap();
    for (index, decision) in [
        WorkRoundBlockerDecision::Handled {
            resolution: "CSV".into(),
        },
        WorkRoundBlockerDecision::Ignored,
    ]
    .into_iter()
    .enumerate()
    {
        f.repository
            .decide_round_blocker(
                project,
                &scope,
                &items[index].id,
                0,
                &format!("decision-{index}"),
                decision,
            )
            .unwrap();
    }
    let decided = context(&f.repository, &f.worker, false).unwrap()["blockerDecisions"].clone();
    assert_eq!(decided.as_array().unwrap().len(), 2);
    assert_eq!(decided[0]["decision"]["resolution"], "CSV");
    assert_eq!(decided[1]["decision"]["kind"], "ignored");
    assert_eq!(decided[1]["roundId"], f.round.round_id);
    f.repository
        .close_work_round(
            project,
            change,
            &f.round.round_id,
            WorkRoundOutcome::Stopped,
            11,
        )
        .unwrap();
    let current = f
        .repository
        .ensure_work_round(project, change, attempt, &"worker-2".to_owned().into(), 12)
        .unwrap();
    let new_reviewer = "reviewer-2".to_owned().into();
    f.repository
        .set_round_review_session(project, change, &current.round_id, &new_reviewer, 13)
        .unwrap();
    for (session, reviewer) in [(&current.worker_session_id, false), (&new_reviewer, true)] {
        let value = context(&f.repository, session, reviewer).unwrap();
        assert_eq!(value["blockerDecisions"], decided);
        assert_eq!(value["reason"], "stopped");
        assert!(context(&f.repository, &f.worker, reviewer).is_none());
    }
}

#[test]
fn round_dispatch_uses_original_report_and_formal_result_across_a_reportless_round() {
    let mut f = fixture();
    let project = &f.change.project_id;
    let change = &f.change.id;
    let attempt = &f.round.attempt_id;
    let rejected = json!({"requirementKey":"req","approved":false,"summary":"Check missing","reason":"Fixture does not exercise it","evidenceFeedback":[]});
    let result = json!({"codebase":{"approved":true,"summary":"Correct","reason":"Implementation checked"},"verdicts":[rejected]});
    let extra = json!({"reason":"branch advanced"});
    let handoff = RoundHandoff {
        handoff_id: crate::work_round::handoff_identity(&f.round.round_id),
        round_id: f.round.round_id.clone(),
        change_id: change.clone(),
        attempt_id: attempt.clone(),
        reason: "reviewRejected".into(),
        failed_items: vec![rejected.clone(), extra.clone()],
        review: Some(json!({"verdicts":[rejected]})),
        previous_work_report: None,
        material_basis: Some("basis".into()),
        delivered: false,
        created_at_ms: 10,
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
            10,
        )
        .unwrap();
    let previous = f.sessions.clone();
    let assigned = f
        .sessions
        .open_change_session(
            project,
            change.clone(),
            vec![],
            Stage::Running,
            Some(attempt.clone()),
            "codex".into(),
            "new-worker".into(),
        )
        .unwrap();
    f.sessions
        .bind_intent(&assigned.id, AgentTrigger::Run)
        .unwrap();
    f.sessions
        .persist_project_delta(
            &f.directory.path().join("authority.sqlite3"),
            project,
            &previous,
        )
        .unwrap();
    let second = f
        .repository
        .ensure_work_round(project, change, attempt, &assigned.id, 12)
        .unwrap();
    let path = f.directory.path().join("authority.sqlite3");
    let db = rusqlite::Connection::open(path).unwrap();
    let request: String = db
        .query_row(
            "SELECT json_extract(record_json,'$.readyRequestId') FROM work_reviews WHERE id=?1",
            [f.reviewer.as_str()],
            |r| r.get(0),
        )
        .unwrap();
    f.repository
        .seed_domains_for_test(project, &FixtureSelection::Change(change.clone()), |work| {
            work.rounds
                .rounds
                .get_mut(&f.round.round_id)
                .unwrap()
                .submission_id = Some(request.clone());
            Ok(())
        })
        .unwrap();
    let report = json!({"authorSummary":"Implemented","verification":"Fixture passed","unresolvedGaps":"Device proof missing"});
    let mut saved: crate::work_round::WorkRoundSubmission = serde_json::from_str(
        &db.query_row(
            "SELECT record_json FROM work_round_submissions WHERE id=?1",
            [&request],
            |r| r.get::<_, String>(0),
        )
        .unwrap(),
    )
    .unwrap();
    saved.work_report = Some(serde_json::from_value(report.clone()).unwrap());
    db.execute(
        "UPDATE work_round_submissions SET record_json=?1 WHERE id=?2",
        params![serde_json::to_string(&saved).unwrap(), request],
    )
    .unwrap();
    let binding = |id: &str, evidence: &str, rationale: &str| json!({"id":id,"evidenceId":evidence,"requirementKey":"req","applicabilityRationale":rationale,"limitations":[],"source":"agentReport","materialBasis":"basis"});
    let material = |ids: &[&str]| {
        ids.iter().map(|id|json!({"id":id,"projectId":project,"changeId":change,"attemptId":attempt,"observerSession":null,"source":"agentReport","kind":"text","contentHash":"hash","summary":"Summary","content":"Observation"})).collect::<Vec<_>>()
    };
    let old_bindings = json!([
        binding("gone", "old", "first"),
        binding("stable", "same", "first"),
        binding("changed", "same", "first")
    ]);
    let mut original: crate::evidence::review::EvidenceReview = serde_json::from_str(
        &db.query_row(
            "SELECT record_json FROM work_reviews WHERE id=?1",
            [f.reviewer.as_str()],
            |r| r.get::<_, String>(0),
        )
        .unwrap(),
    )
    .unwrap();
    original.result = Some(serde_json::from_value(result.clone()).unwrap());
    original.input.evidence = serde_json::from_value(json!(material(&["old", "same"]))).unwrap();
    original.input.bindings = serde_json::from_value(old_bindings).unwrap();
    db.execute(
        "UPDATE work_reviews SET record_json=?1 WHERE id=?2",
        params![
            serde_json::to_string(&original).unwrap(),
            f.reviewer.as_str()
        ],
    )
    .unwrap();
    let worker = f
        .repository
        .round_dispatch_context(project, change, attempt, &second.worker_session_id, false)
        .unwrap()
        .unwrap();
    assert_eq!(worker["additionalItems"], json!([extra]));
    assert_eq!(worker["previousReview"]["result"], result);
    assert!(worker["previousReview"].get("comparison").is_none());
    let (next, turn) = proposed(&f.sessions, &assigned.id, "assignment");
    let basis = crate::work_round::WorkerTurnBasis {
        definition_revision: f.change.frozen_definition.as_ref().unwrap().revision,
        handoff_id: worker["handoffId"].as_str(),
    };
    f.repository.configure_test_writer("CREATE TEMP TRIGGER fail_assignment BEFORE INSERT ON turns BEGIN SELECT RAISE(ABORT,'refuse Turn'); END").unwrap();
    assert!(
        f.repository
            .admit_work_round_turn(&f.sessions, &next, &assigned.id, &turn, None, Some(basis))
            .is_err()
    );
    assert!(
        f.repository
            .pending_worker_handoff(project, &second)
            .unwrap()
            .is_some()
    );
    f.repository
        .configure_test_writer("DROP TRIGGER fail_assignment")
        .unwrap();
    let source = f
        .repository
        .admit_work_round_turn(&f.sessions, &next, &assigned.id, &turn, None, Some(basis))
        .unwrap();
    assert_eq!(source.as_deref(), Some(f.round.round_id.as_str()));
    assert_eq!(
        f.repository
            .admit_work_round_turn(&f.sessions, &next, &assigned.id, &turn, None, Some(basis))
            .unwrap(),
        None
    );
    let reopened =
        AuthorityRepository::open_project(&f.directory.path().join("authority.sqlite3"), project)
            .unwrap();
    assert!(
        reopened
            .pending_worker_handoff(project, &second)
            .unwrap()
            .is_none()
    );
    f.repository
        .close_work_round(
            project,
            change,
            &second.round_id,
            WorkRoundOutcome::Stopped,
            14,
        )
        .unwrap();
    let third = f
        .repository
        .ensure_work_round(project, change, attempt, &"worker-3".to_owned().into(), 15)
        .unwrap();
    let reviewer: SessionId = "reviewer-3".to_owned().into();
    f.repository
        .set_round_review_session(project, change, &third.round_id, &reviewer, 16)
        .unwrap();
    let new_bindings = json!([
        binding("new", "added", "added"),
        binding("stable", "same", "first"),
        binding("changed", "same", "revised")
    ]);
    db.execute("INSERT INTO work_reviews(id,change_id,action_id,record_json) SELECT ?1,change_id,action_id,
       json_set(record_json,'$.sessionId',?1,'$.readyRequestId','request-3','$.result',NULL,'$.input.evidence',json(?2),'$.input.bindings',json(?3)) FROM work_reviews WHERE id=?4",
       params![reviewer.as_str(),json!(material(&["same","added"])).to_string(),new_bindings.to_string(),f.reviewer.as_str()]).unwrap();
    db.execute(
        "INSERT INTO work_review_git VALUES(?1,'new-head','new-target')",
        [reviewer.as_str()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO work_review_git VALUES(?1,'old-head',NULL)",
        [f.reviewer.as_str()],
    )
    .unwrap();
    let current = f
        .repository
        .round_dispatch_context(project, change, attempt, &reviewer, true)
        .unwrap()
        .unwrap();
    assert_eq!(current["previousWork"]["workReport"], report);
    assert_eq!(current["previousWork"]["roundId"], f.round.round_id);
    assert_eq!(
        current["previousReview"]["reviewSessionId"],
        f.reviewer.as_str()
    );
    assert_eq!(current["previousReview"]["result"], result);
    assert_eq!(current["reason"], "stopped");
    assert_eq!(
        current["previousReview"]["comparison"],
        json!({
            "addedEvidenceIds":["added"],"removedEvidenceIds":["old"],"addedBindingIds":["new"],"removedBindingIds":["gone"],"changedBindingIds":["changed"],
            "previousHead":"old-head","currentHead":"new-head","currentTargetHead":"new-target"
        })
    );
    assert!(current.get("additionalItems").is_none());
}

#[test]
fn worker_result_handoff_follows_the_source_round_through_ready_and_session_reuse() {
    let mut f = fixture();
    let project = &f.change.project_id;
    let change = &f.change.id;
    let attempt = &f.round.attempt_id;
    let source = TurnId::from("delegating-turn".to_owned());
    let submitter = TurnId::from("ready-turn".to_owned());
    let handed_off = |repo: &AuthorityRepository, turn: &TurnId, at| {
        repo.worker_result_handed_off(project, change, attempt, &f.worker, turn, at)
    };
    assert!(!handed_off(&f.repository, &source, 2).unwrap());
    let report = crate::work_round::WorkReport {
        author_summary: "Prepared".into(),
        verification: "Verified".into(),
        unresolved_gaps: "None".into(),
    };
    f.repository
        .submit_ready_request(
            project,
            &"review-implementation".to_owned().into(),
            "child-results",
            &f.worker,
            &submitter,
            "fix: deliver child results",
            &report,
            4,
        )
        .unwrap();
    assert!(handed_off(&f.repository, &source, 2).unwrap());
    assert!(handed_off(&f.repository, &submitter, 0).unwrap());
    f.repository
        .close_work_round(
            project,
            change,
            &f.round.round_id,
            WorkRoundOutcome::Rejected,
            6,
        )
        .unwrap();
    f.repository
        .continue_work_round_worker(project, &f.sessions.session(&f.worker).unwrap(), 7)
        .unwrap();
    assert!(handed_off(&f.repository, &source, 2).unwrap());
    assert!(!handed_off(&f.repository, &"new-round-turn".to_owned().into(), 7).unwrap());

    f.repository
        .configure_test_writer(
            "ALTER TABLE work_round_submissions RENAME TO unavailable_submissions",
        )
        .unwrap();
    let error = handed_off(&f.repository, &source, 2).unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("work_round_submissions")
    );
}
