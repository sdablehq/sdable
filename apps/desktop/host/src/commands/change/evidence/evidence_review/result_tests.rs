#![cfg(test)]
use super::*;
use sdable_core::evidence::review::{CodebaseVerdict, RequirementVerdict, ReviewResult};
use sdable_core::evidence::{
    EvidenceBindingInput, EvidenceInput, EvidenceKind, EvidenceProvenance, EvidenceSource,
    EvidenceStore,
};
use sdable_core::session::SessionId;

pub(super) fn fixture() -> (EvidenceStore, ReviewInput, SessionId) {
    fixture_for(&sdable_core::authority::ChangeId::from("c".to_string()))
}

pub(super) fn fixture_for(
    change: &sdable_core::authority::ChangeId,
) -> (EvidenceStore, ReviewInput, SessionId) {
    let (project, change, attempt) = (
        ProjectId::from("p".to_string()),
        change.clone(),
        sdable_core::authority::AttemptId::from("a".to_string()),
    );
    let mut store = EvidenceStore::default();
    store
        .submit_evidence(
            &project,
            &change,
            &attempt,
            None,
            EvidenceInput {
                summary: "Observed result; native and live Agent scope remains explicit".into(),
                kind: EvidenceKind::Terminal,
                content: "observed startup output".into(),
            },
            vec![EvidenceBindingInput {
                requirement_key: "r".into(),
                applicability_rationale: "actual behavior was observed".into(),
                limitations: vec![],
            }],
            "basis".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "observe".into(),
        )
        .unwrap();
    let requirements = vec![serde_json::from_value(serde_json::json!({
        "id":"r","changeId":change,"spec":"startup","operation":"added",
        "content":"Startup recovers after interruption","scenarios":["restart"],"contentFingerprint":"r"
    })).unwrap()];
    let input = store.review_input(&project, &change, &attempt, "basis", requirements, 1);
    let session = SessionId::from("review".to_string());
    store
        .begin_review(
            session.clone(),
            sdable_core::action::ActionExecutionId::from("execution".to_string()),
            "request".into(),
            input.clone(),
        )
        .unwrap();
    (store, input, session)
}

pub(super) fn verdict(approved: bool) -> Vec<RequirementVerdict> {
    vec![RequirementVerdict {
        summary: Some("Scoped Requirement review conclusion".into()),
        requirement_key: "r".into(),
        approved,
        reason: if approved {
            "Observed startup and interruption recovery"
        } else {
            "The restart Scenario still needs an observed recovery after interruption"
        }
        .into(),
        evidence_feedback: vec![],
    }]
}

pub(super) fn result(approved: bool) -> ReviewResult {
    ReviewResult {
        codebase: CodebaseVerdict {
            summary: Some("Scoped code review conclusion".into()),
            approved,
            reason: if approved {
                "Code implements the scoped change"
            } else {
                "The scoped implementation needs correction"
            }
            .into(),
        },
        verdicts: verdict(approved),
    }
}

pub(super) fn current(store: &EvidenceStore, input: &ReviewInput) -> ReviewInput {
    store.review_input(
        &input.project_id,
        &input.change_id,
        &input.attempt_id,
        &input.material_basis,
        input.requirements.clone(),
        input.frozen_definition_revision.unwrap(),
    )
}

pub(super) fn change(input: &ReviewInput) -> ChangeRecord {
    serde_json::from_value(serde_json::json!({"id":input.change_id,"projectId":input.project_id,
        "title":"Startup","stage":sdable_core::authority::Stage::Running,"revision":1,"attemptId":input.attempt_id,"requirements":input.requirements,
        "frozenDefinition": {
            "revision": input.frozen_definition_revision.unwrap(),
            "destinationRef": "main", "destinationHead": "fixture-head",
            "semanticFingerprint": "fixture-definition", "specKeys": [],
            "requirementKeys": input.requirements.iter().map(|requirement| requirement.id.as_str()).collect::<Vec<_>>(),
            "principleKeys": []
        }
    })).unwrap()
}

pub(super) fn execution() -> sdable_core::action::ActionExecution {
    use sdable_core::action::*;
    let definition = ActionDefinition::registered(ActionKey::ImplementChange);
    let mut value: ActionExecution = serde_json::from_value(serde_json::json!({
        "id":"execution","projectId":"p","changeId":"c","attemptId":"a","sessionId":"worker",
        "domain":definition.domain,"actor":{"kind":"human"},"kind":"implementChange","title":"Implement",
        "presentation":definition.presentation,"status":"active","startedAtMs":1,"updatedAtMs":1,
        "deadlineAtMs":1000,"steps":[],"revision":0,"resultSourceTurnId":null
    })).unwrap();
    value.steps = definition
        .steps
        .iter()
        .map(|key| ActionStep {
            key: (*key).into(),
            status: ActionStepStatus::Active,
            ..Default::default()
        })
        .collect();
    value
}

