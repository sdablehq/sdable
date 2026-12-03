use super::*;
use crate::{
    action::{ActionExecution, ActionStore},
    candidate::CandidateStore,
    evidence::{
        EvidenceStore,
        review::{CodebaseVerdict, RequirementVerdict, ReviewResult},
    },
    session::{SessionId, TurnId},
};

impl AuthorityStore {
    pub(crate) fn form_ready_with_review_fixture(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        command: CommandId,
        revision: Revision,
        attempt: AttemptId,
        basis: String,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.form_ready_with_review_fixture_and_basis(
            project, change, command, revision, attempt, basis,
        )
        .map(|(change, _)| change)
    }

    pub(crate) fn form_ready_with_review_fixture_and_basis(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        command: CommandId,
        revision: Revision,
        attempt: AttemptId,
        basis: String,
    ) -> Result<(ChangeRecord, crate::acceptance::AcceptPresentedBasis), AuthorityError> {
        let requirements = self
            .changes
            .get(change)
            .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?
            .requirements
            .clone();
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
                "fix: test ready message",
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
            self.changes[change]
                .frozen_definition
                .as_ref()
                .unwrap()
                .revision,
        );
        current.human_review = self.latest_rework_review(change).cloned();
        current.commit_message = request.commit_message.clone();
        evidence
            .begin_review(
                session.clone(),
                action_id,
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
                        summary: Some("Codebase assessment".into()),
                        approved: true,
                        reason: "Codebase verified".into(),
                    },
                    verdicts: current
                        .requirements
                        .iter()
                        .map(|requirement| RequirementVerdict {
                            summary: Some("Requirement assessment".into()),
                            requirement_key: requirement.id.as_str().into(),
                            approved: true,
                            reason: "Requirement verified".into(),
                            evidence_feedback: Vec::new(),
                        })
                        .collect(),
                },
            )
            .expect("complete Review fixture");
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
                "fixture:material".into(),
                None,
                None,
                "fixture:seal".into(),
            )
            .expect("sealed Candidate fixture");
        let presented = crate::acceptance::AcceptPresentedBasis::for_current(
            &candidate, &evidence, &actions, &current,
        )
        .expect("current presented basis fixture");
        let ready = self.form_ready(
            project,
            change,
            command,
            revision,
            attempt,
            basis,
            &candidate.id,
            &request.request_id,
            &candidates,
            &evidence,
            &actions,
            &current,
        )?;
        Ok((ready, presented))
    }
}
