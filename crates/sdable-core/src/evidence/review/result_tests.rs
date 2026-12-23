#![cfg(test)]
use super::tests::{proposed, requirements};
use super::*;

#[test]
fn persisted_status_keeps_saved_conclusions_despite_late_failure() {
    let (mut store, input, session) = proposed();
    assert_eq!(
        store.review_for_session(&session).unwrap().result_status(),
        ReviewResultStatus::Pending
    );
    store
        .finish_requirement_review_fixture(
            &session,
            &input,
            vec![RequirementVerdict {
                summary: Some("Requirement assessment".into()),
                requirement_key: "r1".into(),
                approved: true,
                reason: "The observed behavior proves this promise.".into(),
                evidence_feedback: vec![],
            }],
        )
        .unwrap();
    let review = store.reviews.get_mut(&session).unwrap();
    review.failure = Some("Late transport failure".into());
    assert_eq!(review.result_status(), ReviewResultStatus::Approved);
    assert!(review.gaps().is_empty());
    assert_eq!(review.result_status(), ReviewResultStatus::Approved);
    review.verdicts = None;
    review.result = None;
    assert_eq!(review.result_status(), ReviewResultStatus::Failed);
}

fn pair() -> (EvidenceStore, ReviewInput, SessionId) {
    let (mut store, mut input, session) = proposed();
    let mut second = requirements().remove(0);
    second.id = "r2".to_string().into();
    input.requirements.push(second);
    store
        .submit_evidence(
            &input.project_id,
            &input.change_id,
            &input.attempt_id,
            None,
            EvidenceInput {
                summary: "Evidence observation".into(),
                kind: EvidenceKind::Text,
                content: "second behavior observed".into(),
            },
            vec![EvidenceBindingInput {
                requirement_key: "r2".into(),
                applicability_rationale: "second behavior".into(),
                limitations: vec![],
            }],
            input.material_basis.clone(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "second".into(),
        )
        .unwrap();
    input = store.review_input(
        &input.project_id,
        &input.change_id,
        &input.attempt_id,
        &input.material_basis,
        input.requirements,
        input.frozen_definition_revision.unwrap(),
    );
    input.preview_context = Some(ReviewPreviewContext {
        availability: ReviewPreviewAvailability::Unavailable,
        reason: Some("No selected Preview service".into()),
        diagnostic: None,
        services: vec![],
        project_services: None,
        selection: None,
    });
    store.reviews.get_mut(&session).unwrap().input = input.clone();
    (store, input, session)
}

fn conclusions() -> Vec<RequirementVerdict> {
    vec![
        RequirementVerdict {
            summary: Some("Requirement assessment".into()),
            requirement_key: "r1".into(),
            approved: true,
            reason: "observed first behavior".into(),
            evidence_feedback: vec![],
        },
        RequirementVerdict {
            summary: Some("Requirement assessment".into()),
            requirement_key: "r2".into(),
            approved: false,
            reason: "recovery observation missing".into(),
            evidence_feedback: vec![],
        },
    ]
}

#[test]
fn complete_results_are_atomic_correctable_and_order_independent() {
    let (mut store, input, session) = pair();
    let before = serde_json::to_value(&store).unwrap();
    let mut empty_reason = conclusions();
    empty_reason[1].reason = "  ".into();
    let mut forged = conclusions();
    forged[1].requirement_key = "outside".into();
    for invalid in [
        vec![],
        vec![conclusions()[0].clone()],
        vec![conclusions()[0].clone(); 2],
        empty_reason,
        forged,
    ] {
        let error = store
            .finish_requirement_review_fixture(&session, &input, invalid)
            .unwrap_err();
        assert_eq!(
            error.code,
            ErrorScope::named("evidenceReviewInvalidResult")
                .descriptor()
                .code
        );
        assert_eq!(serde_json::to_value(&store).unwrap(), before);
    }
    for invalid in [
        serde_json::json!({"requirementKey":"r1","approved":true,"reason":"yes","admission":"agentReviewed"}),
        serde_json::json!({"requirementKey":"r1","approved":"true","reason":"yes"}),
    ] {
        assert!(serde_json::from_value::<RequirementVerdict>(invalid).is_err());
    }
    let saved = store
        .finish_requirement_review_fixture(&session, &input, conclusions())
        .unwrap();
    assert_eq!(saved.requirement_verdicts(), Some(conclusions()));
    assert_eq!(saved.gaps(), vec!["recovery observation missing"]);
    let committed = serde_json::to_value(&store).unwrap();
    let current = store.review_input(
        &input.project_id,
        &input.change_id,
        &input.attempt_id,
        &input.material_basis,
        input.requirements.clone(),
        input.frozen_definition_revision.unwrap(),
    );
    let mut reversed = conclusions();
    reversed.reverse();
    let repeated = store
        .finish_requirement_review_fixture(&session, &current, reversed)
        .unwrap();
    assert_eq!(
        serde_json::to_value(repeated).unwrap(),
        serde_json::to_value(&saved).unwrap()
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), committed);
    let mut conflicting = conclusions();
    conflicting[1].approved = true;
    let error = store
        .finish_requirement_review_fixture(&session, &current, conflicting)
        .unwrap_err();
    assert_eq!(
        error.code,
        ErrorScope::named("evidenceReviewConflict")
            .descriptor()
            .code
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), committed);
    let transport =
        ErrorScope::named("evidenceReviewResultMissing").message("connection closed after save");
    store.fail_review_error(&session, &transport);
    assert_eq!(serde_json::to_value(&store).unwrap(), committed);
}

