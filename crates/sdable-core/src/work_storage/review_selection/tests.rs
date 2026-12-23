#![cfg(test)]
use super::*;
use crate::{
    action::ActionExecution,
    authority::{AuthorityStore, RequirementRecord},
    evidence::review::{CodebaseVerdict, RequirementVerdict, ReviewResult},
    session::{SessionId, SessionStore, TurnId},
};

struct Fixture {
    work: FixtureDomains,
    authority: AuthorityStore,
    change: ChangeRecord,
    input: ReviewInput,
    a: SessionId,
    b: SessionId,
}

fn result(code: bool, requirement: bool, label: &str) -> ReviewResult {
    ReviewResult {
        codebase: CodebaseVerdict {
            summary: Some(label.into()),
            approved: code,
            reason: format!("{label} code"),
        },
        verdicts: vec![RequirementVerdict {
            summary: Some(label.into()),
            requirement_key: "r1".into(),
            approved: requirement,
            reason: format!("{label} limitation"),
            evidence_feedback: vec![],
        }],
    }
}

impl Fixture {
    fn new(reverse: bool) -> Self {
        let mut fixture = Self::without_reviews(reverse);
        fixture.round(
            fixture.a.clone(),
            10,
            fixture.input.clone(),
            result(true, true, "A"),
        );
        fixture.round(
            fixture.b.clone(),
            20,
            fixture.input.clone(),
            result(true, false, "B"),
        );
        fixture
    }

    fn without_reviews(reverse: bool) -> Self {
        let mut authority = AuthorityStore::default();
        let project = ProjectId::from("p".to_string());
        let draft = authority
            .create_change_with_description(
                &project,
                "create".to_string().into(),
                "Source selection".into(),
                "Exact source".into(),
                vec![],
                vec![],
                vec![],
                Some("main".into()),
            )
            .unwrap();
        let mut change = authority
            .begin_running_with_basis(
                &project,
                &draft.id,
                "run".to_string().into(),
                draft.revision,
                "attempt".to_string().into(),
                draft.workspace.id.clone().unwrap(),
                "main".into(),
                "head".into(),
                "catalog".into(),
                vec![],
            )
            .unwrap();
        change.requirements = vec![serde_json::from_value::<RequirementRecord>(serde_json::json!({"id":"r1","changeId":change.id,"spec":"source","operation":"added","content":"Promise","scenarios":["Read"],"contentFingerprint":"r1"})).unwrap()];
        let work = FixtureDomains::default();
        let mut input = work.evidence.review_input(
            &project,
            &change.id,
            change.attempt_id.as_ref().unwrap(),
            "material",
            change.requirements.clone(),
            change.frozen_definition.as_ref().unwrap().revision,
        );
        input.commit_message = Some("fix: test ready message\n".into());
        let (a, b) = if reverse { ("aa", "zz") } else { ("zz", "aa") };
        Self {
            work,
            authority,
            change,
            input,
            a: a.to_string().into(),
            b: b.to_string().into(),
        }
    }

    fn round(&mut self, session: SessionId, at: u64, input: ReviewInput, result: ReviewResult) {
        for mut execution in self.work.actions.executions_for_project(&input.project_id) {
            execution.complete();
            self.work.actions.put(execution).unwrap();
        }
        let execution: ActionExecution = serde_json::from_value(serde_json::json!({
            "id":format!("execution:{}", session.as_str()),"projectId":input.project_id,"changeId":input.change_id,"attemptId":input.attempt_id,"sessionId":session,
            "domain":"change","actor":{"kind":"agent","sessionId":session},"kind":"implementChange","title":"Implement","presentation":"inline","status":"active","startedAtMs":at,"updatedAtMs":at,"deadlineAtMs":1000,"steps":[{"key":"implement","status":"active"}],"revision":0,"resultSourceTurnId":null
        })).unwrap();
        let execution = self.work.actions.put(execution).unwrap();
        let (request, _) = self
            .work
            .actions
            .submit_ready_request(
                &execution.id,
                "ready",
                &session,
                &TurnId::from(format!("turn:{}", session.as_str())),
                "fix: test ready message",
                at,
            )
            .unwrap();
        self.work
            .evidence
            .begin_review(
                session.clone(),
                execution.id,
                request.request_id,
                input.clone(),
            )
            .unwrap();
        self.work
            .evidence
            .finish_review_result(&session, &input, result)
            .unwrap();
        self.work
            .evidence
            .reviews
            .get_mut(&session)
            .unwrap()
            .policy_digest = format!("prior:{}", session.as_str());
    }

