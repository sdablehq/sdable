#![cfg(test)]
use super::test_support::fixture;
use super::*;

#[test]
fn rejected_submission_retains_identity_until_a_successful_submission() {
    let report = ReportError::default();
    let rejection =
        ErrorScope::named("evidenceReviewInvalidResult").rejection("missing requirement");
    let identity = rejection.error_id().unwrap().to_owned();
    let rejected: Result<(), ErrorInput> = report.observe(Err(rejection.into()));
    assert!(rejected.unwrap_err().is_rejection());
    let retained = report.unresolved_rejection().unwrap();
    assert_eq!(
        retained.find_source::<ScopedError>().unwrap().error_id(),
        Some(identity.as_str())
    );
    assert_eq!(report.finish(Ok(7)).unwrap(), 7);
    report.observe(Ok(())).unwrap();
    assert!(report.unresolved_rejection().is_none());
    assert_eq!(report.finish(Ok(8)).unwrap(), 8);
}

#[test]
fn production_turn_submission_rejects_stale_turn_and_accepts_current_turn() {
    let mut f = fixture();
    let path = f.directory.path().join("project.sqlite3");
    let mut sessions =
        sdable_core::session::SessionStore::read_project_snapshot(&path, &f.input.project_id)
            .unwrap();
    let turn = TurnId::from("review-turn".to_string());
    sessions
        .begin_turn(
            turn.clone(),
            &f.reviewer.id,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "fingerprint".into(),
            "assistant:review-turn".into(),
            100,
        )
        .unwrap();
    sessions.mark_turn_running(&turn).unwrap();
    let revision = f.revision();
    let result = f.result(true);
    assert!(
        f.repository
            .submit_evidence_review_for_turn(
                &f.reviewer,
                &TurnId::from("stale".to_string()),
                &sessions,
                revision,
                |_| Ok("basis".into()),
                result.clone()
            )
            .is_err()
    );
    assert!(
        f.work()
            .evidence
            .review_for_session(&f.reviewer.id)
            .unwrap()
            .result
            .is_none()
    );
    let saved = f
        .repository
        .submit_evidence_review_for_turn(
            &f.reviewer,
            &turn,
            &sessions,
            revision,
            |_| Ok("basis".into()),
            result,
        )
        .unwrap();
    assert_eq!(saved.session_id, f.reviewer.id);
    assert!(saved.result.is_some());
}

#[test]
fn bound_reviewer_submission_is_durable_idempotent_and_conflicts_are_rejected() {
    let mut f = fixture();
    let revision = f.revision();
    let result = f.result(true);
    let accepted = submit(
        &mut f.repository,
        &f.reviewer,
        &f.sessions,
        &f.turn,
        |_| Ok("basis".into()),
        revision,
        result.clone(),
    )
    .unwrap();
    assert_eq!(accepted["status"], "accepted");
    let before = serde_json::to_value(&f.work().evidence).unwrap();
    assert_eq!(
        submit(
            &mut f.repository,
            &f.reviewer,
            &f.sessions,
            &f.turn,
            |_| Ok("basis".into()),
            revision,
            result.clone()
        )
        .unwrap(),
        accepted
    );
    let conflicting = f.result(false);
    assert!(
        submit(
            &mut f.repository,
            &f.reviewer,
            &f.sessions,
            &f.turn,
            |_| Ok("basis".into()),
            revision,
            conflicting
        )
        .is_err()
    );
    assert_eq!(serde_json::to_value(&f.work().evidence).unwrap(), before);
    let path = f.directory.path().join("project.sqlite3");
    drop(f.repository);
    let mut reopened = AuthorityRepository::open_project(&path, &f.input.project_id).unwrap();
    assert_eq!(
        submit(
            &mut reopened,
            &f.reviewer,
            &f.sessions,
            &f.turn,
            |_| Ok("basis".into()),
            revision,
            result
        )
        .unwrap(),
        accepted
    );
    let work = reopened
        .read_fixture_domains(
            &f.input.project_id,
            &sdable_core::work_storage::FixtureSelection::Change(f.input.change_id.clone()),
        )
        .unwrap();
    let current = work.evidence.review_input(
        &f.input.project_id,
        &f.input.change_id,
        &f.input.attempt_id,
        "basis",
        f.input.requirements,
        f.input.frozen_definition_revision.unwrap(),
    );
    assert_eq!(current.bindings.len(), 1);
    assert!(
        work.evidence
            .review_for_session(&f.reviewer.id)
            .unwrap()
            .result
            .is_some()
    );
}

