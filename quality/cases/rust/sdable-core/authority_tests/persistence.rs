#![cfg(test)]
use super::*;

#[test]
fn stale_writer_lease_cannot_settle_after_restart() {
    let mut authority = AuthorityStore::default();
    let lease = authority
        .acquire_writer_lease(&project(), "mainline")
        .expect("lease");
    let receipt = authority
        .prepare_effect(
            CommandId::from("effect".to_string()),
            &lease,
            "git checkout".to_string(),
        )
        .expect("prepare");
    authority.restart_project(&project());
    assert!(matches!(
        authority.settle_effect(
            &receipt.id,
            &lease,
            ReceiptState::Settled,
            Some("ok".to_string())
        ),
        Err(AuthorityError::LeaseNotFound(_))
    ));
    assert_eq!(authority.unresolved_receipts().count(), 1);
}

#[test]
fn authority_persistence_round_trip_preserves_changes_and_receipts() {
    let folder = tempfile::tempdir().expect("temp folder");
    let path = folder.path().join("authority.json");
    let mut authority = AuthorityStore::default();
    authority
        .create_change(
            &project(),
            CommandId::from("create".to_string()),
            "Persisted".to_string(),
        )
        .expect("create");
    let lease = authority
        .acquire_writer_lease(&project(), "mainline")
        .expect("lease");
    authority
        .prepare_effect(
            CommandId::from("effect".to_string()),
            &lease,
            "git status".to_string(),
        )
        .expect("prepare");
    authority.persist(&path).expect("persist");
    let loaded = AuthorityStore::load(&path).expect("load");
    assert_eq!(
        loaded.changes().collect::<Vec<_>>(),
        authority.changes().collect::<Vec<_>>()
    );
    assert_eq!(loaded.unresolved_receipts().count(), 1);
}

#[test]
fn change_effect_receipts_are_structurally_scoped_and_settled() {
    let mut authority = AuthorityStore::default();
    let change = authority
        .create_change(
            &project(),
            CommandId::from("create-scoped-effect".to_string()),
            "Scoped effect".to_string(),
        )
        .expect("change");
    let lease = authority
        .acquire_writer_lease(&project(), "accept")
        .expect("lease");
    let receipt = authority
        .prepare_change_effect(
            CommandId::from("scoped-effect".to_string()),
            &lease,
            &change.id,
            "commit worktree".to_string(),
        )
        .expect("prepare");

    assert_eq!(receipt.change_id.as_ref(), Some(&change.id));
    assert_eq!(
        authority
            .unresolved_receipts_for_change(&project(), &change.id)
            .len(),
        1
    );
    let other = authority
        .create_change(
            &project(),
            CommandId::from("create-other-effect-owner".to_string()),
            "Other owner".to_string(),
        )
        .expect("other change");
    assert!(matches!(
        authority
            .settle_change_effect(&receipt.id, &lease, &other.id, ReceiptState::Settled, None,),
        Err(AuthorityError::ReceiptChangeMismatch(_))
    ));
    authority
        .settle_change_effect(
            &receipt.id,
            &lease,
            &change.id,
            ReceiptState::Settled,
            Some("done".to_string()),
        )
        .expect("settle");
    assert!(
        authority
            .unresolved_receipts_for_change(&project(), &change.id)
            .is_empty()
    );
}

#[test]
fn authority_load_accepts_pre_attempt_persistence_shape() {
    let folder = tempfile::tempdir().expect("temp folder");
    let path = folder.path().join("authority.json");
    let mut authority = AuthorityStore::default();
    authority
        .create_change(
            &project(),
            CommandId::from("create".to_string()),
            "Legacy".to_string(),
        )
        .expect("create");
    let mut value = serde_json::to_value(&authority).expect("serialize");
    value
        .as_object_mut()
        .expect("authority object")
        .remove("attempts");
    fs::write(&path, serde_json::to_string(&value).expect("json")).expect("write");
    let loaded = AuthorityStore::load(&path).expect("load legacy");
    assert_eq!(loaded.changes().count(), 1);
    assert!(loaded.attempts_for_project(&project()).is_empty());
}

#[test]
fn loading_authority_fences_persisted_writer_leases() {
    let folder = tempfile::tempdir().expect("temp folder");
    let path = folder.path().join("authority.json");
    let mut authority = AuthorityStore::default();
    let lease = authority
        .acquire_writer_lease(&project(), "mainline")
        .expect("lease");
    let receipt = authority
        .prepare_effect(
            CommandId::from("effect".to_string()),
            &lease,
            "download".to_string(),
        )
        .expect("receipt");
    authority.persist(&path).expect("persist");

    let mut loaded = AuthorityStore::load(&path).expect("load");
    assert!(matches!(
        loaded.settle_effect(
            &receipt.id,
            &lease,
            ReceiptState::Settled,
            Some("late".to_string())
        ),
        Err(AuthorityError::LeaseNotFound(_))
    ));
    assert_eq!(loaded.unresolved_receipts().count(), 1);
}

