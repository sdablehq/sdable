#![cfg(test)]
use super::*;
use crate::git::{checkout_snapshot, leave_clean_pending_pick};

#[test]
fn clean_pending_target_blocks_first_admission_and_prepared_safe_drift() {
    let initial = QualificationFixture::new();
    let eligible_before = initial.read().eligible;
    leave_clean_pending_pick(&initial.source);
    let before = checkout_snapshot(&initial.source);
    let pending = initial.try_read();
    let preserved = checkout_snapshot(&initial.source) == before;
    git(&initial.source, &["cherry-pick", "--quit"]);
    let resumed = initial.try_read();

    let recovery = stale_prepared_fixture();
    fs::write(recovery.source.join("target-advanced"), "new target").unwrap();
    commit(&recovery.source);
    let drift_before = recovery.read().eligible;
    let progress_before = recovery
        .controller
        .authority
        .read_owned(&recovery.project, |authority| {
            authority.accept_progress(&recovery.change)
        })
        .unwrap()
        .unwrap();
    leave_clean_pending_pick(&recovery.source);
    let before_drift = checkout_snapshot(&recovery.source);
    let pending_drift = recovery.try_read();
    let drift_preserved = checkout_snapshot(&recovery.source) == before_drift;
    git(&recovery.source, &["cherry-pick", "--quit"]);
    let resumed_drift = recovery.try_read();
    let (progress_after, receipts_untouched) = recovery
        .controller
        .authority
        .read_owned(&recovery.project, |authority| {
            let progress_after = authority
                .accept_progress(&recovery.change)
                .unwrap()
                .unwrap();
            let receipts_untouched = progress_before.steps.iter().all(|step| {
                authority
                    .effect_receipt(step.receipt_id.as_ref().unwrap())
                    .unwrap()
                    .unwrap()
                    .state
                    == sdable_core::authority::ReceiptState::Prepared
            });
            Ok((progress_after, receipts_untouched))
        })
        .unwrap();
    let blocked = pending.as_ref().map_or(true, |report| !report.eligible);
    let blocked_drift = pending_drift
        .as_ref()
        .map_or(true, |report| !report.eligible);
    assert!(
        eligible_before
            && drift_before
            && blocked
            && blocked_drift
            && preserved
            && drift_preserved
            && resumed.as_ref().is_ok_and(|report| report.eligible)
            && resumed_drift.as_ref().is_ok_and(|report| report.eligible)
            && progress_before.presented_basis == progress_after.presented_basis
            && receipts_untouched,
        "initial eligible={eligible_before}; pending={pending:?}; retry={resumed:?}; drift eligible={drift_before}; pending drift={pending_drift:?}; retry drift={resumed_drift:?}; preserved={preserved}/{drift_preserved}; receipts={receipts_untouched}"
    );
}
