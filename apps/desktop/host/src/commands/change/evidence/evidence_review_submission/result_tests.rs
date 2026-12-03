#![cfg(test)]
use super::test_support::fixture;
use super::*;

#[test]
fn summaries_are_required_and_rejected_atomically_without_losing_error_identity() {
    let mut f = fixture();
    let original = serde_json::to_value(&f.work().evidence).unwrap();
    for (codebase, value) in [
        (true, None),
        (false, None),
        (true, Some("bad\nsummary")),
        (false, Some("bad\rsummary")),
    ] {
        let mut result = f.result(true);
        if codebase {
            result.codebase.summary = value.map(str::to_owned);
        } else {
            result.verdicts[0].summary = value.map(str::to_owned);
        }
        let revision = f.revision();
        let error = submit(
            &mut f.repository,
            &f.reviewer,
            &f.sessions,
            &f.turn,
            |_| Ok("basis".into()),
            revision,
            result,
        )
        .unwrap_err();
        assert!(error.is_rejection());
        assert!(error.as_error().to_string().contains("summary"));
        assert_eq!(original, serde_json::to_value(&f.work().evidence).unwrap());
    }
    let result = f.result(true);
    let revision = f.revision();
    submit(
        &mut f.repository,
        &f.reviewer,
        &f.sessions,
        &f.turn,
        |_| Ok("basis".into()),
        revision,
        result,
    )
    .unwrap();
    let mut changed = f.result(true);
    changed.codebase.summary = Some("Different conclusion".into());
    let revision = f.revision();
    assert!(
        submit(
            &mut f.repository,
            &f.reviewer,
            &f.sessions,
            &f.turn,
            |_| Ok("basis".into()),
            revision,
            changed
        )
        .is_err()
    );
}

#[test]
fn arguments_reject_forged_identity_and_admission_without_preventing_correction() {
    let f = fixture();
    let valid = json!({"codebase":f.result(false).codebase,"verdicts":f.verdicts(false)});
    for invalid in [
        json!({"codebase":f.result(false).codebase,"verdicts":f.verdicts(false),"reviewSessionId":"other"}),
        json!({"codebase":f.result(false).codebase,"verdicts":[{"requirementKey":"r","approved":true,"summary":"Observed conclusion","reason":"x","admission":"humanAdmitted"}]}),
        json!({"codebase":f.result(false).codebase,"verdicts":[{"requirementKey":"r","approved":"true","summary":"Observed conclusion","reason":"x"}]}),
    ] {
        assert!(serde_json::from_value::<Submission>(invalid).is_err());
    }
    assert_eq!(
        serde_json::from_value::<Submission>(valid)
            .unwrap()
            .verdicts,
        f.verdicts(false)
    );
}

#[test]
fn only_the_bound_running_turn_can_report() {
    let f = fixture();
    let id = &f.reviewer.id;
    let expected = f.turn.clone();
    let mut turn = f.sessions.turn(&expected).unwrap().clone();
    validate_turn(Some(&turn), id, &expected).unwrap();
    assert!(validate_turn(None, id, &expected).is_err());
    for status in [
        AgentTurnStatus::Starting,
        AgentTurnStatus::Cancelling,
        AgentTurnStatus::Completed,
        AgentTurnStatus::Failed,
        AgentTurnStatus::Interrupted,
    ] {
        turn.status = status;
        assert!(validate_turn(Some(&turn), id, &expected).is_err());
    }
    turn.status = AgentTurnStatus::Running;
    assert!(validate_turn(Some(&turn), id, &TurnId::from("later".to_string())).is_err());
    assert!(validate_turn(Some(&turn), &f.worker.id, &expected).is_err());
}

