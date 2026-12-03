#![cfg(test)]
use super::*;
use crate::{
    action::{ActionExecution, ActionStore},
    authority::{
        AuthorityStore, CommandId, RequirementId, RequirementKind, RequirementOperation,
        RequirementRecord,
    },
    evidence::{
        EvidenceBindingInput, EvidenceInput, EvidenceKind, EvidenceProvenance, EvidenceSource,
        review::{CodebaseVerdict, RequirementVerdict, ReviewInput, ReviewResult},
    },
    session::TurnId,
};

fn project() -> ProjectId {
    "project:candidate".to_string().into()
}
fn change() -> ChangeId {
    "change:candidate".to_string().into()
}
fn attempt() -> AttemptId {
    "attempt:candidate".to_string().into()
}

struct Prepared {
    evidence: EvidenceStore,
    actions: ActionStore,
    request: ReadyRequest,
    session: SessionId,
    input: ReviewInput,
}

#[test]
fn candidate_binds_request_message_and_accept_projects_the_exact_message() {
    let p = prepared(&[], true, true);
    let mut wrong = p.input.clone();
    wrong.commit_message = Some("fix: different\n".into());
    let original_review = p.evidence.review_for_session(&p.session).unwrap();
    assert!(!p.evidence.review_is_applicable(original_review, &wrong));
    let mut candidates = CandidateStore::default();
    assert!(
        candidates
            .seal_exact(
                &project(),
                &change(),
                &attempt(),
                "git:exact".into(),
                vec![],
                &p.evidence,
                &p.actions,
                &p.request,
                &p.session,
                &wrong,
                "material".into(),
                None,
                None,
                "wrong".into()
            )
            .is_err()
    );
    let candidate = seal(&mut candidates, &p, vec![], "right").unwrap();
    let presented = crate::acceptance::AcceptPresentedBasis::inspect_current(
        &candidate,
        &p.evidence,
        &p.actions,
        &p.input,
    )
    .unwrap();
    assert_eq!(
        presented.final_commit_message.as_deref(),
        Some("fix: test ready message\n\nSdable-Accept: change:candidate\n")
    );
}

fn prepared(keys: &[&str], code_approved: bool, requirement_approved: bool) -> Prepared {
    let session = SessionId::from("session:review".to_string());
    let action: ActionExecution = serde_json::from_value(serde_json::json!({
        "id":"execution:implement", "projectId": project(), "changeId": change(),
        "attemptId": attempt(), "sessionId": session,
        "domain":"change", "actor":{"kind":"agent","sessionId":session},
        "kind":"implementChange", "title":"Implement", "presentation":"inline",
        "status":"active", "startedAtMs":1, "updatedAtMs":1, "deadlineAtMs":100,
        "resultSourceTurnId":null,
        "steps":[{"key":"implement","status":"active"}], "revision":0
    }))
    .unwrap();
    let action_id = action.id.clone();
    let mut actions = ActionStore::default();
    actions.put(action).unwrap();
    let (request, _) = actions
        .submit_ready_request(
            &action_id,
            "ready",
            &session,
            &TurnId::from("turn:ready".to_string()),
            "fix: test ready message",
            2,
        )
        .unwrap();
    let requirements = keys
        .iter()
        .map(|key| RequirementRecord {
            id: RequirementId::from((*key).to_string()),
            change_id: change(),
            kind: RequirementKind::OpenSpec,
            spec: "candidate".into(),
            operation: RequirementOperation::Added,
            content: format!("Promise {key}"),
            scenarios: vec!["observed behavior".into()],
            content_fingerprint: format!("fingerprint:{key}"),
        })
        .collect();
    let mut evidence = EvidenceStore::default();
    let mut input = evidence.review_input(
        &project(),
        &change(),
        &attempt(),
        "git:exact",
        requirements,
        1,
    );
    input.commit_message = request.commit_message.clone();
    evidence
        .begin_review(
            session.clone(),
            action_id,
            request.request_id.clone(),
            input.clone(),
        )
        .unwrap();
    evidence
        .finish_review_result(
            &session,
            &input,
            ReviewResult {
                codebase: CodebaseVerdict {
                    summary: Some("Codebase assessment".into()),
                    approved: code_approved,
                    reason: if code_approved {
                        "Codebase can proceed"
                    } else {
                        "Codebase needs rework"
                    }
                    .into(),
                },
                verdicts: keys
                    .iter()
                    .map(|key| RequirementVerdict {
                        summary: Some("Requirement assessment".into()),
                        requirement_key: (*key).into(),
                        approved: requirement_approved,
                        reason: "Requirement assessment".into(),
                        evidence_feedback: vec![],
                    })
                    .collect(),
            },
        )
        .unwrap();
    Prepared {
        evidence,
        actions,
        request,
        session,
        input,
    }
}

