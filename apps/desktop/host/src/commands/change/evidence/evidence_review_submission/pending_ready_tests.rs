#![cfg(test)]
use super::test_support::fixture;
use super::*;
use crate::commands::evidence_review::{ReviewOutcome, settle_current_review_for_turn};
use sdable_core::{
    action::ready_request::{ReadyRequest, ReadyRequestStatus},
    authority::{ChangeRecord, CommandId, definition_revision::DefinitionRevisionProposal},
    session::{DefinitionPreparation, DefinitionRevisionBasis},
};

fn request(f: &test_support::Fixture) -> ReadyRequest {
    let work = f.work();
    let review = work.evidence.review_for_session(&f.reviewer.id).unwrap();
    work.actions
        .submission_by_id(review.ready_request_id.as_ref().unwrap())
        .unwrap()
}

fn submit_result(f: &mut test_support::Fixture, original: &ChangeRecord) {
    let result = f.result(true);
    submit(
        &mut f.repository,
        &f.reviewer,
        &f.sessions,
        &f.turn,
        |_| Ok("basis".into()),
        original.revision,
        result,
    )
    .expect("A pending edit must not invalidate this same Ready request's review");
}

fn settle(
    f: &test_support::Fixture,
    original: &ChangeRecord,
    basis: &str,
) -> Result<ReviewOutcome, ErrorInput> {
    let (authority, work) = f
        .repository
        .read_change_fixture(&f.input.project_id, &f.input.change_id)?;
    let mut sessions = f.sessions.clone();
    sessions
        .finish_turn(
            &f.turn,
            sdable_core::session::AgentTurnStatus::Completed,
            None,
            None,
            200,
        )
        .map_err(ErrorInput::source)?;
    settle_current_review_for_turn(
        &authority,
        &work.review_facts(),
        &sessions,
        &f.reviewer,
        &f.turn,
        original,
        &basis,
        Err("Fixture transport interruption after a persisted result".into()),
    )
}

fn seal(
    f: &mut test_support::Fixture,
    original: &ChangeRecord,
    request: &ReadyRequest,
) -> sdable_core::candidate::CandidateRecord {
    f.repository
        .seal_candidate(
            &original.project_id,
            &original.id,
            original.attempt_id.as_ref().unwrap(),
            "basis".into(),
            original.requirement_keys.clone(),
            &f.reviewer.id,
            &f.input,
            request,
            "basis".into(),
            "",
            "seal-pending-review".into(),
        )
        .unwrap()
}

#[test]
fn pending_edit_during_same_ready_request_keeps_original_review_valid() {
    let mut f = fixture();
    let original = f
        .repository
        .change(&f.input.project_id, &f.input.change_id)
        .unwrap();
    let request = request(&f);
    let path = f.directory.path().join("project.sqlite3");
    let mut editor = AuthorityRepository::open_project(&path, &f.input.project_id).unwrap();
    let command = sdable_core::authority::CommandId::from("proposal-during-review".to_string());
    let basis = DefinitionRevisionBasis::from_change(&original).unwrap();
    let proposal = DefinitionRevisionProposal {
        source_context_files: None,
        preparation: Some(DefinitionPreparation {
            turn_id: "pending-review-turn".to_string().into(),
            request_id: Some("pending-review-preparation".into()),
            source_ref: Some(basis.destination_ref.clone()),
            material_commit: "pending-review-material".into(),
            revision_basis: Some(basis),
        }),
        source_document_files: None,
        projection_metadata: None,
        source_documents_fingerprint: String::new(),
        description: Some("Pending Human-confirmed proposal".into()),
        documents: None,
        spec_impacts: vec![],
        requirements: vec![],
        title: None,
        review: None,
        source_directory_exists: None,
    };
    let pending = editor
        .update_change(
            &f.input.project_id,
            &f.input.change_id,
            &[command.clone()],
            &[],
            |authority| {
                authority.propose_definition_revision(
                    &f.input.project_id,
                    &f.input.change_id,
                    original.frozen_definition.as_ref().unwrap().revision,
                    proposal,
                    command,
                )
            },
        )
        .unwrap();
    assert_eq!(pending.revision, original.revision);
    assert_eq!(pending.frozen_definition, original.frozen_definition);
    assert_eq!(pending.description, original.description);
    assert!(
        pending
            .definition_revision
            .as_ref()
            .unwrap()
            .proposal
            .is_some()
    );
    submit_result(&mut f, &original);
    let settled = settle(&f, &original, "basis").unwrap();
    assert!(settled.codebase.approved);
    assert_eq!(settled.review.review_session_id, f.reviewer.id);
    let candidate = seal(&mut f, &original, &request);
    let ready_command = CommandId::from("form-pending-review-ready".to_string());
    let ready = f
        .repository
        .form_ready(
            &original.project_id,
            &original.id,
            ready_command.clone(),
            original.revision,
            original.attempt_id.clone().unwrap(),
            "basis".into(),
            &candidate.id,
            &request.request_id,
            &f.input,
        )
        .unwrap();
    assert_eq!(ready.stage, Stage::Ready);
    assert_eq!(ready.description, original.description);
    assert_eq!(ready.frozen_definition, original.frozen_definition);
    assert_eq!(ready.definition_revision, pending.definition_revision);
    let scope = f.scope();
    drop(editor);
    drop(f.repository);
    let mut reopened = AuthorityRepository::open_project(&path, &original.project_id).unwrap();
    assert_eq!(
        reopened.change(&original.project_id, &original.id).unwrap(),
        ready
    );
    let work = reopened
        .read_fixture_domains(&original.project_id, &scope.fixture_selection())
        .unwrap();
    let completed = work.actions.submission_by_id(&request.request_id).unwrap();
    assert_eq!(completed.status, ReadyRequestStatus::Completed);
    assert_eq!(completed.result.as_ref().unwrap()["status"], "ready");
    assert_eq!(
        completed.result.as_ref().unwrap()["review"]["reviewSessionId"],
        f.reviewer.id.as_str()
    );
    assert_eq!(
        work.actions
            .execution(&request.execution_id)
            .unwrap()
            .status,
        ActionStatus::Completed
    );
    assert_eq!(
        work.evidence
            .review_for_session(&f.reviewer.id)
            .unwrap()
            .ready_request_id,
        Some(request.request_id.clone())
    );
    assert_eq!(
        work.candidates.candidate(&candidate.id),
        Some(candidate.clone())
    );
    let replay = reopened
        .form_ready(
            &original.project_id,
            &original.id,
            ready_command,
            original.revision,
            original.attempt_id.clone().unwrap(),
            "basis".into(),
            &candidate.id,
            &request.request_id,
            &f.input,
        )
        .unwrap();
    assert_eq!(replay, ready);
    assert_eq!(
        reopened
            .read_fixture_domains(&original.project_id, &scope.fixture_selection())
            .unwrap()
            .actions
            .submission_by_id(&request.request_id)
            .unwrap(),
        completed
    );
}

