#![cfg(test)]
use super::*;
use crate::commands::acceptance_preflight::tests::QualificationFixture;
use crate::git::{checkout_snapshot, leave_clean_pending_pick};
use sdable_core::authority::ReceiptState;

#[test]
fn pending_target_does_not_settle_unknown_receipt_until_explicit_quit() {
    let mut observations = Vec::new();
    for mode in ["applied", "not-applied", "applied-then-reset"] {
        let fixture_mode = if mode == "applied-then-reset" {
            "applied"
        } else {
            mode
        };
        let (f, basis, commit) = unknown_integration_fixture(fixture_mode);
        if mode == "applied-then-reset" {
            assert_eq!(test_git().resolve_ref(&f.source, "HEAD").unwrap(), commit);
            git(&f.source, &["reset", "--hard", &basis.destination_parent]);
            assert_eq!(
                test_git().resolve_ref(&f.source, "HEAD").unwrap(),
                basis.destination_parent
            );
        }
        leave_clean_pending_pick(&f.source);
        let before = checkout_snapshot(&f.source);
        let head = test_git().resolve_ref(&f.source, "HEAD").unwrap();
        let target_check = verify_target_head(&test_git(), &f.source, &basis, &head);
        let original = f
            .controller
            .authority
            .read_owned(&f.project, |authority| {
                authority
                    .accept_progress(&f.change)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .unwrap();
        let receipt_id = original
            .step(AcceptStep::FastForwardDestination)
            .unwrap()
            .receipt_id
            .clone()
            .unwrap();
        let mut settlements = 0;
        let pending_result = reconcile_unknown_integration(
            &test_git(),
            &f.source,
            &basis,
            &original,
            &commit,
            |state, result, error| {
                settlements += 1;
                f.controller
                    .authority
                    .write_owned(&f.project, |authority| {
                        let mut next = authority
                            .begin_change(&f.project, &f.change, &[], &[])
                            .unwrap();
                        let lease = next
                            .acquire_writer_lease(&f.project, "pending-readback")
                            .unwrap();
                        super::super::super::acceptance_steps::settle_accept_step_in_transaction(
                            &mut next,
                            &lease,
                            &f.change,
                            AcceptStep::FastForwardDestination,
                            state,
                            result,
                            error,
                        )
                        .map(|_| ())
                        .map_err(ErrorInput::from)?;
                        next.release_writer_lease(&lease).unwrap();
                        next.commit().unwrap();
                        Ok(())
                    })
            },
        );
        let pending_receipt = f
            .controller
            .authority
            .read_owned(&f.project, |authority| {
                authority
                    .effect_receipt(&receipt_id)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .unwrap();
        let pending_progress = f
            .controller
            .authority
            .read_owned(&f.project, |authority| {
                authority
                    .accept_progress(&f.change)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .unwrap();
        let preserved = checkout_snapshot(&f.source) == before;
        git(&f.source, &["cherry-pick", "--quit"]);
        let retry_target = verify_target_head(&test_git(), &f.source, &basis, &head);
        let mut retry_settlements = 0;
        let retry = reconcile_unknown_integration(
            &test_git(),
            &f.source,
            &basis,
            &pending_progress,
            &commit,
            |state, result, error| {
                retry_settlements += 1;
                f.controller
                    .authority
                    .write_owned(&f.project, |authority| {
                        let mut next = authority
                            .begin_change(&f.project, &f.change, &[], &[])
                            .unwrap();
                        let lease = next
                            .acquire_writer_lease(&f.project, "after-explicit-quit")
                            .unwrap();
                        super::super::super::acceptance_steps::settle_accept_step_in_transaction(
                            &mut next,
                            &lease,
                            &f.change,
                            AcceptStep::FastForwardDestination,
                            state,
                            result,
                            error,
                        )
                        .map(|_| ())
                        .map_err(ErrorInput::from)?;
                        next.release_writer_lease(&lease).unwrap();
                        next.commit().unwrap();
                        Ok(())
                    })
            },
        );
        let receipt = f
            .controller
            .authority
            .read_owned(&f.project, |authority| {
                authority
                    .effect_receipt(&receipt_id)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .unwrap();
        let finished = f
            .controller
            .authority
            .read_owned(&f.project, |authority| {
                authority
                    .accept_progress(&f.change)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .unwrap();
        let ff = finished.step(AcceptStep::FastForwardDestination).unwrap();
        let expected_receipt = if mode == "applied" {
            ReceiptState::Settled
        } else {
            ReceiptState::Prepared
        };
        let expected_step = if mode == "applied" {
            AcceptStepState::Completed
        } else {
            AcceptStepState::Active
        };
        let unchanged_pending = pending_progress
            .step(AcceptStep::FastForwardDestination)
            .unwrap()
            .state
            == AcceptStepState::Active;
        let valid = target_check.is_err()
            && pending_result.is_err()
            && settlements == 0
            && pending_receipt.state == ReceiptState::Prepared
            && unchanged_pending
            && preserved
            && retry_target.is_ok()
            && if mode == "applied" {
                retry.is_ok() && retry_settlements == 1
            } else {
                retry.as_ref().is_err_and(|error| {
                    error
                        .as_error()
                        .to_string()
                        .contains("may have been applied and subsequently reset")
                }) && retry_settlements == 0
                    && receipt == pending_receipt
            }
            && receipt.state == expected_receipt
            && ff.state == expected_step
            && ff.receipt_id.as_ref() == Some(&receipt_id)
            && (mode != "applied" || ff.result.as_deref() == Some(commit.as_str()))
            && finished.presented_basis == original.presented_basis
            && test_git().resolve_ref(&f.source, "HEAD").unwrap() == head;
        observations.push((valid, format!("{mode}: target={target_check:?}; pending={pending_result:?}; settlements={settlements}; receipt={:?}; active={unchanged_pending}; preserved={preserved}; retry={retry:?}; final={:?}", pending_receipt.state, receipt.state)));
    }
    assert!(
        observations.iter().all(|(valid, _)| *valid),
        "{observations:#?}"
    );
}

#[test]
fn only_current_unprepared_commit_can_be_abandoned_without_a_receipt() {
    let f = QualificationFixture::new();
    f.controller
        .update_authority(&f.project, &f.change, &[], &[], |authority| {
            let change = authority
                .changes()
                .find(|item| item.id == f.change)
                .unwrap()
                .clone();
            let lease = authority.acquire_writer_lease(&f.project, "pending-commit")?;
            let mut progress = AcceptProgress::new(
                f.project.clone(),
                f.change.clone(),
                change.revision,
                "pending-plan".into(),
            );
            progress.presented_basis = Some(f.presented.clone());
            for step in &mut progress.steps {
                if step.step == AcceptStep::CommitWorktree {
                    continue;
                }
                let receipt = authority.prepare_change_effect(
                    format!("pending:{:?}", step.step).into(),
                    &lease,
                    &f.change,
                    format!("pending receipt {:?}", step.step),
                )?;
                step.receipt_id = Some(receipt.id);
            }
            assert!(can_abandon_prepared(&progress, |id| Ok(
                authority.effect_receipt(id)
            ))?);
            progress
                .presented_basis
                .as_mut()
                .unwrap()
                .final_commit_message = None;
            assert!(!can_abandon_prepared(&progress, |id| Ok(
                authority.effect_receipt(id)
            ))?);
            progress
                .presented_basis
                .as_mut()
                .unwrap()
                .final_commit_message = f.presented.final_commit_message.clone();
            progress.step_mut(AcceptStep::CommitWorktree).unwrap().state = AcceptStepState::Active;
            assert!(!can_abandon_prepared(&progress, |id| Ok(
                authority.effect_receipt(id)
            ))?);
            progress.step_mut(AcceptStep::CommitWorktree).unwrap().state = AcceptStepState::Pending;
            let archive = progress.step_mut(AcceptStep::ArchiveOpenSpec).unwrap();
            let archive_receipt = archive.receipt_id.clone().unwrap();
            archive.state = AcceptStepState::Failed;
            authority.settle_effect(
                &archive_receipt,
                &lease,
                sdable_core::authority::ReceiptState::Failed,
                Some("effect failed".into()),
            )?;
            assert!(
                !can_abandon_prepared(&progress, |id| Ok(authority.effect_receipt(id)))?,
                "a failed effect is not proof that no effect occurred"
            );
            authority.release_writer_lease(&lease)?;
            Ok(())
        })
        .unwrap();
}