    fn seal_b(&mut self) {
        let review = self.work.evidence.review_for_session(&self.b).unwrap();
        let request = self
            .work
            .actions
            .submission_by_id(review.ready_request_id.as_ref().unwrap())
            .unwrap();
        self.work
            .candidates
            .seal_exact(
                &self.input.project_id,
                &self.input.change_id,
                &self.input.attempt_id,
                self.input.material_basis.clone(),
                vec!["r1".into()],
                &self.work.evidence,
                &self.work.actions,
                &request,
                &self.b,
                &self.input,
                "fingerprint".into(),
                None,
                None,
                "seal".into(),
            )
            .unwrap();
        self.change.candidate_basis = Some(self.input.material_basis.clone());
    }

    fn selected(&self) -> Result<Option<&EvidenceReview>, ScopedError> {
        self.work
            .completed_review_for_input(&self.change, &self.input)
    }
}

#[test]
fn ready_projection_uses_successful_candidate_when_continue_has_same_input() {
    let mut f = Fixture::new(false);
    for session in [&f.a, &f.b] {
        let review = f.work.evidence.review_for_session(session).unwrap();
        let request = f
            .work
            .actions
            .submission_by_id(review.ready_request_id.as_ref().unwrap())
            .unwrap();
        f.work
            .candidates
            .seal_exact(
                &f.input.project_id,
                &f.input.change_id,
                &f.input.attempt_id,
                f.input.material_basis.clone(),
                vec!["r1".into()],
                &f.work.evidence,
                &f.work.actions,
                &request,
                session,
                &f.input,
                "fingerprint".into(),
                None,
                None,
                format!("seal:{}", session.as_str()),
            )
            .unwrap();
        let response = if session == &f.a {
            serde_json::json!({"status":"continue"})
        } else {
            serde_json::json!({"status":"ready", "changeId":f.change.id,
                "candidateBasis":f.input.material_basis, "revision":f.change.revision})
        };
        f.work
            .actions
            .finish_submission(&request.execution_id, "ready", Ok(response), 30)
            .unwrap();
    }
    f.change.stage = crate::authority::Stage::Ready;
    f.change.candidate_basis = Some(f.input.material_basis.clone());
    let runtime = crate::change_runtime::ChangeRuntime::build(
        f.change.clone(),
        &f.authority,
        &SessionStore::default(),
        &f.work.actions,
        &f.work.evidence,
        &f.work.candidates,
        &f.work.gates,
    );
    let projection = f.work.read_projection(&runtime, Some(&f.input)).unwrap();
    assert_eq!(
        projection
            .candidate
            .unwrap()
            .review_basis
            .unwrap()
            .review_session_id,
        f.b
    );
    assert_eq!(
        projection.requirement_evidence[0].review_summary.as_deref(),
        Some("B")
    );
    let (recorded, diagnostic) = f.work.read_recorded_projection(&runtime, &f.authority);
    assert!(diagnostic.is_none());
    assert!(recorded.recorded_review);
    assert_eq!(
        recorded
            .candidate
            .unwrap()
            .review_basis
            .unwrap()
            .review_session_id,
        f.b
    );
    assert_eq!(
        recorded.requirement_evidence[0].review_summary.as_deref(),
        Some("B")
    );
    assert_eq!(
        ReviewSelection::new(&f.work.actions, &f.work.evidence, &f.work.candidates)
            .read_recorded_requirement_statuses(&f.change, &f.authority)
            .unwrap(),
        vec![crate::change_read_projection::RequirementReadStatus::NotApproved]
    );
    let request_id = f
        .work
        .evidence
        .review_for_session(&f.b)
        .unwrap()
        .ready_request_id
        .as_ref()
        .unwrap()
        .clone();
    let mut missing_receipt = f.work.clone();
    missing_receipt.actions.submissions.remove(&request_id);
    assert!(
        missing_receipt
            .completed_review_for_input(&f.change, &f.input)
            .is_err()
    );
    let mut missing_candidate = f.work.clone();
    missing_candidate
        .candidates
        .candidates
        .retain(|_, candidate| {
            candidate
                .review_basis
                .as_ref()
                .is_none_or(|basis| basis.ready_request_id != request_id)
        });
    assert!(
        missing_candidate
            .completed_review_for_input(&f.change, &f.input)
            .is_err()
    );
    let mut duplicate_receipt = f.work.clone();
    let mut duplicate = duplicate_receipt
        .actions
        .submission_by_id(&request_id)
        .unwrap();
    duplicate.request_id = "duplicate-ready".into();
    duplicate_receipt
        .actions
        .submissions
        .insert(duplicate.request_id.clone(), duplicate);
    assert!(
        duplicate_receipt
            .completed_review_for_input(&f.change, &f.input)
            .is_err()
    );
}