#[test]
fn feedback_stays_on_its_selected_requirement_binding_and_retries_in_any_order() {
    let (mut store, mut input, _) = proposed();
    let mut second = requirements().remove(0);
    second.id = "r2".to_string().into();
    input.requirements.push(second);
    let shared = store
        .submit_evidence(
            &input.project_id,
            &input.change_id,
            &input.attempt_id,
            None,
            EvidenceInput {
                summary: "Evidence observation".into(),
                kind: EvidenceKind::Text,
                content: "one observation supports both promises".into(),
            },
            vec![
                EvidenceBindingInput {
                    requirement_key: "r1".into(),
                    applicability_rationale: "first promise".into(),
                    limitations: vec![],
                },
                EvidenceBindingInput {
                    requirement_key: "r2".into(),
                    applicability_rationale: "second promise".into(),
                    limitations: vec![],
                },
            ],
            input.material_basis.clone(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "shared-observation".into(),
        )
        .unwrap();
    let input = store.review_input(
        &input.project_id,
        &input.change_id,
        &input.attempt_id,
        &input.material_basis,
        input.requirements,
        input.frozen_definition_revision.unwrap(),
    );
    let reviewer = SessionId::from("reviewer:feedback".to_string());
    store
        .begin_review(
            reviewer.clone(),
            ActionExecutionId::from("execution:feedback".to_string()),
            "ready:feedback".into(),
            input.clone(),
        )
        .unwrap();
    let original = input
        .bindings
        .iter()
        .find(|binding| binding.evidence_id != shared.evidence.id)
        .unwrap()
        .id
        .clone();
    let r1_shared = shared.bindings[0].id.clone();
    let r2_shared = shared.bindings[1].id.clone();
    assert_eq!(
        shared.bindings[0].evidence_id,
        shared.bindings[1].evidence_id
    );
    let feedback = |binding_id, reason: &str| BindingFeedback {
        binding_id,
        reason: reason.into(),
    };
    let valid = ReviewResult {
        codebase: CodebaseVerdict {
            summary: Some("Codebase assessment".into()),
            approved: true,
            reason: "Codebase can proceed".into(),
        },
        verdicts: vec![
            RequirementVerdict {
                summary: Some("Requirement assessment".into()),
                requirement_key: "r2".into(),
                approved: false,
                reason: "Second promise remains limited".into(),
                evidence_feedback: vec![feedback(r2_shared.clone(), "r2-specific limit")],
            },
            RequirementVerdict {
                summary: Some("Requirement assessment".into()),
                requirement_key: "r1".into(),
                approved: true,
                reason: "Two observations support r1".into(),
                evidence_feedback: vec![
                    feedback(r1_shared.clone(), "r1-specific observation"),
                    feedback(original.clone(), "original observation"),
                ],
            },
        ],
    };
    let before = serde_json::to_value(&store).unwrap();
    for invalid in [
        feedback(r2_shared.clone(), "cross-R"),
        feedback("binding:unknown".to_string().into(), "not selected"),
    ] {
        let mut attempt = valid.clone();
        attempt.verdicts[1].evidence_feedback.push(invalid);
        assert!(
            store
                .finish_review_result(&reviewer, &input, attempt)
                .is_err()
        );
        assert_eq!(serde_json::to_value(&store).unwrap(), before);
    }
    let mut duplicate = valid.clone();
    duplicate.verdicts[1]
        .evidence_feedback
        .push(feedback(original.clone(), "duplicate"));
    assert!(
        store
            .finish_review_result(&reviewer, &input, duplicate)
            .is_err()
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), before);
    let mut empty_reason = valid.clone();
    empty_reason.verdicts[1].evidence_feedback[0].reason = " ".into();
    assert!(
        store
            .finish_review_result(&reviewer, &input, empty_reason)
            .is_err()
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), before);
    let saved = store
        .finish_review_result(&reviewer, &input, valid.clone())
        .unwrap();
    let result = saved.result.as_ref().unwrap();
    assert_eq!(result.verdicts[0].requirement_key, "r1");
    assert_eq!(result.verdicts[1].requirement_key, "r2");
    assert_eq!(
        result.verdicts[0]
            .evidence_feedback
            .iter()
            .map(|feedback| feedback.binding_id.clone())
            .collect::<Vec<_>>(),
        vec![original.clone(), r1_shared.clone()]
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
    );
    assert_eq!(
        result.verdicts[1].evidence_feedback[0].binding_id,
        r2_shared
    );
    assert_eq!(
        result.verdicts[1].evidence_feedback[0].reason,
        "r2-specific limit"
    );
    assert_eq!(
        result.verdicts[0]
            .evidence_feedback
            .iter()
            .find(|feedback| feedback.binding_id == r1_shared)
            .unwrap()
            .reason,
        "r1-specific observation"
    );
    let committed = serde_json::to_value(&store).unwrap();
    let mut reordered = valid.clone();
    reordered.verdicts.reverse();
    reordered.verdicts[0].evidence_feedback.reverse();
    assert_eq!(
        store
            .finish_review_result(&reviewer, &input, reordered)
            .unwrap()
            .result,
        saved.result
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), committed);
    let mut conflicting = valid;
    conflicting.verdicts[0].evidence_feedback[0].reason = "changed opinion".into();
    assert!(
        store
            .finish_review_result(&reviewer, &input, conflicting)
            .is_err()
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), committed);
}

