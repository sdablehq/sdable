#![cfg(any(test, feature = "definition-command-test-support"))]
use sdable_core::{
    ProjectId,
    acceptance::AcceptPresentedBasis,
    action::{ActionExecution, ActionStore},
    authority::{AttemptId, AuthorityStore, ChangeId, ChangeRecord, CommandId},
    candidate::CandidateStore,
    evidence::{
        EvidenceStore,
        review::{CodebaseVerdict, RequirementVerdict, ReviewResult},
    },
    session::{SessionId, TurnId},
};

#[cfg(test)]
pub(crate) fn form_ready(
    authority: &mut AuthorityStore,
    project: &ProjectId,
    change: &ChangeId,
    command: CommandId,
    revision: u64,
    attempt: AttemptId,
    basis: String,
) -> (ChangeRecord, AcceptPresentedBasis) {
    let (ready, presented, _, _, _) = form_ready_with_work(
        authority, project, change, command, revision, attempt, basis,
    );
    (ready, presented)
}

#[cfg(test)]
pub(crate) fn form_ready_with_work(
    authority: &mut AuthorityStore,
    project: &ProjectId,
    change: &ChangeId,
    command: CommandId,
    revision: u64,
    attempt: AttemptId,
    basis: String,
) -> (
    ChangeRecord,
    AcceptPresentedBasis,
    CandidateStore,
    EvidenceStore,
    ActionStore,
) {
    form_ready_with_material(
        authority,
        project,
        change,
        command,
        revision,
        attempt,
        basis,
        "fixture:material".into(),
    )
}

#[expect(clippy::too_many_arguments)]
pub(crate) fn form_ready_with_material(
    authority: &mut AuthorityStore,
    project: &ProjectId,
    change: &ChangeId,
    command: CommandId,
    revision: u64,
    attempt: AttemptId,
    basis: String,
    material_fingerprint: String,
) -> (
    ChangeRecord,
    AcceptPresentedBasis,
    CandidateStore,
    EvidenceStore,
    ActionStore,
) {
    form_ready_with_review_source(
        authority,
        project,
        change,
        command,
        revision,
        attempt,
        basis,
        material_fingerprint,
        false,
    )
}

#[expect(clippy::too_many_arguments)]
#[expect(
    clippy::disallowed_methods,
    reason = "Test-only fixture constructs historical or faulted receipts to exercise the production owner boundary"
)]
pub(crate) fn form_ready_with_review_source(
    authority: &mut AuthorityStore,
    project: &ProjectId,
    change: &ChangeId,
    command: CommandId,
    revision: u64,
    attempt: AttemptId,
    basis: String,
    material_fingerprint: String,
    reuse_review: bool,
) -> (
    ChangeRecord,
    AcceptPresentedBasis,
    CandidateStore,
    EvidenceStore,
    ActionStore,
) {
    let confirmed = authority
        .changes()
        .find(|record| &record.id == change)
        .expect("Ready fixture Change");
    let requirements = confirmed.requirements.clone();
    let frozen_revision = confirmed.frozen_definition.as_ref().unwrap().revision;
    let session = SessionId::from(format!("fixture:review:{}", change.as_str()));
    let action: ActionExecution = serde_json::from_value(serde_json::json!({
        "id": format!("fixture:implement:{}", change.as_str()),
        "projectId": project, "changeId": change, "attemptId": attempt,
        "sessionId": session,
        "domain": "change", "actor": {"kind":"agent", "sessionId": session},
        "kind": "implementChange", "title": "Implement",
        "presentation": "inline", "status": "active",
        "startedAtMs": 1, "updatedAtMs": 1, "deadlineAtMs": 100,
        "resultSourceTurnId": null,
        "steps": [{"key":"implement", "status":"active"}], "revision": 0
    }))
    .expect("valid ImplementChange fixture");
    let action_id = action.id.clone();
    let mut actions = ActionStore::default();
    actions.put(action).expect("active ImplementChange fixture");
    let (request, _) = actions
        .submit_ready_request(
            &action_id,
            "ready",
            &session,
            &TurnId::from("fixture:turn".to_string()),
            "test: fixture",
            2,
        )
        .expect("Ready request fixture");
    let mut evidence = EvidenceStore::default();
    let mut current = evidence.review_input(
        project,
        change,
        &attempt,
        &basis,
        requirements,
        frozen_revision,
    );
    current.human_review = authority.latest_rework_review(change).cloned();
    current.commit_message = request.commit_message.clone();
    evidence
        .begin_review(
            session.clone(),
            action_id.clone(),
            request.request_id.clone(),
            current.clone(),
        )
        .expect("Review fixture");
    evidence
        .finish_review_result(
            &session,
            &current,
            ReviewResult {
                codebase: CodebaseVerdict {
                    summary: Some("Scoped code review conclusion".into()),
                    approved: true,
                    reason: "Codebase verified".into(),
                },
                verdicts: current
                    .requirements
                    .iter()
                    .map(|requirement| RequirementVerdict {
                        summary: Some("Scoped Requirement review conclusion".into()),
                        requirement_key: requirement.id.as_str().into(),
                        approved: true,
                        reason: "Requirement verified".into(),
                        evidence_feedback: Vec::new(),
                    })
                    .collect(),
            },
        )
        .expect("complete Review fixture");
    let request = if reuse_review {
        actions
            .finish_submission(
                &action_id,
                &request.request_key,
                Ok(serde_json::json!({"status":"continue"})),
                3,
            )
            .unwrap();
        use sdable_core::work_round::{RoundStore, WorkRound};
        let worker = SessionId::from("fixture:next-worker".to_owned());
        let mut rounds = RoundStore::default();
        rounds
            .put_round(WorkRound::new(
                change.clone(),
                attempt.clone(),
                1,
                worker.clone(),
                4,
            ))
            .unwrap();
        actions
            .submit_work_round_submission(
                &mut rounds,
                &action_id,
                "ready-again",
                &worker,
                &TurnId::from("fixture:next-turn".to_owned()),
                "test: fixture",
                request.work_report.as_ref().unwrap(),
                4,
            )
            .unwrap()
            .0
    } else {
        request
    };
    let mut candidates = CandidateStore::default();
    let candidate = candidates
        .seal_exact(
            project,
            change,
            &attempt,
            basis.clone(),
            current
                .requirements
                .iter()
                .map(|requirement| requirement.id.as_str().into())
                .collect(),
            &evidence,
            &actions,
            &request,
            &session,
            &current,
            material_fingerprint,
            None,
            None,
            "fixture:seal".into(),
        )
        .expect("sealed Candidate fixture");
    let presented = AcceptPresentedBasis::for_current(&candidate, &evidence, &actions, &current)
        .expect("current presented basis fixture");
    let ready = authority
        .form_ready(
            project,
            change,
            command,
            revision,
            attempt,
            basis.clone(),
            &candidate.id,
            &request.request_id,
            &candidates,
            &evidence,
            &actions,
            &current,
        )
        .expect("form Ready from exact reviewed Candidate");
    actions
        .finish_submission(
            &request.execution_id,
            &request.request_key,
            Ok(
                serde_json::json!({"status":"ready", "revision": ready.revision, "changeId": change,
            "candidateBasis": basis, "review": {"reviewSessionId": session} }),
            ),
            5,
        )
        .expect("persist successful Ready fixture");
    (ready, presented, candidates, evidence, actions)
}