#[test]
fn submission_write_failure_rolls_back_verdict_then_retries() {
    let mut f = fixture();
    let revision = f.revision();
    let path = f.directory.path().join("project.sqlite3");
    let injection = rusqlite::Connection::open(&path).unwrap();
    injection.execute_batch("CREATE TRIGGER fail_verdict BEFORE UPDATE ON work_reviews BEGIN SELECT RAISE(ABORT,'injected verdict failure'); END;").unwrap();
    let result = f.result(true);
    let before = serde_json::to_value(&f.work().evidence).unwrap();
    let report = ReportError::default();
    assert!(
        report
            .observe(submit(
                &mut f.repository,
                &f.reviewer,
                &f.sessions,
                &f.turn,
                |_| Ok("basis".into()),
                revision,
                result.clone()
            ))
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("injected verdict failure")
    );
    assert_eq!(serde_json::to_value(&f.work().evidence).unwrap(), before);
    injection
        .execute_batch("DROP TRIGGER fail_verdict;")
        .unwrap();
    assert_eq!(
        report
            .observe(submit(
                &mut f.repository,
                &f.reviewer,
                &f.sessions,
                &f.turn,
                |_| Ok("basis".into()),
                revision,
                result
            ))
            .unwrap()["status"],
        "accepted"
    );
    report.finish(Ok(())).unwrap();
}

#[test]
fn submission_rejects_unbound_callers_stale_material_and_cancelled_requests() {
    let mut f = fixture();
    let revision = f.revision();
    let result = f.result(true);
    for caller in [
        f.worker.clone(),
        {
            let mut delegated = f.worker.clone();
            delegated.parent_session_id = Some("parent".to_string().into());
            delegated
        },
        {
            let mut unbound = f.reviewer.clone();
            unbound.id = "unbound".to_string().into();
            unbound
        },
        {
            let mut wrong = f.reviewer.clone();
            wrong.attempt_id = Some("other".to_string().into());
            wrong
        },
    ] {
        assert!(
            submit(
                &mut f.repository,
                &caller,
                &f.sessions,
                &f.turn,
                |_| Ok("basis".into()),
                revision,
                result.clone()
            )
            .is_err()
        );
    }
    assert!(
        submit(
            &mut f.repository,
            &f.reviewer,
            &f.sessions,
            &f.turn,
            |_| Ok("changed".into()),
            revision,
            result.clone()
        )
        .is_err()
    );
    assert!(
        f.work()
            .evidence
            .review_for_session(&f.reviewer.id)
            .unwrap()
            .result
            .is_none()
    );
    // Stop cancels the actual submission. A terminal dispatch alone does not
    // withdraw a request that was already handed off to the WorkRound.
    let rounds = f
        .repository
        .cancel_session_submissions(&f.input.project_id, &f.input.change_id, &f.worker.id, 100)
        .unwrap();
    assert_eq!(rounds.len(), 1);
    assert!(
        submit(
            &mut f.repository,
            &f.reviewer,
            &f.sessions,
            &f.turn,
            |_| Ok("basis".into()),
            revision,
            result
        )
        .is_err()
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Test-only fixture constructs historical or faulted receipts to exercise the production owner boundary"
)]
fn terminal_dispatch_does_not_withdraw_an_accepted_round_review() {
    let mut f = fixture();
    let revision = f.revision();
    let result = f.result(true);
    let scope = f.scope();
    f.repository
        .seed_domains_for_test(&f.input.project_id, &scope.fixture_selection(), |work| {
            let id = work
                .evidence
                .review_for_session(&f.reviewer.id)
                .unwrap()
                .execution_id
                .clone();
            let mut execution = work.actions.execution(&id).unwrap().clone();
            execution.cancel();
            work.actions.put(execution).map_err(ErrorInput::source)?;
            Ok(())
        })
        .unwrap();
    submit(
        &mut f.repository,
        &f.reviewer,
        &f.sessions,
        &f.turn,
        |_| Ok("basis".into()),
        revision,
        result,
    )
    .expect("the bound request is still working");
}

