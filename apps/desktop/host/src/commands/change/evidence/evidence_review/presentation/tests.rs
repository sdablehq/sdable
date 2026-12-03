#![cfg(test)]
use super::super::result_tests::{change, current, fixture, result};
use super::*;

#[test]
fn persisted_review_and_turn_drive_continuation_projection() {
    use sdable_core::authority::{CommandId, CreateChangeInput, Stage};
    use sdable_core::authority_storage::AuthorityRepository;
    use sdable_core::session::{AgentTrigger, AgentTurnStatus, SessionStore, TurnId};
    for approved in [true, false] {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("project.sqlite3");
        let project = ProjectId::from("p".to_string());
        let mut repo = AuthorityRepository::create_project(&path, &project).unwrap();
        let controller = crate::agent_runtime::SessionController::new();
        controller.register(&project, path.clone()).unwrap();
        let change = repo
            .create_change(
                &project,
                CommandId::from("create".to_string()),
                CreateChangeInput {
                    title: "review".into(),
                    description: "review".into(),
                    destination_ref: Some("main".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        let (evidence, input, original_id) = super::super::result_tests::fixture_for(&change.id);
        let mut sessions = SessionStore::default();
        let session = sessions
            .open_change_session(
                &project,
                change.id.clone(),
                vec![],
                Stage::Draft,
                None,
                "codex".into(),
                "projection".into(),
            )
            .unwrap();
        sessions
            .bind_intent(&session.id, AgentTrigger::EvidenceReview)
            .unwrap();
        let turn = TurnId::from("projection-turn".to_string());
        sessions
            .begin_turn(
                turn.clone(),
                &session.id,
                "model".into(),
                None,
                None,
                None,
                "fingerprint".into(),
                "event".into(),
                1,
            )
            .unwrap();
        sessions
            .persist_project_delta(&path, &project, &SessionStore::default())
            .unwrap();
        let mut raw = serde_json::to_value(evidence).unwrap();
        let mut review = raw["reviews"]
            .as_object_mut()
            .unwrap()
            .remove(original_id.as_str())
            .unwrap();
        review["sessionId"] = session.id.as_str().into();
        raw["reviews"]
            .as_object_mut()
            .unwrap()
            .insert(session.id.as_str().to_owned(), review);
        let evidence: EvidenceStore = serde_json::from_value(raw).unwrap();
        repo.seed_domains_for_test(
            &project,
            &sdable_core::work_storage::FixtureSelection::Change(change.id.clone()),
            |work| {
                work.evidence = evidence;
                Ok(())
            },
        )
        .unwrap();
        let saved_sessions = SessionStore::read_project_snapshot(&path, &project).unwrap();
        let active = saved_sessions.active_turn_for_session(&session.id).unwrap();
        assert_eq!(active.status, AgentTurnStatus::Starting);
        let (_, pending) = repo.read_change_fixture(&project, &change.id).unwrap();
        let pending_review = pending.evidence.review_for_session(&session.id).unwrap();
        assert!(controller.read_session(&session.id).is_err());
        let turns = repo
            .with_read_snapshot(|snapshot| {
                let evidence = snapshot.evidence_for_change(&project, &change.id)?;
                let review = evidence.review_for_session(&session.id).unwrap();
                review_turns_in(snapshot, &project, &review.session_id, None)
            })
            .unwrap();
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].id, turn);
        assert_eq!(turns[0].status, AgentTurnStatus::Starting);
        let missing = SessionId::from("missing-reviewer".to_owned());
        assert!(
            review_turns_in(&repo, &project, &missing, None)
                .unwrap_err()
                .as_error()
                .to_string()
                .contains("Session is unavailable: missing-reviewer")
        );
        assert!(continuation_blocker(pending_review, false, false).is_none());
        assert!(
            continuation_blocker(pending_review, true, false)
                .unwrap()
                .as_error()
                .to_string()
                .contains("运行或收束")
        );
        assert!(
            continuation_blocker(pending_review, true, true)
                .unwrap()
                .as_error()
                .to_string()
                .contains("正在停止")
        );
        repo.seed_domains_for_test(
            &project,
            &sdable_core::work_storage::FixtureSelection::Change(change.id.clone()),
            |work| {
                work.evidence
                    .finish_review_result(&session.id, &input, result(approved))
                    .map_err(ErrorInput::from)
            },
        )
        .unwrap();
        let (_, work) = repo.read_change_fixture(&project, &change.id).unwrap();
        let reason = continuation_blocker(
            work.evidence.review_for_session(&session.id).unwrap(),
            !active.status.is_terminal(),
            active.status == AgentTurnStatus::Cancelling,
        )
        .unwrap();
        assert!(reason.as_error().to_string().contains("已有完整正式结论"));
        let mut stopping = saved_sessions.clone();
        stopping.mark_turn_cancelling(&turn).unwrap();
        stopping
            .persist_project_delta(&path, &project, &saved_sessions)
            .unwrap();
        let saved = SessionStore::read_project_snapshot(&path, &project).unwrap();
        let active = saved.active_turn_for_session(&session.id).unwrap();
        assert_eq!(active.status, AgentTurnStatus::Cancelling);
        let reason = continuation_blocker(
            work.evidence.review_for_session(&session.id).unwrap(),
            !active.status.is_terminal(),
            active.status == AgentTurnStatus::Cancelling,
        )
        .unwrap();
        assert!(reason.as_error().to_string().contains("已有完整正式结论"));
    }
}

fn navigation_status(
    review: &EvidenceReview,
    sessions: &sdable_core::session::SessionStore,
) -> serde_json::Value {
    let rows = crate::commands::evidence_review_projection::build_navigation(
        &review.input.project_id,
        sessions,
        sessions.sessions_for_project(&review.input.project_id),
        vec![
            sdable_core::work_storage::review_sessions::ReviewSessionSummary {
                session_id: review.session_id.clone(),
                change_id: review.input.change_id.clone(),
                attempt_id: review.input.attempt_id.clone(),
                ready_request_id: review.ready_request_id.clone(),
                requester_session_id: None,
                request_created_at_ms: None,
                status: review.result_status(),
                policy_digest: review.policy_digest.clone(),
                material_basis: review.input.material_basis.clone(),
                codebase_approved: review
                    .result
                    .as_ref()
                    .map(|result| result.codebase.approved),
            },
        ],
    )
    .unwrap();
    serde_json::to_value(rows).unwrap()[0]["evidenceReview"]["status"].clone()
}

#[test]
fn status_and_historical_applicability_are_independent_facts() {
    let (mut store, input, id) = fixture();
    let change = change(&input);
    store
        .finish_review_result(&id, &input, result(true))
        .unwrap();
    let review = store.review_for_session(&id).unwrap();
    let current = Ok(current(&store, &input));
    let result = summary(&store, review, &change, &current, &[]);
    assert_eq!(result.status, "approved");
    assert_eq!(result.applicability.state, "current");
    let mut old_policy = review.clone();
    old_policy.policy_digest = "previous-policy".into();
    let result = summary(&store, &old_policy, &change, &current, &[]);
    assert_eq!(result.status, "approved");
    assert_eq!(result.applicability.state, "current");
    let unknown = Err(ErrorInput::from("workspace no longer available"));
    let result = summary(&store, review, &change, &unknown, &[]);
    assert_eq!(result.status, "approved");
    assert_eq!(result.applicability.state, "unknown");
}

#[test]
fn system_failure_and_concrete_evidence_rejection_have_distinct_summaries() {
    for rejected in [false, true] {
        let (mut store, input, id) = fixture();
        if rejected {
            store
                .finish_review_result(&id, &input, result(false))
                .unwrap();
        } else {
            store.fail_review_error(
                &id,
                &ErrorScope::named("evidenceReviewResultMissing").message("no formal result"),
            );
        }
        let review = store.review_for_session(&id).unwrap();
        let value = summary(
            &store,
            review,
            &change(&input),
            &Ok(current(&store, &input)),
            &[],
        );
        assert_eq!(
            value.status,
            if rejected {
                "changesRequested"
            } else {
                "failed"
            }
        );
        assert_eq!(value.applicability.state, "current");
        assert_eq!(value.approved_count, 0);
    }
}

#[test]
fn review_directory_is_bounded_and_rejects_a_cursor_outside_its_change() {
    let (store, input, id) = fixture();
    let base = summary(
        &store,
        store.review_for_session(&id).unwrap(),
        &change(&input),
        &Ok(input.clone()),
        &[],
    );
    let all = (0..25)
        .map(|index| ReviewSummary {
            review_session_id: SessionId::from(format!("review-{index}")),
            created_at_ms: Some(index),
            ..base.clone()
        })
        .collect::<Vec<_>>();
    let first = page(all.clone(), None, 7, None).unwrap();
    assert_eq!(first.reviews.len(), 20);
    let second = page(all.clone(), first.next_cursor.as_deref(), 7, None).unwrap();
    assert_eq!(second.reviews.len(), 5);
    assert!(second.next_cursor.is_none());
    assert!(page(all, Some("another-change-review"), 7, None).is_err());
}

#[test]
fn recovered_unfinished_review_does_not_claim_an_active_turn_or_invent_a_verdict() {
    let (mut store, input, id) = fixture();
    let mut sessions: sdable_core::session::SessionStore =
        serde_json::from_value(serde_json::json!({
            "sessions": {
                "review": {
                    "id": "review",
                    "projectId": "p",
                    "adapter": "codex",
                    "status": "connected",
                    "revision": 1,
                    "lastError": null,
                    "sessionSpace": "changes",
                    "subject": {"kind": "change", "changeId": "c"},
                    "createdStage": sdable_core::authority::Stage::Running,
                    "trigger": "evidenceReview",
                    "attemptId": input.attempt_id
                }
            },
            "turns": {
                "turn": {
                    "id": "turn",
                    "sessionId": "review",
                    "providerSessionId": null,
                    "providerTurns": [],
                    "eventId": "event",
                    "status": "running",
                    "phase": "streaming",
                    "startedAtMs": 10,
                    "revision": 1
                }
            }
        }))
        .unwrap();
    let active = summary(
        &store,
        store.review_for_session(&id).unwrap(),
        &change(&input),
        &Ok(input.clone()),
        &sessions.turns_for_session(&id),
    );
    assert_eq!(active.status, "working");
    assert_eq!(
        navigation_status(store.review_for_session(&id).unwrap(), &sessions),
        active.status
    );
    assert_eq!(sessions.reconcile_interrupted_turns(20), 1);
    let recovered = summary(
        &store,
        store.review_for_session(&id).unwrap(),
        &change(&input),
        &Ok(input.clone()),
        &sessions.turns_for_session(&id),
    );
    assert_eq!(recovered.status, "incomplete");
    assert_eq!(
        navigation_status(store.review_for_session(&id).unwrap(), &sessions),
        recovered.status
    );
    assert_eq!(recovered.created_at_ms, Some(10));
    assert!(store.review_for_session(&id).unwrap().result.is_none());
    assert!(store.review_for_session(&id).unwrap().failure.is_none());
    store
        .finish_review_result(&id, &input, result(true))
        .unwrap();
    let completed = summary(
        &store,
        store.review_for_session(&id).unwrap(),
        &change(&input),
        &Ok(current(&store, &input)),
        &sessions.turns_for_session(&id),
    );
    assert_eq!(
        completed.status, "approved",
        "a persisted result still wins over interruption"
    );
    assert_eq!(
        navigation_status(store.review_for_session(&id).unwrap(), &sessions),
        completed.status
    );
}

#[test]
fn code_overview_uses_core_result_before_pagination_and_preserves_new_activity() {
    let (mut store, input, id) = fixture();
    let mut verdict = result(false);
    verdict.codebase.approved = true;
    store.finish_review_result(&id, &input, verdict).unwrap();
    let current = current(&store, &input);
    let work = sdable_core::work_storage::FixtureDomains {
        evidence: store.clone(),
        ..Default::default()
    };
    let selected = sdable_core::work_storage::ReviewSelection::new(
        &work.actions,
        &work.evidence,
        &work.candidates,
    )
    .completed_review_for_input(&change(&input), &current)
    .unwrap()
    .unwrap();
    let formal = summary(&store, selected, &change(&input), &Ok(current), &[]);
    assert_eq!(formal.status, "approved");
    assert_eq!(
        formal.approved_count, 0,
        "R rejection remains independent of code approval"
    );
    assert!(formal.codebase.as_ref().unwrap().approved);
    let mut all = (0..25)
        .map(|index| ReviewSummary {
            review_session_id: SessionId::from(format!("new-{index}")),
            created_at_ms: Some(index),
            status: "working",
            codebase: None,
            ..formal.clone()
        })
        .collect::<Vec<_>>();
    all.push(formal);
    let first = page(all.clone(), None, 7, Some(&id)).unwrap();
    assert!(
        first
            .reviews
            .iter()
            .all(|review| review.review_session_id != id)
    );
    assert_eq!(first.code_review.as_ref().unwrap().review_session_id, id);
    assert!(first.review_in_progress);
    let second = page(all, first.next_cursor.as_deref(), 7, Some(&id)).unwrap();
    assert_eq!(second.code_review.unwrap().review_session_id, id);
    assert!(second.review_in_progress);
}

#[test]
fn code_overview_without_current_result_retains_failure_and_applicability() {
    let (store, input, id) = fixture();
    let pending = summary(
        &store,
        store.review_for_session(&id).unwrap(),
        &change(&input),
        &Ok(input.clone()),
        &[],
    );
    let historical = ReviewSummary {
        review_session_id: SessionId::from("historical".to_string()),
        created_at_ms: Some(40),
        applicability: ReviewApplicability {
            state: "historical",
            reason: Some("Earlier input".into()),
        },
        ..pending.clone()
    };
    let failure = ReviewSummary {
        status: "failed",
        ..pending.clone()
    };
    let failed = page(vec![historical.clone(), failure], None, 1, None).unwrap();
    assert_eq!(failed.code_review.unwrap().status, "failed");
    assert!(!failed.review_in_progress);
    let recovered = page(vec![historical.clone(), pending], None, 1, None).unwrap();
    assert_eq!(recovered.code_review.unwrap().status, "incomplete");
    assert!(!recovered.review_in_progress);
    let old = page(vec![historical], None, 1, None).unwrap();
    assert_eq!(old.code_review.unwrap().applicability.state, "historical");
    let empty = page(vec![], None, 1, None).unwrap();
    assert!(empty.code_review.is_none());
    assert!(!empty.review_in_progress);
}

#[test]
fn old_policy_summary_keeps_code_requirement_and_unknown_or_historical_boundaries() {
    for (code, requirement) in [(true, true), (false, true), (true, false)] {
        let (mut store, input, id) = fixture();
        let mut result = result(code);
        result.verdicts[0].approved = requirement;
        store.finish_review_result(&id, &input, result).unwrap();
        let mut stored = serde_json::to_value(&store).unwrap();
        stored["reviews"][id.as_str()]["policyDigest"] = "prior-policy".into();
        let store: EvidenceStore = serde_json::from_value(stored.clone()).unwrap();
        let review = store.review_for_session(&id).unwrap();
        let change = change(&input);
        let value = summary(&store, review, &change, &Ok(current(&store, &input)), &[]);
        assert_eq!(value.applicability.state, "current");
        assert_eq!(value.codebase.unwrap().approved, code);
        assert_eq!(value.approved_count, usize::from(requirement));
        assert_eq!(
            review.requirement_verdicts().unwrap()[0].approved,
            requirement
        );
        let mut changed = current(&store, &input);
        changed.material_basis = "changed".into();
        assert_eq!(
            summary(&store, review, &change, &Ok(changed), &[])
                .applicability
                .state,
            "historical"
        );
        assert_eq!(
            summary(
                &store,
                review,
                &change,
                &Err("Cannot read material".into()),
                &[]
            )
            .applicability
            .state,
            "unknown"
        );
        assert_eq!(serde_json::to_value(store).unwrap(), stored);
    }
}

#[test]
fn multiple_historical_results_keep_summary_and_ready_reuse_on_candidate_source() {
    let (mut store, input, id) = fixture();
    let mut verdict = result(true);
    verdict.verdicts[0].approved = false;
    verdict.verdicts[0].reason = "Bound B limitation".into();
    store.finish_review_result(&id, &input, verdict).unwrap();
    let mut stored = serde_json::to_value(&store).unwrap();
    stored["reviews"][id.as_str()]["policyDigest"] = "B-policy".into();
    let mut a = stored["reviews"][id.as_str()].clone();
    a["sessionId"] = "zz:earlier".into();
    a["policyDigest"] = "A-policy".into();
    a["result"]["codebase"]["approved"] = false.into();
    a["result"]["verdicts"][0]["approved"] = true.into();
    stored["reviews"]["zz:earlier"] = a;
    let store: EvidenceStore = serde_json::from_value(stored).unwrap();
    let review = store.review_for_session(&id).unwrap();
    let candidates = serde_json::from_value(serde_json::json!({"candidates":{"candidate":{
        "id":"candidate","projectId":input.project_id,"changeId":input.change_id,"attemptId":input.attempt_id,
        "candidateBasis":input.material_basis,"requirementKeys":["r"],"evidenceIds":[],"sealed":true,
        "reviewBasis":{"readyRequestId":"request","reviewSessionId":id,"policyDigest":"B-policy",
            "semanticInputDigest":sdable_core::evidence::review::semantic_input_digest(&input),"result":review.result}
    }}})).unwrap();
    let mut change = change(&input);
    change.candidate_basis = Some(input.material_basis.clone());
    let work = sdable_core::work_storage::FixtureDomains {
        evidence: store.clone(),
        candidates,
        ..Default::default()
    };
    let selected = sdable_core::work_storage::ReviewSelection::new(
        &work.actions,
        &work.evidence,
        &work.candidates,
    )
    .completed_review_for_input(&change, &input)
    .unwrap()
    .unwrap();
    let selected_summary = summary(&store, selected, &change, &Ok(input.clone()), &[]);
    let older_summary = summary(
        &store,
        store
            .review_for_session(&"zz:earlier".to_string().into())
            .unwrap(),
        &change,
        &Ok(input.clone()),
        &[],
    );
    let page = page(
        vec![older_summary, selected_summary],
        None,
        1,
        Some(&selected.session_id),
    )
    .unwrap();
    assert_eq!(page.code_review.as_ref().unwrap().review_session_id, id);
    assert!(page.code_review.unwrap().codebase.unwrap().approved);
    assert_eq!(
        selected.requirement_verdicts().unwrap()[0].reason,
        "Bound B limitation"
    );
    let reused = completed_before_ready(
        &work.actions,
        &work.evidence,
        &work.candidates,
        &change,
        &input,
    )
    .unwrap()
    .unwrap();
    let receipt = serde_json::to_value(reused.review).unwrap();
    assert_eq!(receipt["reviewSessionId"], id.as_str());
    assert_eq!(receipt["policyDigest"], "B-policy");
    let ambiguous = sdable_core::work_storage::FixtureDomains {
        evidence: store,
        ..Default::default()
    };
    change.candidate_basis = None;
    let producer = sdable_core::work_storage::ReviewSelection::new(
        &ambiguous.actions,
        &ambiguous.evidence,
        &ambiguous.candidates,
    )
    .completed_review_for_input(&change, &input)
    .unwrap_err();
    let consumer = completed_before_ready(
        &ambiguous.actions,
        &ambiguous.evidence,
        &ambiguous.candidates,
        &change,
        &input,
    )
    .err()
    .unwrap();
    let transported = consumer.find_source::<ScopedError>().unwrap();
    assert_eq!(
        transported.code,
        ErrorScope::named("evidenceReviewSession").descriptor().code
    );
    assert_eq!(transported.technical_detail, producer.technical_detail);
    let actual = transported.diagnostic_data();
    let mut expected = producer.diagnostic_data();
    expected["errorId"] = actual["errorId"].clone();
    assert_eq!(actual, expected);
    assert!(std::ptr::eq(
        consumer.as_error().downcast_ref::<ScopedError>().unwrap(),
        transported
    ));
    let error_id = actual["errorId"].clone();
    let projected = ErrorScope::named("list_evidence_reviews").capture(consumer);
    assert_eq!(projected.code, producer.code);
    assert_eq!(projected.diagnostic_data()["errorId"], error_id);
}

#[test]
fn completed_continue_review_keeps_its_own_request_message_and_material_applicability() {
    let (store, mut input, session) = fixture();
    let mut actions = sdable_core::action::ActionStore::default();
    let action = super::super::result_tests::execution();
    let action_id = action.id.clone();
    actions.put(action).unwrap();
    let message = "fix: scoped result\n\n正文\n";
    let (request, _) = actions
        .submit_ready_request(
            &action_id,
            "continuation",
            &"worker".to_string().into(),
            &"turn".to_string().into(),
            message,
            1,
        )
        .unwrap();
    actions
        .finish_submission(
            &action_id,
            "continuation",
            Ok(serde_json::json!({"status":"continue"})),
            2,
        )
        .unwrap();
    input.commit_message = request.commit_message.clone();
    let mut raw = serde_json::to_value(store).unwrap();
    raw["reviews"][session.as_str()]["readyRequestId"] = request.request_id.into();
    raw["reviews"][session.as_str()]["input"]["commitMessage"] = message.into();
    let mut store: EvidenceStore = serde_json::from_value(raw).unwrap();
    store
        .finish_review_result(&session, &input, result(false))
        .unwrap();
    let review = store.review_for_session(&session).unwrap();
    let current = Ok(current(&store, &input));
    let projected = current_for_review(&current, review, &change(&input), &actions).unwrap();
    assert_eq!(projected.commit_message, input.commit_message);
    let view = summary(&store, review, &change(&input), &Ok(projected), &[]);
    assert_eq!(view.status, "changesRequested");
    assert_eq!(view.applicability.state, "current");
    let mut changed = current.unwrap();
    changed.material_basis = "different material".into();
    let projected = current_for_review(&Ok(changed), review, &change(&input), &actions).unwrap();
    assert_eq!(
        summary(&store, review, &change(&input), &Ok(projected), &[])
            .applicability
            .state,
        "historical"
    );
}

#[test]
fn delete_cleanup_publishes_session_removal_with_receipt_and_preserves_review() {
    use crate::agent_runtime::SessionController;
    use crate::control_plane::change::make_controller;
    use sdable_core::action::ActionExecutionId;
    use sdable_core::authority::{
        AuthorityStore, CommandId, Stage,
        cleanup::{CleanupKind, CleanupStep},
    };
    use sdable_core::authority_storage::AuthorityRepository;
    use sdable_core::session::{AgentTrigger, SessionStore};
    use sdable_core::work_storage::FixtureSelection;

    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("project.sqlite3");
    let project = ProjectId::from("p".to_owned());
    let mut authority = AuthorityStore::default();
    let [target, peer] = ["deleted", "unrelated"].map(|name| {
        authority
            .create_change(&project, CommandId::from(name.to_owned()), name.into())
            .unwrap()
    });
    let changes = make_controller(authority, path.clone());
    let mut repository = AuthorityRepository::open_project(&path, &project).unwrap();
    let mut sessions = SessionStore::default();
    let [reviewer, peer_reviewer] = [&target, &peer].map(|change| {
        let session = sessions
            .open_change_session(
                &project,
                change.id.clone(),
                vec![],
                Stage::Draft,
                None,
                "codex".into(),
                change.title.clone(),
            )
            .unwrap();
        sessions
            .bind_intent(&session.id, AgentTrigger::EvidenceReview)
            .unwrap();
        let (_, input_template, _) = super::super::result_tests::fixture_for(&change.id);
        repository
            .seed_domains_for_test(
                &project,
                &FixtureSelection::Change(change.id.clone()),
                |work| {
                    let input = current(&work.evidence, &input_template);
                    work.evidence.begin_review(
                        session.id.clone(),
                        ActionExecutionId::from(format!("execution:{}", change.id.as_str())),
                        format!("request:{}", change.id.as_str()),
                        input.clone(),
                    )?;
                    work.evidence
                        .finish_review_result(&session.id, &input, result(true))?;
                    Ok(())
                },
            )
            .unwrap();
        session.id
    });
    sessions
        .persist_project_delta(&path, &project, &SessionStore::default())
        .unwrap();
    let controller = SessionController::new();
    controller.register(&project, path.clone()).unwrap();

    let read_pairs = || {
        changes.authority.read_owned(&project, |repository| {
            repository.with_read_snapshot(|snapshot| {
                [&target, &peer]
                    .into_iter()
                    .zip([&reviewer, &peer_reviewer])
                    .map(|(change, reviewer)| {
                        let evidence = snapshot.evidence_for_change(&project, &change.id)?;
                        let records = evidence.reviews_for_change(&project, &change.id);
                        for review in &records {
                            let authority = snapshot.authority_for_change(&project, &change.id)?;
                            let turns = review_turns_in(
                                snapshot,
                                &project,
                                &review.session_id,
                                authority.pending_cleanup(&change.id),
                            )?;
                            assert_eq!(
                                review_status(review.result_status(), !turns.is_empty()),
                                "approved"
                            );
                        }
                        let sessions = SessionController::read_in(
                            snapshot,
                            &project,
                            &sdable_core::session::SessionReadScope::Session(reviewer.clone()),
                        )?;
                        Ok((records.len(), sessions.session(reviewer).is_some()))
                    })
                    .collect::<Result<Vec<_>, ErrorInput>>()
            })
        })
    };
    let fault = rusqlite::Connection::open(&path).unwrap();
    fault
        .execute_batch(
            "CREATE TRIGGER reject_session_cleanup_receipt
             BEFORE UPDATE ON change_cleanup_progress
             WHEN EXISTS(SELECT 1 FROM json_each(NEW.completed_json) WHERE value='sessions')
             BEGIN SELECT RAISE(ABORT, 'session cleanup receipt failed'); END;",
        )
        .unwrap();
    let run = |completed: bool| {
        changes.cleanup_using(
            &project,
            &target.id,
            target.revision,
            CleanupKind::Delete,
            || {},
            |step, _, progress| {
                match step {
                    CleanupStep::Sessions => {
                        changes.clear_cleanup_sessions(
                            &controller,
                            &project,
                            &target.id,
                            progress,
                        )?;
                        assert_eq!(read_pairs().unwrap(), [(1, false), (1, true)]);
                    }
                    CleanupStep::Materials => {
                        assert!(completed, "failed Session step must stop cleanup");
                    }
                    _ => {}
                }
                Ok(())
            },
        )
    };

    assert_eq!(read_pairs().unwrap(), [(1, true), (1, true)]);
    let error = run(false).unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("session cleanup receipt failed")
    );
    assert_eq!(read_pairs().unwrap(), [(1, true), (1, true)]);
    fault
        .execute_batch("DROP TRIGGER reject_session_cleanup_receipt")
        .unwrap();
    run(true).unwrap();
    assert_eq!(read_pairs().unwrap(), [(0, false), (1, true)]);
    assert!(controller.read_session(&reviewer).is_err());
    assert!(controller.read_session(&peer_reviewer).is_ok());
}
