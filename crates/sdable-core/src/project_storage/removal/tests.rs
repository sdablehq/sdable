#![cfg(test)]
use super::*;
#[test]
fn partial_recursive_removal_resumes_without_activation_file() {
    let directory = tempfile::tempdir().unwrap();
    let project = crate::project_storage::tests::project(directory.path(), "partial");
    crate::project_storage::tests::activate(&project, "publication");
    let paths = ProjectDataPaths::for_project(&project).unwrap();
    let mut store = ProjectRemovalStore::open_or_create(directory.path()).unwrap();
    store.begin(&project, "remove").unwrap();
    let receipt = store.confirm_quiesced(&project.id, "remove").unwrap();
    store.advance(receipt, RemovalPhase::RemovingData).unwrap();
    fs::remove_file(&paths.activation).unwrap();
    drop(store);
    let mut store = ProjectRemovalStore::open_or_create(directory.path()).unwrap();
    assert_eq!(
        store.remove_data(&project.id, "remove").unwrap().phase,
        RemovalPhase::DataRemoved
    );
    assert!(!paths.root.exists());
}

#[test]
fn maintenance_read_preserves_original_receipt_and_rejects_inconsistent_identity() {
    let directory = tempfile::tempdir().unwrap();
    let project = crate::project_storage::tests::project(directory.path(), "pending");
    crate::project_storage::tests::activate(&project, "publication");
    let mut store = ProjectRemovalStore::open_or_create(directory.path()).unwrap();
    let receipt = store.begin(&project, "remove").unwrap();
    assert_eq!(
        pending_removals_for_maintenance(&store.db).unwrap(),
        vec![receipt]
    );
    store
        .db
        .execute("UPDATE project_removal_requests SET request_id='other'", [])
        .unwrap();
    assert!(pending_removals_for_maintenance(&store.db).is_err());
}