#[test]
fn zero_requirements_still_save_a_complete_codebase_result() {
    let (mut store, old_input, _) = proposed();
    let input = store.review_input(
        &old_input.project_id,
        &old_input.change_id,
        &old_input.attempt_id,
        &old_input.material_basis,
        vec![],
        old_input.frozen_definition_revision.unwrap(),
    );
    let reviewer = SessionId::from("reviewer:zero-r".to_string());
    store
        .begin_review(
            reviewer.clone(),
            ActionExecutionId::from("execution:zero-r".to_string()),
            "ready:zero-r".into(),
            input.clone(),
        )
        .unwrap();
    assert!(serde_json::from_value::<ReviewResult>(serde_json::json!({"verdicts":[]})).is_err());
    assert!(
        serde_json::from_value::<ReviewResult>(
            serde_json::json!({"codebase":{"approved":"true","reason":"yes"},"verdicts":[]})
        )
        .is_err()
    );
    let before = serde_json::to_value(&store).unwrap();
    assert!(
        store
            .finish_review_result(
                &reviewer,
                &input,
                ReviewResult {
                    codebase: CodebaseVerdict {
                        summary: Some("Codebase assessment".into()),
                        approved: true,
                        reason: " ".into()
                    },
                    verdicts: vec![],
                }
            )
            .is_err()
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), before);
    let saved = store
        .finish_review_result(
            &reviewer,
            &input,
            ReviewResult {
                codebase: CodebaseVerdict {
                    summary: Some("Codebase assessment".into()),
                    approved: true,
                    reason: "Codebase reviewed without requirements".into(),
                },
                verdicts: vec![],
            },
        )
        .unwrap();
    assert_eq!(saved.result.as_ref().unwrap().verdicts, vec![]);
    assert!(saved.result.as_ref().unwrap().codebase.approved);
    assert_eq!(saved.result_status(), ReviewResultStatus::Approved);
}

