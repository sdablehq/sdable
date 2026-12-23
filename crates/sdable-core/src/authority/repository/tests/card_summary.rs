#![cfg(test)]
use super::*;
use crate::{
    action::{ActionExecutionId, ActionKey, ready_request::ReadyRequest},
    authority::{
        AttemptId, ChangeRequirementSummary, RequirementId, RequirementKind,
        RequirementOperation, RequirementRecord, RequirementSummary,
    },
    candidate::{CandidateId, CandidateRecord, CandidateReviewBasis},
    change_read_projection::RequirementReadStatus,
    change_runtime::{ChangeRuntime, ChangeRuntimeSessions},
    evidence::{
        EvidenceBinding, EvidenceBindingId, EvidenceId, EvidenceKind, EvidenceRecord,
        EvidenceSource,
        review::{CodebaseVerdict, EvidenceReview, RequirementVerdict, ReviewInput, ReviewResult},
    },
    session::{SessionId, TurnId},
};

fn requirement(change_id: &ChangeId, id: &str) -> RequirementRecord {
    RequirementRecord {
        id: RequirementId::from(id.to_string()),
        change_id: change_id.clone(),
        kind: RequirementKind::OpenSpec,
        spec: "summary".into(),
        operation: RequirementOperation::Added,
        content: format!("Promise {id}"),
        scenarios: vec!["Scenario".into()],
        content_fingerprint: format!("fp:{id}"),
    }
}

fn insert_row(
    repo: &AuthorityRepository,
    table: &str,
    id: &str,
    change: &ChangeId,
    action: Option<&str>,
    session: Option<&str>,
    value: &impl serde::Serialize,
) {
    let json = serde_json::to_string(value).unwrap();
    repo.db
        .execute(
            &format!(
                "INSERT INTO {table}(id,change_id,action_id,session_id,record_json) VALUES(?1,?2,?3,?4,?5)"
            ),
            (id, change.as_str(), action, session, json),
        )
        .unwrap();
}

/// Builds one persisted Ready state through the real work tables so the
/// batch summary reader participates in the same verification snapshot as
/// the detail reader.
fn persist_ready_state(repo: &mut AuthorityRepository, requirement_ids: &[&str]) -> ChangeRecord {
    persist_ready_state_named(repo, "default", requirement_ids)
}

