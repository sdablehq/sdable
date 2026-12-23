#![cfg(test)]
use super::*;
#[test]
fn explicit_missing_message_roundtrips_and_message_changes_review_identity() {
    let (_, input, _) = proposed();
    let json = serde_json::to_value(&input).unwrap();
    assert_eq!(json.get("commitMessage"), Some(&serde_json::Value::Null));
    let decoded: ReviewInput = serde_json::from_value(json).unwrap();
    assert_eq!(decoded, input);
    let mut changed = input.clone();
    changed.commit_message = Some("fix: review message\n".into());
    assert_ne!(
        semantic_input_digest(&input),
        semantic_input_digest(&changed)
    );
}
pub(super) fn requirements() -> Vec<RequirementRecord> {
    vec![
        serde_json::from_value(serde_json::json!({
            "id":"r1", "changeId":"c", "spec":"proof", "operation":"added",
            "content":"demonstrate the promised behavior", "scenarios":["actual behavior"],
            "contentFingerprint":"requirement:r1"
        }))
        .unwrap(),
    ]
}
pub(super) fn proposed() -> (EvidenceStore, ReviewInput, SessionId) {
    let (p, c, a) = (
        ProjectId::from("p".to_string()),
        ChangeId::from("c".to_string()),
        AttemptId::from("a".to_string()),
    );
    let mut store = EvidenceStore::default();
    store
        .submit_evidence(
            &p,
            &c,
            &a,
            None,
            EvidenceInput {
                summary: "Evidence observation".into(),
                kind: EvidenceKind::Terminal,
                content: "actual output".into(),
            },
            vec![EvidenceBindingInput {
                requirement_key: "r1".into(),
                applicability_rationale: "promise; method; observation; implication".into(),
                limitations: vec![],
            }],
            "basis".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "submit".into(),
        )
        .unwrap();
    let input = store.review_input(&p, &c, &a, "basis", requirements(), 1);
    let session = SessionId::from("reviewer".to_string());
    store
        .begin_review(
            session.clone(),
            ActionExecutionId::from("execution".to_string()),
            "ready:initial".into(),
            input.clone(),
        )
        .unwrap();
    (store, input, session)
}
fn proven(store: &EvidenceStore, input: &ReviewInput) -> bool {
    let mut current = store.review_input(
        &input.project_id,
        &input.change_id,
        &input.attempt_id,
        &input.material_basis,
        input.requirements.clone(),
        input.frozen_definition_revision.unwrap(),
    );
    current.human_review = input.human_review.clone();
    store
        .only_completed_review_fixture(&current)
        .is_some_and(|review| {
            review.result.as_ref().is_some_and(|result| {
                result.codebase.approved && result.verdicts.iter().all(|verdict| verdict.approved)
            })
        })
}

#[test]
fn formal_review_records_code_and_requirement_without_altering_observation_source() {
    let (mut store, input, session) = proposed();
    assert!(!proven(&store, &input));
    store
        .finish_requirement_review_fixture(
            &session,
            &input,
            vec![RequirementVerdict {
                summary: Some("Requirement assessment".into()),
                requirement_key: "r1".into(),
                approved: true,
                reason: "Observed promised behavior".into(),
                evidence_feedback: vec![],
            }],
        )
        .unwrap();
    assert!(proven(&store, &input));
    assert_eq!(
        store.bindings[&input.bindings[0].id].source,
        EvidenceSource::AgentReport
    );
    assert_eq!(store.bindings[&input.bindings[0].id], input.bindings[0]);
    let restored: EvidenceStore =
        serde_json::from_str(&serde_json::to_string(&store).unwrap()).unwrap();
    assert!(proven(&restored, &input));
    store.reviews.get_mut(&session).unwrap().policy_digest = "retired-policy".into();
    assert!(proven(&store, &input));
}

#[test]
fn changed_selected_evidence_or_human_rework_makes_review_inapplicable() {
    let (mut store, input, session) = proposed();
    store
        .finish_requirement_review_fixture(
            &session,
            &input,
            vec![RequirementVerdict {
                summary: Some("Requirement assessment".into()),
                requirement_key: "r1".into(),
                approved: true,
                reason: "Observed promised behavior".into(),
                evidence_feedback: vec![],
            }],
        )
        .unwrap();
    assert!(proven(&store, &input));
    let mut changed = input.clone();
    changed.human_review = Some(crate::authority::review::ReviewDraft {
        candidate_basis: "basis".into(),
        revision: 1,
        draft_version: 0,
        comments: crate::authority::review::ReviewComments {
            observations: Vec::new(),
            overall: "Rework".into(),
            ..Default::default()
        },
    });
    assert!(!proven(&store, &changed));
    store
        .submit_evidence(
            &input.project_id,
            &input.change_id,
            &input.attempt_id,
            None,
            EvidenceInput {
                summary: "Evidence observation".into(),
                kind: EvidenceKind::Text,
                content: "new relevant observation".into(),
            },
            vec![EvidenceBindingInput {
                requirement_key: "r1".into(),
                applicability_rationale: "additional behavior".into(),
                limitations: vec![],
            }],
            "basis".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "new-relevant".into(),
        )
        .unwrap();
    let current = store.review_input(
        &input.project_id,
        &input.change_id,
        &input.attempt_id,
        &input.material_basis,
        input.requirements.clone(),
        input.frozen_definition_revision.unwrap(),
    );
    assert!(!proven(&store, &current));
}

