#![cfg(test)]
use super::*;

#[test]
fn inspection_needs_no_node_configuration_or_installed_bundle() {
    let root = tempfile::tempdir().unwrap();
    let roots = BTreeSet::from([root.path().join("runtime")]);
    assert_eq!(inspect_roots(&roots).unwrap()["status"], "ready");
    let directory = root.path().join("runtime/attempts/attempt::web");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("process.json"), b"{\"unknown\":true}").unwrap();
    let before = std::fs::read(directory.join("process.json")).unwrap();
    let inspection = inspect_roots(&roots).unwrap();
    assert_eq!(inspection["status"], "blocked");
    assert_eq!(
        std::fs::read(directory.join("process.json")).unwrap(),
        before
    );
    assert!(!directory.join("resource-owner.json").exists());
}