#[test]
fn a_report_failure_keeps_its_identity_until_a_successful_correction() {
    let report = ReportError::default();
    let source =
        ErrorScope::named("evidenceReviewInvalidResult").message("missing selected Requirement");
    let error = report
        .observe::<()>(Err(source.clone().into()))
        .unwrap_err();
    assert_eq!(
        error.find_source::<ScopedError>().unwrap().error_id(),
        source.error_id()
    );
    let transport = ErrorScope::named("agentTurnFailed").message("connection closed");
    let forwarded = report.finish::<()>(Err(transport.into())).unwrap_err();
    let forwarded = forwarded.find_source::<ScopedError>().unwrap();
    assert_eq!(forwarded.error_id(), source.error_id());
    assert_eq!(
        forwarded.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    report.observe(Ok(())).unwrap();
    assert_eq!(report.finish(Ok(42)).unwrap(), 42);
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Test-only fixture constructs historical or faulted receipts to exercise the production owner boundary"
)]
fn sql_save_failure_reaches_its_real_ready_request_without_an_evidence_gap() {
    use crate::commands::evidence_review::settle_result;
    let mut f = fixture();
    let revision = f.revision();
    let result = f.result(true);
    let path = f.directory.path().join("project.sqlite3");
    let connection = rusqlite::Connection::open(&path).unwrap();
    let history_count = || {
        connection
            .query_row("SELECT COUNT(*) FROM change_history_events", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap()
    };
    let initial_history = history_count();
    connection.execute_batch("CREATE TRIGGER reject_review BEFORE UPDATE ON work_reviews BEGIN SELECT RAISE(ABORT, 'injected review save failure'); END;").unwrap();
    let report = ReportError::default();
    let failure = report
        .observe(submit(
            &mut f.repository,
            &f.reviewer,
            &f.sessions,
            &f.turn,
            |_| Ok("basis".into()),
            revision,
            result,
        ))
        .unwrap_err();
    let producer = failure.find_source::<ScopedError>().unwrap().clone();
    assert!(
        producer
            .technical_detail
            .contains("injected review save failure")
    );
    let saved = f.work();
    let review = saved.evidence.review_for_session(&f.reviewer.id).unwrap();
    let request = saved
        .actions
        .submission_by_id(review.ready_request_id.as_ref().unwrap())
        .unwrap();
    assert!(review.result.is_none());
    assert_eq!(history_count(), initial_history);
    let settled = report.finish::<()>(Err(ErrorScope::named("agentTurnFailed")
        .message("connection closed after failed save")
        .into()));
    let failure = settle_result(&saved.evidence, &f.reviewer.id, &f.input, settled)
        .err()
        .unwrap();
    connection
        .execute_batch("DROP TRIGGER reject_review;")
        .unwrap();
    let scope = f.scope();
    let receipt = f
        .repository
        .seed_domains_for_test(&f.input.project_id, &scope.fixture_selection(), |work| {
            work.actions
                .finish_submission(
                    &request.execution_id,
                    &request.request_key,
                    Err(failure),
                    20,
                )
                .map_err(ErrorInput::message)
        })
        .unwrap();
    assert_eq!(receipt.status, ReadyRequestStatus::Failed);
    assert_eq!(receipt.requester_session_id.as_ref(), Some(&f.worker.id));
    let diagnostic = receipt.result.as_ref().unwrap();
    assert_eq!(diagnostic["code"], producer.code.get());
    assert_eq!(diagnostic["data"]["errorId"], producer.error_id().unwrap());
    assert_eq!(
        diagnostic["data"]["handlingErrors"][0]["data"]["technicalDetail"],
        "connection closed after failed save"
    );
    assert!(diagnostic.get("gaps").is_none());
    assert_eq!(
        f.work()
            .actions
            .execution(&request.execution_id)
            .unwrap()
            .status,
        ActionStatus::Active
    );
    let worker = f.worker.id.clone();
    let independent = f
        .repository
        .seed_domains_for_test(&f.input.project_id, &scope.fixture_selection(), |work| {
            work.actions
                .submit_ready_request(
                    &request.execution_id,
                    "retry-after-failure",
                    &worker,
                    &TurnId::from("worker-turn".to_string()),
                    "test: fixture",
                    21,
                )
                .map_err(ErrorInput::message)
        })
        .unwrap()
        .0;
    assert_ne!(independent.request_id, receipt.request_id);
    assert_eq!(independent.status, ReadyRequestStatus::Working);
    assert_eq!(
        f.work().actions.submission_by_id(&receipt.request_id),
        Some(receipt)
    );
}

#[test]
fn owner_refusal_can_be_corrected_without_poisoning_reviewer_report_state() {
    let mut f = fixture();
    let report = ReportError::default();
    let mut invalid = f.result(false);
    invalid.verdicts.clear();
    let revision = f.revision();
    let refusal = report
        .observe(submit(
            &mut f.repository,
            &f.reviewer,
            &f.sessions,
            &f.turn,
            |_| Ok("basis".into()),
            revision,
            invalid,
        ))
        .unwrap_err();
    assert!(refusal.is_rejection());
    assert_eq!(report.finish(Ok(42)).unwrap(), 42);
    let revision = f.revision();
    let valid = f.result(false);
    report
        .observe(submit(
            &mut f.repository,
            &f.reviewer,
            &f.sessions,
            &f.turn,
            |_| Ok("basis".into()),
            revision,
            valid,
        ))
        .unwrap();
    assert_eq!(report.finish(Ok(43)).unwrap(), 43);
    assert!(
        f.work()
            .evidence
            .review_for_session(&f.reviewer.id)
            .unwrap()
            .result
            .is_some()
    );
}