#[test]
fn unselected_observations_do_not_change_review_but_selected_set_does() {
    let (mut store, input, session) = proposed();
    for (command, basis, bindings) in [
        ("unbound", "basis", vec![]),
        (
            "old",
            "old-basis",
            vec![EvidenceBindingInput {
                requirement_key: "r1".into(),
                applicability_rationale: "old".into(),
                limitations: vec![],
            }],
        ),
        (
            "removed",
            "basis",
            vec![EvidenceBindingInput {
                requirement_key: "removed".into(),
                applicability_rationale: "unrelated".into(),
                limitations: vec![],
            }],
        ),
    ] {
        store
            .submit_evidence(
                &input.project_id,
                &input.change_id,
                &input.attempt_id,
                None,
                EvidenceInput {
                    summary: "Evidence observation".into(),
                    kind: EvidenceKind::Text,
                    content: command.into(),
                },
                bindings,
                basis.into(),
                EvidenceProvenance {
                    source: EvidenceSource::AgentReport,
                    source_action_execution: None,
                },
                command.into(),
            )
            .unwrap();
    }
    let current = store.review_input(
        &input.project_id,
        &input.change_id,
        &input.attempt_id,
        "basis",
        requirements(),
        input.frozen_definition_revision.unwrap(),
    );
    assert_eq!(current, input);
    store
        .finish_requirement_review_fixture(
            &session,
            &current,
            vec![RequirementVerdict {
                summary: Some("Requirement assessment".into()),
                requirement_key: "r1".into(),
                approved: true,
                reason: "complete selected set supports requirement".into(),
                evidence_feedback: vec![],
            }],
        )
        .unwrap();
    assert!(proven(&store, &input));
    let normalized = store.review_input(
        &input.project_id,
        &input.change_id,
        &input.attempt_id,
        "basis",
        requirements(),
        input.frozen_definition_revision.unwrap(),
    );
    assert_eq!(store.completed_review_gaps(&normalized), Some(vec![]));
    store
        .submit_evidence(
            &input.project_id,
            &input.change_id,
            &input.attempt_id,
            None,
            EvidenceInput {
                summary: "Evidence observation".into(),
                kind: EvidenceKind::Text,
                content: "new relevant observation".into(),
            },
            vec![EvidenceBindingInput {
                requirement_key: "r1".into(),
                applicability_rationale: "complement".into(),
                limitations: vec![],
            }],
            "basis".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "new-relevant".into(),
        )
        .unwrap();
    assert!(!proven(&store, &input));
    let changed = store.review_input(
        &input.project_id,
        &input.change_id,
        &input.attempt_id,
        "basis",
        requirements(),
        input.frozen_definition_revision.unwrap(),
    );
    assert_eq!(store.completed_review_gaps(&changed), None);
    let reviewer = SessionId::from("joint-new".to_string());
    store
        .begin_review(
            reviewer.clone(),
            ActionExecutionId::from("new".to_string()),
            "ready:changed".into(),
            changed.clone(),
        )
        .unwrap();
    store
        .finish_requirement_review_fixture(
            &reviewer,
            &changed,
            vec![RequirementVerdict {
                summary: Some("Requirement assessment".into()),
                requirement_key: "r1".into(),
                approved: false,
                reason: "one shared gap".into(),
                evidence_feedback: vec![],
            }],
        )
        .unwrap();
    assert_eq!(
        store.completed_review_gaps(&changed),
        Some(vec!["one shared gap".into()])
    );
}
#[test]
fn cached_review_keeps_unbound_requirement_gap() {
    let (mut store, mut input, session) = proposed();
    let mut missing = requirements().remove(0);
    missing.id = crate::authority::RequirementId::from("r2".to_string());
    input.requirements.push(missing);
    store.reviews.get_mut(&session).unwrap().input = input.clone();
    store
        .finish_requirement_review_fixture(
            &session,
            &input,
            vec![
                RequirementVerdict {
                    summary: Some("Requirement assessment".into()),
                    requirement_key: "r1".into(),
                    approved: true,
                    reason: "r1 has complete support".into(),
                    evidence_feedback: vec![],
                },
                RequirementVerdict {
                    summary: Some("Requirement assessment".into()),
                    requirement_key: "r2".into(),
                    approved: false,
                    reason: "Requirement r2 has no selected current-material evidence".into(),
                    evidence_feedback: vec![],
                },
            ],
        )
        .unwrap();
    let current = store.review_input(
        &input.project_id,
        &input.change_id,
        &input.attempt_id,
        &input.material_basis,
        input.requirements.clone(),
        input.frozen_definition_revision.unwrap(),
    );
    let expected = Some(vec![
        "Requirement r2 has no selected current-material evidence".to_string(),
    ]);
    assert_eq!(store.completed_review_gaps(&current), expected);
}