#[test]
fn completed_requester_turn_allows_review_submission_and_consumption() {
    let mut f = fixture();
    let original = f
        .repository
        .change(&f.input.project_id, &f.input.change_id)
        .unwrap();
    let request = request(&f);
    let requester_turn = request.requester_turn_id.clone().unwrap();
    f.sessions.mark_turn_running(&requester_turn).unwrap();
    f.sessions
        .finish_turn(
            &requester_turn,
            sdable_core::session::AgentTurnStatus::Completed,
            None,
            None,
            50,
        )
        .unwrap();
    let scope = f.scope();
    f.repository
        .seed_domains_for_test(&f.input.project_id, &scope.fixture_selection(), |work| {
            let mut execution = work
                .actions
                .execution(&request.execution_id)
                .unwrap()
                .clone();
            execution.status = ActionStatus::Completed;
            execution.result_reason =
                Some(sdable_core::action::ActionExecution::DISPATCH_TURN_COMPLETED_REASON.into());
            for step in &mut execution.steps {
                if step.status == sdable_core::action::ActionStepStatus::Active {
                    step.status = sdable_core::action::ActionStepStatus::Completed;
                }
            }
            work.actions.put(execution).map_err(ErrorInput::source)?;
            Ok(())
        })
        .unwrap();
    submit_result(&mut f, &original);
    let result = settle(&f, &original, "basis").unwrap();
    assert_eq!(result.review.review_session_id, f.reviewer.id);
    assert!(result.codebase.approved);
}

#[test]
fn saved_formal_result_survives_a_later_policy_change_at_consumption() {
    let mut f = fixture();
    let original = f
        .repository
        .change(&f.input.project_id, &f.input.change_id)
        .unwrap();
    submit_result(&mut f, &original);
    let (authority, mut work) = f
        .repository
        .read_change_fixture(&f.input.project_id, &f.input.change_id)
        .unwrap();
    let mut saved = serde_json::to_value(&work.evidence).unwrap();
    saved["reviews"][f.reviewer.id.as_str()]["policyDigest"] = "prior-policy".into();
    work.evidence = serde_json::from_value(saved).unwrap();
    let mut sessions = f.sessions.clone();
    sessions
        .finish_turn(
            &f.turn,
            sdable_core::session::AgentTurnStatus::Completed,
            None,
            None,
            200,
        )
        .unwrap();
    let result = settle_current_review_for_turn(
        &authority,
        &work.review_facts(),
        &sessions,
        &f.reviewer,
        &f.turn,
        &original,
        "basis",
        Ok(()),
    )
    .unwrap();
    assert!(result.codebase.approved);
    assert_eq!(result.review.review_session_id, f.reviewer.id);
}