#[test]
fn recorded_ready_uses_its_sealed_material_and_never_guesses_a_missing_source() {
    use crate::evidence::{
        EvidenceBindingInput, EvidenceInput, EvidenceKind, EvidenceProvenance, EvidenceSource,
    };

    let mut f = Fixture::without_reviews(false);
    for (session, basis, approved, at) in [
        (f.a.clone(), "material:a", true, 10),
        (f.b.clone(), "material:b", false, 20),
    ] {
        f.work
            .evidence
            .submit_evidence(
                &f.input.project_id,
                &f.input.change_id,
                &f.input.attempt_id,
                None,
                EvidenceInput {
                    summary: basis.into(),
                    kind: EvidenceKind::Text,
                    content: basis.into(),
                },
                vec![EvidenceBindingInput {
                    requirement_key: "r1".into(),
                    applicability_rationale: basis.into(),
                    limitations: Vec::new(),
                }],
                basis.into(),
                EvidenceProvenance {
                    source: EvidenceSource::AgentReport,
                    source_action_execution: None,
                },
                format!("submit:{basis}"),
            )
            .unwrap();
        let mut input = f.work.evidence.review_input(
            &f.input.project_id,
            &f.input.change_id,
            &f.input.attempt_id,
            basis,
            f.input.requirements.clone(),
            f.input.frozen_definition_revision.unwrap(),
        );
        input.commit_message = f.input.commit_message.clone();
        f.round(session, at, input.clone(), result(true, approved, basis));
        f.input = input;
    }
    f.seal_b();
    let request_id = f
        .work
        .evidence
        .review_for_session(&f.b)
        .unwrap()
        .ready_request_id
        .clone()
        .unwrap();
    let request = f.work.actions.submission_by_id(&request_id).unwrap();
    f.work
        .actions
        .finish_submission(
            &request.execution_id,
            "ready",
            Ok(serde_json::json!({"status":"ready", "changeId":f.change.id,
            "candidateBasis":f.input.material_basis, "revision":f.change.revision})),
            30,
        )
        .unwrap();
    f.change.stage = Stage::Ready;
    let runtime = crate::change_runtime::ChangeRuntime::build(
        f.change.clone(),
        &f.authority,
        &SessionStore::default(),
        &f.work.actions,
        &f.work.evidence,
        &f.work.candidates,
        &f.work.gates,
    );
    let (view, diagnostic) = f.work.read_recorded_projection(&runtime, &f.authority);
    assert!(diagnostic.is_none());
    assert!(view.recorded_review);
    assert_eq!(
        view.requirement_evidence[0].review_summary.as_deref(),
        Some("material:b")
    );
    assert_eq!(view.requirement_evidence[0].binding_ids.len(), 2);
    assert_eq!(view.candidate.unwrap().candidate_basis, "material:b");

    f.work.actions.submissions.remove(&request_id);
    let (missing, diagnostic) = f.work.read_recorded_projection(&runtime, &f.authority);
    assert!(diagnostic.is_some());
    assert!(missing.candidate.is_none());
    assert_eq!(missing.evidence.len(), 2);
}

