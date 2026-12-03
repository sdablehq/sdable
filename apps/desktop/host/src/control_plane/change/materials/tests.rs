#![cfg(test)]
use super::*;
#[test]
fn collection_preserves_other_references_and_removes_orphans() {
    let root = tempfile::tempdir().unwrap();
    let keep = sdable_core::evidence::resources::retain(root.path(), "data:image/png;base64,AQID")
        .unwrap();
    let remove =
        sdable_core::evidence::resources::retain(root.path(), "data:image/png;base64,BAUG")
            .unwrap();
    collect_unreferenced(root.path(), &BTreeSet::from([keep.clone()])).unwrap();
    assert!(sdable_core::evidence::resources::read(&keep).is_ok());
    assert!(sdable_core::evidence::resources::read(&remove).is_err());
    collect_unreferenced(root.path(), &BTreeSet::from([keep])).unwrap();
}
#[test]
fn original_publication_is_protected_until_metadata_admission_and_close_fences_old_handles() {
    let registry = Arc::new(ProjectMaterials::default());
    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("p".to_string());
    registry
        .register(&project, root.path().to_path_buf())
        .unwrap();
    let old = registry.entry(&project).unwrap();
    let publication = registry.lock(&project).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = registry.clone();
    let p = project.clone();
    let thread = std::thread::spawn(move || {
        let _gc = worker.lock(&p).unwrap();
        tx.send(()).unwrap();
    });
    assert!(
        rx.recv_timeout(std::time::Duration::from_millis(50))
            .is_err()
    );
    drop(publication);
    rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap();
    thread.join().unwrap();
    registry.remove(&project).unwrap();
    assert!(old.lock().is_none());
    assert!(registry.lock(&project).is_err());
}
