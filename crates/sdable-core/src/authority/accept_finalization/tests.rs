#![cfg(test)]
use super::*;
use crate::{
    acceptance::AcceptStepState,
    action::ActionStore,
    candidate::CandidateStore,
    candidate_gate::CandidateGateStore,
    change_runtime::{CapabilityDecision, ChangeRuntime, ChangeRuntimeState, ReadyRuntimeActivity},
    evidence::EvidenceStore,
    session::SessionStore,
};

fn ready() -> (AuthorityStore, ProjectId, ChangeId, WriterLease) {
    let project = ProjectId::from("p".to_string());
    let mut store = AuthorityStore::default();
    let change = store
        .create_change_with_description(
            &project,
            CommandId::from("create".to_string()),
            "Accept".into(),
            "Verify final commit recovery".into(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Some("main".into()),
        )
        .unwrap();
    let attempt = AttemptId::from("attempt:finalization".to_string());
    let running = store
        .begin_running_with_basis(
            &project,
            &change.id,
            CommandId::from("run".to_string()),
            change.revision,
            attempt.clone(),
            change.workspace.id.clone().unwrap(),
            "main".into(),
            "abc".into(),
            "catalog".into(),
            Vec::new(),
        )
        .unwrap();
    let (change, presented_basis) = store
        .form_ready_with_review_fixture_and_basis(
            &project,
            &change.id,
            CommandId::from("ready".to_string()),
            running.revision,
            attempt,
            "candidate".into(),
        )
        .unwrap();
    let mut progress = AcceptProgress::new(
        project.clone(),
        change.id.clone(),
        change.revision,
        "human:accept".into(),
    );
    progress.presented_basis = Some(presented_basis);
    for step in &mut progress.steps {
        step.state = AcceptStepState::Completed;
    }
    store.set_accept_progress(progress).unwrap();
    let lease = store.acquire_writer_lease(&project, "host").unwrap();
    (store, project, change.id, lease)
}

#[test]
fn registered_finalization_completes_before_admitted_deletion_and_preserves_timestamp() {
    let (mut store, project, id, lease) = ready();
    let revision = store.changes[&id].revision;
    let progress = store
        .prepare_accept_finalization(&project, &id, &lease)
        .unwrap();
    assert!(progress.finalization_started_at_ms.is_some());
    assert!(
        store
            .transition(
                &project,
                &id,
                CommandId::from("rework".to_string()),
                revision,
                Stage::Running,
                TransitionOwner::W1
            )
            .is_err()
    );
    let review_revision = store.changes[&id].review_revision;
    let cleanup = store
        .begin_cleanup(&project, &id, revision, cleanup::CleanupKind::Delete)
        .unwrap();
    assert!(cleanup.completed.is_empty());
    assert!(
        store
            .save_review_draft(
                &project,
                &id,
                "candidate",
                review_revision,
                Default::default(),
                CommandId::from("review".to_string())
            )
            .is_err()
    );
    assert_eq!(
        store
            .prepare_accept_finalization(&project, &id, &lease)
            .unwrap(),
        progress
    );
    let done = store
        .complete_accept_finalization(&project, &id, &lease)
        .unwrap();
    assert!(done.done);
    assert!(store.pending_cleanup(&id).is_none());
    assert!(matches!(
        store.begin_cleanup(&project, &id, revision, cleanup::CleanupKind::Delete),
        Err(AuthorityError::InvalidTransition {
            from: Stage::Done,
            ..
        })
    ));
    assert_eq!(
        done.finalization_started_at_ms,
        progress.finalization_started_at_ms
    );
    assert_eq!(
        store
            .complete_accept_finalization(&project, &id, &lease)
            .unwrap(),
        done
    );
    assert!(!store.lease_is_current(&lease));
}

#[test]
fn failed_final_commit_is_recoverable_and_does_not_offer_rework() {
    let (mut store, project, id, lease) = ready();
    let mut progress = store
        .prepare_accept_finalization(&project, &id, &lease)
        .unwrap();
    progress.failed = true;
    progress.failure = Some("storage failed".into());
    store.set_accept_progress(progress).unwrap();
    store.release_writer_lease(&lease).unwrap();
    let runtime = ChangeRuntime::build(
        store.changes[&id].clone(),
        &store,
        &SessionStore::default(),
        &ActionStore::default(),
        &EvidenceStore::default(),
        &CandidateStore::default(),
        &CandidateGateStore::default(),
    );
    assert!(matches!(
        runtime.state,
        ChangeRuntimeState::Ready {
            acceptance: ReadyRuntimeActivity::Recoverable { .. }
        }
    ));
    assert!(matches!(
        runtime.capabilities.rework,
        CapabilityDecision::Blocked { .. }
    ));
    assert_eq!(
        runtime.capabilities.recover_accept,
        CapabilityDecision::Allowed
    );
    assert!(
        store
            .complete_accept_finalization(&project, &id, &lease)
            .is_err()
    );
}

#[test]
fn incomplete_effects_cannot_prepare_or_finish_and_failed_reducer_restores_intent() {
    let (mut store, project, id, lease) = ready();
    assert!(
        store
            .complete_accept_finalization(&project, &id, &lease)
            .is_err()
    );
    let mut progress = store.accept_progress(&id).unwrap();
    progress.steps[2].state = AcceptStepState::Failed;
    store.set_accept_progress(progress).unwrap();
    assert!(
        store
            .prepare_accept_finalization(&project, &id, &lease)
            .is_err()
    );
    store.accept_progress.get_mut(&id).unwrap().steps[2].state = AcceptStepState::Completed;
    store
        .prepare_accept_finalization(&project, &id, &lease)
        .unwrap();
    store.changes.get_mut(&id).unwrap().revision += 1;
    let before = serde_json::to_value(&store).unwrap();
    assert!(
        store
            .complete_accept_finalization(&project, &id, &lease)
            .is_err()
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), before);
}