#[test]
fn candidate_source_controls_reading_and_accept_in_both_hash_orders() {
    for reverse in [false, true] {
        let mut f = Fixture::new(reverse);
        f.seal_b();
        let before =
            serde_json::to_value((&f.work.evidence, &f.work.candidates, &f.work.actions)).unwrap();
        let selected = f.selected().unwrap().unwrap();
        assert_eq!(selected.session_id, f.b);
        assert_eq!(
            selected.result.as_ref().unwrap().verdicts[0].reason,
            "B limitation"
        );
        let runtime = crate::change_runtime::ChangeRuntime::build(
            f.change.clone(),
            &f.authority,
            &SessionStore::default(),
            &f.work.actions,
            &f.work.evidence,
            &f.work.candidates,
            &f.work.gates,
        );
        let read = f.work.read_projection(&runtime, Some(&f.input)).unwrap();
        assert_eq!(
            read.candidate
                .as_ref()
                .unwrap()
                .review_basis
                .as_ref()
                .unwrap()
                .review_session_id,
            f.b
        );
        assert_eq!(
            read.requirement_evidence[0].review_summary.as_deref(),
            Some("B")
        );
        assert_eq!(
            read.requirement_evidence[0].status,
            crate::change_read_projection::RequirementReadStatus::NotApproved
        );
        let (_, basis) = f
            .work
            .candidates
            .applicable_accept_basis(
                &f.input.project_id,
                &f.input.change_id,
                &f.input.attempt_id,
                &f.input.material_basis,
                &f.work.evidence,
                &f.work.actions,
                &f.input,
            )
            .unwrap()
            .unwrap();
        assert_eq!(basis.review_basis.review_session_id, f.b);
        assert_eq!(
            serde_json::to_value((&f.work.evidence, &f.work.candidates, &f.work.actions)).unwrap(),
            before
        );
        let execution_id = f
            .work
            .evidence
            .review_for_session(&f.b)
            .unwrap()
            .execution_id
            .clone();
        let mut execution = f.work.actions.execution(&execution_id).unwrap().clone();
        execution.status = crate::action::ActionStatus::NeedsInput;
        let mut sessions = SessionStore::default();
        let source = sessions
            .open_change_session(
                &f.input.project_id,
                f.input.change_id.clone(),
                vec![],
                crate::authority::Stage::Ready,
                Some(f.input.attempt_id.clone()),
                "agent".into(),
                "question-source".into(),
            )
            .unwrap();
        sessions
            .submit_interaction(
                "still-unanswered",
                &source.id,
                None,
                crate::session::InteractionKind::Form,
                serde_json::json!({}),
                true,
            )
            .unwrap();
        f.work.actions.put(execution).unwrap();
        assert_eq!(f.selected().unwrap().unwrap().session_id, f.b);
        assert!(
            f.work
                .candidates
                .applicable_accept_basis(
                    &f.input.project_id,
                    &f.input.change_id,
                    &f.input.attempt_id,
                    &f.input.material_basis,
                    &f.work.evidence,
                    &f.work.actions,
                    &f.input
                )
                .unwrap()
                .is_some()
        );
        let view = crate::change_runtime::ChangeRuntime::build(
            f.change.clone(),
            &f.authority,
            &sessions,
            &f.work.actions,
            &f.work.evidence,
            &f.work.candidates,
            &f.work.gates,
        );
        assert!(
            f.work
                .read_projection(&view, Some(&f.input))
                .unwrap()
                .candidate
                .is_some()
        );
        assert!(
            sessions
                .interaction("still-unanswered")
                .unwrap()
                .result
                .is_none()
        );
    }
}

#[test]
fn unsealed_source_uses_admission_time_and_preserves_latest_denial() {
    let mut f = Fixture::new(false);
    f.work
        .evidence
        .reviews
        .get_mut(&f.b)
        .unwrap()
        .result
        .as_mut()
        .unwrap()
        .codebase
        .approved = false;
    assert_eq!(f.selected().unwrap().unwrap().session_id, f.b);
    assert!(
        !f.selected()
            .unwrap()
            .unwrap()
            .result
            .as_ref()
            .unwrap()
            .codebase
            .approved
    );
    let request = f
        .work
        .evidence
        .review_for_session(&f.a)
        .unwrap()
        .ready_request_id
        .clone()
        .unwrap();
    f.work
        .actions
        .submissions
        .get_mut(&request)
        .unwrap()
        .created_at_ms = 30;
    assert_eq!(f.selected().unwrap().unwrap().session_id, f.a);
}

