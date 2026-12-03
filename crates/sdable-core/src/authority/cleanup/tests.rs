#![cfg(test)]
use super::*;
use crate::{
    action::ActionStore,
    candidate::CandidateStore,
    candidate_gate::CandidateGateStore,
    change_runtime::{CapabilityDecision, ChangeRuntime, ChangeRuntimeBlocker},
    evidence::EvidenceStore,
    session::SessionStore,
};

fn draft() -> (AuthorityStore, ChangeRecord) {
    let mut store = AuthorityStore::default();
    let change = store
        .create_change_with_description(
            &ProjectId::from("project:cleanup".to_string()),
            CommandId::from("create".to_string()),
            "Retain plan through cleanup".into(),
            "Original description".into(),
            vec!["spec".into()],
            Vec::new(),
            vec!["principle".into()],
            Some("main".into()),
        )
        .unwrap();
    (store, change)
}

fn begin(store: &mut AuthorityStore, change: &ChangeRecord, kind: CleanupKind) -> CleanupProgress {
    store
        .begin_cleanup(&change.project_id, &change.id, change.revision, kind)
        .unwrap()
}

fn finish_steps(store: &mut AuthorityStore, key: &str) {
    while let Some(step) = store.cleanup_request(key).unwrap().next_step() {
        store.acknowledge_cleanup_step(key, step).unwrap();
    }
}