#[test]
fn adopted_description_with_unchanged_requirements_and_material_rejects_old_review() {
    let mut f = fixture();
    let original = f
        .repository
        .change(&f.input.project_id, &f.input.change_id)
        .unwrap();
    submit_result(&mut f, &original);
    let request = request(&f);
    let candidate = seal(&mut f, &original, &request);
    let basis = DefinitionRevisionBasis::from_change(&original).unwrap();
    let proposal = DefinitionRevisionProposal {
        source_context_files: None,
        preparation: Some(DefinitionPreparation {
            turn_id: "fixture-preparation-turn".to_string().into(),
            request_id: Some("fixture-preparation".into()),
            source_ref: Some(basis.destination_ref.clone()),
            material_commit: "fixture-fixed-material".into(),
            revision_basis: Some(basis),
        }),
        source_document_files: None,
        projection_metadata: None,
        source_documents_fingerprint: String::new(),
        description: Some("Explicitly adopted fixture Description".into()),
        documents: None,
        spec_impacts: vec![],
        requirements: vec![],
        title: None,
        review: None,
        source_directory_exists: None,
    };
    let command = CommandId::from("fixture-description-proposal".to_string());
    let proposed = f
        .repository
        .update_change(
            &original.project_id,
            &original.id,
            &[command.clone()],
            &[],
            |authority| {
                authority.propose_definition_revision(
                    &original.project_id,
                    &original.id,
                    original.frozen_definition.as_ref().unwrap().revision,
                    proposal,
                    command,
                )
            },
        )
        .unwrap();
    let command = CommandId::from("fixture-description-approval".to_string());
    let adopted = f
        .repository
        .update_change(
            &original.project_id,
            &original.id,
            &[command.clone()],
            &[],
            |authority| {
                authority.approve_definition_revision(
                    &original.project_id,
                    &original.id,
                    proposed.definition_revision.as_ref().unwrap().revision,
                    command,
                )
            },
        )
        .unwrap();
    assert_ne!(adopted.description, original.description);
    assert_ne!(adopted.frozen_definition, original.frozen_definition);
    assert_eq!(adopted.requirements, original.requirements);
    assert_eq!(f.input.material_basis, "basis");
    let result = f.result(true);
    assert!(
        submit(
            &mut f.repository,
            &f.reviewer,
            &f.sessions,
            &f.turn,
            |_| Ok("basis".into()),
            original.revision,
            result
        )
        .is_err()
    );
    assert!(settle(&f, &original, "basis").is_err());
    let (authority, work) = f
        .repository
        .read_change_fixture(&original.project_id, &original.id)
        .unwrap();
    let current = bound_input(&f.reviewer, &authority, &work.review_facts(), "basis").unwrap();
    assert_eq!(
        current.frozen_definition_revision,
        adopted
            .frozen_definition
            .as_ref()
            .map(|frozen| frozen.revision)
    );
    assert_ne!(
        current.frozen_definition_revision,
        f.input.frozen_definition_revision
    );
    assert!(
        sdable_core::work_storage::ReviewSelection::new(
            &work.actions,
            &work.evidence,
            &work.candidates
        )
        .completed_review_for_input(&adopted, &current)
        .unwrap()
        .is_none()
    );
    assert!(
        f.repository
            .form_ready(
                &original.project_id,
                &original.id,
                "refreshed-description-ready".to_string().into(),
                adopted.revision,
                original.attempt_id.clone().unwrap(),
                "basis".into(),
                &candidate.id,
                &request.request_id,
                &current,
            )
            .is_err()
    );
    assert!(
        f.repository
            .form_ready(
                &original.project_id,
                &original.id,
                "stale-description-ready".to_string().into(),
                original.revision,
                original.attempt_id.clone().unwrap(),
                "basis".into(),
                &candidate.id,
                &request.request_id,
                &f.input,
            )
            .is_err()
    );
    assert!(
        f.work()
            .evidence
            .review_for_session(&f.reviewer.id)
            .unwrap()
            .result
            .is_some()
    );
    assert_eq!(
        f.repository
            .change(&original.project_id, &original.id)
            .unwrap()
            .stage,
        Stage::Running
    );
}

#[test]
fn material_change_and_stopped_objective_reject_saved_review_at_outer_settlement() {
    for stopped in [false, true] {
        let mut f = fixture();
        let original = f
            .repository
            .change(&f.input.project_id, &f.input.change_id)
            .unwrap();
        submit_result(&mut f, &original);
        if stopped {
            f.repository
                .stop_change(
                    &original.project_id,
                    &original.id,
                    "stop-reviewing-objective".to_string().into(),
                    original.revision,
                )
                .unwrap();
            let result = f.result(true);
            assert!(
                submit(
                    &mut f.repository,
                    &f.reviewer,
                    &f.sessions,
                    &f.turn,
                    |_| Ok("basis".into()),
                    original.revision,
                    result
                )
                .is_err()
            );
        }
        let basis = if stopped { "basis" } else { "changed-material" };
        assert!(settle(&f, &original, basis).is_err());
        assert!(
            f.work()
                .evidence
                .review_for_session(&f.reviewer.id)
                .unwrap()
                .result
                .is_some()
        );
        assert_eq!(
            f.repository
                .change(&original.project_id, &original.id)
                .unwrap()
                .stage,
            Stage::Running
        );
    }
}
