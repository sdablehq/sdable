use super::*;
use crate::{
    action::{ActionExecution, ActionStore},
    authority::{RequirementId, RequirementKind, RequirementOperation, RequirementRecord},
    evidence::review::{CodebaseVerdict, RequirementVerdict, ReviewResult},
    session::TurnId,
};

impl CandidateStore {
    pub(crate) fn seal_with_review_fixture(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        attempt: &AttemptId,
        basis: String,
        keys: Vec<String>,
        evidence: &EvidenceStore,
        command: String,
    ) -> Result<CandidateRecord, CandidateError> {
        self.seal_with_material_fixture(
            project,
            change,
            attempt,
            basis,
            keys,
            evidence,
            "fixture:material".into(),
            command,
        )
    }

    pub(crate) fn seal_with_material_fixture(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        attempt: &AttemptId,
        basis: String,
        keys: Vec<String>,
        evidence: &EvidenceStore,
        material: String,
        command: String,
    ) -> Result<CandidateRecord, CandidateError> {
        let session = SessionId::from(format!("fixture:review:{command}"));
        let action: ActionExecution = serde_json::from_value(serde_json::json!({
            "id": format!("fixture:implement:{command}"),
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
        let requirements = keys
            .iter()
            .map(|key| RequirementRecord {
                id: RequirementId::from(key.clone()),
                change_id: change.clone(),
                kind: RequirementKind::OpenSpec,
                spec: "fixture".into(),
                operation: RequirementOperation::Added,
                content: format!("Review {key}"),
                scenarios: vec!["Reviewed behavior".into()],
                content_fingerprint: format!("fixture:{key}"),
            })
            .collect::<Vec<_>>();
        let mut input = evidence.review_input(project, change, attempt, &basis, requirements, 1);
        input.commit_message = request.commit_message.clone();
        let mut reviewed = evidence.clone();
        reviewed
            .begin_review(
                session.clone(),
                action_id,
                request.request_id.clone(),
                input.clone(),
            )
            .expect("Review fixture");
        reviewed
            .finish_review_result(
                &session,
                &input,
                ReviewResult {
                    codebase: CodebaseVerdict {
                        summary: Some("Codebase assessment".into()),
                        approved: true,
                        reason: "Codebase verified".into(),
                    },
                    verdicts: keys
                        .iter()
                        .map(|key| RequirementVerdict {
                            summary: Some("Requirement assessment".into()),
                            requirement_key: key.clone(),
                            approved: true,
                            reason: "Requirement verified".into(),
                            evidence_feedback: Vec::new(),
                        })
                        .collect(),
                },
            )
            .expect("complete Review fixture");
        self.seal_exact(
            project, change, attempt, basis, keys, &reviewed, &actions, &request, &session, &input,
            material, None, None, command,
        )
    }
}