#[test]
fn missing_tied_or_broken_sources_fail_without_fallback() {
    let mut f = Fixture::new(false);
    let request = f
        .work
        .evidence
        .review_for_session(&f.a)
        .unwrap()
        .ready_request_id
        .clone()
        .unwrap();
    f.work
        .actions
        .submissions
        .get_mut(&request)
        .unwrap()
        .created_at_ms = 20;
    assert!(f.selected().is_err());
    f.work
        .evidence
        .reviews
        .get_mut(&f.a)
        .unwrap()
        .ready_request_id = None;
    assert!(f.selected().is_err());
    f.work.evidence.reviews.remove(&f.b);
    assert_eq!(f.selected().unwrap().unwrap().session_id, f.a);
    let mut mismatch = Fixture::new(false);
    let request = mismatch
        .work
        .evidence
        .review_for_session(&mismatch.a)
        .unwrap()
        .ready_request_id
        .clone()
        .unwrap();
    mismatch
        .work
        .actions
        .submissions
        .get_mut(&request)
        .unwrap()
        .execution_id = mismatch
        .work
        .evidence
        .review_for_session(&mismatch.b)
        .unwrap()
        .execution_id
        .clone();
    assert!(mismatch.selected().is_err());
    for broken in 0..4 {
        let mut f = Fixture::new(false);
        f.seal_b();
        let candidate = f
            .work
            .candidates
            .candidates
            .values()
            .next()
            .unwrap()
            .clone();
        match broken {
            0 => {
                f.work.evidence.reviews.remove(&f.b);
            }
            1 => {
                f.work
                    .candidates
                    .candidates
                    .values_mut()
                    .next()
                    .unwrap()
                    .review_basis
                    .as_mut()
                    .unwrap()
                    .policy_digest = "forged".into();
            }
            2 => {
                let mut duplicate = candidate;
                duplicate.id = "duplicate".to_string().into();
                f.work
                    .candidates
                    .candidates
                    .insert(duplicate.id.clone(), duplicate);
            }
            _ => {
                f.work
                    .candidates
                    .candidates
                    .values_mut()
                    .next()
                    .unwrap()
                    .review_basis
                    .as_mut()
                    .unwrap()
                    .review_session_id = f.a.clone();
            }
        }
        assert!(f.selected().is_err());
    }
}

#[test]
fn old_candidate_does_not_block_new_human_or_requirement_input_or_rework() {
    for variant in 0..4 {
        let mut f = Fixture::new(false);
        f.seal_b();
        let mut input = f.input.clone();
        match variant {
            0 => {
                input.human_review = Some(crate::authority::review::ReviewDraft {
                    candidate_basis: input.material_basis.clone(),
                    revision: 1,
                    draft_version: 0,
                    comments: crate::authority::review::ReviewComments {
                        observations: Vec::new(),
                        overall: "Rework".into(),
                        ..Default::default()
                    },
                })
            }
            1 => {
                input.requirements[0].content = "New promise".into();
                f.change.requirements = input.requirements.clone();
            }
            2 => {
                f.change.candidate_basis = None;
                input.material_basis = "next-material".into();
            }
            _ => {
                use crate::evidence::*;
                f.work
                    .evidence
                    .submit_evidence(
                        &input.project_id,
                        &input.change_id,
                        &input.attempt_id,
                        None,
                        EvidenceInput {
                            summary: "New observation".into(),
                            kind: EvidenceKind::Text,
                            content: "Selected new fact".into(),
                        },
                        vec![EvidenceBindingInput {
                            requirement_key: "r1".into(),
                            applicability_rationale: "New observation".into(),
                            limitations: vec![],
                        }],
                        input.material_basis.clone(),
                        EvidenceProvenance {
                            source: EvidenceSource::AgentReport,
                            source_action_execution: None,
                        },
                        "new-observation".into(),
                    )
                    .unwrap();
                input = f.work.evidence.review_input(
                    &input.project_id,
                    &input.change_id,
                    &input.attempt_id,
                    &input.material_basis,
                    input.requirements,
                    input.frozen_definition_revision.unwrap(),
                );
                input.commit_message = Some("fix: test ready message\n".into());
            }
        }
        let next: SessionId = "next".to_string().into();
        f.round(next.clone(), 30, input.clone(), result(false, false, "New"));
        f.input = input;
        assert_eq!(f.selected().unwrap().unwrap().session_id, next);
    }
}

#[test]
fn one_applicable_candidate_is_not_blocked_by_unrelated_historical_candidates() {
    let mut f = Fixture::new(false);
    f.seal_b();
    let mut stale = f
        .work
        .candidates
        .candidates
        .values()
        .next()
        .unwrap()
        .clone();
    stale.id = "aa:stale".to_string().into();
    stale.review_basis = None;
    f.work.candidates.candidates.insert(stale.id.clone(), stale);
    assert_eq!(f.selected().unwrap().unwrap().session_id, f.b);
    assert!(
        f.work
            .candidates
            .applicable_accept_basis(
                &f.input.project_id,
                &f.input.change_id,
                &f.input.attempt_id,
                &f.input.material_basis,
                &f.work.evidence,
                &f.work.actions,
                &f.input
            )
            .unwrap()
            .is_some()
    );
    let runtime = crate::change_runtime::ChangeRuntime::build(
        f.change.clone(),
        &f.authority,
        &SessionStore::default(),
        &f.work.actions,
        &f.work.evidence,
        &f.work.candidates,
        &f.work.gates,
    );
    assert_eq!(
        f.work
            .read_projection(&runtime, Some(&f.input))
            .unwrap()
            .candidate
            .unwrap()
            .review_basis
            .unwrap()
            .review_session_id,
        f.b
    );
}