#[test]
fn submission_keeps_stopped_request_rejected_after_change_resumes() {
    let mut f = fixture();
    let revision = f.revision();
    let result = f.result(true);
    let current = f
        .repository
        .change(&f.input.project_id, &f.input.change_id)
        .unwrap();
    let stopped = f
        .repository
        .stop_change(
            &f.input.project_id,
            &f.input.change_id,
            "stop".to_string().into(),
            current.revision,
        )
        .unwrap();
    assert_eq!(stopped.stage, Stage::Running);
    assert_eq!(
        stopped.execution_state,
        sdable_core::authority::ExecutionState::Idle
    );
    assert!(
        submit(
            &mut f.repository,
            &f.reviewer,
            &f.sessions,
            &f.turn,
            |_| Ok("basis".into()),
            revision,
            result.clone()
        )
        .is_err()
    );
    assert!(
        f.work()
            .evidence
            .review_for_session(&f.reviewer.id)
            .unwrap()
            .result
            .is_none()
    );
    let resumed = f
        .repository
        .resume_change(
            &f.input.project_id,
            &f.input.change_id,
            "resume".to_owned().into(),
            stopped.revision,
        )
        .unwrap();
    assert!(
        submit(
            &mut f.repository,
            &f.reviewer,
            &f.sessions,
            &f.turn,
            |_| Ok("basis".into()),
            revision,
            result.clone()
        )
        .is_err()
    );
    let error = submit(
        &mut f.repository,
        &f.reviewer,
        &f.sessions,
        &f.turn,
        |_| Ok("basis".into()),
        resumed.revision,
        result,
    )
    .unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("Review requires its working Ready request")
    );
    let work = f.work();
    let review = work.evidence.review_for_session(&f.reviewer.id).unwrap();
    let request = work
        .actions
        .submission_by_id(review.ready_request_id.as_ref().unwrap())
        .unwrap();
    assert_eq!(request.status, ReadyRequestStatus::Failed);
    assert!(
        request
            .result
            .as_ref()
            .unwrap()
            .to_string()
            .contains("The original Ready request was cancelled by Stop")
    );
    assert!(review.result.is_none());
}

#[test]
fn submission_arguments_and_bridge_cannot_choose_review_identity() {
    for field in [
        "projectId",
        "changeId",
        "sessionId",
        "requestId",
        "materialBasis",
    ] {
        let mut value = json!({"codebase":{"approved":true,"summary":"Scoped code was reviewed","reason":"Scoped code was reviewed"},"verdicts": []});
        value[field] = json!("forged");
        assert!(serde_json::from_value::<Submission>(value).is_err());
    }
    let reviewer = SessionId::from("actual-reviewer".to_string());
    assert!(require_invocation(&reviewer).is_err());
    agents::with_tool_invocation(
        Some(agents::ToolInvocation {
            invocation_id: "call".into(),
            session_id: "another".into(),
        }),
        || {
            assert!(require_invocation(&reviewer).is_err());
        },
    );
    agents::with_tool_invocation(
        Some(agents::ToolInvocation {
            invocation_id: "call".into(),
            session_id: reviewer.as_str().into(),
        }),
        || {
            require_invocation(&reviewer).unwrap();
        },
    );
}
