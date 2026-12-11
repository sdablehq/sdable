#![cfg(test)]
use super::*;
use crate::action::{ActionExecutionId, ActionStepStatus};
use crate::work_storage::FixtureSelection;
fn fixture() -> (tempfile::TempDir, AuthorityRepository, ChangeRecord) {
    let dir = tempfile::tempdir().unwrap();
    let p = ProjectId::from("proofs".to_string());
    let mut repo =
        AuthorityRepository::create_project(&dir.path().join("project.sqlite3"), &p).unwrap();
    let draft = repo
        .create_change(
            &p,
            "create".to_string().into(),
            CreateChangeInput {
                title: "Proofs".into(),
                description: "Core joint commit".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let running = repo
        .begin_running_with_basis(
            &p,
            &draft.id,
            "run".to_string().into(),
            draft.revision,
            "attempt".to_string().into(),
            draft.workspace.id.unwrap(),
            "main".into(),
            "head".into(),
            "catalog".into(),
            vec![],
        )
        .unwrap();
    (dir, repo, running)
}
fn action(change: &ChangeRecord, id: &str, kind: ActionKey) -> ActionExecution {
    let definition = crate::action::ActionDefinition::registered(kind);
    serde_json::from_value(serde_json::json!({
        "id":id,"projectId":change.project_id,"changeId":change.id,"attemptId":change.attempt_id,
        "domain":definition.domain,"actor":{"kind":"human"},"kind":kind,"title":"Proof",
        "presentation":definition.presentation,"status":"active","startedAtMs":1,"updatedAtMs":1,"deadlineAtMs":10,
        "resultSourceTurnId":null,"materialBasis":"material","configurationBasis":"configuration",
        "steps":definition.steps.iter().map(|key|serde_json::json!({"key":key,"status":"pending"})).collect::<Vec<_>>(),"revision":0
    })).unwrap()
}
#[test]
fn core_admission_serializes_competing_implementation_objectives() {
    let (dir, mut first, change) = fixture();
    let second = AuthorityRepository::open(&dir.path().join("project.sqlite3")).unwrap();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let path = dir.path().join("project.sqlite3");
    let contender = action(&change, "two", ActionKey::ImplementChange);
    let other_barrier = barrier.clone();
    let worker = std::thread::spawn(move || {
        let mut repo = AuthorityRepository::open(&path).unwrap();
        other_barrier.wait();
        repo.put_action(contender)
    });
    barrier.wait();
    let first_result = first.put_action(action(&change, "one", ActionKey::ImplementChange));
    let second_result = worker.join().unwrap();
    assert_ne!(first_result.is_ok(), second_result.is_ok());
    let one = first_result.or(second_result).unwrap();
    assert_eq!(first.put_action(one.clone()).unwrap(), one);
    let mut changed = one.clone();
    changed.attempt_id = Some("other".to_string().into());
    assert!(first.put_action(changed).is_err());
    let work = second
        .read_fixture_domains(
            &change.project_id,
            &FixtureSelection::Change(change.id.clone()),
        )
        .unwrap();
    assert_eq!(
        work.actions
            .executions_for_project(&change.project_id)
            .len(),
        1
    );
}
#[test]
fn gate_requires_original_basis_and_full_result_replay() {
    let (_dir, mut repo, change) = fixture();
    let mut completed = action(&change, "gate", ActionKey::VerifyCandidate);
    completed.status = ActionStatus::Completed;
    completed
        .steps
        .iter_mut()
        .for_each(|step| step.status = ActionStepStatus::Completed);
    let result = CandidateGateResult {
        project_id: change.project_id.clone(),
        change_id: change.id.clone(),
        attempt_id: change.attempt_id.clone().unwrap(),
        action_execution_id: completed.id.clone(),
        material_basis: "material".into(),
        configuration_basis: "configuration".into(),
        outcome: CandidateGateOutcome::Succeeded,
        reason: None,
    };
    assert!(
        repo.commit_gate_result(completed.clone(), result.clone())
            .is_err()
    );
    repo.admit_candidate_verification(action(&change, "gate", ActionKey::VerifyCandidate))
        .unwrap();
    let mut mismatch = completed.clone();
    mismatch.material_basis = Some("other".into());
    assert!(repo.commit_gate_result(mismatch, result.clone()).is_err());
    let saved = repo
        .commit_gate_result(completed.clone(), result.clone())
        .unwrap();
    assert_eq!(
        repo.commit_gate_result(completed.clone(), result.clone())
            .unwrap(),
        saved
    );
    completed.result_summary = Some(serde_json::json!({"different":true}));
    assert!(repo.commit_gate_result(completed, result).is_err());
    assert!(
        repo.update_action(
            &change.project_id,
            &ActionExecutionId::from("gate".to_string()),
            None,
            20,
            |action| {
                action.status = ActionStatus::Active;
                Ok(())
            }
        )
        .is_err()
    );
}

#[test]
fn evidence_joint_command_rejects_scope_and_payload_conflicts_without_partial_facts() {
    let (_dir, mut repo, change) = fixture();
    let mut admitted = action(&change, "admission", ActionKey::AdmitEvidence);
    admitted.status = ActionStatus::Completed;
    admitted
        .steps
        .iter_mut()
        .for_each(|step| step.status = ActionStepStatus::Completed);
    let submit = |repo: &mut AuthorityRepository,
                  proposed: ActionExecution,
                  content: &str,
                  source,
                  summary: &str| {
        repo.submit_evidence(
            &change.project_id,
            &change.id,
            change.attempt_id.as_ref().unwrap(),
            None,
            EvidenceInput {
                kind: EvidenceKind::Text,
                summary: summary.into(),
                content: content.into(),
            },
            vec![],
            "material".into(),
            EvidenceProvenance {
                source,
                source_action_execution: Some(proposed.id.clone()),
            },
            "admission-command".into(),
            Some(proposed),
        )
    };
    let mut wrong = admitted.clone();
    wrong.attempt_id = Some("wrong".to_string().into());
    assert!(
        submit(
            &mut repo,
            wrong,
            "original",
            EvidenceSource::HumanAdmission,
            "Observation"
        )
        .is_err()
    );
    assert!(
        submit(
            &mut repo,
            admitted.clone(),
            "original",
            EvidenceSource::HumanAdmission,
            "invalid\nsummary"
        )
        .is_err()
    );
    let scope = FixtureSelection::Change(change.id.clone());
    assert!(
        repo.read_fixture_domains(&change.project_id, &scope)
            .unwrap()
            .evidence
            .evidence_for_project(&change.project_id)
            .is_empty()
    );
    assert!(
        repo.read_fixture_domains(&change.project_id, &scope)
            .unwrap()
            .actions
            .executions_for_project(&change.project_id)
            .is_empty()
    );
    let result = submit(
        &mut repo,
        admitted.clone(),
        "original",
        EvidenceSource::HumanAdmission,
        "Observation",
    )
    .unwrap();
    assert_eq!(
        submit(
            &mut repo,
            admitted.clone(),
            "original",
            EvidenceSource::HumanAdmission,
            "  Observation  "
        )
        .unwrap(),
        result
    );
    assert!(
        submit(
            &mut repo,
            admitted.clone(),
            "changed",
            EvidenceSource::HumanAdmission,
            "Observation"
        )
        .is_err()
    );
    assert!(
        submit(
            &mut repo,
            admitted.clone(),
            "original",
            EvidenceSource::HumanAdmission,
            "Changed observation"
        )
        .is_err()
    );
    assert!(
        submit(
            &mut repo,
            admitted,
            "original",
            EvidenceSource::HostObservation,
            "Observation"
        )
        .is_err()
    );
    let work = repo
        .read_fixture_domains(&change.project_id, &scope)
        .unwrap();
    assert_eq!(
        work.evidence.evidence_for_project(&change.project_id),
        vec![result.evidence]
    );
    assert_eq!(
        work.actions
            .executions_for_project(&change.project_id)
            .len(),
        1
    );
}

#[test]
fn runtime_view_loads_current_attempt_evidence_without_decoding_old_attempt_bodies() {
    let (_dir, mut repo, change) = fixture();
    let result = repo
        .submit_evidence(
            &change.project_id,
            &change.id,
            change.attempt_id.as_ref().unwrap(),
            None,
            EvidenceInput {
                kind: EvidenceKind::Text,
                summary: "current".into(),
                content: "current observation".into(),
            },
            vec![],
            "material".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "current-command".into(),
            None,
        )
        .unwrap();
    repo.db.execute("INSERT INTO work_evidence(id,change_id,record_json) VALUES('old',?1,'{\"attemptId\":\"old-attempt\",\"content\":\"old body\"}')", [change.id.as_str()]).unwrap();
    repo.db.execute("INSERT INTO work_bindings(id,change_id,record_json) VALUES('old-binding',?1,'{\"evidenceId\":\"old\"}')", [change.id.as_str()]).unwrap();
    assert!(
        repo.read_change_fixture(&change.project_id, &change.id)
            .is_err()
    );
    let (_, scoped) = repo
        .change_verification_snapshot(&change.project_id, &change.id, change.revision)
        .unwrap();
    assert_eq!(
        scoped
            .evidence
            .evidence_for_change(&change.project_id, &change.id),
        vec![result.evidence]
    );
    assert!(
        scoped
            .evidence
            .bindings_for_change(&change.project_id, &change.id)
            .is_empty()
    );
}

#[test]
fn agent_evidence_replay_checks_the_normalized_author_summary() {
    let (_dir, mut repo, change) = fixture();
    let mut input = EvidenceInput {
        kind: EvidenceKind::Text,
        summary: "Observed result".into(),
        content: "Original observation".into(),
    };
    let result = repo
        .submit_evidence(
            &change.project_id,
            &change.id,
            change.attempt_id.as_ref().unwrap(),
            None,
            input.clone(),
            vec![],
            "material".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "agent-observation".into(),
            None,
        )
        .unwrap();
    input.summary = "  Observed result  ".into();
    assert_eq!(
        repo.replay_agent_evidence(
            &change.project_id,
            &change.id,
            &input,
            &[],
            "agent-observation"
        )
        .unwrap(),
        Some(result)
    );
    for summary in ["Changed observation", "invalid\nsummary", ""] {
        input.summary = summary.into();
        assert!(
            repo.replay_agent_evidence(
                &change.project_id,
                &change.id,
                &input,
                &[],
                "agent-observation"
            )
            .is_err()
        );
    }
}

#[test]
fn independent_changes_admit_and_settle_without_sharing_objective_state() {
    let (_dir, mut repo, first) = fixture();
    let draft = repo
        .create_change(
            &first.project_id,
            "create-two".to_string().into(),
            CreateChangeInput {
                title: "Independent".into(),
                description: "A separate objective".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let second = repo
        .begin_running_with_basis(
            &first.project_id,
            &draft.id,
            "run-two".to_string().into(),
            draft.revision,
            "attempt-two".to_string().into(),
            draft.workspace.id.unwrap(),
            "main".into(),
            "head".into(),
            "catalog".into(),
            vec![],
        )
        .unwrap();
    let left = repo
        .put_action(action(&first, "left", ActionKey::ImplementChange))
        .unwrap();
    let right = repo
        .put_action(action(&second, "right", ActionKey::ImplementChange))
        .unwrap();
    repo.update_action(
        &first.project_id,
        &left.id,
        Some(left.revision),
        20,
        |action| {
            action.status = ActionStatus::Cancelled;
            action
                .steps
                .iter_mut()
                .for_each(|step| step.status = ActionStepStatus::Skipped);
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(
        repo.read_fixture_domains(
            &second.project_id,
            &FixtureSelection::Change(second.id.clone())
        )
        .unwrap()
        .actions
        .execution(&right.id)
        .unwrap(),
        &right
    );
}

#[test]
fn referenced_evidence_replays_the_first_snapshot_without_reading_the_source_again() {
    let (_dir, mut repo, change) = fixture();
    let attempt = change.attempt_id.clone().unwrap();
    let range = crate::evidence::EvidenceRange {
        start_line: 1,
        end_line: 2,
    };
    let reference = crate::evidence::EvidenceReference::WorktreeFile {
        path: "src/lib.rs".into(),
        range: Some(range),
    };
    let origin = crate::evidence::EvidenceOrigin::WorktreeFile {
        path: "src/lib.rs".into(),
        file_hash: format!("sha256:{}", "b".repeat(64)),
        head: Some("head".into()),
        range,
        requested_range: Some(range),
    };
    let submitted = repo
        .submit_snapshot(
            &change.project_id,
            &change.id,
            &attempt,
            None,
            crate::evidence::EvidenceSnapshot {
                kind: crate::evidence::EvidenceKind::Code,
                summary: "Observed source".into(),
                content: "first\nsecond\n".into(),
                origin: Some(origin.clone()),
            },
            vec![],
            "basis".into(),
            crate::evidence::EvidenceProvenance {
                source: crate::evidence::EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "reference-command".into(),
            None,
        )
        .unwrap();
    let replayed = repo
        .replay_referenced_evidence(
            &change.project_id,
            &change.id,
            crate::evidence::EvidenceKind::Code,
            &reference,
            "Observed source",
            &[],
            "reference-command",
        )
        .unwrap()
        .expect("the original snapshot replays from its receipt");
    assert_eq!(replayed.evidence.id, submitted.evidence.id);
    assert_eq!(replayed.evidence.origin.as_ref(), Some(&origin));

    let changed_range = crate::evidence::EvidenceReference::WorktreeFile {
        path: "src/lib.rs".into(),
        range: Some(crate::evidence::EvidenceRange {
            start_line: 2,
            end_line: 2,
        }),
    };
    assert!(
        repo.replay_referenced_evidence(
            &change.project_id,
            &change.id,
            crate::evidence::EvidenceKind::Code,
            &changed_range,
            "Observed source",
            &[],
            "reference-command",
        )
        .is_err(),
        "the same request key cannot silently change its saved range"
    );
    let omitted_range = crate::evidence::EvidenceReference::WorktreeFile {
        path: "src/lib.rs".into(),
        range: None,
    };
    assert!(
        repo.replay_referenced_evidence(
            &change.project_id,
            &change.id,
            crate::evidence::EvidenceKind::Code,
            &omitted_range,
            "Observed source",
            &[],
            "reference-command",
        )
        .is_err(),
        "omitting the range requests the full source and conflicts with the saved partial interval"
    );
    assert!(
        repo.replay_referenced_evidence(
            &change.project_id,
            &change.id,
            crate::evidence::EvidenceKind::Code,
            &reference,
            "Changed summary",
            &[],
            "reference-command",
        )
        .is_err(),
        "the same request key cannot silently change its summary"
    );
}

#[test]
fn verification_snapshot_loads_the_completed_accept_review_and_done_conclusion() {
    use crate::acceptance::{AcceptPresentedBasis, AcceptProgress, AcceptStepState};
    use crate::authority::{
        RequirementId, RequirementKind, RequirementOperation, RequirementRecord,
    };
    use crate::candidate::{CandidateId, CandidateReviewBasis};
    use crate::evidence::{
        EvidenceBindingInput, EvidenceInput, EvidenceKind, EvidenceProvenance, EvidenceSource,
        EvidenceStore,
        review::{CodebaseVerdict, RequirementVerdict, ReviewResult},
    };
    use crate::session::SessionId;

    let (_dir, mut repo, change) = fixture();
    let project = change.project_id.clone();
    let requirement = RequirementRecord {
        id: RequirementId::from("requirement:done".to_string()),
        change_id: change.id.clone(),
        kind: RequirementKind::OpenSpec,
        spec: "user-interface/evidence-reader".into(),
        operation: RequirementOperation::Modified,
        content: "Done reads the fixed review".into(),
        scenarios: vec!["Done conclusion".into()],
        content_fingerprint: "requirement:done".into(),
    };
    repo.update_change(&project, &change.id, &[], &[], |authority| {
        authority
            .changes
            .get_mut(&change.id)
            .expect("running change")
            .requirements = vec![requirement.clone()];
        Ok(())
    })
    .unwrap();
    let attempt = change.attempt_id.clone().unwrap();
    let mut evidence = EvidenceStore::default();
    evidence
        .submit_evidence(
            &project,
            &change.id,
            &attempt,
            None,
            EvidenceInput {
                summary: "Reviewed observation".into(),
                kind: EvidenceKind::Text,
                content: "reviewed material".into(),
            },
            vec![EvidenceBindingInput {
                requirement_key: requirement.id.as_str().into(),
                applicability_rationale: "reviewed binding".into(),
                limitations: vec![],
            }],
            "material".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "done-reviewed-evidence".into(),
        )
        .unwrap();
    let mut input = evidence.review_input(
        &project,
        &change.id,
        &attempt,
        "material",
        vec![requirement.clone()],
        change.frozen_definition.as_ref().unwrap().revision,
    );
    input.commit_message = Some("fix: done\n".into());
    let session = SessionId::from("review:done".to_string());
    evidence
        .begin_review(
            session.clone(),
            ActionExecutionId::from("execution:done".to_string()),
            "ready:done".into(),
            input.clone(),
        )
        .unwrap();
    let review = evidence
        .finish_review_result(
            &session,
            &input,
            ReviewResult {
                codebase: CodebaseVerdict {
                    summary: Some("Codebase assessment".into()),
                    approved: true,
                    reason: "Codebase reason".into(),
                },
                verdicts: vec![RequirementVerdict {
                    summary: Some("Requirement assessment".into()),
                    requirement_key: requirement.id.as_str().into(),
                    approved: false,
                    reason: "Requirement reason".into(),
                    evidence_feedback: vec![],
                }],
            },
        )
        .unwrap();
    evidence
        .submit_evidence(
            &project,
            &change.id,
            &attempt,
            None,
            EvidenceInput {
                summary: "Later observation".into(),
                kind: EvidenceKind::Text,
                content: "later material".into(),
            },
            vec![EvidenceBindingInput {
                requirement_key: requirement.id.as_str().into(),
                applicability_rationale: "later binding".into(),
                limitations: vec![],
            }],
            "material".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "done-later-evidence".into(),
        )
        .unwrap();
    repo.seed_domains_for_test(
        &project,
        &FixtureSelection::Change(change.id.clone()),
        |work| {
            work.evidence = evidence;
            Ok(())
        },
    )
    .unwrap();
    let (ready, _) = repo
        .update_change(
            &project,
            &change.id,
            &[crate::authority::CommandId::from("ready:done".to_string())],
            &[],
            |authority| {
                authority
                    .form_ready_with_review_fixture_and_basis(
                        &project,
                        &change.id,
                        crate::authority::CommandId::from("ready:done".to_string()),
                        change.revision,
                        attempt.clone(),
                        "material".into(),
                    )
                    .map_err(crate::error::ErrorInput::from)
            },
        )
        .unwrap();
    let mut progress = AcceptProgress::new(
        project.clone(),
        change.id.clone(),
        ready.revision,
        "accept:done".into(),
    );
    progress.presented_basis = Some(AcceptPresentedBasis {
        execution_source: None,
        final_commit_message: Some("fix: done\n".into()),
        candidate_id: CandidateId::from("candidate:done".to_owned()),
        candidate_basis: "material".into(),
        review_basis: CandidateReviewBasis {
            ready_request_id: "ready:done".into(),
            review_session_id: session.clone(),
            policy_digest: review.policy_digest.clone(),
            semantic_input_digest: crate::evidence::review::semantic_input_digest(&input),
            result: review.result.clone().unwrap(),
        },
        limitations: vec![],
        integration: None,
    });
    for step in &mut progress.steps {
        step.state = AcceptStepState::Completed;
    }
    let lease = repo
        .update_change(&project, &change.id, &[], &[], |authority| {
            authority.set_accept_progress(progress)?;
            authority
                .acquire_writer_lease(&project, "host")
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    repo.update_change(&project, &change.id, &[], &[], |authority| {
        authority
            .prepare_accept_finalization(&project, &change.id, &lease)
            .map_err(crate::error::ErrorInput::from)
    })
    .unwrap();
    repo.update_change(&project, &change.id, &[], &[], |authority| {
        authority
            .complete_accept_finalization(&project, &change.id, &lease)
            .map_err(crate::error::ErrorInput::from)
    })
    .unwrap();
    let done = repo.change(&project, &change.id).unwrap();
    assert_eq!(done.stage, Stage::Done);
    let (authority, proofs) = repo
        .change_verification_snapshot(&project, &change.id, done.revision)
        .unwrap();
    assert_eq!(
        authority
            .accept_progress(&change.id)
            .expect("verification snapshot must load accept progress")
            .presented_basis
            .as_ref()
            .expect("presented basis")
            .review_basis
            .review_session_id,
        session
    );
    let runtime = crate::change_runtime::ChangeRuntime::build(
        done.clone(),
        &authority,
        &crate::session::SessionStore::default(),
        &proofs.actions,
        &proofs.evidence,
        &proofs.candidates,
        &crate::candidate_gate::CandidateGateStore::default(),
    );
    let (projection, diagnostic) = proofs.read_recorded_projection(&runtime, &authority);
    assert!(diagnostic.is_none(), "{diagnostic:?}");
    let read = projection
        .requirement_evidence
        .iter()
        .find(|item| item.requirement_key == requirement.id.as_str())
        .expect("requirement read");
    assert_eq!(read.binding_ids.len(), 2);
    assert_eq!(
        read.status,
        crate::change_read_projection::RequirementReadStatus::NotApproved
    );
    assert_eq!(
        read.review_summary.as_deref(),
        Some("Requirement assessment")
    );
    assert_eq!(read.review_reason.as_deref(), Some("Requirement reason"));
    assert!(projection.recorded_review);
}