#[test]
fn interrupted_cleanup_preserves_plan_and_resumes_only_unfinished_steps() {
    let (mut store, change) = draft();
    let progress = begin(&mut store, &change, CleanupKind::Delete);
    let key = progress.key();
    assert!(
        store
            .acknowledge_cleanup_step(&key, CleanupStep::Workspace)
            .is_err()
    );
    assert!(store.finish_cleanup(&key).is_err());
    store
        .acknowledge_cleanup_step(&key, CleanupStep::SessionsStopped)
        .unwrap();
    store
        .fail_cleanup(
            &key,
            CleanupStep::RuntimeBindings,
            "provider could not stop".into(),
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("authority.json");
    store.persist(&path).unwrap();
    let mut restarted = AuthorityStore::load(&path).unwrap();
    assert_eq!(restarted.changes.get(&change.id), Some(&change));
    let retry = begin(&mut restarted, &change, CleanupKind::Delete);
    assert_eq!(retry.next_step(), Some(CleanupStep::RuntimeBindings));
    assert_eq!(retry.failure.as_deref(), Some("provider could not stop"));
    assert_eq!(
        restarted
            .acknowledge_cleanup_step(&key, CleanupStep::SessionsStopped)
            .unwrap(),
        retry
    );
    finish_steps(&mut restarted, &key);
    let cancelled = restarted.finish_cleanup(&key).unwrap();
    let retained = restarted.changes.get(&change.id).unwrap();
    assert_eq!(retained.stage, Stage::Cancelled);
    assert_eq!(retained.description, change.description);
    assert_eq!(retained.spec_keys, change.spec_keys);
    assert_eq!(retained.principle_keys, change.principle_keys);
    assert_eq!(retained.workspace.state, WorkspaceState::Removed);
    assert_eq!(restarted.finish_cleanup(&key).unwrap(), cancelled);
}

#[test]
fn request_admission_rejects_wrong_project_kind_and_done() {
    let (mut store, change) = draft();
    assert!(
        store
            .begin_cleanup(
                &ProjectId::from("other".to_string()),
                &change.id,
                change.revision,
                CleanupKind::Delete
            )
            .is_err()
    );
    let alternate = store
        .begin_cleanup(
            &change.project_id,
            &change.id,
            change.revision + 1,
            CleanupKind::Delete,
        )
        .unwrap();
    assert_eq!(alternate.kind, CleanupKind::Delete);
    assert!(
        store
            .begin_cleanup(
                &change.project_id,
                &change.id,
                change.revision,
                CleanupKind::Remove
            )
            .is_err()
    );
    let p = begin(&mut store, &change, CleanupKind::Delete);
    assert_eq!(begin(&mut store, &change, CleanupKind::Delete), p);
    assert!(
        store
            .begin_cleanup(
                &change.project_id,
                &change.id,
                change.revision,
                CleanupKind::Remove
            )
            .is_err()
    );
    let (mut other, change) = draft();
    other.changes.get_mut(&change.id).unwrap().stage = Stage::Done;
    assert!(
        other
            .begin_cleanup(
                &change.project_id,
                &change.id,
                change.revision,
                CleanupKind::Delete
            )
            .is_err()
    );
    assert!(other.cleanup_progress.is_empty());
}

#[test]
fn cleanup_conflicts_keep_exact_request_identity_and_unknown_keys_are_distinct() {
    let (mut store, change) = draft();
    let progress = begin(&mut store, &change, CleanupKind::Delete);

    let conflict = store
        .begin_cleanup(
            &change.project_id,
            &change.id,
            change.revision,
            CleanupKind::Remove,
        )
        .unwrap_err();
    let AuthorityError::CleanupConflict {
        request,
        attempt,
        diagnostic,
    } = conflict
    else {
        panic!("expected typed cleanup conflict");
    };
    assert_eq!(request.project_id, change.project_id);
    assert_eq!(request.change_id, change.id);
    assert_eq!(request.expected_revision, change.revision);
    assert_eq!(request.request_key, progress.key());
    assert_eq!(request.kind, CleanupKind::Delete);
    assert_eq!(
        attempt,
        CleanupConflictAttempt::CleanupOwner(CleanupOwnerOperation::Begin)
    );
    assert!(!diagnostic.is_empty());
    assert_eq!(store.cleanup_request(&progress.key()), Some(progress));

    assert!(matches!(
        store.finish_cleanup("missing-request"),
        Err(AuthorityError::CleanupRequestNotFound(key)) if key == "missing-request"
    ));
}

#[test]
fn cleanup_fences_domain_writes_and_runtime_but_allows_same_delete_retry() {
    let (mut store, change) = draft();
    begin(&mut store, &change, CleanupKind::Delete);
    assert!(
        store
            .set_draft_observation(&change.project_id, &change.id, "main".into(), "new".into())
            .is_err()
    );
    assert!(store.delete_change(&change.project_id, &change.id).is_err());
    let other = store
        .create_change_with_description(
            &change.project_id,
            CommandId::from("create-other".to_string()),
            "Other Change".into(),
            "Remains mutable".into(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Some("main".into()),
        )
        .unwrap();
    store
        .set_draft_observation(
            &other.project_id,
            &other.id,
            "main".into(),
            "observed".into(),
        )
        .unwrap();
    let runtime = ChangeRuntime::build(
        change.clone(),
        &store,
        &SessionStore::default(),
        &ActionStore::default(),
        &EvidenceStore::default(),
        &CandidateStore::default(),
        &CandidateGateStore::default(),
    );
    assert_eq!(runtime.capabilities.delete, CapabilityDecision::Allowed);
    assert_eq!(
        runtime.capabilities.approve_and_run,
        CapabilityDecision::Blocked {
            reason: ChangeRuntimeBlocker::CleanupPending
        }
    );
    assert_eq!(store.changes.get(&change.id), Some(&change));
}

#[test]
fn remove_result_survives_row_removal_and_restart() {
    let (mut store, change) = draft();
    let deletion = begin(&mut store, &change, CleanupKind::Delete);
    finish_steps(&mut store, &deletion.key());
    store.finish_cleanup(&deletion.key()).unwrap();
    let cancelled = store.changes.get(&change.id).unwrap().clone();
    let removal = begin(&mut store, &cancelled, CleanupKind::Remove);
    finish_steps(&mut store, &removal.key());
    let result = store.finish_cleanup(&removal.key()).unwrap();
    assert_eq!(result.change_id, cancelled.id);
    assert_eq!(result.kind, CleanupKind::Remove);
    assert!(!store.changes.contains_key(&change.id));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("authority.json");
    store.persist(&path).unwrap();
    let mut restarted = AuthorityStore::load(&path).unwrap();
    assert_eq!(
        begin(&mut restarted, &cancelled, CleanupKind::Remove).result,
        Some(result.clone())
    );
    assert_eq!(restarted.finish_cleanup(&removal.key()).unwrap(), result);
    let old_result = begin(&mut restarted, &change, CleanupKind::Delete)
        .result
        .unwrap();
    assert_eq!(old_result.change_id, cancelled.id);
    assert_eq!(old_result.kind, CleanupKind::Delete);
    let serialized = serde_json::to_string(&restarted.cleanup_progress).unwrap();
    assert!(!serialized.contains(&change.description));
    assert!(!serialized.contains(&change.title));
}

#[test]
fn failed_finalization_keeps_fence_and_completed_external_steps() {
    let (mut store, change) = draft();
    let p = begin(&mut store, &change, CleanupKind::Delete);
    finish_steps(&mut store, &p.key());
    store.changes.get_mut(&change.id).unwrap().stage = Stage::Done;
    let before = serde_json::to_value(&store).unwrap();
    assert!(store.finish_cleanup(&p.key()).is_err());
    assert_eq!(serde_json::to_value(&store).unwrap(), before);
    assert!(store.pending_cleanup(&change.id).is_some());
}

#[test]
fn invalid_cleanup_history_is_not_loaded_as_a_valid_request() {
    let (mut store, change) = draft();
    let p = begin(&mut store, &change, CleanupKind::Delete);
    store
        .cleanup_progress
        .get_mut(&p.key())
        .unwrap()
        .completed
        .push(CleanupStep::Sessions);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("authority.json");
    store.persist(&path).unwrap();
    assert!(AuthorityStore::load(&path).is_err());
}

#[test]
fn retired_identity_cannot_be_allocated_to_another_plan_while_receipts_exist() {
    let (mut store, change) = draft();
    let deletion = begin(&mut store, &change, CleanupKind::Delete);
    finish_steps(&mut store, &deletion.key());
    store.finish_cleanup(&deletion.key()).unwrap();
    let cancelled = store.changes.get(&change.id).unwrap().clone();
    let removal = begin(&mut store, &cancelled, CleanupKind::Remove);
    finish_steps(&mut store, &removal.key());
    store.finish_cleanup(&removal.key()).unwrap();
    assert!(store.ensure_cleanup_identity_unused(&change.id).is_err());
    assert!(
        store
            .ensure_cleanup_identity_unused(&ChangeId::from("change:fresh".to_string()))
            .is_ok()
    );
}

#[test]
fn pending_cleanup_rejects_new_accept_progress_and_context_references() {
    let (mut store, change) = draft();
    begin(&mut store, &change, CleanupKind::Delete);
    let progress = crate::acceptance::AcceptProgress::new(
        change.project_id.clone(),
        change.id.clone(),
        change.revision,
        "accept".into(),
    );
    assert!(store.set_accept_progress(progress).is_err());
    assert!(
        store
            .validate_context_changes(&change.project_id, None, vec![change.id.clone()])
            .is_err()
    );
}

#[test]
fn restart_stop_preserves_original_cleanup_identity_and_allows_current_revision_retry() {
    let (mut store, draft) = draft();
    let running = store
        .begin_running_with_basis(
            &draft.project_id,
            &draft.id,
            CommandId::from("run".to_string()),
            draft.revision,
            AttemptId::from("attempt:cleanup".to_string()),
            draft.workspace.id.clone().unwrap(),
            "main".into(),
            "abc123".into(),
            "catalog".into(),
            Vec::new(),
        )
        .unwrap();
    let p = begin(&mut store, &running, CleanupKind::Delete);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("authority.json");
    store.persist(&path).unwrap();
    let mut restarted = AuthorityStore::load(&path).unwrap();
    let stopped = restarted.changes.get(&running.id).unwrap().clone();
    assert_eq!(stopped.execution_state, ExecutionState::Idle);
    assert_eq!(stopped.revision, running.revision);
    assert_eq!(
        begin(&mut restarted, &stopped, CleanupKind::Delete).key(),
        p.key()
    );
    assert!(
        restarted
            .resume_change(
                &stopped.project_id,
                &stopped.id,
                CommandId::from("resume".to_string()),
                stopped.revision
            )
            .is_err()
    );
    finish_steps(&mut restarted, &p.key());
    let cancelled = restarted.finish_cleanup(&p.key()).unwrap();
    assert_eq!(cancelled.kind, CleanupKind::Delete);
    assert_eq!(cancelled.revision, stopped.revision);
    assert_eq!(
        restarted
            .changes
            .get(&running.id)
            .unwrap()
            .frozen_definition,
        running.frozen_definition
    );
}

#[test]
fn failure_callback_cannot_overwrite_a_later_cleanup_step() {
    let (mut store, change) = draft();
    let progress = begin(&mut store, &change, CleanupKind::Delete);
    let key = progress.key();
    store
        .fail_cleanup(&key, CleanupStep::SessionsStopped, "stop failed".into())
        .unwrap();
    let before = serde_json::to_value(&store).unwrap();
    store
        .fail_cleanup(&key, CleanupStep::SessionsStopped, "stop failed".into())
        .unwrap();
    assert_eq!(serde_json::to_value(&store).unwrap(), before);
    store
        .acknowledge_cleanup_step(&key, CleanupStep::SessionsStopped)
        .unwrap();
    let next = serde_json::to_value(&store).unwrap();
    assert!(
        store
            .fail_cleanup(&key, CleanupStep::SessionsStopped, "late failure".into())
            .is_err()
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), next);
    assert!(store.cleanup_request(&key).unwrap().failure.is_none());
    finish_steps(&mut store, &key);
    store.finish_cleanup(&key).unwrap();
    assert!(
        store
            .fail_cleanup(&key, CleanupStep::Sessions, "late final failure".into())
            .is_err()
    );
}
