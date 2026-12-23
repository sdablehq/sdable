#![cfg(test)]
use super::*;
use crate::commands::definition_materials::test_git;
use sdable_core::acceptance::AcceptPreflightBlocker as B;
use std::{fs, path::Path, process::Command};

mod diagnostics;
mod fixture;
mod material;
mod recovery;
mod review_policy;
pub(crate) use fixture::QualificationFixture;

fn git(path: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
fn commit(path: &Path) {
    git(path, &["add", "."]);
    git(
        path,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-m",
            "material",
        ],
    );
}

#[test]
fn complete_preflight_uses_live_writer_and_keeps_saved_reviews_nonblocking() {
    use sdable_core::authority::{CommandId, ReceiptState};
    let fixture = QualificationFixture::new();
    let clean = fixture.read();
    assert!(clean.eligible, "{:?}", clean.blockers);
    assert!(clean.acceptance_basis.is_some());
    let (lease, receipt) = fixture
        .controller
        .update_authority(&fixture.project, &fixture.change, &[], &[], |authority| {
            let lease = authority.acquire_writer_lease(&fixture.project, "test")?;
            let receipt = authority.prepare_effect(
                CommandId::from("prepare".to_owned()),
                &lease,
                "shared operation".into(),
            )?;
            Ok((lease, receipt))
        })
        .unwrap();
    let prepared = fixture.read();
    assert!(!prepared.eligible);
    assert_eq!(prepared.blockers, vec![B::WriterBusy]);
    assert_eq!(prepared.writer_holder.as_deref(), Some("test"));
    fixture
        .controller
        .authority
        .write_owned(&fixture.project, |authority| {
            authority.release_writer_lease(&lease)
        })
        .unwrap();
    assert!(fixture.read().eligible);
    assert_eq!(
        fixture
            .controller
            .authority
            .read_owned(&fixture.project, |authority| {
                authority.effect_receipt(&receipt.id)
            })
            .unwrap()
            .unwrap()
            .state,
        ReceiptState::Prepared
    );
    let fixture = QualificationFixture::new();
    let clean = fixture.read();
    let revision = clean.revision;
    let review_revision = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            authority
                .change(&fixture.project, &fixture.change)
                .map_err(ErrorInput::from)
        })
        .unwrap()
        .review_revision;
    fixture
        .controller
        .update_authority(&fixture.project, &fixture.change, &[], &[], |authority| {
            let lease = authority.acquire_writer_lease(&fixture.project, "settled-test")?;
            let receipt = authority.prepare_effect(
                CommandId::from("settled".to_owned()),
                &lease,
                "shared completed operation".into(),
            )?;
            authority.settle_effect(
                &receipt.id,
                &lease,
                ReceiptState::Settled,
                Some("done".into()),
            )?;
            authority.release_writer_lease(&lease)?;
            Ok(())
        })
        .unwrap();
    assert!(fixture.read().eligible);
    fixture
        .controller
        .update_authority(&fixture.project, &fixture.change, &[], &[], |authority| {
            authority
                .save_review_draft(
                    &fixture.project,
                    &fixture.change,
                    &fixture.presented.candidate_basis,
                    review_revision,
                    sdable_core::authority::review::ReviewComments {
                        observations: Vec::new(),
                        overall: "unsubmitted concern".into(),
                        requirements: Default::default(),
                    },
                    CommandId::from("draft".to_owned()),
                )?;
            Ok(())
        })
        .unwrap();
    let pending = fixture.read();
    assert!(pending.eligible, "{:?}", pending.blockers);
    assert_eq!(pending.revision, revision);
    assert_eq!(pending.candidate_basis, clean.candidate_basis);
}

