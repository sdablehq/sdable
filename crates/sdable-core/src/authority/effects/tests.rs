#![cfg(test)]
use super::*;
use crate::authority_storage::AuthorityRepository;

#[test]
fn reacquiring_same_holder_fences_old_release_and_settlement_without_losing_recovery() {
    let mut store = AuthorityStore::default();
    let project = ProjectId::from("writer-project".to_string());
    let old = store
        .acquire_writer_lease(&project, "desktop-accept")
        .unwrap();
    let receipt = store
        .prepare_effect(
            CommandId::from("effect".to_string()),
            &old,
            "integration".into(),
        )
        .unwrap();
    store.release_writer_lease(&old).unwrap();
    let current = store
        .acquire_writer_lease(&project, "desktop-accept")
        .unwrap();
    assert_ne!(old, current);
    assert!(matches!(
        store.release_writer_lease(&old),
        Err(AuthorityError::StaleLease)
    ));
    assert!(matches!(
        store.settle_effect(
            &receipt.id,
            &old,
            ReceiptState::Settled,
            Some("late result".into()),
        ),
        Err(AuthorityError::StaleLease)
    ));
    assert!(store.lease_is_current(&current));
    assert_eq!(
        store.effect_receipt(&receipt.id).unwrap().state,
        ReceiptState::Prepared
    );
    let recovered = store
        .settle_effect(
            &receipt.id,
            &current,
            ReceiptState::Settled,
            Some("confirmed by recovery".into()),
        )
        .unwrap();
    assert_eq!(recovered.state, ReceiptState::Settled);
    assert_eq!(recovered.lease, old);
    assert!(store.lease_is_current(&current));
}

#[test]
fn persisted_reacquisition_and_restart_fence_old_owners_and_recover_original_receipt() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("authority.sqlite3");
    let project = ProjectId::from("persisted-writer".to_string());
    let mut repo = AuthorityRepository::create_project(&path, &project).unwrap();
    let old = repo
        .acquire_writer_lease(&project, "desktop-accept")
        .unwrap();
    let receipt = repo
        .update_project_effects(&project, &[], &[], |store| {
            store
                .prepare_effect(
                    CommandId::from("effect".to_string()),
                    &old,
                    "integration".into(),
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    repo.release_writer_lease(&old).unwrap();
    drop(repo);
    let mut repo = AuthorityRepository::open(&path).unwrap();
    let second = repo
        .acquire_writer_lease(&project, "desktop-accept")
        .unwrap();
    assert_ne!(old, second);
    assert!(repo.release_writer_lease(&old).is_err());
    assert_eq!(
        repo.current_writer_lease(&project).unwrap(),
        Some(second.clone())
    );
    drop(repo);
    let mut repo = AuthorityRepository::open(&path).unwrap();
    repo.recover_after_restart().unwrap();
    assert!(repo.current_writer_lease(&project).unwrap().is_none());
    let recovery = repo
        .acquire_writer_lease(&project, "desktop-accept")
        .unwrap();
    assert_ne!(recovery, second);
    let settle = |store: &mut AuthorityStore, lease: &WriterLease| {
        store
            .settle_effect(
                &receipt.id,
                lease,
                ReceiptState::Settled,
                Some("confirmed".into()),
            )
            .map_err(crate::error::ErrorInput::from)
    };
    assert!(
        repo.update_project_effects(&project, &[], &[receipt.id.clone()], |store| settle(
            store, &second
        ))
        .is_err()
    );
    assert_eq!(
        repo.current_writer_lease(&project).unwrap(),
        Some(recovery.clone())
    );
    repo.update_project_effects(&project, &[], &[receipt.id.clone()], |store| {
        settle(store, &recovery)
    })
    .unwrap();
    assert_eq!(
        repo.effect_receipt(&receipt.id).unwrap().unwrap().state,
        ReceiptState::Settled
    );
}
