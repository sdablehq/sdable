#![cfg(test)]
use super::*;
use crate::action::{
    ActionActor, ActionDefinition, ActionKey, ActionStatus, ActionStep, ActionStepStatus,
};
use crate::authority::RequirementRecord;
use crate::evidence::review::{CodebaseVerdict, RequirementVerdict, ReviewInput, ReviewResult};
use crate::evidence::{
    EvidenceBindingInput, EvidenceInput, EvidenceKind, EvidenceProvenance, EvidenceSource,
};
use rusqlite::params;

fn action() -> ActionExecution {
    let definition = ActionDefinition::registered(ActionKey::ImplementChange);
    ActionExecution {
        id: "implementation".to_owned().into(),
        project_id: "project".to_owned().into(),
        change_id: Some("change".to_owned().into()),
        attempt_id: Some("attempt".to_owned().into()),
        session_id: Some("first-worker".to_owned().into()),
        domain: definition.domain,
        actor: ActionActor::Human,
        kind: definition.key,
        title: "Work".into(),
        presentation: definition.presentation,
        status: ActionStatus::Active,
        started_at_ms: 1,
        updated_at_ms: 1,
        deadline_at_ms: 1000,
        objective: None,
        trigger: None,
        supersedes_execution_id: None,
        material_basis: None,
        configuration_basis: None,
        result_reason: None,
        result_source_turn_id: None,
        source_command_id: None,
        confirmation_basis: None,
        steps: definition
            .steps
            .iter()
            .map(|key| ActionStep {
                key: (*key).into(),
                status: ActionStepStatus::Active,
                ..Default::default()
            })
            .collect(),
        outputs: vec![],
        blocker: None,
        next_action: None,
        error_code: None,
        recoverable: false,
        result_summary: None,
        projection_revision: None,
        revision: 0,
    }
}

fn input(work: &mut FixtureDomains) -> ReviewInput {
    let project = ProjectId::from("project".to_owned());
    let change = ChangeId::from("change".to_owned());
    let attempt = AttemptId::from("attempt".to_owned());
    work.evidence
        .submit_evidence(
            &project,
            &change,
            &attempt,
            None,
            EvidenceInput {
                summary: "Evidence observation".into(),
                kind: EvidenceKind::Terminal,
                content: "actual observation".into(),
            },
            vec![EvidenceBindingInput {
                requirement_key: "r".into(),
                applicability_rationale: "observed promise".into(),
                limitations: vec![],
            }],
            "basis".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "submit-observation".into(),
        )
        .unwrap();
    let requirement: RequirementRecord = serde_json::from_value(serde_json::json!({
        "id":"r", "changeId":"change", "spec":"proof", "operation":"added",
        "content":"promise", "scenarios":["observation"], "contentFingerprint":"r"
    }))
    .unwrap();
    work.evidence
        .review_input(&project, &change, &attempt, "basis", vec![requirement], 1)
}