#[test]
fn loading_authority_pauses_active_running_changes_for_explicit_resume() {
    let folder = tempfile::tempdir().expect("temp folder");
    let path = folder.path().join("authority.json");
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change(
            &project(),
            CommandId::from("restart-create".to_string()),
            "Restart execution".to_string(),
        )
        .expect("create");
    let running = authority
        .transition(
            &project(),
            &draft.id,
            CommandId::from("restart-start".to_string()),
            draft.revision,
            Stage::Running,
            TransitionOwner::C1,
        )
        .expect("start");
    assert_eq!(running.execution_state, ExecutionState::Active);
    authority.persist(&path).expect("persist");

    let loaded = AuthorityStore::load(&path).expect("load");
    let paused = loaded
        .changes_for_project(&project())
        .into_iter()
        .find(|change| change.id == draft.id)
        .expect("change");
    assert_eq!(paused.execution_state, ExecutionState::Idle);
    assert_eq!(paused.revision, running.revision);

    let persisted = loaded;
    persisted.persist(&path).expect("persist paused");
    let reloaded = AuthorityStore::load(&path).expect("reload");
    let stable = reloaded
        .changes_for_project(&project())
        .into_iter()
        .find(|change| change.id == draft.id)
        .expect("stable change");
    assert_eq!(stable.execution_state, ExecutionState::Idle);
    assert_eq!(stable.revision, paused.revision);

    let mut resumed_store = reloaded;
    let resumed = resumed_store
        .resume_change(
            &project(),
            &draft.id,
            CommandId::from("restart-resume".to_string()),
            stable.revision,
        )
        .expect("resume after first restart");
    resumed_store.persist(&path).expect("persist resumed");
    let restarted_again = AuthorityStore::load(&path).expect("load after resume");
    let paused_again = restarted_again
        .changes_for_project(&project())
        .into_iter()
        .find(|change| change.id == draft.id)
        .expect("paused after second restart");
    assert_eq!(paused_again.execution_state, ExecutionState::Idle);
    assert_eq!(paused_again.revision, resumed.revision);
}

#[test]
fn attempt_reservation_binds_change_to_its_single_workspace() {
    let mut authority = AuthorityStore::default();
    let change = authority
        .create_change(
            &project(),
            CommandId::from("create".to_string()),
            "Attempted".to_string(),
        )
        .expect("create");
    let lease = authority
        .acquire_writer_lease(&project(), "worktree")
        .expect("lease");
    let _receipt = authority
        .prepare_effect(
            CommandId::from("effect".to_string()),
            &lease,
            "allocate attempt".to_string(),
        )
        .expect("receipt");
    let attempt = authority
        .reserve_attempt(
            &project(),
            &change.id,
            CommandId::from("reserve".to_string()),
            change.revision,
            AttemptId::from("attempt-1".to_string()),
            "main".to_string(),
            change.workspace.id.clone().expect("workspace"),
        )
        .expect("reserve");
    assert_eq!(attempt.state, AttemptState::Bound);
    assert_eq!(attempt.workspace_id, change.workspace.id);
    let serialized = serde_json::to_string(&attempt).expect("serialize attempt");
    assert!(!serialized.contains("allocationReceiptId"));
    assert!(!serialized.contains("worktreePath"));
    assert_eq!(
        authority
            .changes_for_project(&project())
            .first()
            .and_then(|record| record.attempt_id.as_ref()),
        Some(&attempt.id)
    );
    assert_eq!(authority.attempts_for_project(&project()), vec![attempt]);
}

#[test]
fn attempt_cannot_split_from_the_change_workspace() {
    let mut authority = AuthorityStore::default();
    let change = authority
        .create_change(
            &project(),
            CommandId::from("workspace-create".to_string()),
            "Single workspace".to_string(),
        )
        .expect("create");
    let error = authority
        .reserve_attempt(
            &project(),
            &change.id,
            CommandId::from("workspace-split".to_string()),
            change.revision,
            AttemptId::from("attempt-split".to_string()),
            "main".to_string(),
            WorkspaceId::from("different-workspace".to_string()),
        )
        .expect_err("split workspace must be rejected");
    assert!(matches!(error, AuthorityError::AttemptConflict(_)));
}

