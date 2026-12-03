#![cfg(test)]
use super::*;

#[test]
fn running_basis_becomes_authoritative_without_advancing_material() {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change_with_description(
            &project(),
            CommandId::from("atomic-create".to_string()),
            "Atomic start".to_string(),
            "Run only after the basis is complete".to_string(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Some("main".to_string()),
        )
        .expect("create");
    let workspace_id = draft.workspace.id.clone().expect("workspace identity");

    let running = authority
        .begin_running_with_basis(
            &project(),
            &draft.id,
            CommandId::from("atomic-start".to_string()),
            draft.revision,
            AttemptId::from("attempt:atomic".to_string()),
            workspace_id,
            "main".to_string(),
            "abc123".to_string(),
            "sha256:catalog".to_string(),
            vec!["principle:base".to_string()],
        )
        .expect("start");

    assert_eq!(running.stage, Stage::Running);
    assert_eq!(running.execution_state, ExecutionState::Active);
    assert_eq!(running.revision, draft.revision);
    assert_eq!(running.workspace.state, WorkspaceState::Active);
    assert_eq!(
        running
            .frozen_definition
            .as_ref()
            .map(|description| description.revision),
        Some(running.revision)
    );
    assert_eq!(
        authority
            .attempt(running.attempt_id.as_ref().expect("attempt"))
            .map(|attempt| attempt.state),
        Some(AttemptState::Bound)
    );
}

#[test]
fn legacy_draft_preparation_can_be_discarded_before_retry() {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change_with_description(
            &project(),
            CommandId::from("legacy-create".to_string()),
            "Legacy preparation".to_string(),
            "Retry without retaining a frozen Draft".to_string(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Some("main".to_string()),
        )
        .expect("create");
    let prepared = authority
        .freeze_change(
            &project(),
            &draft.id,
            CommandId::from("legacy-freeze".to_string()),
            draft.revision,
            "main".to_string(),
            "abc123".to_string(),
            "sha256:catalog".to_string(),
            Vec::new(),
        )
        .expect("freeze");
    let workspace_id = prepared.workspace.id.clone().expect("workspace");
    authority
        .reserve_attempt(
            &project(),
            &prepared.id,
            CommandId::from("legacy-attempt".to_string()),
            prepared.revision,
            AttemptId::from("attempt:legacy".to_string()),
            "main".to_string(),
            workspace_id,
        )
        .expect("reserve");
    let prepared = authority
        .changes_for_project(&project())
        .into_iter()
        .find(|change| change.id == draft.id)
        .expect("prepared draft");
    let attempt_id = prepared.attempt_id.clone().expect("attempt");

    let draft = authority
        .discard_draft_preparation(&project(), &prepared.id)
        .expect("discard");

    assert_eq!(draft.stage, Stage::Draft);
    assert!(draft.frozen_definition.is_none());
    assert!(draft.attempt_id.is_none());
    assert_eq!(draft.workspace.state, WorkspaceState::Planned);
    assert_eq!(
        authority.attempt(&attempt_id).map(|attempt| attempt.state),
        Some(AttemptState::Retired)
    );
}

#[test]
fn draft_ref_can_be_retargeted_without_a_persistent_workspace() {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change(
            &project(),
            CommandId::from("base-create".to_string()),
            "Stable base".to_string(),
        )
        .expect("create");
    let defined = authority
        .record_definition(
            &project(),
            &draft.id,
            CommandId::from("base-record".to_string()),
            draft.revision,
            "HEAD".to_string(),
            "head-1".to_string(),
            "material:v1".to_string(),
            definition_documents(),
            Vec::new(),
            Vec::new(),
        )
        .expect("record definition");
    let retargeted = authority
        .update_change_draft(
            &project(),
            &draft.id,
            CommandId::from("base-retarget".to_string()),
            defined.revision,
            defined.title,
            defined.description,
            defined.spec_keys,
            defined.requirement_keys,
            defined.principle_keys,
            Some("other".to_string()),
        )
        .expect("Draft changeRef may move before execution");
    assert_eq!(retargeted.destination_ref.as_deref(), Some("other"));
    assert_eq!(retargeted.workspace.state, WorkspaceState::Planned);
    assert!(retargeted.definition_documents.is_some());
    assert!(retargeted.definition_fingerprint.is_none());
}

#[test]
fn freezing_draft_records_the_observed_destination_and_keeps_material_revision() {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change_with_description(
            &project(),
            CommandId::from("create".to_string()),
            "Freeze".to_string(),
            "Implement the frozen Change".to_string(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Some("main".to_string()),
        )
        .expect("create");
    let frozen = authority
        .freeze_change(
            &project(),
            &draft.id,
            CommandId::from("freeze".to_string()),
            draft.revision,
            "main".to_string(),
            "abc123".to_string(),
            "sha256:catalog".to_string(),
            vec!["principle:base".to_string()],
        )
        .expect("freeze");
    assert_eq!(frozen.stage, Stage::Draft);
    assert_eq!(frozen.revision, draft.revision);
    assert_eq!(frozen.workspace.state, WorkspaceState::Active);
    assert_eq!(frozen.workspace.base_ref.as_deref(), Some("main"));
    assert_eq!(frozen.workspace.base_head.as_deref(), Some("abc123"));
    assert_eq!(
        frozen
            .frozen_definition
            .as_ref()
            .map(|description| description.destination_head.as_str()),
        Some("abc123")
    );
    assert!(matches!(
        authority.freeze_change(
            &project(),
            &draft.id,
            CommandId::from("stale".to_string()),
            draft.revision,
            "main".to_string(),
            "changed".to_string(),
            "sha256:catalog".to_string(),
            vec!["principle:base".to_string()],
        ),
        Err(AuthorityError::FrozenChange(_))
    ));
}

#[test]
fn forming_ready_binds_candidate_basis_and_rework_clears_it() {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change_with_description(
            &project(),
            CommandId::from("ready-create".to_string()),
            "Ready binding".to_string(),
            "Form Ready against the confirmed execution basis".to_string(),
            vec![],
            vec![],
            vec![],
            Some("main".to_string()),
        )
        .expect("create");
    let running = authority
        .begin_running_with_basis(
            &project(),
            &draft.id,
            CommandId::from("ready-run".to_string()),
            draft.revision,
            AttemptId::from("ready-attempt".to_string()),
            draft.workspace.id.clone().expect("workspace"),
            "main".to_string(),
            "ready-head".to_string(),
            "ready-definition".to_string(),
            vec![],
        )
        .expect("running");
    let attempt = authority
        .attempt(running.attempt_id.as_ref().expect("attempt"))
        .expect("bound attempt")
        .clone();
    let wrong_attempt = AttemptId::from("wrong-attempt".to_string());
    assert!(matches!(
        authority.form_ready_with_review_fixture(
            &project(),
            &draft.id,
            CommandId::from("ready-wrong-attempt".to_string()),
            running.revision,
            wrong_attempt,
            "candidate:wrong".to_string(),
        ),
        Err(AuthorityError::AttemptConflict(_))
    ));
    let ready = authority
        .form_ready_with_review_fixture(
            &project(),
            &draft.id,
            CommandId::from("ready-form".to_string()),
            running.revision,
            attempt.id,
            "candidate:exact".to_string(),
        )
        .expect("ready");
    assert_eq!(ready.stage, Stage::Ready);
    assert_eq!(ready.candidate_basis.as_deref(), Some("candidate:exact"));

    let reworked = authority
        .transition(
            &project(),
            &draft.id,
            CommandId::from("ready-rework".to_string()),
            ready.revision,
            Stage::Running,
            TransitionOwner::W1,
        )
        .expect("rework");
    assert_eq!(reworked.stage, Stage::Running);
    assert_eq!(reworked.execution_state, ExecutionState::Idle);
    assert!(reworked.candidate_basis.is_none());
    let handoff = authority
        .latest_rework_review(&draft.id)
        .expect("the committed rework leaves its review for the next worker");
    assert_eq!(handoff.candidate_basis, "candidate:exact");
    assert_eq!(authority.rework_reviews(&draft.id).len(), 1);
    let replay = authority
        .transition(
            &project(),
            &draft.id,
            CommandId::from("ready-rework".to_string()),
            ready.revision,
            Stage::Running,
            TransitionOwner::W1,
        )
        .expect("original rework receipt is replayed");
    assert_eq!(replay, reworked);
    assert_eq!(authority.rework_reviews(&draft.id).len(), 1);
}

#[test]
fn transition_requires_the_actual_stage_and_owner() {
    let mut authority = AuthorityStore::default();
    let change = authority
        .create_change(
            &project(),
            CommandId::from("create".to_string()),
            "One".to_string(),
        )
        .expect("create");
    assert!(matches!(
        authority.transition(
            &project(),
            &change.id,
            CommandId::from("cancel-draft".to_string()),
            change.revision,
            Stage::Cancelled,
            TransitionOwner::W1,
        ),
        Err(AuthorityError::InvalidTransition {
            from: Stage::Draft,
            to: Stage::Cancelled,
        })
    ));
    let running = authority
        .transition(
            &project(),
            &change.id,
            CommandId::from("run".to_string()),
            0,
            Stage::Running,
            TransitionOwner::C1,
        )
        .expect("transition");
    assert_eq!(running.revision, change.revision);
    assert!(matches!(
        authority.transition(
            &project(),
            &change.id,
            CommandId::from("competing-run".to_string()),
            0,
            Stage::Running,
            TransitionOwner::C1,
        ),
        Err(AuthorityError::InvalidTransition {
            from: Stage::Running,
            to: Stage::Running,
        })
    ));
    assert!(matches!(
        authority.transition(
            &project(),
            &change.id,
            CommandId::from("wrong-owner".to_string()),
            0,
            Stage::Ready,
            TransitionOwner::C1,
        ),
        Err(AuthorityError::WrongTransitionOwner { .. })
    ));
    let ready = authority
        .transition(
            &project(),
            &change.id,
            CommandId::from("ready".to_string()),
            0,
            Stage::Ready,
            TransitionOwner::R1,
        )
        .expect("ready");
    assert_eq!(ready.revision, change.revision);
}

#[test]
fn running_execution_can_stop_resume_and_delete_execution() {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change(
            &project(),
            CommandId::from("execution-create".to_string()),
            "Execution".to_string(),
        )
        .expect("create");
    let running = authority
        .transition(
            &project(),
            &draft.id,
            CommandId::from("execution-start".to_string()),
            draft.revision,
            Stage::Running,
            TransitionOwner::C1,
        )
        .expect("running");
    assert_eq!(running.execution_state, ExecutionState::Active);
    let stopped = authority
        .stop_change(
            &project(),
            &draft.id,
            CommandId::from("execution-stop".to_string()),
            running.revision,
        )
        .expect("stop");
    assert_eq!(stopped.execution_state, ExecutionState::Idle);
    let resumed = authority
        .resume_change(
            &project(),
            &draft.id,
            CommandId::from("execution-resume".to_string()),
            stopped.revision,
        )
        .expect("resume");
    assert_eq!(resumed.execution_state, ExecutionState::Active);
    let stopped_again = authority
        .stop_change(
            &project(),
            &draft.id,
            CommandId::from("execution-stop-again".to_string()),
            resumed.revision,
        )
        .expect("stop again");
    let attempt_id = AttemptId::from("execution-attempt".to_string());
    authority
        .reserve_attempt(
            &project(),
            &draft.id,
            CommandId::from("execution-attempt-reserve".to_string()),
            stopped_again.revision,
            attempt_id.clone(),
            "main".to_string(),
            draft.workspace.id.clone().expect("workspace"),
        )
        .expect("reserve attempt");
    let cancelled = authority
        .delete_change(&project(), &draft.id)
        .expect("cancel");
    assert_eq!(cancelled.stage, Stage::Cancelled);
    assert_eq!(cancelled.execution_state, ExecutionState::Idle);
    assert_eq!(cancelled.workspace.state, WorkspaceState::Removed);
    assert!(cancelled.attempt_id.is_none());
    assert!(authority.attempt(&attempt_id).is_none());
}

#[test]
fn stop_all_only_moves_active_running_changes_and_replays_as_a_batch() {
    let mut authority = AuthorityStore::default();
    let first = authority
        .create_change(
            &project(),
            CommandId::from("stop-all-create-1".to_string()),
            "One".to_string(),
        )
        .expect("create one");
    authority
        .transition(
            &project(),
            &first.id,
            CommandId::from("stop-all-run-1".to_string()),
            first.revision,
            Stage::Running,
            TransitionOwner::C1,
        )
        .expect("run one");
    let second = authority
        .create_change(
            &project(),
            CommandId::from("stop-all-create-2".to_string()),
            "Two".to_string(),
        )
        .expect("create two");
    let lease = authority
        .acquire_writer_lease(&project(), "stop-all-writer")
        .expect("writer lease");
    let receipt = authority
        .prepare_effect(
            CommandId::from("stop-all-effect".to_string()),
            &lease,
            "delayed write".to_string(),
        )
        .expect("prepare delayed effect");
    let stopped = authority
        .stop_all(&project(), CommandId::from("stop-all".to_string()))
        .expect("stop all");
    assert_eq!(stopped.len(), 1);
    assert_eq!(stopped[0].id, first.id);
    assert_eq!(stopped[0].execution_state, ExecutionState::Idle);
    assert_eq!(
        authority
            .changes_for_project(&project())
            .into_iter()
            .find(|change| change.id == second.id)
            .expect("second")
            .stage,
        Stage::Draft
    );
    assert!(matches!(
        authority.settle_effect(
            &receipt.id,
            &lease,
            ReceiptState::Settled,
            Some("late".to_string())
        ),
        Err(AuthorityError::LeaseNotFound(_))
    ));
    let replacement_lease = authority
        .acquire_writer_lease(&project(), "after-stop")
        .expect("replacement lease");
    let retry = authority
        .stop_all(&project(), CommandId::from("stop-all".to_string()))
        .expect("retry");
    assert_eq!(retry, stopped);
    authority
        .release_writer_lease(&replacement_lease)
        .expect("idempotent retry must not fence a newer lease");
}

#[test]
fn duplicate_transition_returns_the_original_committed_result() {
    let mut authority = AuthorityStore::default();
    let change = authority
        .create_change(
            &project(),
            CommandId::from("create".to_string()),
            "One".to_string(),
        )
        .expect("create");
    let first = authority
        .transition(
            &project(),
            &change.id,
            CommandId::from("run".to_string()),
            0,
            Stage::Running,
            TransitionOwner::C1,
        )
        .expect("run");
    authority
        .transition(
            &project(),
            &change.id,
            CommandId::from("ready".to_string()),
            0,
            Stage::Ready,
            TransitionOwner::R1,
        )
        .expect("ready");
    let retry = authority
        .transition(
            &project(),
            &change.id,
            CommandId::from("run".to_string()),
            0,
            Stage::Running,
            TransitionOwner::C1,
        )
        .expect("idempotent retry");
    assert_eq!(retry, first);
}