fn seal(
    candidates: &mut CandidateStore,
    prepared: &Prepared,
    keys: Vec<String>,
    command: &str,
) -> Result<CandidateRecord, CandidateError> {
    candidates.seal_exact(
        &project(),
        &change(),
        &attempt(),
        "git:exact".into(),
        keys,
        &prepared.evidence,
        &prepared.actions,
        &prepared.request,
        &prepared.session,
        &prepared.input,
        "material:exact".into(),
        None,
        None,
        command.into(),
    )
}

#[test]
fn code_decision_controls_sealing_independently_of_requirement_conclusions() {
    let rejected = prepared(&["r1"], false, true);
    assert_eq!(
        seal(
            &mut CandidateStore::default(),
            &rejected,
            vec!["r1".into()],
            "rejected"
        ),
        Err(CandidateError::CodebaseRejected(
            "Codebase needs rework".into()
        ))
    );
    let approved_with_gap = prepared(&["r1"], true, false);
    let mut candidates = CandidateStore::default();
    let candidate = seal(
        &mut candidates,
        &approved_with_gap,
        vec!["r1".into()],
        "approved",
    )
    .unwrap();
    assert!(candidate.sealed);
    assert!(!candidate.review_basis.as_ref().unwrap().result.verdicts[0].approved);
    assert!(
        candidates
            .applicable_accept_basis(
                &project(),
                &change(),
                &attempt(),
                "git:exact",
                &approved_with_gap.evidence,
                &approved_with_gap.actions,
                &approved_with_gap.input
            )
            .unwrap()
            .is_some()
    );
}

#[test]
fn zero_requirements_still_require_an_explicit_positive_code_decision() {
    let approved = prepared(&[], true, true);
    let candidate = seal(&mut CandidateStore::default(), &approved, vec![], "empty").unwrap();
    assert!(candidate.requirement_keys.is_empty());
    assert!(candidate.evidence_ids.is_empty());
    let rejected = prepared(&[], false, true);
    assert!(matches!(
        seal(
            &mut CandidateStore::default(),
            &rejected,
            vec![],
            "empty-rejected"
        ),
        Err(CandidateError::CodebaseRejected(_))
    ));
}

#[test]
fn candidate_seal_and_accept_lookup_reject_changed_current_input() {
    let prepared = prepared(&["r1"], true, true);
    let mut candidates = CandidateStore::default();
    let candidate = seal(&mut candidates, &prepared, vec!["r1".into()], "first").unwrap();
    assert_eq!(
        seal(&mut candidates, &prepared, vec!["r1".into()], "first").unwrap(),
        candidate
    );
    let mut changed = prepared.input.clone();
    changed.requirements[0].content = "Changed promise".into();
    assert!(
        candidates
            .applicable_accept_basis(
                &project(),
                &change(),
                &attempt(),
                "git:exact",
                &prepared.evidence,
                &prepared.actions,
                &changed
            )
            .is_err()
    );
    assert!(
        candidates
            .applicable_accept_basis(
                &project(),
                &change(),
                &attempt(),
                "git:other",
                &prepared.evidence,
                &prepared.actions,
                &prepared.input
            )
            .unwrap()
            .is_none()
    );
    assert_eq!(
        seal(&mut candidates, &prepared, vec!["other".into()], "mismatch"),
        Err(CandidateError::ReviewUnavailable)
    );
}