#[test]
fn complete_preflight_recovers_without_workspace_and_ignores_unsubmitted_review_drafts() {
    use sdable_core::acceptance::{
        AcceptPreflightOperation, AcceptProgress, AcceptStep, AcceptStepState,
    };
    let fixture = QualificationFixture::with_current_spec(true);
    let ready = fixture.read();
    let review_revision = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            authority
                .change(&fixture.project, &fixture.change)
                .map_err(ErrorInput::from)
        })
        .unwrap()
        .review_revision;
    fixture
        .controller
        .update_authority(&fixture.project, &fixture.change, &[], &[], |authority| {
            let mut progress = AcceptProgress::new(
                fixture.project.clone(),
                fixture.change.clone(),
                ready.revision,
                "original-plan".into(),
            );
            progress.presented_basis = Some(fixture.presented.clone());
            progress.failed = true;
            let lease = authority.acquire_writer_lease(&fixture.project, "fixture-effects")?;
            for step in &mut progress.steps {
                if step.step != AcceptStep::StopChangeSessions {
                    let receipt = authority.prepare_change_effect(
                        sdable_core::authority::CommandId::from(format!("effect:{:?}", step.step)),
                        &lease,
                        &fixture.change,
                        format!("settled integration step:{:?}", step.step),
                    )?;
                    authority.settle_effect(
                        &receipt.id,
                        &lease,
                        sdable_core::authority::ReceiptState::Settled,
                        Some("complete".into()),
                    )?;
                    step.state = AcceptStepState::Completed;
                    step.receipt_id = Some(receipt.id);
                }
            }
            authority.release_writer_lease(&lease)?;
            authority.set_accept_progress(progress)?;
            Ok(())
        })
        .unwrap();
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
    test_git()
        .remove_temporary_workspace(
            &fixture.source,
            &workspace.id,
            workspace.head.as_deref().unwrap_or(crate::git::UNBORN_HEAD),
        )
        .unwrap();
    let recovery = fixture.read();
    assert!(recovery.eligible, "{:?}", recovery.blockers);
    assert_eq!(recovery.operation, AcceptPreflightOperation::Recover);
    assert!(recovery.acceptance_basis.is_some());
    assert_ne!(recovery.acceptance_basis, ready.acceptance_basis);
    fixture
        .controller
        .update_authority(&fixture.project, &fixture.change, &[], &[], |authority| {
            authority
                .save_review_draft(
                    &fixture.project,
                    &fixture.change,
                    &fixture.presented.candidate_basis,
                    review_revision,
                    sdable_core::authority::review::ReviewComments::default(),
                    sdable_core::authority::CommandId::from("empty-draft-after-failure".to_owned()),
                )?;
            Ok(())
        })
        .unwrap();
    let changed = fixture.read();
    assert!(changed.eligible);
    assert_eq!(changed.operation, AcceptPreflightOperation::Recover);
    assert_eq!(changed.acceptance_basis, recovery.acceptance_basis);
}

#[test]
fn transaction_admission_rejects_stale_click_basis_without_partial_plan() {
    use super::super::acceptance_and_worktree::presented_basis_for_plan;
    use sdable_core::acceptance::AcceptProgress;
    let fixture = QualificationFixture::new();
    let displayed = fixture.read();
    let current = fixture
        .controller
        .current_review_input(
            &fixture.project,
            &fixture.change,
            &fixture.presented.candidate_basis,
        )
        .unwrap();
    let result = fixture.controller.seed_change_domains_for_test(
        &fixture.project,
        &fixture.change,
        &[],
        &[],
        |authority, work| {
            let lease = authority.acquire_writer_lease(&fixture.project, "test-admission")?;
            authority.prepare_effect(
                sdable_core::authority::CommandId::from("must-rollback".to_owned()),
                &lease,
                "uncommitted operation".into(),
            )?;
            let presented = presented_basis_for_plan(
                authority,
                &work.actions, &work.evidence, &work.candidates,
                &fixture.change,
                displayed.revision,
                "sha256:stale-click",
                &current,
            )?;
            let mut progress = AcceptProgress::new(
                fixture.project.clone(),
                fixture.change.clone(),
                displayed.revision,
                "must-not-exist".into(),
            );
            progress.presented_basis = Some(presented);
            authority.set_accept_progress(progress)?;
            Ok(())
        },
    );
    assert!(
        result
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("Accept presentation changed")
    );
    fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            assert!(
                authority
                    .accept_progress(&fixture.change)
                    .unwrap()
                    .is_none()
            );
            assert!(
                authority
                    .unresolved_receipts_for_project(&fixture.project)
                    .unwrap()
                    .is_empty()
            );
            Ok(())
        })
        .unwrap();
    assert_eq!(fixture.read().acceptance_basis, displayed.acceptance_basis);
    fixture
        .controller
        .seed_change_domains_for_test(
            &fixture.project,
            &fixture.change,
            &[],
            &[],
            |authority, work| {
                presented_basis_for_plan(
                    authority,
                    &work.actions, &work.evidence, &work.candidates,
                    &fixture.change,
                    displayed.revision,
                    displayed.acceptance_basis.as_deref().unwrap(),
                    &current,
                )?;
                Ok(())
            },
        )
        .unwrap();
}

