#![cfg(test)]
use super::*;
use crate::commands::definition_materials::test_git;
use sdable_core::{
    acceptance::{
        AcceptIntegrationBasis, AcceptPreflightOperation, AcceptProgress, AcceptStep,
        AcceptStepState,
    },
    authority::{CommandId, ReceiptState},
};

#[test]
fn untouched_recovery_compares_original_input_without_requalifying_candidate() {
    let mut fixture = QualificationFixture::with_reused_review();
    let ready = fixture.read();
    fixture
        .controller
        .update_authority(&fixture.project, &fixture.change, &[], &[], |authority| {
            let lease = authority.acquire_writer_lease(&fixture.project, "recovery-fixture")?;
            let mut progress = AcceptProgress::new(
                fixture.project.clone(),
                fixture.change.clone(),
                ready.revision,
                "original-plan".into(),
            );
            progress.presented_basis = Some(fixture.presented.clone());
            progress.failed = true;
            let step = progress.step_mut(AcceptStep::StopChangeSessions).unwrap();
            let receipt = authority.prepare_change_effect(
                CommandId::from("original-stop".to_owned()),
                &lease,
                &fixture.change,
                "stop".into(),
            )?;
            authority.settle_effect(
                &receipt.id,
                &lease,
                ReceiptState::Failed,
                Some("interrupted".into()),
            )?;
            step.state = AcceptStepState::Failed;
            step.receipt_id = Some(receipt.id);
            step.result = Some("interrupted".into());
            step.error = Some("interrupted".into());
            authority.set_accept_progress(progress)?;
            authority.release_writer_lease(&lease)?;
            Ok(())
        })
        .unwrap();
    fixture
        .controller
        .seed_change_domains_for_test(&fixture.project, &fixture.change, &[], &[], |_, work| {
            let mut candidates = serde_json::to_value(&work.candidates).unwrap();
            candidates["candidates"][fixture.presented.candidate_id.as_str()]["sealed"] =
                false.into();
            work.candidates = serde_json::from_value(candidates).unwrap();
            Ok(())
        })
        .unwrap();
    drop(fixture.controller);
    fixture.controller = crate::control_plane::change::reopen_controller(
        fixture._root.path().join("authority.sqlite3"),
    );
    fixture
        .controller
        .behavior
        .register(
            &fixture.project,
            fixture._root.path().join("principles.sqlite3"),
        )
        .unwrap();
    fixture
        .controller
        .authority
        .read_owned(&fixture.project, |repo| {
            let evidence = repo.evidence_for_change(&fixture.project, &fixture.change)?;
            let basis = &fixture.presented.review_basis;
            let review = evidence
                .review_for_session(&basis.review_session_id)
                .unwrap();
            let source_id = review.ready_request_id.as_ref().unwrap();
            assert_ne!(source_id, &basis.ready_request_id);
            let source = repo
                .ready_request_for_change(&fixture.project, &fixture.change, source_id)?
                .unwrap();
            let consumer = repo
                .ready_request_for_change(
                    &fixture.project,
                    &fixture.change,
                    &basis.ready_request_id,
                )?
                .unwrap();
            assert_eq!(
                (source.request_key.as_str(), consumer.request_key.as_str()),
                ("ready", "ready-again")
            );
            assert_ne!(source.round_id, consumer.round_id);
            Ok(())
        })
        .unwrap();
    let report = fixture.read();
    assert_eq!(report.operation, AcceptPreflightOperation::Recover);
    assert!(report.eligible, "{:?} {:?}", report.blockers, report.checks);
    let changed = fixture
        .try_read_with_basis(&|_| Ok("changed material".into()))
        .unwrap();
    assert!(!changed.eligible);
    assert!(changed.blockers.contains(&B::AcceptanceBasisChanged));
}

