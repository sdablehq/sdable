#![cfg(test)]
use super::super::acceptance_preflight::tests::QualificationFixture;
use super::execution::recovery_hands_off;
use super::*;
use crate::commands::definition_materials::test_git;
use sdable_core::{
    authority::{ReceiptState, WriterLease},
    runtime::RuntimeStore,
};

mod process;
mod startup;

#[test]
fn recovered_rework_hands_off_even_after_the_coordinator_admits_a_worker() {
    use sdable_core::{
        authority::{CommandId, Stage, review::ReviewComments},
        session::{SessionAnchorKind, SessionMessageSource, SessionStore, TurnId},
    };

    let fixture = QualificationFixture::new();
    let project = fixture.project.clone();
    let change_id = fixture.change.clone();
    let ready = fixture
        .controller
        .authority
        .read_owned(&project, |repository| {
            repository
                .change(&project, &change_id)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    assert_eq!(ready.stage, Stage::Ready);
    let candidate = ready
        .candidate_basis
        .clone()
        .expect("Ready Change has a Candidate");
    fixture
        .controller
        .authority
        .write_owned(&project, |repository| {
            repository.save_review_draft(
                &project,
                &change_id,
                &candidate,
                ready.review_revision,
                ReviewComments {
                    observations: Vec::new(),
                    overall: "恢复工作区后交回 Coordinator".into(),
                    ..Default::default()
                },
                CommandId::from("recovery-handoff:review".to_owned()),
            )
        })
        .unwrap();
    let running = fixture
        .controller
        .authority
        .write_owned(&project, |repository| {
            repository
                .commit_rework(
                    &project,
                    &change_id,
                    CommandId::from("recovery-handoff:rework".to_owned()),
                    ready.revision,
                )
                .map_err(ErrorInput::from)
        })
        .unwrap();
    assert_eq!(running.stage, Stage::Running);
    assert_eq!(
        fixture
            .controller
            .authority
            .read_owned(&project, |repository| {
                repository.pending_rework_worker_review(&project, &change_id)
            })
            .unwrap()
            .map(|pending| pending.comments.overall),
        Some("恢复工作区后交回 Coordinator".into())
    );

    let attempt = running
        .attempt_id
        .clone()
        .expect("Running Change has an Attempt");
    let at = running
        .stage_entered_at_ms
        .expect("Running entry has a time")
        + 1;
    let database = fixture._root.path().join("authority.sqlite3");
    let before = SessionStore::default();
    let mut sessions = before.clone();
    let worker = sessions
        .open_change_session(
            &project,
            change_id.clone(),
            vec![],
            Stage::Running,
            Some(attempt.clone()),
            "codex".into(),
            "recovery-handoff:open-session".into(),
        )
        .unwrap();
    sessions
        .persist_project_delta(&database, &project, &before)
        .unwrap();
    fixture
        .controller
        .authority
        .write_owned(&project, |repository| {
            repository
                .bind_work_round(&project, &change_id, &attempt, &worker.id, at)
                .map(|_| ())
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let before = sessions.clone();
    let turn = TurnId::from("turn:recovery-handoff:session-turn".to_owned());
    sessions
        .begin_turn(
            turn.clone(),
            &worker.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "assistant:recovery-handoff".into(),
            at,
        )
        .unwrap();
    sessions
        .admit_human_anchor(
            &worker.id,
            &turn,
            "user:turn:recovery-handoff:session-turn",
            SessionAnchorKind::HumanCommand,
            SessionMessageSource::Sdable,
            "Rework",
        )
        .unwrap();
    sessions
        .persist_project_delta(&database, &project, &before)
        .unwrap();

    let pending = fixture
        .controller
        .authority
        .read_owned(&project, |repository| {
            repository.pending_rework_worker_review(&project, &change_id)
        })
        .unwrap();
    assert!(
        pending.is_none(),
        "the derived query stops reporting the rework once a worker Turn is admitted"
    );
    assert!(
        recovery_hands_off(true, pending.is_some()),
        "the recovery must keep the rework committed by its own preflight"
    );
    assert!(
        !recovery_hands_off(false, pending.is_some()),
        "deciding from the released query alone is what resumed and created a second role Session"
    );
    let role_sessions = sessions
        .sessions_for_project(&project)
        .into_iter()
        .filter(|session| session.change_id() == Some(&change_id))
        .count();
    assert_eq!(
        role_sessions, 1,
        "recovery must not create another role Session"
    );
}

fn missing() -> (
    QualificationFixture,
    ChangeRecord,
    RecoveryApproval,
    WriterLease,
    Arc<crate::git::Git>,
) {
    let fixture = QualificationFixture::new();
    let ready = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            authority
                .change(&fixture.project, &fixture.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let running = fixture
        .controller
        .authority
        .write_owned(&fixture.project, |authority| {
            authority.commit_rework(
                &fixture.project,
                &fixture.change,
                "explicit-rework".to_owned().into(),
                ready.revision,
            )
        })
        .unwrap();
    let workspace = test_git()
        .verify_workspace(
            &fixture.source,
            running.workspace.id.as_ref().unwrap().as_str(),
        )
        .unwrap();
    std::fs::remove_dir_all(workspace.path).unwrap();
    let git = test_git()
        .prepare_workspace_recovery(
            &fixture.source,
            running.workspace.id.as_ref().unwrap().as_str(),
            running.workspace.base_head.as_deref().unwrap(),
        )
        .unwrap();
    let approval = RecoveryApproval {
        project_id: fixture.project.clone(),
        change_id: fixture.change.clone(),
        attempt_id: running.attempt_id.clone().unwrap(),
        workspace_id: running.workspace.id.clone().unwrap(),
        workspace_revision: running.workspace.revision,
        definition_basis: observation::definition_basis(&running).unwrap(),
        git,
        startup: startup_execution::StartupInput {
            selection: RuntimeStore::default()
                .effective_selection(&fixture.project, &fixture.change, None)
                .unwrap(),
            services: vec![],
            node_basis: None,
            node: None,
            node_status: None,
            workspace_command: Some(String::new()),
            reuse_runtime: false,
        },
        continuation: None,
        superseded_receipt: None,
    };
    let lease = fixture
        .controller
        .update_authority(&fixture.project, &fixture.change, &[], &[], |authority| {
            authority
                .acquire_writer_lease(&fixture.project, "recovery-test")
                .map_err(ErrorInput::from)
        })
        .unwrap();
    (
        fixture,
        running,
        approval,
        lease,
        crate::git::Git::new(crate::control_plane::process::command_executor()),
    )
}

#[test]
fn original_effect_survives_lost_git_response_and_registers_once_after_restart() {
    let (fixture, before, mut approval, lease, coordinator) = missing();
    let (basis, receipt) = material::prepare(
        &coordinator,
        &fixture.controller,
        &approval,
        "recover",
        &lease,
    )
    .unwrap();
    coordinator
        .session()
        .with_receipt_owner(crate::git::workspace_recovery_owner(
            &fixture.project,
            &receipt,
        ))
        .recover_workspace(&fixture.source, &approval.git)
        .unwrap();
    assert!(
        fixture
            .controller
            .authority
            .read_owned(&fixture.project, |authority| {
                authority.require_registered_workspace_recovery(&fixture.project, &fixture.change)
            })
            .is_err()
    );
    fixture
        .controller
        .update_authority(&fixture.project, &fixture.change, &[], &[], |authority| {
            authority.restart_project(&fixture.project);
            Ok(())
        })
        .unwrap();
    let successor = fixture
        .controller
        .update_authority(&fixture.project, &fixture.change, &[], &[], |authority| {
            authority
                .acquire_writer_lease(&fixture.project, "explicit-retry")
                .map_err(ErrorInput::from)
        })
        .unwrap();
    approval.continuation = Some(RecoveryContinuation {
        command_id: "recover".into(),
        receipt_id: receipt.id.clone(),
        basis: basis.clone(),
    });
    let (same_basis, resumed) = material::prepare(
        &coordinator,
        &fixture.controller,
        &approval,
        "recover",
        &successor,
    )
    .unwrap();
    assert_eq!(resumed.id, receipt.id);
    assert_eq!(same_basis, basis);
    material::rebuild(
        &coordinator,
        &fixture.controller,
        &fixture.source,
        &approval,
        &basis,
        &resumed,
        &successor,
    )
    .unwrap();
    let after = material::commit(
        &coordinator.session(),
        &fixture.controller,
        &fixture.source,
        &approval,
        "recover",
        &basis,
        &resumed,
        &successor,
    )
    .unwrap();
    assert_eq!(after.stage, sdable_core::authority::Stage::Running);
    assert_eq!(after.workspace.revision, before.workspace.revision + 1);
    assert_eq!(after.workspace.id, before.workspace.id);
    assert_eq!(after.workspace.base_head, before.workspace.base_head);
    assert_eq!(after.frozen_definition, before.frozen_definition);
    assert_eq!(after.attempt_id, before.attempt_id);
    assert_eq!(
        fixture
            .controller
            .authority
            .read_owned(&fixture.project, |authority| {
                authority.workspace_recovery_result(
                    &fixture.project,
                    &fixture.change,
                    &"recover:commit".to_owned().into(),
                    &basis,
                    &receipt.id,
                )
            })
            .unwrap(),
        Some(after)
    );
    fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            authority.require_registered_workspace_recovery(&fixture.project, &fixture.change)
        })
        .unwrap();
}

#[test]
fn failed_or_unknown_checkout_keeps_original_material_and_blocks_registration() {
    let (fixture, before, approval, lease, coordinator) = missing();
    let (basis, receipt) = material::prepare(
        &coordinator,
        &fixture.controller,
        &approval,
        "recover",
        &lease,
    )
    .unwrap();
    std::fs::create_dir(&approval.git.path).unwrap();
    std::fs::write(approval.git.path.join("owner.txt"), "preserve me").unwrap();
    assert!(
        material::rebuild(
            &coordinator,
            &fixture.controller,
            &fixture.source,
            &approval,
            &basis,
            &receipt,
            &lease
        )
        .is_err()
    );
    assert_eq!(
        std::fs::read_to_string(approval.git.path.join("owner.txt")).unwrap(),
        "preserve me"
    );
    fixture
        .controller
        .authority
        .read_owned(&fixture.project, |repository| {
            assert_eq!(
                repository
                    .change(&fixture.project, &fixture.change)
                    .unwrap(),
                before
            );
            assert_eq!(
                repository
                    .pending_workspace_recovery(&fixture.project, &fixture.change)
                    .unwrap()
                    .unwrap()
                    .0
                    .state,
                ReceiptState::Prepared
            );
            assert!(
                repository
                    .require_registered_workspace_recovery(&fixture.project, &fixture.change)
                    .is_err()
            );
            Ok(())
        })
        .unwrap();
}

#[test]
fn description_change_keeps_approved_recovery_basis_and_preserves_each_git_completion_state() {
    for phase in 0..3 {
        let (fixture, before, original_approval, lease, coordinator) = missing();
        let (basis, original) = material::prepare(
            &coordinator,
            &fixture.controller,
            &original_approval,
            "recover",
            &lease,
        )
        .unwrap();
        if phase == 1 {
            coordinator
                .session()
                .with_receipt_owner(crate::git::workspace_recovery_owner(
                    &fixture.project,
                    &original,
                ))
                .recover_workspace(&fixture.source, &original_approval.git)
                .unwrap();
        } else if phase == 2 {
            material::rebuild(
                &coordinator,
                &fixture.controller,
                &fixture.source,
                &original_approval,
                &basis,
                &original,
                &lease,
            )
            .unwrap();
        }
        let changed = fixture
            .controller
            .update_authority(
                &fixture.project,
                &fixture.change,
                &["edit-intent".to_owned().into()],
                &[],
                |store| {
                    store.save_definition_description(
                        &fixture.project,
                        &fixture.change,
                        before.revision,
                        "直接生效的描述修订".into(),
                        "edit-intent".to_owned().into(),
                    )
                },
            )
            .unwrap();
        let (receipt, stored_basis) = fixture
            .controller
            .authority
            .read_owned(&fixture.project, |authority| {
                authority.pending_workspace_recovery(&fixture.project, &fixture.change)
            })
            .unwrap()
            .unwrap();
        let intent = serde_json::from_str(&stored_basis.material_basis).unwrap();
        let observed = test_git()
            .observe_workspace_availability(&fixture.source, basis.workspace_id.as_str())
            .unwrap();
        let (git, continuation, superseded) = observation::pending_materials(
            &test_git(),
            &fixture.source,
            changed.workspace.base_head.as_deref().unwrap(),
            observed,
            receipt,
            intent,
            stored_basis,
        )
        .unwrap();
        assert!(superseded.is_none());
        assert_eq!(git, original_approval.git);
        let mut approved = original_approval.clone();
        approved.continuation = continuation;
        assert!(
            material::prepare(
                &coordinator,
                &fixture.controller,
                &approved,
                "recover",
                &lease,
            )
            .is_ok(),
            "an unconfirmed intent is not effective material and keeps the approved basis"
        );
        approved.definition_basis = observation::definition_basis(&changed).unwrap();
        super::super::definition_documents::recovery::inspect_commit(
            &test_git(),
            &fixture.source,
            &git.commit,
            &changed,
        )
        .unwrap();
        let (same_basis, adopted) = material::prepare(
            &coordinator,
            &fixture.controller,
            &approved,
            "recover",
            &lease,
        )
        .unwrap();
        assert_eq!(same_basis, basis);
        assert_eq!(adopted.id, original.id);
        material::rebuild(
            &coordinator,
            &fixture.controller,
            &fixture.source,
            &approved,
            &same_basis,
            &adopted,
            &lease,
        )
        .unwrap();
        let settled = fixture
            .controller
            .authority
            .read_owned(&fixture.project, |authority| {
                authority.pending_workspace_recovery(&fixture.project, &fixture.change)
            })
            .unwrap()
            .unwrap()
            .0;
        let witness = approved.git.path.join("preserve-after-rebuild.txt");
        std::fs::write(&witness, "already restored").unwrap();
        material::rebuild(
            &coordinator,
            &fixture.controller,
            &fixture.source,
            &approved,
            &same_basis,
            &settled,
            &lease,
        )
        .unwrap();
        let result = material::commit(
            &coordinator.session(),
            &fixture.controller,
            &fixture.source,
            &approved,
            "recover",
            &same_basis,
            &settled,
            &lease,
        )
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(witness).unwrap(),
            "already restored"
        );
        assert_eq!(result.workspace.revision, before.workspace.revision + 1);
        assert_eq!(result.workspace.id, before.workspace.id);
        assert_eq!(result.attempt_id, before.attempt_id);
        assert_eq!(result.frozen_definition, changed.frozen_definition);
        assert_eq!(result.definition_revision, changed.definition_revision);
        assert_eq!(
            fixture
                .controller
                .authority
                .read_owned(&fixture.project, |authority| {
                    authority.workspace_recovery_result(
                        &fixture.project,
                        &fixture.change,
                        &"recover:commit".to_owned().into(),
                        &basis,
                        &original.id,
                    )
                })
                .unwrap(),
            Some(result)
        );
    }
}
