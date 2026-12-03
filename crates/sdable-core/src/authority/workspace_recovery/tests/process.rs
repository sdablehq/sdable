#![cfg(test)]
use super::*;

#[test]
fn legacy_unknown_process_cannot_be_cleared_settled_or_abandoned() {
    let (mut store, project, change, basis, lease) = fixture();
    let original = store
        .prepare_change_effect(
            "legacy-prepare".to_owned().into(),
            &lease,
            &change.id,
            basis.effect_description(),
        )
        .unwrap();
    assert!(WorkspaceRecoveryBasis::recorded_process(&original).is_err());
    assert!(
        store
            .record_workspace_recovery_process(
                &project,
                &change.id,
                &original.id,
                &lease,
                None,
                None,
            )
            .is_err()
    );
    assert!(
        store
            .settle_change_effect(
                &original.id,
                &lease,
                &change.id,
                ReceiptState::Settled,
                Some(basis.effect_description()),
            )
            .is_err()
    );
    assert!(
        store
            .abandon_workspace_recovery(&project, &change.id, &original.id, &basis, &lease,)
            .is_err()
    );
    assert_eq!(store.effect_receipt(&original.id).unwrap(), original);
    assert_eq!(
        store
            .pending_workspace_recovery(&project, &change.id)
            .unwrap(),
        Some((original, basis))
    );
}