#[test]
fn preview_and_policy_changes_preserve_completed_results_while_material_still_gates() {
    let (mut store, input, session) = pair();
    let review = store
        .finish_requirement_review_fixture(&session, &input, conclusions())
        .unwrap();
    let mut current = store.review_input(
        &input.project_id,
        &input.change_id,
        &input.attempt_id,
        &input.material_basis,
        input.requirements.clone(),
        input.frozen_definition_revision.unwrap(),
    );
    current.preview_context = Some(ReviewPreviewContext {
        availability: ReviewPreviewAvailability::Available,
        reason: None,
        diagnostic: None,
        services: vec![],
        project_services: None,
        selection: None,
    });
    assert!(store.review_is_applicable(&review, &current));
    assert_eq!(
        store
            .only_completed_review_fixture(&current)
            .unwrap()
            .input
            .preview_context,
        input.preview_context
    );
    current.material_basis = "changed".into();
    assert!(!store.review_input_is_current(&review, &current));
    assert!(
        store
            .finish_requirement_review_fixture(&session, &current, conclusions())
            .is_err()
    );
    current.material_basis = input.material_basis.clone();
    let mut retired = review.clone();
    retired.policy_digest = "old-policy".into();
    assert!(store.review_is_applicable(&retired, &current));
    let mut rework = store.review_input(
        &input.project_id,
        &input.change_id,
        &input.attempt_id,
        &input.material_basis,
        input.requirements.clone(),
        input.frozen_definition_revision.unwrap(),
    );
    rework.human_review = Some(crate::authority::review::ReviewDraft {
        candidate_basis: rework.material_basis.clone(),
        revision: 1,
        draft_version: 0,
        comments: crate::authority::review::ReviewComments {
            observations: Vec::new(),
            overall: "Rework".into(),
            ..Default::default()
        },
    });
    assert!(!store.review_is_applicable(&review, &rework));
    assert!(
        store
            .finish_requirement_review_fixture(&session, &rework, conclusions())
            .is_err()
    );
}

#[test]
fn failed_review_preserves_original_error_identity_and_scope_bound_history() {
    let (mut store, input, session) = proposed();
    let error = ErrorScope::named("evidenceReviewResultMissing")
        .source(std::io::Error::other("transport unavailable"));
    store.fail_review_error(&session, &error);
    let saved = store.review_for_session(&session).unwrap();
    assert_eq!(
        saved.failure_diagnostic.as_ref().unwrap()["data"]["errorId"],
        error.diagnostic_data()["errorId"]
    );
    assert!(store.review_input_is_current(saved, &input));
    assert!(!store.review_is_applicable(saved, &input));
    assert_eq!(
        store
            .reviews_for_change(&input.project_id, &input.change_id)
            .len(),
        1
    );
    assert!(
        store
            .reviews_for_change(&"other".to_string().into(), &input.change_id)
            .is_empty()
    );
    assert!(
        store
            .reviews_for_change(&input.project_id, &"other".to_string().into())
            .is_empty()
    );
}

#[test]
fn formal_summaries_are_atomic_and_conflict_checked() {
    let (mut store, input, session) = pair();
    let result = ReviewResult {
        codebase: CodebaseVerdict {
            approved: true,
            summary: Some("  代码无阻断；原生待验。  ".into()),
            reason: "full reasoning".into(),
        },
        verdicts: conclusions(),
    };
    let before = serde_json::to_value(&store).unwrap();
    for summary in [
        None,
        Some(" ".into()),
        Some("a\nb".into()),
        Some("x".repeat(161)),
    ] {
        let mut invalid = result.clone();
        invalid.verdicts[0].summary = summary;
        let error = store
            .finish_review_result(&session, &input, invalid)
            .unwrap_err();
        let error = crate::error::ErrorInput::from(error);
        assert!(error.find_source::<EvidenceError>().is_some());
        assert!(error.is_rejection());
        assert_eq!(serde_json::to_value(&store).unwrap(), before);
    }
    let accepted = store
        .finish_review_result(&session, &input, result.clone())
        .unwrap();
    assert_eq!(
        accepted
            .result
            .as_ref()
            .unwrap()
            .codebase
            .summary
            .as_deref(),
        Some("代码无阻断；原生待验。")
    );
    assert_eq!(
        store
            .finish_review_result(&session, &input, result.clone())
            .unwrap()
            .result,
        accepted.result
    );
    let mut changed = result;
    changed.verdicts[0].summary = Some("Different short decision".into());
    assert!(
        store
            .finish_review_result(&session, &input, changed)
            .is_err()
    );
}