#[test]
fn historical_unknown_basis_recovers_only_the_original_accept_plan() {
    let (mut store, project, id, lease) = ready();
    let original = store.accept_progress(&id).unwrap();
    store.accept_progress.get_mut(&id).unwrap().presented_basis = None;
    let mut historical = store.accept_progress(&id).unwrap();
    historical.steps[0].result = Some("recovered existing effect".into());
    store.set_accept_progress(historical.clone()).unwrap();
    let mut invented = historical.clone();
    invented.presented_basis = original.presented_basis;
    assert!(store.set_accept_progress(invented).is_err());
    let new_command = AcceptProgress::new(
        project.clone(),
        id.clone(),
        historical.revision,
        "new-accept".into(),
    );
    assert!(store.set_accept_progress(new_command).is_err());
    let prepared = store
        .prepare_accept_finalization(&project, &id, &lease)
        .unwrap();
    assert!(prepared.presented_basis.is_none());
    let completed = store
        .complete_accept_finalization(&project, &id, &lease)
        .unwrap();
    assert!(completed.done);
    assert!(completed.presented_basis.is_none());
}

#[test]
fn saved_review_survives_accept_finalization_failure_and_recovery() {
    let (mut store, project, id, lease) = ready();
    let mut progress = store.accept_progress.remove(&id).unwrap();
    let review_revision = store.changes[&id].review_revision;
    let saved = store
        .save_review_draft(
            &project,
            &id,
            "candidate",
            review_revision,
            super::super::review::ReviewComments {
                observations: Vec::new(),
                overall: "follow-up observation".into(),
                ..Default::default()
            },
            CommandId::from("save-review".to_string()),
        )
        .unwrap();
    progress.revision = store.changes[&id].revision;
    store.set_accept_progress(progress).unwrap();
    assert_eq!(
        store.review_draft(&project, &id).unwrap(),
        Some(saved.clone())
    );
    let mut prepared = store
        .prepare_accept_finalization(&project, &id, &lease)
        .unwrap();
    prepared.failed = true;
    prepared.failure = Some("final commit interrupted".into());
    store.set_accept_progress(prepared).unwrap();
    store.release_writer_lease(&lease).unwrap();
    let mut restored: AuthorityStore =
        serde_json::from_str(&serde_json::to_string(&store).unwrap()).unwrap();
    let lease = restored.acquire_writer_lease(&project, "recovery").unwrap();
    restored
        .prepare_accept_finalization(&project, &id, &lease)
        .unwrap();
    let done = restored
        .complete_accept_finalization(&project, &id, &lease)
        .unwrap();
    assert!(done.done);
    assert_eq!(restored.review_draft(&project, &id).unwrap(), Some(saved));
    assert!(restored.latest_rework_review(&id).is_none());
}