#[test]
fn completed_integration_recovers_cleanup_after_another_change_advances_target() {
    for prepared in [false, true] {
        let fixture = QualificationFixture::new();
        let ready = fixture.read();
        let record = fixture
            .controller
            .authority
            .read_owned(&fixture.project, |authority| {
                authority
                    .change(&fixture.project, &fixture.change)
                    .map_err(ErrorInput::from)
            })
            .unwrap();
        let workspace = verified_change_workspace(&test_git(), &fixture.source, &record).unwrap();
        let parent = test_git().resolve_ref(&fixture.source, "HEAD").unwrap();
        fs::write(fixture.source.join("change-a"), "integrated A").unwrap();
        commit(&fixture.source);
        let integrated = test_git().resolve_ref(&fixture.source, "HEAD").unwrap();
        let tree = test_git()
            .resolve_ref(&fixture.source, "HEAD^{tree}")
            .unwrap();
        fixture.controller.update_authority(&fixture.project, &fixture.change, &[], &[], |authority| {
            let lease = authority.acquire_writer_lease(&fixture.project, "Change A")?;
            let mut progress = AcceptProgress::new(fixture.project.clone(), fixture.change.clone(), ready.revision, "accept-a".into());
            let mut presented = fixture.presented.clone();
            if prepared {
                presented.integration = Some(AcceptIntegrationBasis {
                    definition_digest: super::super::super::acceptance_preparation::definition_digest(&record)?,
                    destination_ref: "main".into(), destination_parent: parent.clone(),
                    final_tree: tree.clone(), preparation_id: "completed-a".into(), current_spec_paths: vec![],
                    original_workspace_cleanup: Some(sdable_core::git_material::WorkspaceCleanupBasis {
                        workspace_id: workspace.id.clone(), common_directory: workspace.common_dir.clone(),
                        commit: workspace.head.clone().unwrap_or_else(|| crate::git::UNBORN_HEAD.into()),
                    }),
                });
            }
            progress.presented_basis = Some(presented);
            progress.failed = true;
            for step in &mut progress.steps {
                let receipt = authority.prepare_change_effect(CommandId::from(format!("a:{:?}", step.step)), &lease, &fixture.change, format!("accept A {:?}", step.step))?;
                step.receipt_id = Some(receipt.id.clone());
                if matches!(step.step, AcceptStep::ArchiveOpenSpec | AcceptStep::CommitWorktree | AcceptStep::FastForwardDestination | AcceptStep::StopChangeSessions) {
                    step.state = AcceptStepState::Completed;
                    step.result = Some(integrated.clone());
                    authority.settle_effect(&receipt.id, &lease, ReceiptState::Settled, step.result.clone())?;
                } else if step.step == AcceptStep::CleanupWorktree {
                    step.state = AcceptStepState::Failed;
                    step.error = Some("cleanup interrupted".into());
                    authority.settle_effect(&receipt.id, &lease, ReceiptState::Failed, step.error.clone())?;
                }
            }
            authority.set_accept_progress(progress)?;
            authority.release_writer_lease(&lease)?;
            Ok(())
        }).unwrap();
        test_git()
            .remove_temporary_workspace(
                &fixture.source,
                &workspace.id,
                workspace.head.as_deref().unwrap_or(crate::git::UNBORN_HEAD),
            )
            .unwrap();
        fs::write(fixture.source.join("change-b"), "integrated B").unwrap();
        commit(&fixture.source);
        let target = test_git().resolve_ref(&fixture.source, "HEAD").unwrap();
        crate::git::leave_clean_pending_pick(&fixture.source);
        let pending_target = crate::git::checkout_snapshot(&fixture.source);
        let recoverable = fixture.read();
        assert!(
            recoverable.eligible,
            "prepared={prepared}: {:?}",
            recoverable.blockers
        );
        assert_eq!(recoverable.operation, AcceptPreflightOperation::Recover);
        assert_eq!(recoverable.candidate_basis, ready.candidate_basis);
        assert_eq!(
            test_git().resolve_ref(&fixture.source, "HEAD").unwrap(),
            target
        );
        let progress = fixture
            .controller
            .authority
            .read_owned(&fixture.project, |authority| {
                authority.accept_progress(&fixture.change)
            })
            .unwrap()
            .unwrap();
        assert_eq!(
            progress
                .step(AcceptStep::FastForwardDestination)
                .unwrap()
                .result
                .as_deref(),
            Some(integrated.as_str())
        );
        assert_eq!(
            progress.step(AcceptStep::CleanupWorktree).unwrap().state,
            AcceptStepState::Failed
        );
        let receipt_id = progress
            .step(AcceptStep::FastForwardDestination)
            .unwrap()
            .receipt_id
            .as_ref()
            .unwrap();
        assert_eq!(
            fixture
                .controller
                .authority
                .read_owned(&fixture.project, |authority| {
                    authority.effect_receipt(receipt_id)
                })
                .unwrap()
                .unwrap()
                .state,
            ReceiptState::Settled
        );
        super::super::super::acceptance_integration_guard::verify_integrated_target(
            &test_git(),
            &fixture.source,
            "main",
            &integrated,
        )
        .unwrap();
        assert_eq!(
            crate::git::checkout_snapshot(&fixture.source),
            pending_target
        );
        git(&fixture.source, &["cherry-pick", "--quit"]);
        fs::write(fixture.source.join("dirty"), "target is busy").unwrap();
        assert!(fixture.read().blockers.contains(&B::DestinationDirty));
        fs::remove_file(fixture.source.join("dirty")).unwrap();
        git(&fixture.source, &["reset", "--hard", &parent]);
        assert!(fixture.read().blockers.contains(&B::AcceptanceBasisChanged));
    }
}
