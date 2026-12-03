#![cfg(test)]
use super::*;
#[test]
fn historical_manifests_without_materials_remain_unavailable() {
    let root = tempfile::tempdir().unwrap();
    let registry = PreviewBundleRegistry::new(root.path().to_path_buf(), None, String::new());
    assert!(
        !registry
            .configuration_material_available(PreviewBundleId::Tauri, None)
            .unwrap()
    );
    let old = root.path().join("tauri/1.1.12");
    fs::create_dir_all(&old).unwrap();
    let manifest = |version: &str| {
        serde_json::to_vec(&InstalledManifest {
            service_protocol: service::ServiceBundleProtocol::CURRENT,
            protocol_version: PREVIEW_BUNDLE_PROTOCOL_VERSION,
            id: "tauri".into(),
            version: version.into(),
            entry: "preview-tauri/provider.mjs".into(),
            sha256: "b".repeat(64),
        })
        .unwrap()
    };
    fs::write(old.join("manifest.json"), manifest("1.1.12")).unwrap();
    assert!(prepare_installations(&registry.root).is_err());
    assert!(
        !registry
            .configuration_material_available(PreviewBundleId::Tauri, None)
            .unwrap()
    );
    assert!(
        !registry
            .configuration_material_available(PreviewBundleId::Tauri, Some("1.1.12"))
            .unwrap()
    );
    assert!(
        !registry
            .configuration_material_available(PreviewBundleId::Tauri, Some("3.0.0"))
            .unwrap()
    );
    assert_eq!(
        fs::read(old.join("manifest.json")).unwrap(),
        manifest("1.1.12")
    );
    assert!(!old.join("bundle-materials.json").exists());
    assert!(registry.service_reference(PreviewBundleId::Tauri).is_err());
}
