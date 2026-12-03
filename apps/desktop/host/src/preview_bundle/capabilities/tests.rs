#![cfg(test)]
use super::*;
#[test]
fn bundle_declarations_control_expansion_and_invalid_material_fails() {
    let root = tempfile::tempdir().unwrap();
    assert!(!read(root.path()).unwrap().expand);
    for (source, expected) in [
        (
            include_str!("../../../../../../previews/web/native/preview-capabilities.json"),
            true,
        ),
        (
            include_str!("../../../../../../previews/tauri/src/preview-capabilities.json"),
            false,
        ),
    ] {
        fs::write(root.path().join("preview-capabilities.json"), source).unwrap();
        assert_eq!(read(root.path()).unwrap().expand, expected);
    }
    fs::write(
        root.path().join("preview-capabilities.json"),
        r#"{"expand":"true"}"#,
    )
    .unwrap();
    let invalid = read(root.path()).unwrap_err();
    assert!(invalid.find_source::<serde_json::Error>().is_some());
    fs::write(
        root.path().join("preview-capabilities.json"),
        r#"{"expand":true}"#,
    )
    .unwrap();
    let recovered = read(root.path()).unwrap();
    let persisted = serde_json::to_vec(&recovered).unwrap();
    let reloaded: PreviewCapabilities = serde_json::from_slice(&persisted).unwrap();
    assert!(reloaded.expand);
}
