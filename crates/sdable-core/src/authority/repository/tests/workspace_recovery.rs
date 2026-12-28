#![cfg(test)]
use super::*;

#[test]
fn recovery_records_are_isolated_in_batch_single_and_reopened_projections() {
    use crate::change_runtime::{CapabilityDecision, ChangeRuntime, ChangeRuntimeBlocker};

    let (dir, mut repository, draft) = repo();
    let recovering = run(&mut repository, &draft);
    let other_draft = repository
        .create_change(
            &p(),
            c("create-other"),
            CreateChangeInput {
                title: "Unaffected Change".into(),
                description: "Has no recovery operation".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let other = repository
        .update_change(&p(), &other_draft.id, &[c("run-other")], &[], |store| {
            store
                .begin_running_with_basis(
                    &p(),
                    &other_draft.id,
                    c("run-other"),
                    other_draft.revision,
                    AttemptId::from("attempt:other".to_owned()),
                    other_draft.workspace.id.clone().unwrap(),
                    "main".into(),
                    "basis".into(),
                    "catalog".into(),
                    vec![],
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    let basis = WorkspaceRecoveryBasis {
        change_revision: recovering.revision,
        attempt_id: recovering.attempt_id.clone().unwrap(),
        workspace_id: recovering.workspace.id.clone().unwrap(),
        workspace_revision: recovering.workspace.revision,
        worktree_path: std::env::temp_dir().join("managed/workspace").to_string_lossy().into_owned(),
        branch: "sdable/workspace".into(),
        commit: "b".repeat(40),
        material_basis: "exact recovery materials".into(),
    };
    let lease = repository.acquire_writer_lease(&p(), "host").unwrap();
    let receipt = repository
        .prepare_workspace_recovery(&p(), &recovering.id, c("prepare"), &basis, &lease)
        .unwrap();

    fn check(
        repository: &AuthorityRepository,
        recovering: &ChangeId,
        other: &ChangeId,
        pending: bool,
    ) {
        let sessions = SessionStore::default();
        let batch = repository
            .change_summaries(&p(), &[recovering.clone(), other.clone()], &sessions)
            .unwrap();
        let page = repository
            .query_change_page(&p(), &ChangeListQuery::default(), "test", &sessions)
            .unwrap();
        for id in [other, recovering] {
            let authority = repository.change_snapshot(&p(), id).unwrap();
            let full = ChangeRuntime::build(
                repository.change(&p(), id).unwrap(),
                &authority,
                &sessions,
                &Default::default(),
                &Default::default(),
                &Default::default(),
                &Default::default(),
            );
            let expected = if id == recovering && pending {
                CapabilityDecision::Blocked {
                    reason: ChangeRuntimeBlocker::WorkspaceRecoveryRequired,
                }
            } else {
                CapabilityDecision::Allowed
            };
            assert_eq!(full.capabilities.resume, expected);
            let single = repository
                .change_summaries(&p(), &[id.clone()], &sessions)
                .unwrap();
            for projection in [&batch.items, &page.items, &single.items] {
                let item = projection
                    .iter()
                    .find(|item| &item.change.id == id)
                    .unwrap();
                assert_eq!(
                    item.capabilities,
                    full.capabilities,
                    "Change {}",
                    id.as_str()
                );
            }
        }
    }

    check(&repository, &recovering.id, &other.id, true);
    repository
        .update_change(&p(), &recovering.id, &[], &[], |store| {
            store
                .settle_change_effect(
                    &receipt.id,
                    &lease,
                    &recovering.id,
                    ReceiptState::Settled,
                    Some(basis.effect_description()),
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    check(&repository, &recovering.id, &other.id, true);
    repository
        .complete_workspace_recovery(
            &p(),
            &recovering.id,
            c("complete"),
            &basis,
            &lease,
            &receipt.id,
        )
        .unwrap();
    check(&repository, &recovering.id, &other.id, false);
    drop(repository);
    let reopened =
        AuthorityRepository::open_project(&dir.path().join("authority.sqlite3"), &p()).unwrap();
    check(&reopened, &recovering.id, &other.id, false);
}

#[test]
fn recovery_process_facts_commit_before_execution_and_survive_failed_clear_and_restart() {
    let (dir, mut repository, draft) = repo();
    let change = run(&mut repository, &draft);
    let basis = WorkspaceRecoveryBasis {
        change_revision: change.revision,
        attempt_id: change.attempt_id.clone().unwrap(),
        workspace_id: change.workspace.id.clone().unwrap(),
        workspace_revision: change.workspace.revision,
        worktree_path: std::env::temp_dir().join("managed/workspace").to_string_lossy().into_owned(),
        branch: "sdable/workspace".into(),
        commit: "b".repeat(40),
        material_basis: "approved original recovery".into(),
    };
    let old = repository.acquire_writer_lease(&p(), "old-host").unwrap();
    let prepared = repository
        .prepare_workspace_recovery(&p(), &change.id, c("prepare-process"), &basis, &old)
        .unwrap();
    assert_eq!(
        WorkspaceRecoveryBasis::recorded_process(&prepared).unwrap(),
        None
    );
    let process = crate::command_execution::ProcessFact {
        supervisor_pid: 42,
        supervisor_started_at: "original-start-identity".into(),
    };
    let recorded = repository
        .record_workspace_recovery_process(
            &p(),
            &change.id,
            &prepared.id,
            &old,
            None,
            Some(process.clone()),
        )
        .unwrap();
    assert!(
        repository
            .update_change(&p(), &change.id, &[], &[], |store| {
                store
                    .settle_change_effect(
                        &prepared.id,
                        &old,
                        &change.id,
                        ReceiptState::Settled,
                        Some(basis.effect_description()),
                    )
                    .map_err(crate::error::ErrorInput::from)
            })
            .is_err()
    );
    repository.configure_test_writer("CREATE TRIGGER reject_process_clear BEFORE UPDATE ON effect_receipts BEGIN SELECT RAISE(ABORT,'injected receipt write failure'); END;").unwrap();
    assert!(
        repository
            .record_workspace_recovery_process(
                &p(),
                &change.id,
                &prepared.id,
                &old,
                Some(process.clone()),
                None,
            )
            .is_err()
    );
    assert_eq!(
        repository.effect_receipt(&prepared.id).unwrap().unwrap(),
        recorded
    );
    repository
        .configure_test_writer("DROP TRIGGER reject_process_clear")
        .unwrap();
    drop(repository);
    let path = dir.path().join("authority.sqlite3");
    let reader = crate::authority_storage::AuthorityReader::open_project(&path, &p()).unwrap();
    assert_eq!(
        reader.pending_workspace_recoveries(&p()).unwrap(),
        vec![(recorded.clone(), basis.clone())]
    );
    drop(reader);
    let mut repository = AuthorityRepository::open_project(&path, &p()).unwrap();
    repository.recover_after_restart().unwrap();
    let lease = repository.acquire_writer_lease(&p(), "new-host").unwrap();
    let resumed = repository
        .resume_workspace_recovery(&p(), &change.id, &prepared.id, &basis, &lease)
        .unwrap();
    assert_eq!(
        WorkspaceRecoveryBasis::recorded_process(&resumed).unwrap(),
        Some(process.clone())
    );
    assert!(
        repository
            .record_workspace_recovery_process(
                &p(),
                &change.id,
                &prepared.id,
                &old,
                Some(process.clone()),
                None,
            )
            .is_err()
    );
    assert!(
        repository
            .record_workspace_recovery_process(&p(), &change.id, &prepared.id, &lease, None, None,)
            .is_err()
    );
    assert!(
        repository
            .update_change(&p(), &change.id, &[], &[], |store| {
                store
                    .abandon_workspace_recovery(&p(), &change.id, &prepared.id, &basis, &lease)
                    .map_err(crate::error::ErrorInput::from)
            })
            .is_err()
    );
    repository
        .record_workspace_recovery_process(
            &p(),
            &change.id,
            &prepared.id,
            &lease,
            Some(process),
            None,
        )
        .unwrap();
    let settled = repository
        .update_change(&p(), &change.id, &[], &[], |store| {
            store
                .settle_change_effect(
                    &prepared.id,
                    &lease,
                    &change.id,
                    ReceiptState::Settled,
                    Some(basis.effect_description()),
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    assert_eq!(settled.result, Some(basis.effect_description()));
    assert_eq!(
        repository
            .prepare_workspace_recovery(&p(), &change.id, c("prepare-process"), &basis, &lease,)
            .unwrap(),
        prepared
    );
    repository
        .complete_workspace_recovery(
            &p(),
            &change.id,
            c("complete-process"),
            &basis,
            &lease,
            &prepared.id,
        )
        .unwrap();
    assert!(
        crate::authority_storage::AuthorityReader::open_project(&path, &p())
            .unwrap()
            .pending_workspace_recoveries(&p())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn recovery_revision_and_command_commit_atomically_and_reopen_reads_original_result() {
    let (dir, mut repository, draft) = repo();
    let before = run(&mut repository, &draft);
    let basis = WorkspaceRecoveryBasis {
        change_revision: before.revision,
        attempt_id: before.attempt_id.clone().unwrap(),
        workspace_id: before.workspace.id.clone().unwrap(),
        workspace_revision: before.workspace.revision,
        worktree_path: std::env::temp_dir().join("managed/workspace").to_string_lossy().into_owned(),
        branch: "sdable/workspace".into(),
        commit: "b".repeat(40),
        material_basis: "exact-original-recovery-materials".into(),
    };
    let lease = repository.acquire_writer_lease(&p(), "host").unwrap();
    let receipt = repository
        .prepare_workspace_recovery(&p(), &before.id, c("prepare-recovery"), &basis, &lease)
        .unwrap();
    repository
        .update_change(&p(), &before.id, &[], &[], |store| {
            store
                .settle_change_effect(
                    &receipt.id,
                    &lease,
                    &before.id,
                    ReceiptState::Settled,
                    Some(basis.effect_description()),
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    repository.configure_test_writer("CREATE TRIGGER reject_recovery_command BEFORE INSERT ON authority_command_receipts WHEN NEW.command_id='complete-recovery' BEGIN SELECT RAISE(ABORT,'injected command write failure'); END;").unwrap();
    assert!(
        repository
            .complete_workspace_recovery(
                &p(),
                &before.id,
                c("complete-recovery"),
                &basis,
                &lease,
                &receipt.id
            )
            .is_err()
    );
    assert_eq!(repository.change(&p(), &before.id).unwrap(), before);
    repository
        .configure_test_writer("DROP TRIGGER reject_recovery_command")
        .unwrap();
    let result = repository
        .complete_workspace_recovery(
            &p(),
            &before.id,
            c("complete-recovery"),
            &basis,
            &lease,
            &receipt.id,
        )
        .unwrap();
    drop(repository);
    for _ in 0..2 {
        let mut reopened =
            AuthorityRepository::open_project(&dir.path().join("authority.sqlite3"), &p()).unwrap();
        reopened.recover_after_restart().unwrap();
        assert_eq!(
            reopened
                .complete_workspace_recovery(
                    &p(),
                    &before.id,
                    c("complete-recovery"),
                    &basis,
                    &lease,
                    &receipt.id
                )
                .unwrap(),
            result
        );
        assert_eq!(
            reopened
                .workspace_recovery_result(
                    &p(),
                    &before.id,
                    &c("complete-recovery"),
                    &basis,
                    &receipt.id,
                )
                .unwrap(),
            Some(result.clone())
        );
        assert_eq!(
            reopened
                .change(&p(), &before.id)
                .unwrap()
                .workspace
                .revision,
            result.workspace.revision
        );
    }
}

#[test]
fn restart_preserves_pending_approval_and_fences_ready_and_candidate_until_atomic_registration() {
    use crate::{
        action::ActionExecution,
        evidence::EvidenceStore,
        session::{SessionId, TurnId},
    };
    for settled in [false, true] {
        let (dir, mut repository, draft) = repo();
        let before = run(&mut repository, &draft);
        let session: SessionId = "requester".to_owned().into();
        let turn: TurnId = "turn".to_owned().into();
        let action:ActionExecution=serde_json::from_value(serde_json::json!({
            "id":"implementation","projectId":p(),"changeId":before.id,"attemptId":before.attempt_id,"sessionId":session,
            "domain":"change","actor":{"kind":"agent","sessionId":session},"kind":"implementChange","title":"Implement",
            "presentation":"inline","status":"active","startedAtMs":1,"updatedAtMs":1,"deadlineAtMs":100,
            "resultSourceTurnId":null,"steps":[{"key":"implement","status":"active"}],"revision":0
        })).unwrap();
        let action_id = action.id.clone();
        repository.put_action(action).unwrap();
        repository
            .ensure_work_round(
                &p(),
                &before.id,
                before.attempt_id.as_ref().unwrap(),
                &session,
                1,
            )
            .unwrap();
        let (request, _) = repository
            .submit_ready_request(
                &p(),
                &action_id,
                "original",
                &session,
                &turn,
                "fix: test ready message",
                &crate::work_round::WorkReport {
                    author_summary: "fixture".into(),
                    verification: "fixture".into(),
                    unresolved_gaps: "fixture".into(),
                },
                2,
            )
            .unwrap();
        let basis = WorkspaceRecoveryBasis {
            change_revision: before.revision,
            attempt_id: before.attempt_id.clone().unwrap(),
            workspace_id: before.workspace.id.clone().unwrap(),
            workspace_revision: before.workspace.revision,
            worktree_path: std::env::temp_dir().join("managed/workspace").to_string_lossy().into_owned(),
            branch: "sdable/workspace".into(),
            commit: "b".repeat(40),
            material_basis: "approved Git, Definition and preparation original".into(),
        };
        let old = repository.acquire_writer_lease(&p(), "old-host").unwrap();
        let receipt = repository
            .prepare_workspace_recovery(&p(), &before.id, c("prepare"), &basis, &old)
            .unwrap();
        if settled {
            repository
                .update_change(&p(), &before.id, &[], &[], |store| {
                    store
                        .settle_change_effect(
                            &receipt.id,
                            &old,
                            &before.id,
                            ReceiptState::Settled,
                            Some(basis.effect_description()),
                        )
                        .map_err(crate::error::ErrorInput::from)
                })
                .unwrap();
        }
        drop(repository);
        let mut repository =
            AuthorityRepository::open_project(&dir.path().join("authority.sqlite3"), &p()).unwrap();
        repository.recover_after_restart().unwrap();
        assert_eq!(repository.change(&p(), &before.id).unwrap(), before);
        assert!(repository.current_writer_lease(&p()).unwrap().is_none());
        assert!(
            repository
                .pending_workspace_recovery(&p(), &before.id)
                .unwrap()
                .is_some()
        );
        let discovered = crate::authority_storage::AuthorityReader::open_project(
            &dir.path().join("authority.sqlite3"),
            &p(),
        )
        .unwrap()
        .pending_workspace_recoveries(&p())
        .unwrap();
        assert_eq!(
            discovered,
            vec![(
                repository.effect_receipt(&receipt.id).unwrap().unwrap(),
                basis.clone()
            )]
        );
        let blocked = repository
            .submit_ready_request(
                &p(),
                &action_id,
                "new-request",
                &session,
                &turn,
                "fix: test ready message",
                &crate::work_round::WorkReport {
                    author_summary: "fixture".into(),
                    verification: "fixture".into(),
                    unresolved_gaps: "fixture".into(),
                },
                3,
            )
            .unwrap_err();
        assert!(blocked.as_error().to_string().contains("not registered"));
        assert_eq!(
            repository
                .submit_ready_request(
                    &p(),
                    &action_id,
                    "original",
                    &session,
                    &turn,
                    "fix: test ready message",
                    &crate::work_round::WorkReport {
                        author_summary: "fixture".into(),
                        verification: "fixture".into(),
                        unresolved_gaps: "fixture".into(),
                    },
                    3
                )
                .unwrap(),
            (request.clone(), false)
        );
        let input = EvidenceStore::default().review_input(
            &p(),
            &before.id,
            &basis.attempt_id,
            "material",
            vec![],
            before.frozen_definition.as_ref().unwrap().revision,
        );
        let blocked = repository
            .seal_candidate(
                &p(),
                &before.id,
                &basis.attempt_id,
                "material".into(),
                vec![],
                &session,
                &input,
                &request,
                "fingerprint".into(),
                "node",
                "seal".into(),
            )
            .unwrap_err();
        assert!(blocked.as_error().to_string().contains("not registered"));
        let current = repository
            .acquire_writer_lease(&p(), "current-host")
            .unwrap();
        let adopted = repository
            .resume_workspace_recovery(&p(), &before.id, &receipt.id, &basis, &current)
            .unwrap();
        assert_eq!(adopted.lease, current);
        assert_eq!(
            repository
                .prepare_workspace_recovery(&p(), &before.id, c("prepare"), &basis, &current)
                .unwrap(),
            receipt
        );
        if !settled {
            repository
                .update_change(&p(), &before.id, &[], &[], |store| {
                    store
                        .settle_change_effect(
                            &receipt.id,
                            &current,
                            &before.id,
                            ReceiptState::Settled,
                            Some(basis.effect_description()),
                        )
                        .map_err(crate::error::ErrorInput::from)
                })
                .unwrap();
        }
        assert!(
            repository
                .workspace_recovery_result(&p(), &before.id, &c("complete"), &basis, &receipt.id)
                .unwrap()
                .is_none()
        );
        let after = repository
            .complete_workspace_recovery(
                &p(),
                &before.id,
                c("complete"),
                &basis,
                &current,
                &receipt.id,
            )
            .unwrap();
        assert_eq!(
            repository
                .workspace_recovery_result(&p(), &before.id, &c("complete"), &basis, &receipt.id)
                .unwrap(),
            Some(after.clone())
        );
        assert!(
            repository
                .pending_workspace_recovery(&p(), &before.id)
                .unwrap()
                .is_none()
        );
        assert!(
            crate::authority_storage::AuthorityReader::open_project(
                &dir.path().join("authority.sqlite3"),
                &p(),
            )
            .unwrap()
            .pending_workspace_recoveries(&p())
            .unwrap()
            .is_empty()
        );
        repository
            .resume_change(&p(), &before.id, c("resume-after"), after.revision)
            .unwrap();
    }
}