#[test]
fn interrupted_accept_before_material_effects_keeps_original_plan_despite_semantic_drift() {
    use sdable_core::acceptance::{AcceptPreflightOperation, AcceptProgress};
    let fixture = QualificationFixture::with_current_spec(true);
    let ready = fixture.read();
    let mut progress = AcceptProgress::new(
        fixture.project.clone(),
        fixture.change.clone(),
        ready.revision,
        "interrupted-before-material".into(),
    );
    progress.presented_basis = Some(fixture.presented.clone());
    progress.failed = true;
    fixture
        .controller
        .update_authority(&fixture.project, &fixture.change, &[], &[], |authority| {
            authority.set_accept_progress(progress.clone())?;
            Ok(())
        })
        .unwrap();
    for _ in 0..2 {
        let recovery = fixture.read();
        assert!(recovery.eligible, "{:?}", recovery.blockers);
        assert_eq!(recovery.operation, AcceptPreflightOperation::Recover);
        assert_ne!(recovery.acceptance_basis, ready.acceptance_basis);
    }
    fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            let saved = authority.accept_progress(&fixture.change).unwrap().unwrap();
            assert_eq!(saved, progress);
            assert!(
                authority
                    .unresolved_receipts_for_project(&fixture.project)
                    .unwrap()
                    .is_empty()
            );
            Ok(())
        })
        .unwrap();
}

#[test]
fn dirty_target_before_ready_preserves_exact_candidate_and_review() {
    let fixture = QualificationFixture::with_dirty_target_before_ready();
    let snapshot = || {
        fixture
            .controller
            .authority
            .read_owned(&fixture.project, |authority| {
                let (authority, work) = authority
                    .read_change_fixture(&fixture.project, &fixture.change)
                    .map_err(ErrorInput::from)?;
                let change = authority
                    .changes()
                    .find(|change| change.id == fixture.change)
                    .unwrap()
                    .clone();
                let candidate = work
                    .candidates
                    .candidate(&fixture.presented.candidate_id)
                    .unwrap();
                Ok((change, candidate))
            })
            .unwrap()
    };
    let (ready, candidate) = snapshot();
    assert_eq!(ready.stage, sdable_core::authority::Stage::Ready);
    assert_eq!(
        ready.candidate_basis.as_ref(),
        Some(&fixture.presented.candidate_basis)
    );
    assert_eq!(candidate.candidate_basis, fixture.presented.candidate_basis);
    assert_eq!(
        candidate.review_basis.as_ref(),
        Some(&fixture.presented.review_basis)
    );
    let report = fixture.read();
    assert!(!report.eligible);
    assert_eq!(report.blockers, vec![B::DestinationDirty]);
    assert_eq!(
        report.candidate_basis.as_ref(),
        Some(&fixture.presented.candidate_basis)
    );
    assert!(report.acceptance_basis.is_some());
    let (after, retained) = snapshot();
    assert_eq!(after, ready);
    assert_eq!(retained, candidate);
}

#[test]
fn target_advancement_preserves_original_candidate_and_acceptance_token() {
    let fixture = QualificationFixture::new();
    let before = fixture.read();
    fs::write(fixture.source.join("target-only"), "new target material").unwrap();
    commit(&fixture.source);
    let advanced = fixture.read();
    assert!(advanced.eligible, "{:?}", advanced.blockers);
    assert!(advanced.basis_changes.is_some());
    assert_eq!(advanced.acceptance_basis, before.acceptance_basis);
    assert_eq!(advanced.candidate_basis, before.candidate_basis);
    assert_eq!(advanced.revision, before.revision);
    fs::write(fixture.source.join("dirty"), "must remain blocked").unwrap();
    let dirty = fixture.read();
    assert!(!dirty.eligible);
    assert!(dirty.blockers.contains(&B::DestinationDirty));
    assert!(dirty.basis_changes.is_some());
}

