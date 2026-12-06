#![cfg(test)]
use super::*;
use crate::commands::candidate_gate::read_tests::Fixture;
use sdable_core::orchestration::{Delegation, Group, OperationState, POLICY};

#[test]
fn project_policy_pause_blocked_takeover_and_settlement_never_gate_workrounds() {
    let fixture = Fixture::new();
    let task = fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repository| {
            repository.set_change_prepared(&fixture.project, &fixture.change, 0, true, "mark")?;
            repository.orchestration().play_orchestration(
                &fixture.project,
                0,
                Delegation {
                    id: "play".into(),
                    policy: POLICY.into(),
                    granted_at_ms: 1,
                },
            )?;
            let admitted = repository
                .orchestration()
                .admit_next_prepared(&fixture.project, "start", |_| Ok(serde_json::json!({})))?
                .unwrap();
            repository.orchestration().settle_orchestration_operation(
                &fixture.project,
                "start",
                OperationState::Succeeded,
                None,
            )?;
            Ok(admitted.operation().subscription_id.clone())
        })
        .unwrap();
    let allowed = || {
        assert_eq!(
            change_advance_block_reason(
                &fixture.controller.authority,
                &fixture.project,
                &fixture.change
            )
            .unwrap(),
            None
        )
    };
    allowed();
    fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repository| {
            repository
                .orchestration()
                .pause_orchestration(&fixture.project, "human")?;
            repository
                .orchestration()
                .update_orchestration_subscription(
                    &fixture.project,
                    &task,
                    Some("humanDecision".into()),
                    None,
                    false,
                )?;
            let snapshot = repository
                .orchestration_read()
                .orchestration_snapshot(&fixture.project)?;
            assert!(snapshot.configuration.paused);
            assert_eq!(snapshot.subscriptions[0].group, Group::Blocked);
            Ok(())
        })
        .unwrap();
    allowed();
    fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repository| {
            repository
                .orchestration()
                .handover_orchestration(&fixture.project, &fixture.change)?;
            Ok(())
        })
        .unwrap();
    allowed();
    fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repository| {
            repository
                .orchestration()
                .update_orchestration_subscription(
                    &fixture.project,
                    &task,
                    None,
                    Some("done".into()),
                    false,
                )?;
            Ok(())
        })
        .unwrap();
    allowed();
}

#[test]
fn human_play_cannot_bypass_a_change_owned_no_progress_stop() {
    let fixture = Fixture::new();
    fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repository| {
            repository.save_workflow_control(
                &fixture.project,
                &WorkflowControl::paused(fixture.change.clone(), "noProgress", 1),
            )
        })
        .unwrap();
    assert_eq!(
        change_advance_block_reason(
            &fixture.controller.authority,
            &fixture.project,
            &fixture.change
        )
        .unwrap(),
        Some("noProgress")
    );
}

#[test]
fn restart_pauses_playing_work_but_preserves_committed_loop_end_reason() {
    let change = sdable_core::authority::ChangeId::from("restart-work".to_owned());
    for reason in [
        "humanPaused",
        "humanGate",
        "noProgress",
        "workerUnavailable",
        "changeStopped",
    ] {
        let control = WorkflowControl::paused(change.clone(), reason, 7);
        assert_eq!(restart_control(Some(control.clone()), &change), control);
    }
    for current in [None, Some(WorkflowControl::playing(change.clone(), 3))] {
        let control = restart_control(current, &change);
        assert!(!control.playing);
        assert_eq!(control.reason.as_deref(), Some("hostRestart"));
    }
}

#[test]
fn pending_definition_waits_without_overwriting_workround_playback() {
    use sdable_core::authority::definition_revision::DefinitionRevisionProposal;
    use sdable_core::session::{DefinitionPreparation, DefinitionRevisionBasis};

    let f = Fixture::new();
    let authority = &f.controller.authority;
    let allowed = || change_automatic_advance_allowed(authority, &f.project, &f.change).unwrap();
    let playing = WorkflowControl::playing(f.change.clone(), 1);
    let pending = authority
        .write_owned(&f.project, |repo| {
            let draft = repo.change(&f.project, &f.change)?;
            let running = repo.begin_running_with_basis(
                &f.project,
                &f.change,
                "start".to_owned().into(),
                draft.revision,
                "attempt".to_owned().into(),
                draft.workspace.id.unwrap(),
                "main".into(),
                "head".into(),
                "fingerprint".into(),
                vec![],
            )?;
            repo.save_workflow_control(&f.project, &playing)?;
            let basis = DefinitionRevisionBasis::from_change(&running)?;
            let command = "propose".to_owned().into();
            repo.update_change(
                &f.project,
                &f.change,
                std::slice::from_ref(&command),
                &[],
                |store| {
                    store.propose_definition_revision(
                        &f.project,
                        &f.change,
                        basis.frozen_revision,
                        DefinitionRevisionProposal {
                            source_context_files: None,
                            description: Some("Updated delivery scope".into()),
                            preparation: Some(DefinitionPreparation {
                                turn_id: "turn".to_owned().into(),
                                request_id: Some("request".into()),
                                source_ref: Some("main".into()),
                                material_commit: "head".into(),
                                revision_basis: Some(basis),
                            }),
                            title: None,
                            documents: None,
                            source_document_files: None,
                            projection_metadata: None,
                            source_documents_fingerprint: String::new(),
                            spec_impacts: Vec::new(),
                            requirements: Vec::new(),
                            review: None,
                            source_directory_exists: None,
                        },
                        command.clone(),
                    )
                },
            )
        })
        .unwrap();
    assert!(!allowed());
    assert_eq!(advance_control(&f), Some(playing.clone()));
    let revision = pending.definition_revision.unwrap().revision;
    let apply = |revision, key: &str| {
        authority.write_owned(&f.project, |repo| {
            let command = key.to_owned().into();
            repo.update_change(
                &f.project,
                &f.change,
                std::slice::from_ref(&command),
                &[],
                |store| {
                    store.approve_definition_revision(
                        &f.project,
                        &f.change,
                        revision,
                        command.clone(),
                    )
                },
            )
        })
    };
    assert!(apply(revision + 1, "stale").is_err());
    assert!(!allowed());
    let applied = apply(revision, "approve").unwrap();
    assert_eq!(applied.description, "Updated delivery scope");
    assert_eq!(advance_control(&f), Some(playing));
    assert!(allowed());

    let paused = WorkflowControl::paused(f.change.clone(), "humanPaused", 2);
    authority
        .write_owned(&f.project, |repo| {
            repo.save_workflow_control(&f.project, &paused)
        })
        .unwrap();
    assert!(!allowed());
    assert_eq!(advance_control(&f), Some(paused));
}

fn advance_control(f: &Fixture) -> Option<WorkflowControl> {
    f.controller
        .authority
        .read_owned(&f.project, |repo| {
            repo.read_workflow_control(&f.project, &f.change)
        })
        .unwrap()
}
