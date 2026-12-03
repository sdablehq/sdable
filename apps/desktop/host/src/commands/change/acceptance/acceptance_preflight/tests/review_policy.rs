#![cfg(test)]
use super::*;

#[test]
fn old_policy_ready_uses_original_basis_for_actual_preflight_without_writes() {
    let fixture = QualificationFixture::with_review_policy("prior-policy");
    fixture
        .controller
        .seed_change_domains_for_test(&fixture.project, &fixture.change, &[], &[], |_, work| {
            let saved = work
                .evidence
                .reviews_for_change(&fixture.project, &fixture.change)
                .remove(0);
            let mut action = work.actions.execution(&saved.execution_id).unwrap().clone();
            action.id = "execution:historical-A".to_string().into();
            action.status = sdable_core::action::ActionStatus::Active;
            let action = work.actions.put(action).unwrap();
            let session_id = sdable_core::session::SessionId::from(format!(
                "zz:earlier:{}",
                saved.session_id.as_str()
            ));
            let (request, _) = work
                .actions
                .submit_ready_request(
                    &action.id,
                    "earlier-ready",
                    &session_id,
                    &"turn:historical-A".to_string().into(),
                    "test: fixture",
                    0,
                )
                .unwrap();
            let mut action = action;
            action.complete();
            work.actions.put(action).unwrap();
            let mut original = serde_json::to_value(&work.evidence).unwrap();
            let mut earlier = serde_json::to_value(&saved).unwrap();
            let session = format!("zz:earlier:{}", saved.session_id.as_str());
            earlier["sessionId"] = session.clone().into();
            earlier["executionId"] = request.execution_id.as_str().into();
            earlier["readyRequestId"] = request.request_id.into();
            earlier["policyDigest"] = "different-prior-policy".into();
            earlier["result"]["codebase"]["approved"] = false.into();
            earlier["result"]["codebase"]["summary"] = "Earlier code denial".into();
            original["reviews"][&session] = earlier;
            work.evidence = serde_json::from_value(original).unwrap();
            Ok(())
        })
        .unwrap();
    let snapshot = || {
        let (authority, work) = fixture
            .controller
            .authority
            .read_owned(&fixture.project, |authority| {
                authority
                    .read_change_fixture(&fixture.project, &fixture.change)
                    .map_err(ErrorInput::from)
            })
            .unwrap();
        serde_json::json!({
            "change": authority.changes().find(|change| change.id == fixture.change).unwrap(),
            "evidence": work.evidence,
            "candidates": work.candidates,
            "actions": work.actions,
        })
    };
    let before = snapshot();
    let resources = fixture
        .controller
        .image_resources(&fixture.project)
        .unwrap();
    for _ in 0..2 {
        fixture.controller.remove(&fixture.project).unwrap();
        fixture
            .controller
            .register(
                fixture.project.clone(),
                sdable_core::authority_storage::AuthorityRepository::open_project(
                    &fixture._root.path().join("authority.sqlite3"),
                    &fixture.project,
                )
                .unwrap(),
                resources.clone(),
            )
            .unwrap();
        assert_eq!(snapshot(), before);
    }
    let qualification = fixture.read();
    assert!(qualification.eligible, "{:?}", qualification.blockers);
    let current = fixture
        .controller
        .current_review_input(
            &fixture.project,
            &fixture.change,
            &fixture.presented.candidate_basis,
        )
        .unwrap();
    let (authority, work) = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            authority
                .read_change_fixture(&fixture.project, &fixture.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let current_change = authority
        .changes()
        .find(|change| change.id == fixture.change)
        .unwrap();
    let selected = sdable_core::work_storage::ReviewSelection::new(&work.actions, &work.evidence, &work.candidates)
        .completed_review_for_input(current_change, &current)
        .unwrap()
        .unwrap();
    assert_eq!(
        selected.session_id,
        fixture.presented.review_basis.review_session_id
    );
    assert_eq!(
        selected.result.as_ref().unwrap(),
        &fixture.presented.review_basis.result
    );
    let presented = super::super::super::acceptance_and_worktree::presented_basis_for_plan(
        &authority,
        &work.actions, &work.evidence, &work.candidates,
        &fixture.change,
        qualification.revision,
        qualification.acceptance_basis.as_deref().unwrap(),
        &current,
    )
    .unwrap();
    assert_eq!(presented, fixture.presented);
    assert_eq!(presented.review_basis.policy_digest, "prior-policy");
    assert_eq!(snapshot(), before);
    fs::write(fixture.source.join("dirty"), "uncommitted").unwrap();
    let blocked = fixture.read();
    assert!(!blocked.eligible);
    assert_eq!(snapshot(), before);
}

#[test]
fn preflight_uses_successful_ready_candidate_over_prior_continue_with_same_message() {
    let fixture = QualificationFixture::new();
    let selected_id = fixture.presented.candidate_id.clone();
    fixture
        .controller
        .seed_change_domains_for_test(&fixture.project, &fixture.change, &[], &[], |_, work| {
            let original = work
                .evidence
                .reviews_for_change(&fixture.project, &fixture.change)
                .remove(0);
            let original_request = work
                .actions
                .submission_by_id(original.ready_request_id.as_deref().unwrap())
                .unwrap();
            let mut execution = work
                .actions
                .execution(&original.execution_id)
                .unwrap()
                .clone();
            execution.id = "execution:prior-continue".to_string().into();
            execution.status = sdable_core::action::ActionStatus::Active;
            let execution = work.actions.put(execution).unwrap();
            let session: sdable_core::session::SessionId =
                "review:prior-continue".to_string().into();
            let (request, _) = work
                .actions
                .submit_ready_request(
                    &execution.id,
                    "prior",
                    &session,
                    &"turn:prior".to_string().into(),
                    original_request.commit_message.as_deref().unwrap(),
                    0,
                )
                .unwrap();
            work.actions
                .finish_submission(
                    &execution.id,
                    "prior",
                    Ok(serde_json::json!({"status":"continue"})),
                    1,
                )
                .unwrap();
            let mut execution = execution;
            execution.complete();
            work.actions.put(execution.clone()).unwrap();
            let mut review = serde_json::to_value(&original).unwrap();
            review["sessionId"] = session.as_str().into();
            review["executionId"] = execution.id.as_str().into();
            review["readyRequestId"] = request.request_id.clone().into();
            let mut evidence = serde_json::to_value(&work.evidence).unwrap();
            evidence["reviews"][session.as_str()] = review;
            work.evidence = serde_json::from_value(evidence).unwrap();
            let original_candidate = work.candidates.candidate(&selected_id).unwrap();
            let mut candidate = serde_json::to_value(original_candidate).unwrap();
            let prior_id = "candidate:prior-continue";
            candidate["id"] = prior_id.into();
            candidate["reviewBasis"]["readyRequestId"] = request.request_id.into();
            candidate["reviewBasis"]["reviewSessionId"] = session.as_str().into();
            let mut candidates = serde_json::to_value(&work.candidates).unwrap();
            candidates["candidates"][prior_id] = candidate;
            work.candidates = serde_json::from_value(candidates).unwrap();
            Ok(())
        })
        .unwrap();
    let report = fixture.read();
    assert!(report.eligible, "{:?}", report.blockers);
    let current = fixture
        .controller
        .current_review_input(
            &fixture.project,
            &fixture.change,
            &fixture.presented.candidate_basis,
        )
        .unwrap();
    let (authority, work) = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            authority
                .read_change_fixture(&fixture.project, &fixture.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let actual = super::super::super::acceptance_and_worktree::presented_basis_for_plan(
        &authority,
        &work.actions, &work.evidence, &work.candidates,
        &fixture.change,
        report.revision,
        report.acceptance_basis.as_deref().unwrap(),
        &current,
    )
    .unwrap();
    assert_eq!(actual.candidate_id, selected_id);
    assert_eq!(actual.review_basis, fixture.presented.review_basis);
}
