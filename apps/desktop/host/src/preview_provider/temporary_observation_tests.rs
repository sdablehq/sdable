#![cfg(test)]
#[test]
fn retention_keeps_registered_material_and_recent_observations() {
    let root = tempfile::tempdir().unwrap();
    for name in [
        "observation-001.png",
        "observation-002.png",
        "capture-001.png",
    ] {
        std::fs::write(root.path().join(name), b"image").unwrap();
    }
    super::retain_recent_observations(root.path(), 1).unwrap();
    assert!(!root.path().join("observation-001.png").exists());
    assert!(root.path().join("observation-002.png").exists());
    assert!(root.path().join("capture-001.png").exists());
}