#[test]
fn deletion_precedes_finalization_and_legacy_conflicts_remain_intact() {
    let (mut store, project, id, lease) = ready();
    let revision = store.changes[&id].revision;
    let original = store.accept_progress(&id).unwrap();
    let mut historical = store.clone();
    historical.accept_progress.remove(&id);
    let old_cleanup = historical
        .begin_cleanup(&project, &id, revision, cleanup::CleanupKind::Delete)
        .unwrap();
    historical
        .accept_progress
        .insert(id.clone(), original.clone());
    let before = serde_json::to_value(&historical).unwrap();
    assert!(matches!(
        historical.begin_cleanup(&project, &id, revision, cleanup::CleanupKind::Delete),
        Err(AuthorityError::CleanupConflict { .. })
    ));
    assert_eq!(
        historical.cleanup_request(&old_cleanup.key()),
        Some(old_cleanup)
    );
    assert_eq!(serde_json::to_value(&historical).unwrap(), before);
    let cleanup = store
        .begin_cleanup(&project, &id, revision, cleanup::CleanupKind::Delete)
        .unwrap();
    let conflict = store
        .prepare_accept_finalization(&project, &id, &lease)
        .unwrap_err();
    assert!(matches!(
        conflict,
        AuthorityError::CleanupConflict {
            attempt: cleanup::CleanupConflictAttempt::OrdinaryMutation(
                cleanup::OrdinaryMutationOperation::StartAcceptFinalization
            ),
            ..
        }
    ));
    assert_eq!(store.accept_progress(&id), Some(original));
    let mut mismatched = store.clone();
    mismatched.changes.get_mut(&id).unwrap().revision += 1;
    assert!(matches!(
        mismatched.prepare_accept_finalization(&project, &id, &lease),
        Err(AuthorityError::StaleRevision { .. })
    ));
    assert!(
        mismatched
            .accept_progress(&id)
            .is_some_and(|progress| progress.finalization_started_at_ms.is_none())
    );
    while let Some(step) = store.cleanup_request(&cleanup.key()).unwrap().next_step() {
        store
            .acknowledge_cleanup_step(&cleanup.key(), step)
            .unwrap();
    }
    store.finish_cleanup(&cleanup.key()).unwrap();
    assert_eq!(store.changes[&id].stage, Stage::Cancelled);
}

#[test]
fn deletion_allows_issued_receipt_to_settle_and_blocks_the_next_effect() {
    use crate::acceptance::AcceptStep;
    let (mut store, project, id, lease) = ready();
    let revision = store.changes[&id].revision;
    let step = AcceptStep::FastForwardDestination;
    let receipt = store
        .prepare_change_effect(
            CommandId::from("issued".to_string()),
            &lease,
            &id,
            "fast-forward".into(),
        )
        .unwrap();
    let mut progress = store.accept_progress(&id).unwrap();
    let item = progress.step_mut(step).unwrap();
    item.receipt_id = Some(receipt.id.clone());
    item.state = AcceptStepState::Active;
    store.set_accept_progress(progress).unwrap();
    store
        .begin_cleanup(&project, &id, revision, cleanup::CleanupKind::Delete)
        .unwrap();
    store
        .settle_accept_step(
            &id,
            &lease,
            step,
            ReceiptState::Settled,
            Some("original-commit".into()),
            None,
            None,
        )
        .unwrap();
    assert_eq!(
        store.effect_receipt(&receipt.id).unwrap().result.as_deref(),
        Some("original-commit")
    );
    assert!(
        store
            .prepare_change_effect(
                CommandId::from("next".to_string()),
                &lease,
                &id,
                "another effect".into()
            )
            .is_err()
    );
    assert!(
        store
            .prepare_accept_finalization(&project, &id, &lease)
            .is_err()
    );
}
