#![cfg(test)]
use super::*;
use crate::{
    ProjectId,
    authority::{AttemptId, CommandId, CreateChangeInput, review::ReviewComments},
    authority_storage::AuthorityRepository,
    candidate::CandidateStore,
    evidence::review::{CodebaseVerdict, ReviewResult},
    session::{SessionId, TurnId},
};

fn command(key: &str) -> CommandId {
    key.to_string().into()
}
fn project() -> ProjectId {
    "rework-project".to_string().into()
}
fn setup() -> (tempfile::TempDir, AuthorityRepository, ChangeRecord) {
    let dir = tempfile::tempdir().unwrap();
    let mut repo =
        AuthorityRepository::create_project(&dir.path().join("project.sqlite3"), &project())
            .unwrap();
    let draft = repo
        .create_change(
            &project(),
            command("create"),
            CreateChangeInput {
                title: "Rework handoff".into(),
                description: "Keep exact original sources".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let running = repo
        .update_change(&project(), &draft.id, &[command("run")], &[], |authority| {
            authority
                .begin_running_with_basis(
                    &project(),
                    &draft.id,
                    command("run"),
                    draft.revision,
                    AttemptId::from("attempt".to_string()),
                    draft.workspace.id.clone().unwrap(),
                    "main".into(),
                    "basis".into(),
                    "catalog".into(),
                    vec![],
                )
                .map_err(Into::into)
        })
        .unwrap();
    (dir, repo, running)
}

fn ready(repo: &mut AuthorityRepository, running: &ChangeRecord, round: &str) -> ChangeRecord {
    ready_with_execution(repo, running, round, None)
}

fn ready_with_execution(
    repo: &mut AuthorityRepository,
    running: &ChangeRecord,
    round: &str,
    existing: Option<ActionExecutionId>,
) -> ChangeRecord {
    repo.seed_change_domains_for_test(
        &project(),
        &running.id,
        &[command(round)],
        &[],
        |authority, work| {
            let session = SessionId::from(format!("review:{round}"));
            let action: ActionExecution = serde_json::from_value(serde_json::json!({
            "id":format!("implement:{round}"),"projectId":project(),"changeId":running.id,
            "attemptId":running.attempt_id,"domain":"change","actor":{"kind":"hostRecovery"},
            "kind":"implementChange","title":"Implement","presentation":"inline","status":"active",
            "startedAtMs":1,"updatedAtMs":1,"deadlineAtMs":100,"resultSourceTurnId":null,
            "steps":[{"key":"implement","status":"active"}],"revision":0
        })).unwrap();
            let id = if let Some(id) = existing {
                id
            } else {
                let id = action.id.clone();
                work.actions.put(action)?;
                id
            };
            let (request, _) = work
                .actions
                .submit_ready_request(
                    &id,
                    "ready",
                    &session,
                    &TurnId::from(format!("turn:{round}")),
                    "fix: test ready message",
                    2,
                )
                .map_err(crate::error::ErrorInput::message)?;
            let mut input = work.evidence.review_input(
                &project(),
                &running.id,
                running.attempt_id.as_ref().unwrap(),
                "same-material",
                vec![],
                running.frozen_definition.as_ref().unwrap().revision,
            );
            input.human_review = authority.latest_rework_review(&running.id).cloned();
            input.commit_message = request.commit_message.clone();
            work.evidence.begin_review(
                session.clone(),
                id,
                request.request_id.clone(),
                input.clone(),
            )?;
            work.evidence.finish_review_result(
                &session,
                &input,
                ReviewResult {
                    codebase: CodebaseVerdict {
                        summary: Some(format!("Round {round}")),
                        approved: true,
                        reason: format!("Reason {round}"),
                    },
                    verdicts: vec![],
                },
            )?;
            let candidate = work
                .candidates
                .seal_exact(
                    &project(),
                    &running.id,
                    running.attempt_id.as_ref().unwrap(),
                    "same-material".into(),
                    vec![],
                    &work.evidence,
                    &work.actions,
                    &request,
                    &session,
                    &input,
                    "fingerprint".into(),
                    None,
                    None,
                    format!("seal:{round}"),
                )
                .map_err(crate::candidate::CandidateError::into_scoped)?;
            let formed = authority.form_ready(
                &project(),
                &running.id,
                command(round),
                running.revision,
                running.attempt_id.clone().unwrap(),
                "same-material".into(),
                &candidate.id,
                &request.request_id,
                &work.candidates,
                &work.evidence,
                &work.actions,
                &input,
            )?;
            work.actions.complete_formed_ready(
                &formed,
                &request.request_id,
                work.evidence.review_for_session(&session).unwrap(),
                10,
            )?;
            Ok(formed)
        },
    )
    .unwrap()
}
fn rework(
    repo: &mut AuthorityRepository,
    ready: &ChangeRecord,
    key: &str,
    comment: Option<&str>,
) -> ChangeRecord {
    if let Some(comment) = comment {
        repo.update_change(
            &project(),
            &ready.id,
            &[command(&format!("save:{key}"))],
            &[],
            |authority| {
                authority
                    .save_review_draft(
                        &project(),
                        &ready.id,
                        "same-material",
                        ready.review_revision,
                        ReviewComments {
                            observations: Vec::new(),
                            overall: comment.into(),
                            ..Default::default()
                        },
                        command(&format!("save:{key}")),
                    )
                    .map(|_| ())
                    .map_err(Into::into)
            },
        )
        .unwrap();
    }
    repo.commit_rework(&project(), &ready.id, command(key), ready.revision)
        .unwrap()
}
fn context(repo: &AuthorityRepository, change: &ChangeRecord) -> ReworkContext {
    let (authority, work) = repo.read_change_fixture(&project(), &change.id).unwrap();
    ReworkContext::build(
        change,
        &authority,
        &work.actions,
        &work.evidence,
        &work.candidates,
    )
    .unwrap()
}

#[test]
fn successful_ready_candidate_ignores_earlier_continue_with_same_material() {
    let (_dir, mut repo, running) = setup();
    let old_request = repo.seed_change_domains_for_test(&project(), &running.id, &[], &[], |authority, work| {
        let session: SessionId = "review:continued".to_string().into();
        let action: ActionExecution = serde_json::from_value(serde_json::json!({
            "id":"implement:continued", "projectId":project(), "changeId":running.id,
            "attemptId":running.attempt_id, "domain":"change", "actor":{"kind":"hostRecovery"},
            "kind":"implementChange", "title":"Implement", "presentation":"inline", "status":"active",
            "startedAtMs":1, "updatedAtMs":1, "deadlineAtMs":100, "resultSourceTurnId":null,
            "steps":[{"key":"implement","status":"active"}], "revision":0
        })).unwrap();
        let id = action.id.clone();
        work.actions.put(action)?;
            let (request, _) = work.actions.submit_ready_request(&id, "ready-old", &session, &"turn:continued".to_string().into(), "fix: old message", 2).map_err(crate::error::ErrorInput::message)?;
        let mut input = work.evidence.review_input(&project(), &running.id, running.attempt_id.as_ref().unwrap(), "same-material", vec![], running.frozen_definition.as_ref().unwrap().revision);
        input.human_review = authority.latest_rework_review(&running.id).cloned();
        input.commit_message = request.commit_message.clone();
        work.evidence.begin_review(session.clone(), id.clone(), request.request_id.clone(), input.clone())?;
        work.evidence.finish_review_result(&session, &input, ReviewResult { codebase: CodebaseVerdict { summary: Some("Reviewed old message".into()), approved: true, reason: "Old review".into() }, verdicts: vec![] })?;
        work.candidates.seal_exact(&project(), &running.id, running.attempt_id.as_ref().unwrap(), "same-material".into(), vec![], &work.evidence, &work.actions, &request, &session, &input, "fingerprint".into(), None, None, "seal:continued".into()).map_err(crate::candidate::CandidateError::into_scoped)?;
            work.actions.finish_submission(&id, "ready-old", Ok(serde_json::json!({"status":"continue"})), 3).map_err(crate::error::ErrorInput::message)?;
        Ok(request.request_id)
    }).unwrap();
    let formed = ready_with_execution(
        &mut repo,
        &running,
        "success",
        Some("implement:continued".to_string().into()),
    );
    let (authority, work) = repo.read_change_fixture(&project(), &formed.id).unwrap();
    let (request, candidate) = work
        .successful_ready_candidate(&formed, &authority)
        .unwrap()
        .unwrap();
    assert_ne!(request.request_id, old_request);
    assert_eq!(
        request.commit_message.as_deref(),
        Some("fix: test ready message\n")
    );
    assert_eq!(
        candidate.review_basis.as_ref().unwrap().ready_request_id,
        request.request_id
    );
    let mut input = work.evidence.review_input(
        &project(),
        &formed.id,
        formed.attempt_id.as_ref().unwrap(),
        "same-material",
        vec![],
        formed.frozen_definition.as_ref().unwrap().revision,
    );
    input.human_review = authority.latest_rework_review(&formed.id).cloned();
    input.commit_message = request.commit_message.clone();
    let presentation = crate::acceptance::AcceptPresentedBasis::inspect_current(
        &candidate,
        &work.evidence,
        &work.actions,
        &input,
    )
    .unwrap();
    assert!(
        presentation
            .final_commit_message
            .unwrap()
            .starts_with("fix: test ready message\n")
    );
    let mut mismatch = work.clone();
    mismatch
        .actions
        .submissions
        .get_mut(&request.request_id)
        .unwrap()
        .result
        .as_mut()
        .unwrap()["review"]["reviewSessionId"] = serde_json::json!("review:different");
    assert!(matches!(
        mismatch.successful_ready_candidate(&formed, &authority),
        Err(ReadySourceError::ReviewIdentityMismatch)
    ));
    let mut duplicate = work.clone();
    let mut same_revision = request.clone();
    same_revision.request_id = "duplicate-success".into();
    duplicate
        .actions
        .submissions
        .insert(same_revision.request_id.clone(), same_revision);
    assert!(matches!(
        duplicate.successful_ready_candidate(&formed, &authority),
        Err(ReadySourceError::AmbiguousReceipt)
    ));
}

#[test]
fn committed_rework_reopens_with_exact_ready_and_original_comments() {
    let (dir, mut repo, running) = setup();
    let first = ready(&mut repo, &running, "first");
    let reworked = rework(&mut repo, &first, "rework", Some("修复 B；保留 A\n原文"));
    let before = context(&repo, &reworked);
    assert_eq!(
        before.submitted_review.comments.overall,
        "修复 B；保留 A\n原文"
    );
    assert_eq!(
        before.original_ready.as_ref().unwrap().change_revision,
        first.revision
    );
    assert_eq!(
        before
            .original_review
            .as_ref()
            .unwrap()
            .result
            .as_ref()
            .unwrap()
            .codebase
            .reason,
        "Reason first"
    );
    assert!(before.limitations.is_empty());
    drop(repo);
    let repo =
        AuthorityRepository::open_project(&dir.path().join("project.sqlite3"), &project()).unwrap();
    assert_eq!(context(&repo, &reworked), before);
}

#[test]
fn same_material_rounds_use_change_revision_not_session_or_timestamp_order() {
    let (_dir, mut repo, running) = setup();
    let first = ready(&mut repo, &running, "zz-old");
    let reworked = rework(&mut repo, &first, "rework:first", Some("first feedback"));
    let resumed = repo
        .update_change(
            &project(),
            &reworked.id,
            &[command("resume")],
            &[],
            |authority| {
                authority
                    .resume_change(
                        &project(),
                        &reworked.id,
                        command("resume"),
                        reworked.revision,
                    )
                    .map_err(Into::into)
            },
        )
        .unwrap();
    let second = ready(&mut repo, &resumed, "aa-new");
    let reworked = rework(&mut repo, &second, "rework:second", Some("second feedback"));
    let result = context(&repo, &reworked);
    assert_eq!(
        result.original_ready.unwrap().change_revision,
        second.revision
    );
    assert_eq!(
        result.original_review.unwrap().session_id.as_str(),
        "review:aa-new"
    );
    assert_eq!(result.executions.len(), 2);
}

#[test]
fn missing_current_round_source_never_borrows_a_previous_round() {
    let (_dir, mut repo, running) = setup();
    let first = ready(&mut repo, &running, "first");
    let reworked = rework(&mut repo, &first, "rework:first", Some("first feedback"));
    let second = ready(&mut repo, &reworked, "second");
    let reworked = rework(&mut repo, &second, "rework:second", Some("second feedback"));
    let (authority, work) = repo.read_change_fixture(&project(), &reworked.id).unwrap();
    let original = context(&repo, &reworked);
    let request = &original.original_ready.as_ref().unwrap().receipt;

    for missing in ["receipt", "revision", "execution"] {
        let mut actions = work.actions.clone();
        match missing {
            "receipt" => {
                actions.submissions.remove(&request.request_id);
            }
            "revision" => {
                let result = actions
                    .submissions
                    .get_mut(&request.request_id)
                    .unwrap()
                    .result
                    .as_mut()
                    .unwrap()
                    .as_object_mut()
                    .unwrap();
                result.remove("reviewRevision");
                result.remove("revision");
            }
            "execution" => {
                actions.executions.remove(&request.execution_id);
            }
            _ => unreachable!(),
        }
        let handoff = ReworkContext::build(
            &reworked,
            &authority,
            &actions,
            &work.evidence,
            &work.candidates,
        )
        .unwrap();
        assert_eq!(handoff.submitted_review.comments.overall, "second feedback");
        assert!(
            handoff.original_ready.is_none(),
            "missing {missing}: {handoff:?}"
        );
        assert!(handoff.original_candidate.is_none());
        assert!(handoff.original_review.is_none());
        assert!(!handoff.limitations.is_empty());
    }

    let restored = context(&repo, &reworked);
    assert_eq!(restored, original);
    assert_eq!(
        restored.original_ready.unwrap().change_revision,
        second.revision
    );
    assert_eq!(
        restored.original_review.unwrap().session_id.as_str(),
        "review:second"
    );
}

#[test]
fn conflicting_ready_review_identity_does_not_present_candidate_verdict_as_original() {
    let (_dir, mut repo, running) = setup();
    let first = ready(&mut repo, &running, "first");
    let reworked = rework(&mut repo, &first, "rework", Some("修复 B"));
    let (authority, mut work) = repo.read_change_fixture(&project(), &first.id).unwrap();
    let request = work.actions.submissions.values_mut().next().unwrap();
    request.result.as_mut().unwrap()["review"]["reviewSessionId"] =
        serde_json::json!("review:other");
    let handoff = ReworkContext::build(
        &reworked,
        &authority,
        &work.actions,
        &work.evidence,
        &work.candidates,
    )
    .unwrap();
    assert_eq!(handoff.submitted_review.comments.overall, "修复 B");
    assert!(handoff.original_ready.is_some());
    assert!(handoff.original_candidate.is_none());
    assert!(handoff.original_review.is_none());
    assert!(
        handoff
            .limitations
            .iter()
            .any(|item| item.contains("Review 身份不一致"))
    );
}

#[test]
fn draft_alone_is_not_rework_and_empty_submission_is_preserved() {
    let (_dir, mut repo, running) = setup();
    let first = ready(&mut repo, &running, "first");
    let (authority, work) = repo.read_change_fixture(&project(), &first.id).unwrap();
    let mut hypothetical_running = first.clone();
    hypothetical_running.stage = Stage::Running;
    assert!(
        ReworkContext::build(
            &hypothetical_running,
            &authority,
            &work.actions,
            &work.evidence,
            &work.candidates
        )
        .is_none()
    );
    let reworked = rework(&mut repo, &first, "empty", None);
    let result = context(&repo, &reworked);
    assert!(result.submitted_review.comments.is_empty());
    assert!(result.original_ready.is_some());
}

#[test]
fn missing_and_ambiguous_sources_are_explicit_and_other_changes_are_excluded() {
    let (_dir, mut repo, running) = setup();
    let first = ready(&mut repo, &running, "first");
    let reworked = rework(&mut repo, &first, "rework", None);
    let (authority, mut work) = repo.read_change_fixture(&project(), &first.id).unwrap();
    let original = work.actions.submissions.values().next().unwrap().clone();
    let mut foreign = original.clone();
    foreign.request_id = "foreign".into();
    let mut foreign_action = work
        .actions
        .execution(&foreign.execution_id)
        .unwrap()
        .clone();
    foreign_action.id = "foreign-action".to_string().into();
    foreign_action.change_id = Some("other-change".to_string().into());
    foreign.execution_id = foreign_action.id.clone();
    work.actions
        .executions
        .insert(foreign_action.id.clone(), foreign_action);
    work.actions
        .submissions
        .insert(foreign.request_id.clone(), foreign);
    let result = ReworkContext::build(
        &reworked,
        &authority,
        &work.actions,
        &work.evidence,
        &work.candidates,
    )
    .unwrap();
    assert!(result.original_review.is_some());
    assert_eq!(result.executions.len(), 1);
    let mut duplicate = original.clone();
    duplicate.request_id = "ambiguous".into();
    work.actions
        .submissions
        .insert(duplicate.request_id.clone(), duplicate);
    let result = ReworkContext::build(
        &reworked,
        &authority,
        &work.actions,
        &work.evidence,
        &work.candidates,
    )
    .unwrap();
    assert!(result.original_ready.is_none());
    assert!(result.limitations[0].contains("多个回执"));
    work.actions.submissions.clear();
    let result = ReworkContext::build(
        &reworked,
        &authority,
        &work.actions,
        &work.evidence,
        &work.candidates,
    )
    .unwrap();
    assert!(result.original_ready.is_none());
    assert!(!result.limitations.is_empty());
}

#[test]
fn sealed_old_review_reference_is_not_replaced_by_current_ready_request_identity() {
    let (_dir, mut repo, running) = setup();
    let first = ready(&mut repo, &running, "first");
    let reworked = rework(&mut repo, &first, "rework", None);
    let (authority, mut work) = repo.read_change_fixture(&project(), &first.id).unwrap();
    let mut persisted = serde_json::to_value(&work.evidence).unwrap();
    persisted["reviews"]["review:first"]["executionId"] =
        serde_json::json!("older-review-execution");
    persisted["reviews"]["review:first"]["readyRequestId"] =
        serde_json::json!("older-review-request");
    work.evidence = serde_json::from_value(persisted).unwrap();
    let result = ReworkContext::build(
        &reworked,
        &authority,
        &work.actions,
        &work.evidence,
        &work.candidates,
    )
    .unwrap();
    assert_eq!(
        result.original_review.unwrap().ready_request_id.as_deref(),
        Some("older-review-request")
    );
    assert!(
        result
            .limitations
            .iter()
            .any(|value| value.contains("请求来源缺失"))
    );
    let missing = ReworkContext::build(
        &reworked,
        &authority,
        &work.actions,
        &EvidenceStore::default(),
        &work.candidates,
    )
    .unwrap();
    assert!(missing.original_review.is_none());
    assert!(missing.original_candidate.is_some());
    let missing_candidate = ReworkContext::build(
        &reworked,
        &authority,
        &work.actions,
        &work.evidence,
        &CandidateStore::default(),
    )
    .unwrap();
    assert!(missing_candidate.original_candidate.is_none());
}

#[test]
fn candidate_ambiguity_and_missing_historical_summary_remain_visible() {
    let (_dir, mut repo, running) = setup();
    let first = ready(&mut repo, &running, "first");
    let reworked = rework(&mut repo, &first, "rework", None);
    let (authority, mut work) = repo.read_change_fixture(&project(), &first.id).unwrap();
    let mut original = work
        .candidates
        .candidates_for_change(&project(), &first.id)
        .pop()
        .unwrap();
    original
        .review_basis
        .as_mut()
        .unwrap()
        .result
        .codebase
        .summary = None;
    work.candidates
        .candidates
        .insert(original.id.clone(), original.clone());
    work.evidence
        .reviews
        .get_mut(&SessionId::from("review:first".to_string()))
        .unwrap()
        .result
        .as_mut()
        .unwrap()
        .codebase
        .summary = None;
    let result = ReworkContext::build(
        &reworked,
        &authority,
        &work.actions,
        &work.evidence,
        &work.candidates,
    )
    .unwrap();
    assert!(
        result
            .original_review
            .unwrap()
            .result
            .unwrap()
            .codebase
            .summary
            .is_none()
    );
    assert!(
        result
            .limitations
            .iter()
            .any(|v| v.contains("缺失的作者摘要"))
    );
    original.id = "ambiguous-candidate".to_string().into();
    work.candidates
        .candidates
        .insert(original.id.clone(), original);
    let result = ReworkContext::build(
        &reworked,
        &authority,
        &work.actions,
        &work.evidence,
        &work.candidates,
    )
    .unwrap();
    assert!(result.original_candidate.is_none());
    assert!(
        result
            .limitations
            .iter()
            .any(|v| v.contains("多个 Candidate"))
    );
}

#[test]
fn runtime_build_and_explicit_resume_rederive_the_same_committed_handoff() {
    let (_dir, mut repo, running) = setup();
    let first = ready(&mut repo, &running, "first");
    let reworked = rework(&mut repo, &first, "rework", Some("局部返工"));
    let before = context(&repo, &reworked);
    let resumed = repo
        .update_change(
            &project(),
            &reworked.id,
            &[command("resume")],
            &[],
            |authority| {
                authority
                    .resume_change(
                        &project(),
                        &reworked.id,
                        command("resume"),
                        reworked.revision,
                    )
                    .map_err(Into::into)
            },
        )
        .unwrap();
    let (authority, work) = repo.read_change_fixture(&project(), &resumed.id).unwrap();
    let runtime = crate::change_runtime::ChangeRuntime::build(
        resumed,
        &authority,
        &crate::session::SessionStore::default(),
        &work.actions,
        &work.evidence,
        &work.candidates,
        &crate::candidate_gate::CandidateGateStore::default(),
    );
    assert_eq!(runtime.rework_context, Some(before));
}

#[test]
fn unsubmitted_saved_draft_and_foreign_project_do_not_become_handoff() {
    let (_dir, mut repo, running) = setup();
    let first = ready(&mut repo, &running, "first");
    repo.update_change(
        &project(),
        &first.id,
        &[command("draft")],
        &[],
        |authority| {
            authority
                .save_review_draft(
                    &project(),
                    &first.id,
                    "same-material",
                    first.review_revision,
                    ReviewComments {
                        observations: Vec::new(),
                        overall: "尚未提交的草稿".into(),
                        ..Default::default()
                    },
                    command("draft"),
                )
        },
    )
    .unwrap();
    let (authority, work) = repo.read_change_fixture(&project(), &first.id).unwrap();
    let mut hypothetical_running = first.clone();
    hypothetical_running.stage = Stage::Running;
    assert!(
        ReworkContext::build(
            &hypothetical_running,
            &authority,
            &work.actions,
            &work.evidence,
            &work.candidates
        )
        .is_none()
    );
    let reworked = repo
        .commit_rework(&project(), &first.id, command("rework"), first.revision)
        .unwrap();
    let (authority, work) = repo.read_change_fixture(&project(), &first.id).unwrap();
    let mut foreign = reworked;
    foreign.project_id = "another-project".to_string().into();
    assert!(
        ReworkContext::build(
            &foreign,
            &authority,
            &work.actions,
            &work.evidence,
            &work.candidates
        )
        .is_none()
    );
}