#[test]
fn rebinding_a_project_does_not_rewrite_workspace_identity() {
    let mut authority = AuthorityStore::default();
    let change = authority
        .create_change(
            &project(),
            CommandId::from("rebind-create".to_string()),
            "Rebind".to_string(),
        )
        .expect("create");
    let lease = authority
        .acquire_writer_lease(&project(), "rebind")
        .expect("lease");
    let _receipt = authority
        .prepare_effect(
            CommandId::from("rebind-effect".to_string()),
            &lease,
            "rebind allocation".to_string(),
        )
        .expect("receipt");
    let attempt_id = AttemptId::from("rebind-attempt".to_string());
    authority
        .reserve_attempt(
            &project(),
            &change.id,
            CommandId::from("rebind-reserve".to_string()),
            change.revision,
            attempt_id.clone(),
            "main".to_string(),
            change.workspace.id.clone().expect("workspace"),
        )
        .expect("reserve");

    let moved = authority
        .rebind_project_worktree_paths(&project(), Path::new("/old"), Path::new("/new"))
        .expect("move attempt paths");
    assert_eq!(moved, 0);
    assert_eq!(
        authority
            .attempt(&attempt_id)
            .and_then(|attempt| attempt.workspace_id),
        change.workspace.id
    );
    let replay = authority
        .reserve_attempt(
            &project(),
            &change.id,
            CommandId::from("rebind-reserve".to_string()),
            change.revision,
            attempt_id,
            "main".to_string(),
            change.workspace.id.clone().expect("workspace"),
        )
        .expect("replay");
    assert_eq!(replay.workspace_id, change.workspace.id);
}

#[test]
fn attempt_binding_has_no_allocation_receipt() {
    let mut authority = AuthorityStore::default();
    let change = authority
        .create_change(
            &project(),
            CommandId::from("create".to_string()),
            "Failed attempt".to_string(),
        )
        .expect("create");
    let lease = authority
        .acquire_writer_lease(&project(), "worktree")
        .expect("lease");
    let _receipt = authority
        .prepare_effect(
            CommandId::from("effect".to_string()),
            &lease,
            "failed allocation".to_string(),
        )
        .expect("receipt");
    let attempt = authority
        .reserve_attempt(
            &project(),
            &change.id,
            CommandId::from("reserve".to_string()),
            change.revision,
            AttemptId::from("attempt-failed".to_string()),
            "main".to_string(),
            change.workspace.id.clone().expect("workspace"),
        )
        .expect("reserve");
    assert_eq!(attempt.state, AttemptState::Bound);
    assert!(attempt.legacy_allocation_receipt_id.is_none());
    assert!(attempt.legacy_worktree_path.is_none());
}

#[test]
fn accept_progress_round_trip_is_project_scoped_and_durable() {
    let folder = tempfile::tempdir().expect("temp folder");
    let path = folder.path().join("authority.json");
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change_with_description(
            &project(),
            CommandId::from("create-accept-progress".to_string()),
            "Accept progress".to_string(),
            "Verify durable Accept progress".to_string(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Some("main".to_string()),
        )
        .expect("create");
    let attempt = AttemptId::from("attempt:accept-progress".to_string());
    let running = authority
        .begin_running_with_basis(
            &project(),
            &draft.id,
            CommandId::from("run-accept-progress".to_string()),
            draft.revision,
            attempt.clone(),
            draft.workspace.id.clone().expect("workspace"),
            "main".to_string(),
            "head:accept-progress".to_string(),
            "semantic:accept-progress".to_string(),
            Vec::new(),
        )
        .expect("running");
    let (change, presented_basis) = authority
        .form_ready_with_review_fixture_and_basis(
            &project(),
            &draft.id,
            CommandId::from("ready-accept-progress".to_string()),
            running.revision,
            attempt,
            "candidate:accept-progress".to_string(),
        )
        .expect("reviewed Ready");
    let mut progress = crate::acceptance::AcceptProgress::new(
        project(),
        change.id.clone(),
        change.revision,
        "accept-command".to_string(),
    );
    progress.presented_basis = Some(presented_basis);
    authority.set_accept_progress(progress.clone()).unwrap();
    assert_eq!(
        authority.accept_progress(&change.id),
        Some(progress.clone())
    );
    authority.persist(&path).expect("persist");
    let loaded = AuthorityStore::load(&path).expect("load");
    assert_eq!(loaded.accept_progress(&change.id), Some(progress));
    assert_eq!(loaded.accept_progress_for_project(&project()).len(), 1);
}
