#![cfg(test)]
use super::*;
use sdable_core::{
    acceptance::{AcceptProgress, AcceptStep, AcceptStepState},
    authority::{ChangeId, ReceiptId},
};

fn progress() -> AcceptProgress {
    AcceptProgress::new(
        ProjectId::from("project".to_string()),
        ChangeId::from("change".to_string()),
        7,
        "original-accept".into(),
    )
}

#[test]
fn failed_step_without_original_receipt_cannot_be_replaced() {
    let mut original = progress();
    let step = original.step_mut(AcceptStep::CleanupWorktree).unwrap();
    step.state = AcceptStepState::Failed;
    step.receipt_id = Some(ReceiptId::from("unknown".to_string()));
    let snapshot = original.clone();
    assert!(
        super::super::acceptance_effects::require_settled_failed_receipts(&original, |_| Ok(None))
            .is_err()
    );
    assert_eq!(original, snapshot);
}

#[test]
fn before_material_effect_drift_rejects_original_review_basis() {
    let progress = progress();
    verify_pre_effect_review_basis(&progress, || Ok(())).unwrap();
    let error =
        verify_pre_effect_review_basis(&progress, || Err("Accept review input changed".into()))
            .unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("Accept review input changed")
    );
}

#[test]
fn interrupted_archive_or_commit_resumes_saved_plan_without_rechecking_mutated_material() {
    for step in [AcceptStep::ArchiveOpenSpec, AcceptStep::CommitWorktree] {
        for state in [
            AcceptStepState::Active,
            AcceptStepState::Failed,
            AcceptStepState::Completed,
        ] {
            let mut progress = progress();
            let item = progress.step_mut(step).unwrap();
            item.state = state;
            item.receipt_id = Some(ReceiptId::from("material-effect".to_string()));
            verify_pre_effect_review_basis(&progress, || {
                panic!("Accept's own effect changed the material fingerprint")
            })
            .unwrap();
        }
    }
    let mut missing_receipt = progress();
    missing_receipt
        .step_mut(AcceptStep::CommitWorktree)
        .unwrap()
        .state = AcceptStepState::Completed;
    assert!(verify_pre_effect_review_basis(&missing_receipt, || Ok(())).is_err());
}
