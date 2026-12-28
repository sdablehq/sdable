#![cfg(test)]
use super::*;
mod process;

fn fixture() -> (
    AuthorityStore,
    ProjectId,
    ChangeRecord,
    WorkspaceRecoveryBasis,
    WriterLease,
) {
    let mut store = AuthorityStore::default();
    let project: ProjectId = "p".to_owned().into();
    let draft = store
        .create_change_with_description(
            &project,
            "create".to_owned().into(),
            "恢复".into(),
            "确认目标".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    let change = store
        .begin_running_with_basis(
            &project,
            &draft.id,
            "run".to_owned().into(),
            draft.revision,
            "a".to_owned().into(),
            draft.workspace.id.clone().unwrap(),
            "main".into(),
            "a".repeat(40),
            "original".into(),
            vec![],
        )
        .unwrap();
    let basis = WorkspaceRecoveryBasis {
        change_revision: change.revision,
        attempt_id: change.attempt_id.clone().unwrap(),
        workspace_id: change.workspace.id.clone().unwrap(),
        workspace_revision: change.workspace.revision,
        worktree_path: std::env::temp_dir().join("managed/workspace").to_string_lossy().into_owned(),
        branch: "sdable/workspace".into(),
        commit: "b".repeat(40),
        material_basis: "exact-original-recovery-materials".into(),
    };
    let lease = store.acquire_writer_lease(&project, "host").unwrap();
    (store, project, change, basis, lease)
}

#[test]
fn verified_effect_commits_same_identity_once_and_replays_after_restart() {
    let (mut store, project, before, basis, lease) = fixture();
    let receipt = store
        .prepare_workspace_recovery(
            &project,
            &before.id,
            "prepare".to_owned().into(),
            &basis,
            &lease,
        )
        .unwrap();
    assert!(
        store
            .complete_workspace_recovery(
                &project,
                &before.id,
                "complete".to_owned().into(),
                &basis,
                &lease,
                &receipt.id
            )
            .is_err()
    );
    store
        .settle_change_effect(
            &receipt.id,
            &lease,
            &before.id,
            ReceiptState::Settled,
            Some(basis.effect_description()),
        )
        .unwrap();
    let result = store
        .complete_workspace_recovery(
            &project,
            &before.id,
            "complete".to_owned().into(),
            &basis,
            &lease,
            &receipt.id,
        )
        .unwrap();
    assert_eq!(result.workspace.revision, before.workspace.revision + 1);
    assert_eq!(result.workspace.id, before.workspace.id);
    assert_eq!(result.workspace.base_head, before.workspace.base_head);
    assert_eq!(result.frozen_definition, before.frozen_definition);
    assert_eq!(result.attempt_id, before.attempt_id);
    store.restart_project(&project);
    assert_eq!(
        store
            .complete_workspace_recovery(
                &project,
                &before.id,
                "complete".to_owned().into(),
                &basis,
                &lease,
                &receipt.id
            )
            .unwrap(),
        result
    );
    let mut changed = basis.clone();
    changed.material_basis = "different recovery source".into();
    assert!(matches!(
        store.complete_workspace_recovery(
            &project,
            &before.id,
            "complete".to_owned().into(),
            &changed,
            &lease,
            &receipt.id
        ),
        Err(AuthorityError::CommandPayloadMismatch(_))
    ));
}

#[test]
fn changed_approval_or_wrong_receipt_never_advances_workspace() {
    let (mut store, project, before, basis, lease) = fixture();
    let receipt = store
        .prepare_workspace_recovery(
            &project,
            &before.id,
            "prepare".to_owned().into(),
            &basis,
            &lease,
        )
        .unwrap();
    store
        .settle_change_effect(
            &receipt.id,
            &lease,
            &before.id,
            ReceiptState::Settled,
            Some("other proof".into()),
        )
        .unwrap();
    assert!(
        store
            .complete_workspace_recovery(
                &project,
                &before.id,
                "complete".to_owned().into(),
                &basis,
                &lease,
                &receipt.id
            )
            .is_err()
    );
    assert_eq!(store.changes[&before.id], before);
    for field in 0..3 {
        let mut invalid = basis.clone();
        match field {
            0 => invalid.workspace_id = "other".to_owned().into(),
            1 => invalid.workspace_revision += 1,
            _ => invalid.attempt_id = "other".to_owned().into(),
        };
        assert!(
            store
                .prepare_workspace_recovery(
                    &project,
                    &before.id,
                    format!("bad-{field}").into(),
                    &invalid,
                    &lease
                )
                .is_err()
        );
    }
    store.restart_project(&project);
    assert!(matches!(
        store.complete_workspace_recovery(
            &project,
            &before.id,
            "complete".to_owned().into(),
            &basis,
            &lease,
            &receipt.id
        ),
        Err(AuthorityError::StaleLease)
    ));
    assert_eq!(store.changes[&before.id], before);
}

#[test]
fn successor_writer_explicitly_resumes_original_effect_and_keeps_prepare_response() {
    let (mut store, project, before, basis, old) = fixture();
    let prepare: CommandId = "prepare".to_owned().into();
    let receipt = store
        .prepare_workspace_recovery(&project, &before.id, prepare.clone(), &basis, &old)
        .unwrap();
    assert_eq!(
        WorkspaceRecoveryBasis::from_effect_receipt(&receipt).unwrap(),
        Some(basis.clone())
    );
    let mut corrupt = receipt.clone();
    corrupt.description = "workspace-recovery:{}".into();
    assert!(WorkspaceRecoveryBasis::from_effect_receipt(&corrupt).is_err());
    store.restart_project(&project);
    let current = store.acquire_writer_lease(&project, "successor").unwrap();
    assert!(matches!(
        store.settle_change_effect(
            &receipt.id,
            &old,
            &before.id,
            ReceiptState::Settled,
            Some(basis.effect_description())
        ),
        Err(AuthorityError::StaleLease)
    ));
    assert!(matches!(
        store.settle_change_effect(
            &receipt.id,
            &current,
            &before.id,
            ReceiptState::Settled,
            Some(basis.effect_description())
        ),
        Err(AuthorityError::StaleLease)
    ));
    let mut different = basis.clone();
    different.material_basis = "different confirmation".into();
    assert!(
        store
            .resume_workspace_recovery(&project, &before.id, &receipt.id, &different, &current)
            .is_err()
    );
    let adopted = store
        .resume_workspace_recovery(&project, &before.id, &receipt.id, &basis, &current)
        .unwrap();
    assert_eq!(adopted.id, receipt.id);
    assert_eq!(adopted.lease, current);
    assert_eq!(
        store
            .prepare_workspace_recovery(&project, &before.id, prepare, &basis, &current)
            .unwrap(),
        receipt
    );
    assert_eq!(store.effect_receipt(&receipt.id).unwrap().lease, current);
    store
        .settle_change_effect(
            &receipt.id,
            &current,
            &before.id,
            ReceiptState::Settled,
            Some(basis.effect_description()),
        )
        .unwrap();
    let result = store
        .complete_workspace_recovery(
            &project,
            &before.id,
            "complete".to_owned().into(),
            &basis,
            &current,
            &receipt.id,
        )
        .unwrap();
    assert_eq!(
        store
            .workspace_recovery_result(
                &project,
                &before.id,
                &"complete".to_owned().into(),
                &basis,
                &receipt.id
            )
            .unwrap(),
        Some(result)
    );
    assert!(
        store
            .pending_workspace_recovery(&project, &before.id)
            .unwrap()
            .is_none()
    );
}

#[test]
fn unregistered_git_effect_fences_resume_ready_and_runtime_but_not_explicit_recovery() {
    use crate::{
        action::ActionStore,
        candidate::CandidateStore,
        candidate_gate::CandidateGateStore,
        change_runtime::{CapabilityDecision, ChangeRuntime, ChangeRuntimeBlocker},
        evidence::EvidenceStore,
        session::SessionStore,
    };
    let (mut store, project, before, basis, lease) = fixture();
    let receipt = store
        .prepare_workspace_recovery(
            &project,
            &before.id,
            "prepare".to_owned().into(),
            &basis,
            &lease,
        )
        .unwrap();
    let evidence = EvidenceStore::default();
    let actions = ActionStore::default();
    let candidates = CandidateStore::default();
    let input = evidence.review_input(
        &project,
        &before.id,
        &basis.attempt_id,
        "material",
        vec![],
        before.frozen_definition.as_ref().unwrap().revision,
    );
    for state in [ReceiptState::Prepared, ReceiptState::Settled] {
        if state == ReceiptState::Settled {
            store
                .settle_change_effect(
                    &receipt.id,
                    &lease,
                    &before.id,
                    state,
                    Some(basis.effect_description()),
                )
                .unwrap();
        }
        assert!(matches!(
            store.resume_change(
                &project,
                &before.id,
                "resume".to_owned().into(),
                before.revision
            ),
            Err(AuthorityError::WorkspaceRecoveryInvalid(_))
        ));
        assert!(matches!(
            store.form_ready(
                &project,
                &before.id,
                "ready".to_owned().into(),
                before.revision,
                basis.attempt_id.clone(),
                "material".into(),
                &"candidate".to_owned().into(),
                "request",
                &candidates,
                &evidence,
                &actions,
                &input
            ),
            Err(AuthorityError::WorkspaceRecoveryInvalid(_))
        ));
        let runtime = ChangeRuntime::build(
            before.clone(),
            &store,
            &SessionStore::default(),
            &actions,
            &evidence,
            &candidates,
            &CandidateGateStore::default(),
        );
        assert_eq!(
            runtime.capabilities.resume,
            CapabilityDecision::Blocked {
                reason: ChangeRuntimeBlocker::WorkspaceRecoveryRequired
            }
        );
        assert_eq!(
            runtime.capabilities.request_ready,
            runtime.capabilities.resume
        );
        assert_eq!(
            runtime.capabilities.begin_implementation,
            runtime.capabilities.resume
        );
        assert_eq!(
            runtime.workspace_recovery_admission(),
            CapabilityDecision::Allowed
        );
    }
    let after = store
        .complete_workspace_recovery(
            &project,
            &before.id,
            "complete".to_owned().into(),
            &basis,
            &lease,
            &receipt.id,
        )
        .unwrap();
    store
        .resume_change(
            &project,
            &before.id,
            "resume".to_owned().into(),
            after.revision,
        )
        .unwrap();
}

#[test]
fn explicitly_abandon_settled_unregistered_recovery_before_preparing_new_materials() {
    let (mut store, project, before, basis, old_lease) = fixture();
    let prepare: CommandId = "prepare-original".to_owned().into();
    let original = store
        .prepare_workspace_recovery(&project, &before.id, prepare.clone(), &basis, &old_lease)
        .unwrap();
    let settled = store
        .settle_change_effect(
            &original.id,
            &old_lease,
            &before.id,
            ReceiptState::Settled,
            Some(basis.effect_description()),
        )
        .unwrap();
    store.restart_project(&project);
    let lease = store
        .acquire_writer_lease(&project, "new-approval-owner")
        .unwrap();
    assert!(matches!(
        store.abandon_workspace_recovery(&project, &before.id, &original.id, &basis, &old_lease),
        Err(AuthorityError::StaleLease)
    ));
    let mut stale = basis.clone();
    stale.workspace_revision += 1;
    assert!(matches!(
        store.abandon_workspace_recovery(&project, &before.id, &original.id, &stale, &lease),
        Err(AuthorityError::AttemptConflict(_))
    ));
    let mut next_basis = basis.clone();
    next_basis.commit = "c".repeat(40);
    next_basis.material_basis = "new explicit approval of newly observed materials".into();
    assert!(
        store
            .abandon_workspace_recovery(&project, &before.id, &original.id, &next_basis, &lease)
            .is_err()
    );
    assert_eq!(store.effect_receipt(&original.id).unwrap(), settled);
    let settled = store
        .resume_workspace_recovery(&project, &before.id, &original.id, &basis, &lease)
        .unwrap();
    let abandoned = store
        .abandon_workspace_recovery(&project, &before.id, &original.id, &basis, &lease)
        .unwrap();
    assert_eq!(
        abandoned,
        EffectReceipt {
            state: ReceiptState::Failed,
            ..settled
        }
    );
    assert_eq!(
        store
            .prepare_workspace_recovery(&project, &before.id, prepare, &basis, &lease)
            .unwrap(),
        original
    );
    let next = store
        .prepare_workspace_recovery(
            &project,
            &before.id,
            "prepare-new".to_owned().into(),
            &next_basis,
            &lease,
        )
        .unwrap();
    assert_ne!(next.id, original.id);
    assert_eq!(next.state, ReceiptState::Prepared);
    assert!(matches!(
        store.complete_workspace_recovery(
            &project,
            &before.id,
            "complete-original".to_owned().into(),
            &basis,
            &lease,
            &original.id
        ),
        Err(AuthorityError::WorkspaceRecoveryInvalid(_))
    ));
    assert_eq!(store.changes[&before.id], before);
    store
        .settle_change_effect(
            &next.id,
            &lease,
            &before.id,
            ReceiptState::Settled,
            Some(next_basis.effect_description()),
        )
        .unwrap();
    let registered = store
        .complete_workspace_recovery(
            &project,
            &before.id,
            "complete-new".to_owned().into(),
            &next_basis,
            &lease,
            &next.id,
        )
        .unwrap();
    assert_eq!(registered.workspace.revision, before.workspace.revision + 1);
    assert!(
        store
            .abandon_workspace_recovery(&project, &before.id, &next.id, &next_basis, &lease)
            .is_err()
    );
}

#[test]
fn fresh_approval_can_retire_missing_recovery_after_revision_change() {
    let (mut store, project, before, basis, lease) = fixture();
    let original = store
        .prepare_workspace_recovery(
            &project,
            &before.id,
            "prepare".to_owned().into(),
            &basis,
            &lease,
        )
        .unwrap();
    let settled = store
        .settle_change_effect(
            &original.id,
            &lease,
            &before.id,
            ReceiptState::Settled,
            Some(basis.effect_description()),
        )
        .unwrap();
    let changed = store
        .save_definition_description(
            &project,
            &before.id,
            before.revision,
            "直接生效的修订描述".into(),
            "edit".to_owned().into(),
        )
        .unwrap();
    assert_eq!(changed.revision, before.revision + 1);
    assert_eq!(changed.description, "直接生效的修订描述");
    let retired = store
        .abandon_workspace_recovery(&project, &before.id, &original.id, &basis, &lease)
        .unwrap();
    assert_eq!(retired.description, settled.description);
    assert_eq!(retired.result, settled.result);
    assert_eq!(retired.state, ReceiptState::Failed);
    let mut next = basis.clone();
    next.change_revision = changed.revision;
    next.commit = "c".repeat(40);
    let replacement = store
        .prepare_workspace_recovery(
            &project,
            &before.id,
            "new-approval".to_owned().into(),
            &next,
            &lease,
        )
        .unwrap();
    assert_ne!(replacement.id, original.id);
    assert_eq!(store.changes[&before.id], changed);
}