#[test]
fn persisted_verdicts_survive_transport_failure_and_keep_the_exact_review_reference() {
    for approved in [false, true] {
        let (mut store, input, session) = fixture();
        store
            .finish_review_result(&session, &input, result(approved))
            .unwrap();
        let failure =
            ErrorScope::named("agentTurnFailed").message("connection closed after tool commit");
        let outcome = settle_result(
            &store,
            &session,
            &current(&store, &input),
            Err(failure.into()),
        )
        .unwrap();
        assert_eq!(outcome.codebase.approved, approved);
        let receipt = serde_json::to_value(outcome.review).unwrap();
        assert_eq!(receipt["reviewSessionId"], session.as_str());
        assert_eq!(receipt["codebase"]["approved"], approved);
        assert_eq!(receipt["verdicts"][0]["approved"], approved);
        assert_eq!(
            receipt["verdicts"][0]["reason"],
            verdict(approved)[0].reason
        );
        assert!(
            store
                .review_for_session(&session)
                .unwrap()
                .failure
                .is_none()
        );
    }
}

#[test]
fn old_policy_ready_settlement_reuses_positive_code_and_requirement_rejections() {
    for (code, requirement) in [(true, true), (false, true), (true, false)] {
        let (mut store, input, session) = fixture();
        let mut result = result(code);
        result.verdicts[0].approved = requirement;
        store
            .finish_review_result(&session, &input, result)
            .unwrap();
        let mut stored = serde_json::to_value(&store).unwrap();
        stored["reviews"][session.as_str()]["policyDigest"] = "prior-policy".into();
        let store: EvidenceStore = serde_json::from_value(stored.clone()).unwrap();
        let current = current(&store, &input);
        let work = sdable_core::work_storage::FixtureDomains {
            evidence: store.clone(),
            ..Default::default()
        };
        assert_eq!(
            sdable_core::work_storage::ReviewSelection::new(
                &work.actions,
                &work.evidence,
                &work.candidates
            )
            .completed_review_for_input(&change(&input), &current)
            .unwrap()
            .unwrap()
            .session_id,
            session
        );
        let outcome = settle_result(&store, &session, &current, Ok(())).unwrap();
        assert_eq!(outcome.codebase.approved, code);
        let receipt = serde_json::to_value(outcome.review).unwrap();
        assert_eq!(receipt["policyDigest"], "prior-policy");
        assert_eq!(receipt["verdicts"][0]["approved"], requirement);
        assert_eq!(serde_json::to_value(store).unwrap(), stored);
    }
}

#[test]
fn zero_requirement_and_unbound_requirement_still_have_complete_codebase_results() {
    for keep_requirement in [false, true] {
        let (_, mut input, session) = fixture();
        input.evidence.clear();
        input.bindings.clear();
        if !keep_requirement {
            input.requirements.clear();
        }
        let mut store = EvidenceStore::default();
        store
            .begin_review(
                session.clone(),
                sdable_core::action::ActionExecutionId::from("execution".to_string()),
                "request".into(),
                input.clone(),
            )
            .unwrap();
        let mut assessment = result(true);
        assessment.verdicts = if keep_requirement {
            verdict(false)
        } else {
            vec![]
        };
        store
            .finish_review_result(&session, &input, assessment)
            .unwrap();
        let settled = settle_result(&store, &session, &input, Ok(())).unwrap();
        assert!(settled.codebase.approved);
        let receipt = serde_json::to_value(settled.review).unwrap();
        assert_eq!(receipt["codebase"]["approved"], true);
        assert_eq!(
            receipt["verdicts"].as_array().unwrap().len(),
            usize::from(keep_requirement)
        );
        if keep_requirement {
            assert_eq!(receipt["verdicts"][0]["approved"], false);
        }
    }
}

#[test]
fn a_completed_provider_turn_without_a_formal_result_fails_instead_of_requesting_evidence() {
    let (store, input, session) = fixture();
    let error = settle_result(&store, &session, &input, Ok(()))
        .err()
        .unwrap();
    let error = error.find_source::<ScopedError>().unwrap();
    assert_eq!(
        error.code,
        ErrorScope::named("evidenceReviewResultMissing")
            .descriptor()
            .code
    );
    assert!(store.review_for_session(&session).unwrap().result.is_none());
}