#[test]
fn review_request_identity_is_immutable_and_duplicate_begin_preserves_outcome() {
    let (mut store, input, session) = proposed();
    let initial = store.review_for_session(&session).unwrap().clone();
    let request = initial.ready_request_id.clone().unwrap();
    store
        .begin_review(
            session.clone(),
            initial.execution_id.clone(),
            request.clone(),
            input.clone(),
        )
        .unwrap();
    store.fail_review_error(
        &session,
        &ErrorScope::named("agentToolFailed").message("transport interrupted"),
    );
    let mut retry_input = input.clone();
    retry_input.preview_context = Some(ReviewPreviewContext {
        availability: ReviewPreviewAvailability::Available,
        reason: None,
        diagnostic: None,
        services: vec![],
        project_services: None,
        selection: None,
    });
    store
        .begin_review(
            session.clone(),
            initial.execution_id.clone(),
            request.clone(),
            retry_input,
        )
        .unwrap();
    assert_eq!(
        store.review_for_session(&session).unwrap().input,
        initial.input
    );
    assert_eq!(
        store
            .review_for_session(&session)
            .unwrap()
            .failure
            .as_deref(),
        Some("transport interrupted")
    );
    let mut different = input.clone();
    different.material_basis = "changed".into();
    assert!(
        store
            .begin_review(
                session.clone(),
                initial.execution_id.clone(),
                request.clone(),
                different
            )
            .is_err()
    );
    assert!(
        store
            .begin_review(
                session.clone(),
                initial.execution_id.clone(),
                "other-request".into(),
                input.clone()
            )
            .is_err()
    );
    assert!(
        store
            .begin_review(
                "second-reviewer".to_string().into(),
                initial.execution_id,
                request.clone(),
                input
            )
            .is_err()
    );
    assert_eq!(
        store.review_for_ready_request(&request).unwrap().session_id,
        session
    );
    assert_eq!(store.reviews.len(), 1);
}

#[test]
fn accepted_conclusions_retry_without_rewriting_and_conflicts_or_stale_input_fail() {
    let (mut store, input, session) = proposed();
    let verdicts = vec![RequirementVerdict {
        summary: Some("Requirement assessment".into()),
        requirement_key: "r1".into(),
        approved: true,
        reason: "Actual observation supports the promise".into(),
        evidence_feedback: vec![],
    }];
    store
        .finish_requirement_review_fixture(&session, &input, verdicts.clone())
        .unwrap();
    let accepted = serde_json::to_value(&store).unwrap();
    let current = store.review_input(
        &input.project_id,
        &input.change_id,
        &input.attempt_id,
        &input.material_basis,
        input.requirements.clone(),
        input.frozen_definition_revision.unwrap(),
    );
    store
        .finish_requirement_review_fixture(&session, &current, verdicts.clone())
        .unwrap();
    assert_eq!(
        store.completed_review_gaps_for_session(&session, &current),
        Some(vec![])
    );
    assert_eq!(
        store.completed_review_gaps_for_session(&"unrelated-reviewer".to_string().into(), &current),
        None
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), accepted);
    let mut conflicting = verdicts.clone();
    conflicting[0].reason = "Different conclusion".into();
    assert!(
        store
            .finish_requirement_review_fixture(&session, &current, conflicting)
            .is_err()
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), accepted);
    store.fail_review_error(
        &session,
        &ErrorScope::named("agentToolFailed").message("late transport failure"),
    );
    assert!(
        store
            .review_for_session(&session)
            .unwrap()
            .failure
            .is_none()
    );
    let mut changed = current.clone();
    changed.requirements[0].content = "Changed promise".into();
    assert!(
        store
            .finish_requirement_review_fixture(&session, &changed, verdicts.clone())
            .is_err()
    );
    let mut rework = store.review_input(
        &input.project_id,
        &input.change_id,
        &input.attempt_id,
        &input.material_basis,
        input.requirements,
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
    assert!(
        store
            .finish_requirement_review_fixture(&session, &rework, verdicts)
            .is_err()
    );
}