fn stale_prepared_fixture() -> QualificationFixture {
    use sdable_core::acceptance::{AcceptIntegrationBasis, AcceptProgress};
    use sdable_core::authority::CommandId;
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
    let parent = test_git().resolve_ref(&fixture.source, "HEAD").unwrap();
    let tree = test_git()
        .resolve_ref(&fixture.source, "HEAD^{tree}")
        .unwrap();
    let message = fixture.presented.final_commit_message.as_deref().unwrap();
    let prepared_commit = test_git()
        .commit_accept_tree(&fixture.source, &tree, &parent, message)
        .unwrap();
    test_git()
        .allocate_ephemeral_worktree(&fixture.source, "accept-stale-plan", &prepared_commit, None)
        .unwrap();
    let integration = AcceptIntegrationBasis {
        definition_digest: super::super::acceptance_preparation::definition_digest(&record)
            .unwrap(),
        destination_ref: "main".into(),
        destination_parent: parent,
        final_tree: tree,
        preparation_id: "accept-stale-plan".into(),
        current_spec_paths: vec![],
        original_workspace_cleanup: None,
    };
    fixture
        .controller
        .update_authority(&fixture.project, &fixture.change, &[], &[], |authority| {
            let lease = authority.acquire_writer_lease(&fixture.project, "stale-fixture")?;
            let mut progress = AcceptProgress::new(
                fixture.project.clone(),
                fixture.change.clone(),
                ready.revision,
                "old-prepared-plan".into(),
            );
            let mut presented = fixture.presented.clone();
            presented.integration = Some(integration.clone());
            progress.presented_basis = Some(presented);
            progress.failed = true;
            for step in &mut progress.steps {
                let receipt = authority.prepare_change_effect(
                    CommandId::from(format!("stale:{:?}", step.step)),
                    &lease,
                    &fixture.change,
                    if step.step == sdable_core::acceptance::AcceptStep::CommitWorktree {
                        super::super::acceptance_commit_effect::prepared_description(
                            "old-prepared-plan",
                            &prepared_commit,
                            &integration,
                            message,
                        )?
                    } else {
                        format!("undispatched prepared effect:{:?}", step.step)
                    },
                )?;
                step.receipt_id = Some(receipt.id);
            }
            authority.set_accept_progress(progress)?;
            authority.release_writer_lease(&lease)?;
            Ok(())
        })
        .unwrap();
    fixture
}

#[test]
fn stale_prepared_plan_can_recover_only_proven_pending_effects_and_settle_old_receipts() {
    use sdable_core::acceptance::{AcceptStep, AcceptStepState};
    use sdable_core::authority::ReceiptState;
    let fixture = stale_prepared_fixture();
    fs::write(fixture.source.join("target-advanced"), "new target").unwrap();
    commit(&fixture.source);
    let recoverable = fixture.read();
    assert!(recoverable.eligible, "{:?}", recoverable.blockers);
    assert_eq!(
        recoverable.operation,
        sdable_core::acceptance::AcceptPreflightOperation::Recover
    );
    fs::write(fixture.source.join("dirty"), "must not write").unwrap();
    assert!(!fixture.read().eligible);
    fs::remove_file(fixture.source.join("dirty")).unwrap();
    git(&fixture.source, &["checkout", "-b", "wrong-target"]);
    assert!(!fixture.read().eligible);
    git(&fixture.source, &["checkout", "main"]);
    fixture
        .controller
        .update_authority(&fixture.project, &fixture.change, &[], &[], |authority| {
            let mut progress = authority.accept_progress(&fixture.change).unwrap();
            progress
                .step_mut(AcceptStep::FastForwardDestination)
                .unwrap()
                .state = AcceptStepState::Active;
            authority.set_accept_progress(progress)?;
            Ok(())
        })
        .unwrap();
    assert!(
        !fixture.read().eligible,
        "Unknown dispatch cannot masquerade as pending"
    );
    fixture
        .controller
        .update_authority(&fixture.project, &fixture.change, &[], &[], |authority| {
            let mut progress = authority.accept_progress(&fixture.change).unwrap();
            progress
                .step_mut(AcceptStep::FastForwardDestination)
                .unwrap()
                .state = AcceptStepState::Pending;
            authority.set_accept_progress(progress)?;
            Ok(())
        })
        .unwrap();
    fixture
        .controller
        .authority
        .write_owned(&fixture.project, |authority| {
            let before = authority.accept_progress(&fixture.change).unwrap().unwrap();
            assert!(
                super::super::acceptance_prepared_execution::can_abandon_prepared(&before, |id| {
                    authority.effect_receipt(id)
                })
                .unwrap()
            );
            let mut next = authority
                .begin_change(&fixture.project, &fixture.change, &[], &[])
                .unwrap();
            let lease = next
                .acquire_writer_lease(&fixture.project, "stale-settlement")
                .unwrap();
            let abandoned = super::super::acceptance_effects::abandon_in_transaction(
                &mut next,
                &fixture.project,
                &fixture.change,
                &lease,
                "target advanced",
            )
            .unwrap();
            assert!(
                abandoned
                    .steps
                    .iter()
                    .all(|step| step.state == AcceptStepState::Failed)
            );
            next.release_writer_lease(&lease).unwrap();
            next.commit().unwrap();
            for step in &before.steps {
                assert_eq!(
                    authority
                        .effect_receipt(step.receipt_id.as_ref().unwrap())
                        .unwrap()
                        .unwrap()
                        .state,
                    ReceiptState::Failed
                );
            }
            assert!(
                authority
                    .unresolved_receipts_for_project(&fixture.project)
                    .unwrap()
                    .is_empty()
            );
            Ok(())
        })
        .unwrap();
    assert_eq!(
        test_git().observe(&fixture.source).unwrap().head,
        recoverable.destination_observation.unwrap().head
    );
}