#[test]
fn missing_result_recovers_the_unresolved_submission_rejection() {
    let (mut store, input, session) = fixture();
    let mut rejection =
        ErrorScope::named("evidenceReviewInvalidResult").rejection("missing requirement verdict");
    rejection.context["turnId"] = serde_json::json!("turn:review");
    rejection.context["ordinaryRejection"] = serde_json::json!(true);
    let identity = rejection.error_id().unwrap().to_owned();
    store.fail_review_error(&session, &rejection);
    let error = settle_result(&store, &session, &input, Ok(()))
        .err()
        .unwrap();
    assert!(error.is_rejection());
    let original = error.find_source::<ScopedError>().unwrap();
    assert_eq!(original.error_id(), Some(identity.as_str()));
    assert_eq!(
        original.diagnostic_data()["context"]["turnId"],
        "turn:review"
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Test-only fixture constructs historical or faulted receipts to exercise the production owner boundary"
)]
fn provider_failure_reaches_ready_without_becoming_a_semantic_rejection() {
    use sdable_core::action::{ActionStatus, ActionStore, ready_request::ReadyRequestStatus};
    let (store, input, session) = fixture();
    let mut producer = ErrorScope::named("agentTurnFailed").message("review transport failed");
    producer.handling_failed(ErrorScope::named("errorHandlingFailed").message("disconnect failed"));
    let error = settle_result(&store, &session, &input, Err(producer.clone().into()))
        .err()
        .unwrap();
    let mut actions = ActionStore::default();
    let execution = actions.put(execution()).unwrap();
    // These attempts target the same round. Keep its receipt across retries.
    use sdable_core::work_round::{RoundStore, WorkReport, WorkRound};
    let mut rounds = RoundStore::default();
    rounds
        .put_round(WorkRound::new(
            execution.change_id.clone().unwrap(),
            execution.attempt_id.clone().unwrap(),
            0,
            SessionId::from("worker".to_string()),
            2,
        ))
        .unwrap();
    let report = WorkReport {
        author_summary: "Test fixture".into(),
        verification: "Test fixture".into(),
        unresolved_gaps: "Test fixture".into(),
    };
    actions
        .submit_work_round_submission(
            &mut rounds,
            &execution.id,
            "first",
            &SessionId::from("worker".to_string()),
            &sdable_core::session::TurnId::from("worker-turn".to_string()),
            "test: fixture",
            &report,
            2,
        )
        .unwrap();
    let receipt = actions
        .finish_submission(&execution.id, "first", Err(error), 3)
        .unwrap();
    assert_eq!(receipt.status, ReadyRequestStatus::Failed);
    let diagnostic = receipt.result.as_ref().unwrap();
    assert_eq!(diagnostic["code"], producer.code.get());
    assert_eq!(diagnostic["data"]["errorId"], producer.error_id().unwrap());
    assert_eq!(
        diagnostic["data"]["handlingErrors"][0]["data"]["technicalDetail"],
        "disconnect failed"
    );
    assert!(diagnostic.get("gaps").is_none());
    assert_eq!(
        actions.execution(&execution.id).unwrap().status,
        ActionStatus::Active
    );
    assert!(
        !actions
            .submit_work_round_submission(
                &mut rounds,
                &execution.id,
                "first",
                &SessionId::from("worker".to_string()),
                &sdable_core::session::TurnId::from("worker-turn".to_string()),
                "test: fixture",
                &report,
                4,
            )
            .unwrap()
            .1
    );
    assert!(
        actions
            .submit_work_round_submission(
                &mut rounds,
                &execution.id,
                "second",
                &SessionId::from("worker".to_string()),
                &sdable_core::session::TurnId::from("worker-turn".to_string()),
                "test: fixture",
                &report,
                5,
            )
            .is_err()
    );
}

#[test]
fn changed_material_rejects_a_saved_result_but_keeps_its_historical_verdict() {
    let (mut store, input, session) = fixture();
    store
        .finish_review_result(&session, &input, result(true))
        .unwrap();
    let mut changed = current(&store, &input);
    changed.material_basis = "new-basis".into();
    let error = settle_result(&store, &session, &changed, Ok(()))
        .err()
        .unwrap();
    assert_eq!(
        error.find_source::<ScopedError>().unwrap().code,
        ErrorScope::named("evidenceReviewStale").descriptor().code
    );
    assert!(
        store
            .review_for_session(&session)
            .unwrap()
            .requirement_verdicts()
            .unwrap()[0]
            .approved
    );
}

#[test]
fn negative_formal_review_is_readable_and_reused_only_for_exact_commit_message() {
    let (store, mut input, session) = fixture();
    let message = "feat(core)!: 完整交付\n\n正文\n\nBREAKING CHANGE: 原接口移除\n";
    input.commit_message = Some(message.into());
    let mut stored = serde_json::to_value(store).unwrap();
    stored["reviews"][session.as_str()]["input"]["commitMessage"] = message.into();
    let mut store: EvidenceStore = serde_json::from_value(stored).unwrap();
    store
        .finish_review_result(&session, &input, result(false))
        .unwrap();
    let work = sdable_core::work_storage::FixtureDomains {
        evidence: store.clone(),
        ..Default::default()
    };
    let exact = sdable_core::work_storage::ReviewSelection::new(
        &work.actions,
        &work.evidence,
        &work.candidates,
    )
    .completed_review_for_input(&change(&input), &input)
    .unwrap()
    .unwrap();
    assert_eq!(exact.session_id, session);
    let verdict = settle_result(&store, &session, &input, Ok(())).unwrap();
    assert!(!verdict.codebase.approved);
    assert_eq!(
        verdict.codebase.reason,
        "The scoped implementation needs correction"
    );
    let mut changed = input.clone();
    changed.commit_message = Some("fix: a different message\n".into());
    assert!(
        sdable_core::work_storage::ReviewSelection::new(
            &work.actions,
            &work.evidence,
            &work.candidates
        )
        .completed_review_for_input(&change(&changed), &changed)
        .unwrap()
        .is_none()
    );
    assert!(settle_result(&store, &session, &changed, Ok(())).is_err());
}
