#![cfg(test)]
use super::*;
use crate::{
    acceptance::{AcceptPresentedBasis, AcceptProgress},
    action::ActionExecution,
    authority::{RequirementDefinition, RequirementKind, RequirementOperation},
    evidence::{
        EvidenceBindingInput, EvidenceInput, EvidenceKind, EvidenceProvenance, EvidenceSource,
        review::{CodebaseVerdict, RequirementVerdict, ReviewResult},
    },
    session::{SessionId, TurnId},
};

#[test]
fn accept_persists_exact_negative_requirement_and_binding_limits_after_reopen() {
    verify_accept_basis(false);
}

#[test]
fn ready_with_playing_workflow_requires_explicit_rework() {
    use crate::work_round::{WorkRoundOutcome, WorkflowControl};
    let (_directory, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let attempt = running.attempt_id.clone().unwrap();
    let worker = SessionId::from("worker:ready-destination".to_owned());
    let round = repo
        .ensure_work_round(&p(), &draft.id, &attempt, &worker, 10)
        .unwrap();
    repo.close_work_round(
        &p(),
        &draft.id,
        &round.round_id,
        WorkRoundOutcome::Ready,
        11,
    )
    .unwrap();
    let (ready, _) = ready_with_basis(&mut repo, &running);
    let old_basis = ready.candidate_basis.as_deref().unwrap();
    repo.save_review_draft(
        &p(),
        &draft.id,
        old_basis,
        ready.review_revision,
        crate::authority::review::ReviewComments {
            overall: "unsent Human comment".into(),
            ..Default::default()
        },
        c("old-review-draft"),
    )
    .unwrap();
    let ready = repo.change(&p(), &draft.id).unwrap();
    repo.save_workflow_control(&p(), &WorkflowControl::playing(draft.id.clone(), 13))
        .unwrap();
    assert!(
        repo.running_change_ids_page(&p(), "", 200)
            .unwrap()
            .is_empty()
    );
    assert!(
        repo.work_round_advance_candidate(&p(), &draft.id, false)
            .unwrap()
            .is_none()
    );
    assert_eq!(repo.change(&p(), &draft.id).unwrap(), ready);
    assert!(
        repo.latest_work_round(&p(), &draft.id, &attempt)
            .unwrap()
            .unwrap()
            .handoff_id
            .is_none()
    );
    repo.commit_rework(&p(), &draft.id, c("explicit-rework"), ready.revision)
        .unwrap();
    let snapshot = repo.authority_for_change(&p(), &draft.id).unwrap();
    let submitted = snapshot.latest_rework_review(&draft.id).unwrap();
    assert_eq!(submitted.candidate_basis, old_basis);
    assert_eq!(submitted.comments.overall, "unsent Human comment");
    assert_eq!(repo.change(&p(), &draft.id).unwrap().stage, Stage::Running);
}

#[test]
fn completed_dispatch_still_forms_ready_and_commits_the_request() {
    verify_accept_basis(true);
}

fn verify_accept_basis(completed_dispatch: bool) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("accept-basis.sqlite3");
    let mut repo = AuthorityRepository::create_project(&path, &p()).unwrap();
    let draft = repo
        .create_change(
            &p(),
            c("create:accept-basis"),
            CreateChangeInput {
                title: "Accept with known limitations".into(),
                description: "Keep the formal negative Requirement visible".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let defined = repo
        .add_draft_requirement(
            &p(),
            &draft.id,
            c("requirement:accept-basis"),
            draft.revision,
            RequirementDefinition {
                kind: RequirementKind::VisualResult,
                spec: "accept-basis".into(),
                operation: RequirementOperation::Added,
                content: "Native rendering SHALL be implemented".into(),
                scenarios: vec!["Native rendering".into()],
            },
        )
        .unwrap();
    let attempt = AttemptId::from("attempt:accept-basis".to_string());
    let running = repo
        .begin_running_with_basis(
            &p(),
            &draft.id,
            c("run:accept-basis"),
            defined.revision,
            attempt.clone(),
            defined.workspace.id.clone().unwrap(),
            "main".into(),
            "head:accept-basis".into(),
            "catalog:accept-basis".into(),
            vec![],
        )
        .unwrap();
    let session = SessionId::from("reviewer:accept-basis".to_string());
    let creator = SessionId::from("creator:accept-basis".to_string());
    let (ready, presented) = repo
        .seed_change_domains_for_test(
            &p(),
            &draft.id,
            &[c("ready:accept-basis")],
            &[],
            |authority, work| {
                let observed = work
                    .evidence
                    .submit_evidence(
                        &p(),
                        &draft.id,
                        &attempt,
                        None,
                        EvidenceInput {
                            summary: "Evidence observation".into(),
                            kind: EvidenceKind::Text,
                            content: "Browser rendering was observed".into(),
                        },
                        vec![EvidenceBindingInput {
                            requirement_key: running.requirements[0].id.as_str().into(),
                            applicability_rationale: "Browser only, not native".into(),
                            limitations: vec!["Native rendering remains unimplemented".into()],
                        }],
                        "basis:accept".into(),
                        EvidenceProvenance {
                            source: EvidenceSource::AgentReport,
                            source_action_execution: None,
                        },
                        "evidence:accept-basis".into(),
                    )
                    .map_err(crate::error::ErrorInput::source)?;
                let mut input = work.evidence.review_input(
                    &p(),
                    &draft.id,
                    &attempt,
                    "basis:accept",
                    running.requirements.clone(),
                    running.frozen_definition.as_ref().unwrap().revision,
                );
                let action: ActionExecution = serde_json::from_value(serde_json::json!({
                    "id":"execution:accept-basis","projectId":p(),"changeId":draft.id,
                    "attemptId":attempt,"sessionId":creator,"domain":"change",
                    "actor":{"kind":"agent","sessionId":creator},"kind":"implementChange",
                    "title":"Implement","presentation":"inline","status":"active",
                    "startedAtMs":1,"updatedAtMs":1,"deadlineAtMs":100,
                    "resultSourceTurnId":null,
                    "steps":[{"key":"implement","status":"active"}],"revision":0
                }))
                .unwrap();
                let action_id = action.id.clone();
                work.actions.put(action).unwrap();
                let (request, _) = work
                    .actions
                    .submit_ready_request(
                        &action_id,
                        "ready",
                        &session,
                        &TurnId::from("turn:accept-basis".to_string()),
                        "fix: test ready message",
                        2,
                    )
                    .unwrap();
                input.commit_message = request.commit_message.clone();
                work.evidence
                    .begin_review(
                        session.clone(),
                        action_id,
                        request.request_id.clone(),
                        input.clone(),
                    )
                    .map_err(crate::error::ErrorInput::from)?;
                work.evidence
                    .finish_review_result(
                        &session,
                        &input,
                        ReviewResult {
                            codebase: CodebaseVerdict {
                                summary: Some("Codebase assessment".into()),
                                approved: true,
                                reason: "Codebase can proceed".into(),
                            },
                            verdicts: vec![RequirementVerdict {
                                summary: Some("Requirement assessment".into()),
                                requirement_key: running.requirements[0].id.as_str().into(),
                                approved: false,
                                reason: "Native rendering remains unimplemented".into(),
                                evidence_feedback: vec![],
                            }],
                        },
                    )
                    .map_err(crate::error::ErrorInput::from)?;
                let candidate = work
                    .candidates
                    .seal_exact(
                        &p(),
                        &draft.id,
                        &attempt,
                        "basis:accept".into(),
                        running.requirement_keys.clone(),
                        &work.evidence,
                        &work.actions,
                        &request,
                        &session,
                        &input,
                        "material:accept".into(),
                        None,
                        None,
                        "seal:accept-basis".into(),
                    )
                    .map_err(crate::error::ErrorInput::source)?;
                if completed_dispatch {
                    let execution = work
                        .actions
                        .execution(&request.execution_id)
                        .unwrap()
                        .clone();
                    work.actions
                        .update(&execution.id, execution.revision, 3, |action| {
                            action.status = crate::action::ActionStatus::Completed;
                            action.result_reason = Some(
                                crate::action::ActionExecution::DISPATCH_TURN_COMPLETED_REASON
                                    .into(),
                            );
                            for step in &mut action.steps {
                                step.status = crate::action::ActionStepStatus::Completed;
                            }
                        })
                        .map_err(crate::error::ErrorInput::source)?;
                }
                let ready = authority
                    .form_ready(
                        &p(),
                        &draft.id,
                        c("ready:accept-basis"),
                        running.revision,
                        attempt.clone(),
                        "basis:accept".into(),
                        &candidate.id,
                        &request.request_id,
                        &work.candidates,
                        &work.evidence,
                        &work.actions,
                        &input,
                    )
                    .map_err(crate::error::ErrorInput::from)?;
                if completed_dispatch {
                    let review = work.evidence.review_for_session(&session).unwrap().clone();
                    let completed = work.actions.complete_formed_ready(
                        &ready,
                        &request.request_id,
                        &review,
                        10,
                    )?;
                    assert_eq!(
                        completed.status,
                        crate::action::ready_request::ReadyRequestStatus::Completed
                    );
                    assert_eq!(completed.result.as_ref().unwrap()["status"], "ready");
                    assert_eq!(completed.requester_session_id.as_ref(), Some(&session));
                }
                let basis = AcceptPresentedBasis::for_current(
                    &candidate,
                    &work.evidence,
                    &work.actions,
                    &input,
                )
                .map_err(crate::error::ErrorInput::from)?;
                assert_eq!(
                    observed.bindings[0].limitations,
                    vec!["Native rendering remains unimplemented"]
                );
                Ok((ready, basis))
            },
        )
        .unwrap();
    let chat = repo.chat_ready_basis(&p(), &draft.id).unwrap();
    if completed_dispatch {
        let chat = chat.unwrap();
        assert_eq!(chat.source_turn_id.as_str(), "turn:accept-basis");
        assert_eq!(chat.revision, ready.revision);
    } else {
        assert!(chat.is_none());
    }
    assert!(!presented.review_basis.result.verdicts[0].approved);
    assert_eq!(
        presented.review_basis.result.verdicts[0].reason,
        "Native rendering remains unimplemented"
    );
    assert_eq!(
        presented.limitations[0].limitations,
        vec!["Native rendering remains unimplemented"]
    );
    let snapshot_fixture = |repo: &AuthorityRepository| {
        let work = repo
            .read_fixture_domains(
                &p(),
                &crate::work_storage::FixtureSelection::Change(draft.id.clone()),
            )
            .unwrap();
        serde_json::to_value((&work.actions, &work.evidence, &work.candidates, &work.gates))
            .unwrap()
    };
    let original_work = snapshot_fixture(&repo);
    let lease = repo.acquire_writer_lease(&p(), "desktop-accept").unwrap();
    repo.release_writer_lease(&lease).unwrap();
    let successor = repo.acquire_writer_lease(&p(), "desktop-accept").unwrap();
    assert_ne!(lease, successor);
    assert!(repo.release_writer_lease(&lease).is_err());
    assert_eq!(
        repo.current_writer_lease(&p()).unwrap(),
        Some(successor.clone())
    );
    assert_eq!(snapshot_fixture(&repo), original_work);
    repo.recover_after_restart().unwrap();
    assert!(repo.current_writer_lease(&p()).unwrap().is_none());
    assert_eq!(snapshot_fixture(&repo), original_work);
    let mut progress = AcceptProgress::new(
        p(),
        draft.id.clone(),
        ready.revision,
        "accept:known-limit".into(),
    );
    progress.presented_basis = Some(presented.clone());
    repo.update_change(&p(), &draft.id, &[], &[], |authority| {
        authority
            .set_accept_progress(progress)
            .map_err(crate::error::ErrorInput::from)
    })
    .unwrap();
    drop(repo);
    let reopened = AuthorityRepository::open_project(&path, &p()).unwrap();
    assert!(
        reopened
            .chat_ready_basis(&p(), &draft.id)
            .unwrap()
            .is_none()
    );
    let restored = reopened
        .change_snapshot(&p(), &draft.id)
        .unwrap()
        .accept_progress(&draft.id)
        .unwrap();
    assert_eq!(restored.presented_basis, Some(presented));
}

#[test]
fn a_new_accept_without_a_presented_basis_is_not_persisted() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("missing-accept-basis.sqlite3");
    let mut repo = AuthorityRepository::create_project(&path, &p()).unwrap();
    let change = repo
        .create_change(
            &p(),
            c("create:missing-accept-basis"),
            CreateChangeInput {
                title: "Missing Accept basis".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let progress =
        AcceptProgress::new(p(), change.id.clone(), change.revision, "accept:new".into());
    assert!(
        repo.update_change(&p(), &change.id, &[], &[], |authority| {
            authority
                .set_accept_progress(progress)
                .map_err(crate::error::ErrorInput::from)
        })
        .is_err()
    );
    drop(repo);
    let reopened = AuthorityRepository::open_project(&path, &p()).unwrap();
    assert!(
        reopened
            .change_snapshot(&p(), &change.id)
            .unwrap()
            .accept_progress(&change.id)
            .is_none()
    );
}

#[test]
fn historical_missing_message_allows_only_the_existing_recovery_command() {
    let (_dir, mut repo, draft) = super::repo();
    let running = super::run(&mut repo, &draft);
    let (ready, presented) = super::ready_with_basis(&mut repo, &running);
    let mut progress = AcceptProgress::new(
        p(),
        ready.id.clone(),
        ready.revision,
        "accept:original".into(),
    );
    progress.presented_basis = Some(presented);
    repo.update_change(&p(), &ready.id, &[], &[], |authority| {
        authority
            .set_accept_progress(progress)
            .map_err(crate::error::ErrorInput::from)
    })
    .unwrap();
    repo.db.execute("UPDATE change_accept_progress SET presented_basis_json=json_set(presented_basis_json,'$.finalCommitMessage',NULL) WHERE change_id=?1", [ready.id.as_str()]).unwrap();
    let original = repo.accept_progress(&ready.id).unwrap().unwrap();
    assert!(
        original
            .presented_basis
            .as_ref()
            .unwrap()
            .final_commit_message
            .is_none()
    );
    let mut replacement = original.clone();
    replacement.command_id = "accept:new".into();
    assert!(
        repo.update_change(&p(), &ready.id, &[], &[], |authority| {
            authority
                .set_accept_progress(replacement)
                .map_err(crate::error::ErrorInput::from)
        })
        .is_err()
    );
    repo.update_change(&p(), &ready.id, &[], &[], |authority| {
        authority
            .set_accept_progress(original.clone())
            .map_err(crate::error::ErrorInput::from)
    })
    .unwrap();
    assert_eq!(repo.accept_progress(&ready.id).unwrap(), Some(original));
}

#[test]
fn prepared_accept_retains_parent_and_tree_across_restart_and_rejects_replacement() {
    let (dir, mut repo, draft) = super::repo();
    let running = super::run(&mut repo, &draft);
    let (ready, mut presented) = super::ready_with_basis(&mut repo, &running);
    presented.integration = Some(crate::acceptance::AcceptIntegrationBasis {
        definition_digest: "definition:original".into(),
        destination_ref: "main".into(),
        destination_parent: "parent:original".into(),
        final_tree: "tree:original".into(),
        preparation_id: "accept-preparation-original".into(),
        current_spec_paths: vec!["openspec/specs/one/spec.md".into()],
        original_workspace_cleanup: Some(crate::git_material::WorkspaceCleanupBasis {
            workspace_id: ready.workspace.id.as_ref().unwrap().as_str().into(),
            common_directory: dir.path().join("original/common.git"),
            commit: "original-workspace-commit".into(),
        }),
    });
    let mut progress = AcceptProgress::new(
        p(),
        ready.id.clone(),
        ready.revision,
        "accept:prepared".into(),
    );
    progress.presented_basis = Some(presented.clone());
    repo.update_change(&p(), &ready.id, &[], &[], |authority| {
        authority
            .set_accept_progress(progress.clone())
            .map_err(crate::error::ErrorInput::from)
    })
    .unwrap();
    drop(repo);
    let mut repo =
        AuthorityRepository::open_project(&dir.path().join("authority.sqlite3"), &p()).unwrap();
    assert_eq!(
        repo.accept_progress(&ready.id)
            .unwrap()
            .unwrap()
            .presented_basis,
        Some(presented)
    );
    for replace_parent in [true, false] {
        let mut changed = progress.clone();
        let integration = changed
            .presented_basis
            .as_mut()
            .unwrap()
            .integration
            .as_mut()
            .unwrap();
        if replace_parent {
            integration.destination_parent = "replacement parent".into();
        } else {
            integration.final_tree = "replacement tree".into();
        }
        assert!(
            repo.update_change(&p(), &ready.id, &[], &[], |authority| authority
                .set_accept_progress(changed)
                .map_err(crate::error::ErrorInput::from))
                .is_err()
        );
    }
    assert_eq!(repo.accept_progress(&ready.id).unwrap().unwrap(), progress);
}

#[test]
fn authority_only_transaction_rejects_work_access_without_poisoning_commit() {
    let (_dir, mut repo, change) = super::repo();
    let mut transaction = repo.begin_project(&p(), &[], &[]).unwrap();
    assert!(matches!(
        transaction.actions_for_change(&change.id),
        Err(AuthorityError::Persistence(_))
    ));
    let lease = transaction
        .acquire_writer_lease(&p(), "authority-only")
        .unwrap();
    transaction.commit().unwrap();
    assert_eq!(repo.current_writer_lease(&p()).unwrap(), Some(lease));
}