#[test]
fn sql_navigation_joins_actual_ready_requester_and_preserves_settled_status_on_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("review-navigation.sqlite3");
    let mut db = Connection::open(&path).unwrap();
    super::super::initialize_schema(&db).unwrap();
    crate::project_storage::bind_new_database_owner(
        &mut db,
        &ProjectId::from("project".to_owned()),
    )
    .unwrap();
    db.execute_batch(
        "CREATE TABLE changes(id TEXT PRIMARY KEY,stage TEXT);
        CREATE TABLE change_cleanup_progress(project_id TEXT,change_id TEXT,result_json TEXT);
        INSERT INTO changes VALUES('change','Running');",
    )
    .unwrap();
    db.execute_batch(super::super::round_blockers::SCHEMA).unwrap();
    super::super::project_owner::scope_round_rows(&db, None).unwrap();
    super::super::project_owner::scope_remaining_rows(&db, None).unwrap();
    db.pragma_update(None, "user_version", 48).unwrap();
    let project = ProjectId::from("project".to_owned());
    let mut work = FixtureDomains::default();
    let execution = action();
    work.actions.put(execution.clone()).unwrap();
    let input = input(&mut work);
    let requirement_key = input.bindings[0].requirement_key.clone();
    for (index, (status, uncovered, no_selected_evidence)) in [
        (ReviewResultStatus::Pending, false, false),
        (ReviewResultStatus::Approved, false, false),
        (ReviewResultStatus::ChangesRequested, false, false),
        (ReviewResultStatus::Failed, false, false),
        (ReviewResultStatus::ChangesRequested, true, false),
        (ReviewResultStatus::ChangesRequested, true, true),
    ]
    .into_iter()
    .enumerate()
    {
        let key = format!("request-{index}");
        let reviewer = SessionId::from(format!("reviewer-{index}"));
        let requester = SessionId::from(if index == 0 {
            "first-worker".to_owned()
        } else {
            format!("actual-later-worker-{index}")
        });
        let (request, _) = work
            .actions
            .submit_ready_request(
                &execution.id,
                &key,
                &requester,
                &format!("turn:request:{index}").into(),
                "fix: test ready message",
                index as u64 + 10,
            )
            .unwrap();
        let mut input = work.evidence.review_input(
            &input.project_id,
            &input.change_id,
            &input.attempt_id,
            if no_selected_evidence {
                "another-material"
            } else {
                &input.material_basis
            },
            input.requirements.clone(),
            input.frozen_definition_revision.unwrap(),
        );
        if uncovered {
            let mut requirement = input.requirements[0].clone();
            requirement.id = "uncovered".to_owned().into();
            input.requirements.push(requirement);
        }
        work.evidence
            .begin_review(
                reviewer.clone(),
                execution.id.clone(),
                request.request_id,
                input.clone(),
            )
            .unwrap();
        match status {
            ReviewResultStatus::Approved | ReviewResultStatus::ChangesRequested => {
                work.evidence
                    .finish_review_result(
                        &reviewer,
                        &input,
                        ReviewResult {
                            codebase: CodebaseVerdict {
                                summary: Some("Codebase assessment".into()),
                                approved: status == ReviewResultStatus::Approved,
                                reason: "specific codebase assessment".into(),
                            },
                            verdicts: input
                                .requirements
                                .iter()
                                .map(|requirement| RequirementVerdict {
                                    summary: Some("Requirement assessment".into()),
                                    requirement_key: requirement.id.as_str().into(),
                                    approved: requirement.id.as_str() == requirement_key
                                        && !no_selected_evidence,
                                    reason: "specific Requirement assessment".into(),
                                    evidence_feedback: vec![],
                                })
                                .collect(),
                        },
                    )
                    .unwrap();
            }
            ReviewResultStatus::Failed => work.evidence.fail_review_error(
                &reviewer,
                &crate::error::ErrorScope::named("agentToolFailed").message("transport failed"),
            ),
            ReviewResultStatus::Pending => {}
            ReviewResultStatus::Historical => {
                unreachable!("fixture creates current Review outcomes")
            }
        }
        work.actions
            .finish_submission(
                &execution.id,
                &key,
                Ok(serde_json::json!({"status":"continue"})),
                100 + index as u64,
            )
            .unwrap();
    }
    let tx = db.transaction().unwrap();
    super::super::write_fixture_domains(
        &tx,
        &project,
        &FixtureSelection::Project,
        &FixtureDomains::default(),
        &work,
    )
    .unwrap();
    tx.commit().unwrap();
    let mut saved = work
        .evidence
        .review_for_session(&SessionId::from("reviewer-1".to_owned()))
        .unwrap()
        .clone();
    saved.failure = Some("historical transport interruption".into());
    db.execute(
        "UPDATE work_reviews SET record_json=?1 WHERE id=?2",
        params![
            serde_json::to_string(&saved).unwrap(),
            saved.session_id.as_str()
        ],
    )
    .unwrap();
    assert_eq!(saved.result_status(), ReviewResultStatus::Approved);
    let before = read(&db).unwrap();
    assert_eq!(before.len(), 6);
    for (index, expected) in [
        ReviewResultStatus::Pending,
        ReviewResultStatus::Approved,
        ReviewResultStatus::ChangesRequested,
        ReviewResultStatus::Failed,
        ReviewResultStatus::ChangesRequested,
        ReviewResultStatus::ChangesRequested,
    ]
    .into_iter()
    .enumerate()
    {
        let item = before
            .iter()
            .find(|item| item.session_id.as_str() == format!("reviewer-{index}"))
            .unwrap();
        assert_eq!(item.status, expected);
        assert_eq!(
            item.status,
            work.evidence
                .review_for_session(&item.session_id)
                .unwrap()
                .result_status()
        );
        assert_eq!(
            item.requester_session_id.as_ref().unwrap().as_str(),
            if index == 0 {
                "first-worker".to_owned()
            } else {
                format!("actual-later-worker-{index}")
            }
        );
    }
    drop(db);
    let db = Connection::open(&path).unwrap();
    assert_eq!(read(&db).unwrap(), before);
    let repo = crate::authority_storage::AuthorityRepository::from_read_connection(
        Connection::open(&path).unwrap(),
        &project,
        crate::project_storage::database_identity(&path).unwrap(),
    );
    assert!(repo.review_session_summaries(&ProjectId::from("unrelated".to_owned())).is_err());

    db.execute("UPDATE work_reviews SET record_json=json_set(record_json,'$.readyRequestId',NULL) WHERE id='reviewer-0'", []).unwrap();
    db.execute(
        "UPDATE work_reviews SET action_id='another-execution' WHERE id='reviewer-1'",
        [],
    )
    .unwrap();
    let historical = read(&db).unwrap();
    for id in ["reviewer-0", "reviewer-1"] {
        let item = historical
            .iter()
            .find(|item| item.session_id.as_str() == id)
            .unwrap();
        assert!(item.requester_session_id.is_none());
        assert!(item.ready_request_id.is_none());
        assert!(item.request_created_at_ms.is_none());
    }
}

#[test]
fn review_summary_read_is_bounded_by_the_projection_limit() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("review-summary-limit.sqlite3");
    let mut db = Connection::open(&path).unwrap();
    super::super::initialize_schema(&db).unwrap();
    super::super::project_owner::scope_remaining_rows(&db, None).unwrap();
    let project = ProjectId::from("project".to_owned());
    crate::project_storage::bind_new_database_owner(&mut db, &project).unwrap();
    for index in 0..55 {
        let record = serde_json::json!({
            "input": {"attemptId": "attempt:limit", "materialBasis": "basis"},
            "failure": null,
            "verdicts": [],
            "policyDigest": "policy"
        });
        db.execute(
            "INSERT INTO work_reviews(id,change_id,action_id,session_id,record_json) VALUES(?1,'change','action',?1,?2)",
            params![format!("review-{index:02}"), record.to_string()],
        )
        .unwrap();
    }
    let rows = read(&db).unwrap();
    assert_eq!(rows.len(), 50);
    assert_eq!(rows.first().unwrap().session_id.as_str(), "review-00");
    assert_eq!(rows.last().unwrap().session_id.as_str(), "review-49");
}