fn fixed_accept_progress(
    f: &Fixture,
    review_session: &SessionId,
    result: crate::evidence::review::ReviewResult,
    final_commit_message: Option<String>,
) -> crate::acceptance::AcceptProgress {
    crate::acceptance::AcceptProgress {
        project_id: f.change.project_id.clone(),
        change_id: f.change.id.clone(),
        revision: f.change.revision,
        command_id: "accept:done".into(),
        failed: false,
        done: true,
        failure: None,
        closing: None,
        steps: Vec::new(),
        presented_basis: Some(crate::acceptance::AcceptPresentedBasis {
            execution_source: None,
            final_commit_message,
            candidate_id: crate::candidate::CandidateId::from("candidate:test".to_owned()),
            candidate_basis: f.input.material_basis.clone(),
            review_basis: crate::candidate::CandidateReviewBasis {
                ready_request_id: format!("ready:{}", review_session.as_str()),
                review_session_id: review_session.clone(),
                policy_digest: "policy".into(),
                semantic_input_digest: "input".into(),
                result,
            },
            limitations: Vec::new(),
            integration: None,
        }),
        finalization_started_at_ms: None,
    }
}

#[test]
fn done_reads_the_requirement_conclusion_fixed_by_the_completed_accept() {
    let mut f = Fixture::new(false);
    f.change.stage = Stage::Done;
    let review = f.work.evidence.review_for_session(&f.b).unwrap();
    let result = review.result.clone().unwrap();
    f.authority
        .set_accept_progress(fixed_accept_progress(
            &f,
            &f.b,
            result,
            Some("fix: test ready message\n".into()),
        ))
        .unwrap();
    f.work
        .evidence
        .submit_evidence(
            &f.input.project_id,
            &f.input.change_id,
            &f.input.attempt_id,
            None,
            crate::evidence::EvidenceInput {
                summary: "Later observation".into(),
                kind: crate::evidence::EvidenceKind::Text,
                content: "later material".into(),
            },
            vec![crate::evidence::EvidenceBindingInput {
                requirement_key: "r1".into(),
                applicability_rationale: "later binding".into(),
                limitations: vec![],
            }],
            "material".into(),
            crate::evidence::EvidenceProvenance {
                source: crate::evidence::EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "done-later-binding".into(),
        )
        .unwrap();
    let runtime = crate::change_runtime::ChangeRuntime::build(
        f.change.clone(),
        &f.authority,
        &SessionStore::default(),
        &f.work.actions,
        &f.work.evidence,
        &f.work.candidates,
        &f.work.gates,
    );
    let (projection, diagnostic) = f.work.read_recorded_projection(&runtime, &f.authority);
    assert!(diagnostic.is_none());
    assert_eq!(
        projection.requirement_evidence[0].status,
        crate::change_read_projection::RequirementReadStatus::NotApproved
    );
    assert_eq!(
        projection.requirement_evidence[0].review_reason.as_deref(),
        Some("B limitation")
    );
    assert_eq!(
        projection.requirement_evidence[0].review_summary.as_deref(),
        Some("B")
    );
    assert!(projection.recorded_review);
}

#[test]
fn done_reports_a_diagnostic_when_the_fixed_review_cannot_be_verified() {
    let mut f = Fixture::new(false);
    f.change.stage = Stage::Done;
    let other_result = f
        .work
        .evidence
        .review_for_session(&f.a)
        .unwrap()
        .result
        .clone()
        .unwrap();
    f.authority
        .set_accept_progress(fixed_accept_progress(
            &f,
            &f.b,
            other_result,
            Some("fix: test ready message\n".into()),
        ))
        .unwrap();
    let runtime = crate::change_runtime::ChangeRuntime::build(
        f.change.clone(),
        &f.authority,
        &SessionStore::default(),
        &f.work.actions,
        &f.work.evidence,
        &f.work.candidates,
        &f.work.gates,
    );
    let (projection, diagnostic) = f.work.read_recorded_projection(&runtime, &f.authority);
    assert!(diagnostic.is_some());
    assert_eq!(
        projection.requirement_evidence[0].status,
        crate::change_read_projection::RequirementReadStatus::Unverified
    );
    assert!(!projection.recorded_review);
}