fn persist_ready_state_named(
    repo: &mut AuthorityRepository,
    suffix: &str,
    requirement_ids: &[&str],
) -> ChangeRecord {
    let draft = repo
        .create_change(
            &p(),
            c(&format!("summary-create-{suffix}")),
            CreateChangeInput {
                title: "Summary".into(),
                description: "Description".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let requirements: Vec<_> = requirement_ids
        .iter()
        .map(|id| requirement(&draft.id, id))
        .collect();
    repo.update_change(&p(), &draft.id, &[], &[], |authority| {
        let change = authority.changes.get_mut(&draft.id).unwrap();
        change.requirement_keys = requirements
            .iter()
            .map(|item| item.id.as_str().to_owned())
            .collect();
        change.requirements = requirements;
        Ok(())
    })
    .unwrap();
    let draft = repo.change(&p(), &draft.id).unwrap();
    let running = repo
        .update_change(
            &p(),
            &draft.id,
            &[c(&format!("summary-run-{suffix}"))],
            &[],
            |authority| {
                let change = authority.changes.get(&draft.id).unwrap();
                let workspace_id = change.workspace.id.clone().unwrap();
                authority
                    .begin_running_with_basis(
                        &p(),
                        &draft.id,
                        c(&format!("summary-run-{suffix}")),
                        change.revision,
                        AttemptId::from(format!("attempt-{suffix}")),
                        workspace_id,
                        "main".into(),
                        "basis".into(),
                        "catalog".into(),
                        vec![],
                    )
                    .map_err(Into::into)
            },
        )
        .unwrap();
    let attempt = running.attempt_id.clone().unwrap();
    let requirements = running.requirements.clone();
    let frozen_revision = running.frozen_definition.as_ref().unwrap().revision;

    let execution_id = ActionExecutionId::from(format!("execution:summary-{suffix}"));
    let action_session = SessionId::from(format!("session:implement-{suffix}"));
    let review_session = SessionId::from(format!("session:review-{suffix}"));
    let action: crate::action::ActionExecution = serde_json::from_value(serde_json::json!({
        "id": execution_id,
        "projectId": running.project_id,
        "changeId": running.id,
        "attemptId": attempt,
        "sessionId": action_session,
        "domain": "change",
        "actor": {"kind": "agent", "sessionId": action_session},
        "kind": ActionKey::ImplementChange,
        "title": "Implement",
        "presentation": "inline",
        "status": "active",
        "startedAtMs": 1,
        "updatedAtMs": 1,
        "deadlineAtMs": 100,
        "resultSourceTurnId": null,
        "steps": [{"key": "implement", "status": "active"}],
        "revision": 0
    }))
    .unwrap();
    let request_id = format!("ready:summary-{suffix}");
    let commitment = "fix: summary";
    let request = ReadyRequest {
        request_id: request_id.clone(),
        round_id: None,
        execution_id: execution_id.clone(),
        requester_session_id: Some(action_session.clone()),
        requester_turn_id: Some(TurnId::from(format!("turn:summary-{suffix}"))),
        commit_message: Some(commitment.into()),
        work_report: None,
        request_key: "ready".into(),
        status: crate::work_round::SubmissionStatus::Completed,
        created_at_ms: 1,
        updated_at_ms: 2,
        result: Some(serde_json::json!({
            "status": "ready",
            "changeId": running.id,
            "candidateBasis": "candidate",
            "revision": 1,
            "reviewRevision": 1,
            "review": {"reviewSessionId": review_session}
        })),
        error: None,
    };

    let shared_id = format!("evidence:shared-{suffix}");
    let content = "shared observation";
    let evidence = (!requirement_ids.is_empty()).then(|| -> EvidenceRecord {
        serde_json::from_value(serde_json::json!({
            "id": shared_id,
            "projectId": running.project_id,
            "changeId": running.id,
            "attemptId": attempt,
            "observerSession": null,
            "source": EvidenceSource::AgentReport,
            "kind": EvidenceKind::Text,
            "contentHash": crate::evidence::resources::content_hash(EvidenceKind::Text, content).unwrap(),
            "summary": "Shared observation",
            "content": content,
        }))
        .unwrap()
    });
    let bindings: Vec<EvidenceBinding> = requirement_ids
        .iter()
        .take(2)
        .enumerate()
        .map(|(index, requirement_key)| EvidenceBinding {
            id: EvidenceBindingId::from(format!("binding:shared-{suffix}-{index}")),
            evidence_id: EvidenceId::from(shared_id.clone()),
            requirement_key: (*requirement_key).to_string(),
            applicability_rationale: "Shared material applies to both requirements".into(),
            limitations: vec![],
            source: EvidenceSource::AgentReport,
            material_basis: "candidate".into(),
            source_action_execution: None,
        })
        .collect();

    let input = ReviewInput {
        commit_message: Some(commitment.into()),
        human_review: None,
        project_id: running.project_id.clone(),
        change_id: running.id.clone(),
        attempt_id: attempt.clone(),
        material_basis: "candidate".into(),
        requirements,
        evidence: evidence.iter().cloned().collect(),
        bindings: bindings.clone(),
        preview_context: None,
        frozen_definition_revision: Some(frozen_revision),
    };
    let result = ReviewResult {
        codebase: CodebaseVerdict {
            summary: Some("code".into()),
            approved: true,
            reason: "verified".into(),
        },
        verdicts: requirement_ids
            .iter()
            .take(2)
            .enumerate()
            .map(|(index, requirement_key)| RequirementVerdict {
                summary: Some(if index == 0 { "approved" } else { "not approved" }.into()),
                requirement_key: (*requirement_key).into(),
                approved: index == 0,
                reason: if index == 0 { "verified" } else { "missing" }.into(),
                evidence_feedback: vec![],
            })
            .collect(),
    };
    let review = EvidenceReview {
        session_id: review_session.clone(),
        execution_id: execution_id.clone(),
        ready_request_id: Some(request_id.clone()),
        policy_digest: crate::evidence::review::policy_digest(),
        input: input.clone(),
        verdicts: None,
        result: Some(result.clone()),
        failure: None,
        failure_diagnostic: None,
    };
    let candidate = CandidateRecord {
        id: CandidateId::from(format!("candidate:summary-{suffix}")),
        project_id: running.project_id.clone(),
        change_id: running.id.clone(),
        attempt_id: attempt,
        candidate_basis: "candidate".into(),
        material_fingerprint: String::new(),
        gate_configuration_basis: None,
        requirement_keys: input
            .requirements
            .iter()
            .map(|item| item.id.as_str().to_owned())
            .collect(),
        evidence_ids: evidence.iter().map(|item| item.id.clone()).collect(),
        review_basis: Some(CandidateReviewBasis {
            ready_request_id: request_id.clone(),
            review_session_id: review_session.clone(),
            policy_digest: crate::evidence::review::policy_digest(),
            semantic_input_digest: crate::evidence::review::semantic_input_digest(&input),
            result,
        }),
        sealed: true,
    };

    repo.db
        .execute(
            "UPDATE changes SET stage='Ready', execution_state='idle', candidate_basis='candidate', review_revision=1 WHERE id=?1",
            [running.id.as_str()],
        )
        .unwrap();
    insert_row(repo, "work_actions", execution_id.as_str(), &running.id, Some(execution_id.as_str()),
        Some(action_session.as_str()), &action);
    insert_row(repo, "work_round_submissions", &request_id, &running.id, Some(execution_id.as_str()),
        Some(action_session.as_str()), &request);
    insert_row(repo, "work_reviews", review_session.as_str(), &running.id, Some(execution_id.as_str()),
        None, &review);
    insert_row(repo, "work_candidates", candidate.id.as_str(), &running.id, None, None, &candidate);
    if let Some(evidence) = &evidence {
        insert_row(repo, "work_evidence", evidence.id.as_str(), &running.id, None, None, evidence);
    }
    for binding in &bindings {
        insert_row(repo, "work_bindings", binding.id.as_str(), &running.id, None, None, binding);
    }
    repo.change(&p(), &running.id).unwrap()
}

fn detail_counts(repo: &AuthorityRepository, change: &ChangeRecord) -> RequirementSummary {
    let (authority, proofs) = repo
        .change_verification_snapshot(&p(), &change.id, change.revision)
        .unwrap();
    let record = authority
        .changes()
        .find(|item| item.id == change.id)
        .cloned()
        .unwrap();
    let runtime = ChangeRuntime::build_with_session_projection(
        record,
        &authority,
        ChangeRuntimeSessions::from_activity(false, Vec::new()),
        &proofs.actions,
        &proofs.evidence,
        &proofs.candidates,
        &Default::default(),
    );
    let (projection, diagnostic) = proofs.read_recorded_projection(&runtime, &authority);
    assert!(diagnostic.is_none(), "{diagnostic:?}");
    let mut counts = RequirementSummary::default();
    for item in projection.requirement_evidence {
        match item.status {
            RequirementReadStatus::Approved => counts.approved += 1,
            RequirementReadStatus::NotApproved => counts.not_approved += 1,
            RequirementReadStatus::Unverified => counts.unverified += 1,
        }
    }
    counts
}

#[test]
fn ready_card_summary_matches_the_detail_assessment_for_the_same_candidate() {
    let (_dir, mut repo, _draft) = repo();
    let ready = persist_ready_state(&mut repo, &["r1", "r2", "r3"]);
    let summaries: Vec<ChangeRequirementSummary> = repo
        .read_ready_requirement_summaries(&p(), &[ready.id.clone(), ready.id.clone()])
        .unwrap();
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].change_id, ready.id);
    assert_eq!(summaries[0].revision, ready.revision);
    assert_eq!(summaries[0].candidate_basis.as_deref(), Some("candidate"));
    let expected = RequirementSummary {
        approved: 1,
        not_approved: 1,
        unverified: 1,
    };
    assert_eq!(summaries[0].summary, Some(expected));
    assert_eq!(detail_counts(&repo, &ready), expected);
    let bindings: i64 = repo
        .db
        .query_row(
            "SELECT COUNT(*) FROM work_bindings WHERE change_id=?1",
            [ready.id.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    let shared_evidence: i64 = repo
        .db
        .query_row(
            "SELECT COUNT(DISTINCT json_extract(record_json,'$.evidenceId')) FROM work_bindings WHERE change_id=?1",
            [ready.id.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!((bindings, shared_evidence), (2, 1));

    repo.db
        .execute("DELETE FROM work_candidates WHERE change_id=?1", [ready.id.as_str()])
        .unwrap();
    let missing = repo
        .read_ready_requirement_summaries(&p(), std::slice::from_ref(&ready.id))
        .unwrap();
    assert_eq!(missing[0].summary, None, "a missing review source is unknown, not empty");
}

#[test]
fn ready_card_summary_distinguishes_an_empty_requirement_set_from_unknown() {
    let (_dir, mut repo, _draft) = repo();
    let ready = persist_ready_state(&mut repo, &[]);
    let summaries = repo
        .read_ready_requirement_summaries(&p(), &[ready.id.clone()])
        .unwrap();
    assert_eq!(summaries[0].summary, Some(RequirementSummary::default()));
    assert_eq!(detail_counts(&repo, &ready), RequirementSummary::default());

    repo.db
        .execute("DELETE FROM work_reviews WHERE change_id=?1", [ready.id.as_str()])
        .unwrap();
    let still_empty = repo
        .read_ready_requirement_summaries(&p(), &[ready.id.clone()])
        .unwrap();
    assert_eq!(still_empty[0].summary, Some(RequirementSummary::default()));
}

#[test]
fn ready_card_summary_reports_non_ready_changes_as_unknown_and_rejects_oversized_batches() {
    let (_dir, repo, draft) = repo();
    let summaries = repo
        .read_ready_requirement_summaries(&p(), std::slice::from_ref(&draft.id))
        .unwrap();
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].change_id, draft.id);
    assert_eq!(summaries[0].summary, None);

    let ids: Vec<ChangeId> = (0..101).map(|index| ChangeId::from(format!("missing-{index}"))).collect();
    assert!(repo.read_ready_requirement_summaries(&p(), &ids).is_err());
    assert!(repo
        .read_ready_requirement_summaries(&p(), &[ChangeId::from("missing".to_string())])
        .unwrap()
        .is_empty());
}

#[test]
fn ready_card_summary_reads_batch_rows_once_instead_of_per_card_snapshots() {
    let (_dir, mut repo, _draft) = repo();
    let first = persist_ready_state_named(&mut repo, "first", &["r1", "r2", "r3"]);
    let second = persist_ready_state_named(&mut repo, "second", &["s1", "s2", "s3"]);

    std::thread_local! {
        static STATEMENTS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    use rusqlite::trace::{TraceEvent, TraceEventCodes};
    repo.db.trace_v2(
        TraceEventCodes::SQLITE_TRACE_PROFILE,
        Some(|event| {
            if let TraceEvent::Profile(statement, _) = event {
                STATEMENTS.with_borrow_mut(|statements| {
                    statements.push(statement.sql().into_owned());
                });
            }
        }),
    );
    let summaries = repo
        .read_ready_requirement_summaries(&p(), &[first.id.clone(), second.id.clone()])
        .unwrap();
    repo.db.trace_v2(TraceEventCodes::SQLITE_TRACE_PROFILE, None);
    let statements = STATEMENTS.with_borrow_mut(std::mem::take);
    let selects: Vec<_> = statements
        .iter()
        .filter(|statement| statement.trim_start().starts_with("SELECT "))
        .collect();
    assert_eq!(summaries.len(), 2);
    assert!(summaries.iter().all(|item| item.summary == Some(RequirementSummary {
        approved: 1,
        not_approved: 1,
        unverified: 1,
    })));
    assert!(selects.len() <= 12, "expected one bounded batch read, got {} SELECTs: {selects:#?}", selects.len());
    assert!(!selects.iter().any(|statement| statement.contains("work_evidence WHERE change_id=:scope")));
}