#[test]
fn acceptance_observation_does_not_requalify_material_during_effects_or_after_done() {
    use sdable_core::acceptance::{AcceptProgress, AcceptStep, AcceptStepState};
    use sdable_core::authority::{CommandId, ReceiptState};
    for phase in ["integrating", "finalizing", "done"] {
        let fixture = QualificationFixture::new();
        let ready = fixture.read();
        let change = fixture
            .controller
            .authority
            .read_owned(&fixture.project, |authority| {
                authority
                    .change(&fixture.project, &fixture.change)
                    .map_err(ErrorInput::from)
            })
            .unwrap();
        let workspace = verified_change_workspace(&test_git(), &fixture.source, &change).unwrap();
        fixture
            .controller
            .update_authority(&fixture.project, &fixture.change, &[], &[], |authority| {
                let lease =
                    authority.acquire_writer_lease(&fixture.project, "test:accept-observation")?;
                let mut progress = AcceptProgress::new(
                    fixture.project.clone(),
                    fixture.change.clone(),
                    ready.revision,
                    "human:observation".into(),
                );
                progress.presented_basis = Some(fixture.presented.clone());
                for item in &mut progress.steps {
                    let receipt = authority.prepare_change_effect(
                        CommandId::from(format!("observation:{:?}", item.step)),
                        &lease,
                        &fixture.change,
                        "test external-effect fixture".into(),
                    )?;
                    item.receipt_id = Some(receipt.id.clone());
                    if phase == "integrating" {
                        if item.step == AcceptStep::ArchiveOpenSpec {
                            item.state = AcceptStepState::Active;
                        }
                    } else {
                        item.state = AcceptStepState::Completed;
                        authority.settle_change_effect(
                            &receipt.id,
                            &lease,
                            &fixture.change,
                            ReceiptState::Settled,
                            Some("fixture postcondition".into()),
                        )?;
                    }
                }
                authority.set_accept_progress(progress)?;
                if phase == "done" {
                    authority.prepare_accept_finalization(
                        &fixture.project,
                        &fixture.change,
                        &lease,
                    )?;
                    authority.complete_accept_finalization(
                        &fixture.project,
                        &fixture.change,
                        &lease,
                    )?;
                }
                Ok(())
            })
            .unwrap();
        if phase == "integrating" {
            fs::write(
                workspace.path.join("openspec/changed-by-accept"),
                "actual material may change",
            )
            .unwrap();
        } else {
            test_git()
                .remove_temporary_workspace(
                    &fixture.source,
                    &workspace.id,
                    workspace.head.as_deref().unwrap_or(crate::git::UNBORN_HEAD),
                )
                .unwrap();
        }
        let observation = fixture
            .try_read_with_basis(&|_| panic!("observation must not read current material"))
            .unwrap();
        assert!(!observation.eligible);
        assert!(observation.destination_observation.is_none());
        assert!(observation.worktree_observation.is_none());
        assert_eq!(
            observation.blockers,
            vec![if phase == "done" {
                B::NotReady
            } else {
                B::AcceptInProgress
            }],
            "{phase}"
        );
    }
}

#[cfg(test)]
mod pending_operation;
