#![cfg(test)]
use super::*;

#[test]
fn declared_materials_validate_identity_version_paths_and_presence() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path();
    let entry = "service-bundle/entry.mjs";
    fs::create_dir(directory.join("service-bundle")).unwrap();
    fs::write(directory.join(entry), "export {};").unwrap();
    assert!(validate(directory, PreviewBundleId::Web, entry).is_err());
    let valid =
        serde_json::json!({"schemaVersion":1,"id":"web","entry":entry,"requiredFiles":[entry]});
    let write = |value: &serde_json::Value| {
        fs::write(
            directory.join("bundle-materials.json"),
            serde_json::to_vec(value).unwrap(),
        )
        .unwrap()
    };
    write(&valid);
    validate(directory, PreviewBundleId::Web, entry).unwrap();
    for (field, value) in [
        ("schemaVersion", serde_json::json!(2)),
        ("id", serde_json::json!("tauri")),
        ("entry", serde_json::json!("different.mjs")),
        ("requiredFiles", serde_json::json!([entry, "../escape"])),
        ("requiredFiles", serde_json::json!([entry, "/absolute"])),
        ("requiredFiles", serde_json::json!([entry, "missing.mjs"])),
        ("requiredFiles", serde_json::json!([])),
    ] {
        let mut invalid = valid.clone();
        invalid[field] = value;
        write(&invalid);
        assert!(
            validate(directory, PreviewBundleId::Web, entry).is_err(),
            "{invalid}"
        );
    }
    write(&valid);
    fs::remove_file(directory.join(entry)).unwrap();
    assert!(validate(directory, PreviewBundleId::Web, entry).is_err());
}

#[test]
fn materials_failure_retains_identity_through_diagnostic_and_command_consumers() {
    let root = tempfile::tempdir().unwrap();
    let failure = validate(root.path(), PreviewBundleId::Web, "entry.mjs").unwrap_err();
    let identity = failure.0.error_id().unwrap().to_owned();
    assert_eq!(failure.0.code.get(), 50521);
    let snapshot = crate::response::diagnostic("check_preview_bundles", failure);
    let restored = crate::response::error_from_response(&snapshot).unwrap();
    assert_eq!(restored.error_id(), Some(identity.as_str()));
    let command = crate::response::transport_error(
        sdable_core::error::ErrorScope::named("install_preview_bundle"),
        restored,
    );
    assert_eq!(command.error_id(), Some(identity.as_str()));
    assert_eq!(command.code.get(), 50521);
}

#[test]
fn tauri_materials_validate_without_a_bundled_driver() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let entry = "preview-tauri/provider.mjs";
    fs::create_dir(root.join("preview-tauri")).unwrap();
    fs::write(root.join(entry), "fixture").unwrap();
    let material = serde_json::json!({"schemaVersion":1,"id":"tauri","entry":entry,"requiredFiles":[entry]});
    fs::write(root.join("bundle-materials.json"), material.to_string()).unwrap();
    validate(root, PreviewBundleId::Tauri, entry).unwrap();
}
