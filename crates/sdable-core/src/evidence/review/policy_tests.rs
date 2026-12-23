#![cfg(test)]
use super::tests::proposed;
use super::*;

fn result(code: bool, requirement: bool) -> ReviewResult {
    ReviewResult {
        codebase: CodebaseVerdict {
            summary: Some("Scoped code conclusion".into()),
            approved: code,
            reason: "Code conclusion with original limitations".into(),
        },
        verdicts: vec![RequirementVerdict {
            summary: Some("Scoped Requirement conclusion".into()),
            requirement_key: "r1".into(),
            approved: requirement,
            reason: "Requirement conclusion with original limitations".into(),
            evidence_feedback: vec![],
        }],
    }
}

#[test]
fn completed_old_policy_reuses_positive_and_negative_results_without_mutating_history() {
    for (code, requirement) in [(true, true), (false, true), (true, false)] {
        let (mut store, input, session) = proposed();
        store
            .finish_review_result(&session, &input, result(code, requirement))
            .unwrap();
        let review = store.reviews.get_mut(&session).unwrap();
        review.policy_digest = "prior-policy".into();
        let result = review.result.as_mut().unwrap();
        result.codebase.summary = None;
        result.verdicts[0].summary = None;
        let before = serde_json::to_value(&store).unwrap();
        let restored: EvidenceStore = serde_json::from_value(before.clone()).unwrap();
        let completed = restored.only_completed_review_fixture(&input).unwrap();
        assert_eq!(completed.session_id, session);
        assert_eq!(completed.policy_digest, "prior-policy");
        assert_eq!(completed.result.as_ref().unwrap().codebase.approved, code);
        assert_eq!(
            completed.result.as_ref().unwrap().verdicts[0].approved,
            requirement
        );
        assert_eq!(completed.result.as_ref().unwrap().codebase.summary, None);
        assert_eq!(
            restored.completed_review_gaps(&input).unwrap().is_empty(),
            requirement
        );
        assert_eq!(serde_json::to_value(restored).unwrap(), before);
    }
}

#[test]
fn policy_upgrade_does_not_hide_semantic_changes_or_missing_and_failed_results() {
    let (mut store, input, session) = proposed();
    store
        .finish_review_result(&session, &input, result(true, true))
        .unwrap();
    store.reviews.get_mut(&session).unwrap().policy_digest = "prior-policy".into();
    let saved = store.review_for_session(&session).unwrap().clone();
    let mut changed = vec![input.clone(); 7];
    changed[0].requirements[0].content = "Changed promise".into();
    changed[1].bindings.clear();
    changed[2].evidence[0].content = "Changed observation".into();
    changed[3].attempt_id = "next-attempt".to_string().into();
    changed[4].material_basis = "next-material".into();
    changed[5].human_review = Some(crate::authority::review::ReviewDraft {
        candidate_basis: input.material_basis.clone(),
        revision: 1,
        draft_version: 0,
        comments: crate::authority::review::ReviewComments {
            observations: Vec::new(),
            overall: "Rework".into(),
            ..Default::default()
        },
    });
    changed[6].frozen_definition_revision = input
        .frozen_definition_revision
        .map(|revision| revision + 1);
    for current in changed {
        assert!(!store.review_is_applicable(&saved, &current));
        assert!(store.only_completed_review_fixture(&current).is_none());
    }
    let mut missing = saved.clone();
    missing.result = None;
    assert!(!store.review_is_applicable(&missing, &input));
    let mut failed = saved;
    failed.failure = Some("Execution failed".into());
    assert!(!store.review_is_applicable(&failed, &input));
}

#[test]
fn unknown_definition_identity_preserves_history_without_current_review_qualification() {
    let (mut store, input, session) = proposed();
    store
        .finish_review_result(&session, &input, result(true, false))
        .unwrap();
    store
        .reviews
        .get_mut(&session)
        .unwrap()
        .input
        .frozen_definition_revision = None;
    let before = serde_json::to_value(&store).unwrap();
    let mut restored: EvidenceStore = serde_json::from_value(before.clone()).unwrap();
    let historical = restored.review_for_session(&session).unwrap().clone();
    assert_eq!(
        historical.result.as_ref().unwrap().verdicts[0].approved,
        false
    );
    assert!(
        serde_json::to_value(&historical).unwrap()["input"]
            .get("frozenDefinitionRevision")
            .is_none()
    );
    assert!(!restored.review_is_applicable(&historical, &input));
    assert!(!restored.review_is_applicable(&historical, &historical.input));
    assert!(!restored.review_input_is_current(&historical, &historical.input));
    assert!(
        restored
            .finish_review_result(&session, &historical.input, result(true, false))
            .is_err()
    );
    assert!(
        restored
            .begin_review(
                "reviewer:unknown".to_owned().into(),
                "execution:unknown".to_owned().into(),
                "ready:unknown".into(),
                historical.input,
            )
            .is_err()
    );
    assert_eq!(serde_json::to_value(restored).unwrap(), before);
}

#[test]
fn unfinished_old_policy_rejects_submission_and_new_round_records_current_policy() {
    let (mut store, input, session) = proposed();
    store.reviews.get_mut(&session).unwrap().policy_digest = "prior-policy".into();
    let before = serde_json::to_value(&store).unwrap();
    let error = store
        .finish_review_result(&session, &input, result(true, true))
        .unwrap_err();
    assert_eq!(
        error.code,
        ErrorScope::named("evidenceReviewStale").descriptor().code
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), before);
    assert!(store.only_completed_review_fixture(&input).is_none());
    let next = SessionId::from("reviewer:next".to_string());
    store
        .begin_review(
            next.clone(),
            "execution:next".to_string().into(),
            "ready:next".into(),
            input.clone(),
        )
        .unwrap();
    assert_eq!(
        store.review_for_session(&next).unwrap().policy_digest,
        policy_digest()
    );
    store
        .finish_review_result(&next, &input, result(true, true))
        .unwrap();
    assert_eq!(
        store
            .only_completed_review_fixture(&input)
            .unwrap()
            .session_id,
        next
    );
}