#[test]
fn newly_selected_evidence_makes_the_sealed_review_inapplicable() {
    let prepared = prepared(&["r1"], true, true);
    let mut candidates = CandidateStore::default();
    seal(
        &mut candidates,
        &prepared,
        vec!["r1".into()],
        "before-evidence",
    )
    .unwrap();
    let mut changed_evidence = prepared.evidence.clone();
    changed_evidence
        .submit_evidence(
            &project(),
            &change(),
            &attempt(),
            None,
            EvidenceInput {
                summary: "Evidence observation".into(),
                kind: EvidenceKind::Text,
                content: "New observation".into(),
            },
            vec![EvidenceBindingInput {
                requirement_key: "r1".into(),
                applicability_rationale: "Observed behavior".into(),
                limitations: vec![],
            }],
            "git:exact".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "new-evidence".into(),
        )
        .unwrap();
    assert!(
        candidates
            .applicable_accept_basis(
                &project(),
                &change(),
                &attempt(),
                "git:exact",
                &changed_evidence,
                &prepared.actions,
                &prepared.input
            )
            .is_err()
    );
}

#[test]
fn configured_gate_must_match_current_material_when_requirements_exist() {
    let prepared = prepared(&["r1"], true, true);
    let gate = CandidateGate::new(vec!["cargo".into(), "test".into()]).unwrap();
    let mut candidates = CandidateStore::default();
    assert_eq!(
        candidates.seal_exact(
            &project(),
            &change(),
            &attempt(),
            "git:exact".into(),
            vec!["r1".into()],
            &prepared.evidence,
            &prepared.actions,
            &prepared.request,
            &prepared.session,
            &prepared.input,
            "material:exact".into(),
            Some(&gate),
            None,
            "gate".into(),
        ),
        Err(CandidateError::CandidateGateIncomplete)
    );
    assert!(
        candidates
            .candidates_for_change(&project(), &change())
            .is_empty()
    );
}

#[test]
fn candidate_error_classifies_review_rejections_at_its_owner() {
    let error = CandidateError::CodebaseRejected("Needs rework".into()).into_scoped();
    assert_eq!(
        error.code,
        ErrorScope::named("changeAuthorityRejected")
            .descriptor()
            .code
    );
    assert!(error.technical_detail.contains("Needs rework"));
}

#[test]
fn old_policy_candidate_keeps_review_identity_for_sealing_and_accept() {
    let mut prepared = prepared(&["r1"], true, false);
    prepared
        .evidence
        .reviews
        .get_mut(&prepared.session)
        .unwrap()
        .policy_digest = "prior-policy".into();
    let mut candidates = CandidateStore::default();
    let candidate = seal(&mut candidates, &prepared, vec!["r1".into()], "old-policy").unwrap();
    assert_eq!(
        candidate.review_basis.as_ref().unwrap().policy_digest,
        "prior-policy"
    );
    let before =
        serde_json::to_value((&candidates, &prepared.evidence, &prepared.actions)).unwrap();
    let (restored_candidates, restored_evidence, restored_actions): (
        CandidateStore,
        EvidenceStore,
        ActionStore,
    ) = serde_json::from_value(before.clone()).unwrap();
    let (actual, basis) = restored_candidates
        .applicable_accept_basis(
            &project(),
            &change(),
            &attempt(),
            "git:exact",
            &restored_evidence,
            &restored_actions,
            &prepared.input,
        )
        .unwrap()
        .unwrap();
    assert_eq!(actual, candidate);
    assert_eq!(basis.review_basis, candidate.review_basis.clone().unwrap());
    assert_eq!(basis.review_basis.policy_digest, "prior-policy");
    assert!(!basis.review_basis.result.verdicts[0].approved);
    assert_eq!(
        serde_json::to_value((&restored_candidates, &restored_evidence, &restored_actions))
            .unwrap(),
        before
    );
    let mut forged = candidate.clone();
    forged.review_basis.as_mut().unwrap().policy_digest = crate::evidence::review::policy_digest();
    assert!(
        AcceptPresentedBasis::for_current(
            &forged,
            &prepared.evidence,
            &prepared.actions,
            &prepared.input
        )
        .is_err()
    );
    let mut rejected = prepared;
    rejected
        .evidence
        .reviews
        .get_mut(&rejected.session)
        .unwrap()
        .result
        .as_mut()
        .unwrap()
        .codebase
        .approved = false;
    assert!(matches!(
        seal(
            &mut CandidateStore::default(),
            &rejected,
            vec!["r1".into()],
            "rejected-old-policy"
        ),
        Err(CandidateError::CodebaseRejected(_))
    ));
}
