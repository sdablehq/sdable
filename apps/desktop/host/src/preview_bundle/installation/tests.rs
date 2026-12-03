#![cfg(test)]
use super::*;

fn registry() -> (tempfile::TempDir, PreviewBundleRegistry) {
    let temp = tempfile::tempdir().unwrap();
    let registry = PreviewBundleRegistry::new(temp.path().join("bundles"), None, String::new());
    (temp, registry)
}

fn material(registry: &PreviewBundleRegistry, version: &str, digest_byte: char) -> Material {
    let id = PreviewBundleId::Web;
    let directory = registry.bundle_dir(id, version);
    fs::create_dir_all(&directory).unwrap();
    let digest = digest_byte.to_string().repeat(64);
    let manifest = InstalledManifest {
        service_protocol: service::ServiceBundleProtocol::CURRENT,
        protocol_version: id.protocol_version(),
        id: id.as_str().into(),
        version: version.into(),
        entry: "provider.mjs".into(),
        sha256: digest.clone(),
    };
    fs::write(
        directory.join("manifest.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    fs::write(directory.join("provider.mjs"), b"export {};").unwrap();
    Material {
        version: version.into(),
        digest,
    }
}

fn node() -> sdable_core::node_runtime::NodeRuntimeStatus {
    sdable_core::node_runtime::NodeRuntimeStatus {
        available: true,
        supported: true,
        command: Some("/managed/node".into()),
        version: Some("v24.15.0".into()),
        minimum_version: "20.19.0".into(),
        source: Some("test".into()),
        npm: None,
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
fn upgrade_checks_usage_before_and_inside_the_existing_material_lock() {
    tauri::async_runtime::block_on(async {
        let (_temp, registry) = registry();
        let mut checks = 0;
        let result = registry
            .upgrade(PreviewBundleId::Web, &node(), |_| {
                checks += 1;
                Ok(())
            })
            .await;
        assert!(result.is_err());
        assert_eq!(checks, 2);

        let _running_use = registry.service_guard(false).unwrap();
        checks = 0;
        assert!(registry
            .upgrade(PreviewBundleId::Web, &node(), |_| {
                checks += 1;
                Ok(())
            })
            .await
            .is_err());
        assert_eq!(checks, 1);
    });
}

#[test]
fn unregistered_material_is_not_imported_and_does_not_change_active_selection() {
    let (_temp, registry) = registry();
    let id = PreviewBundleId::Web;
    let active = material(&registry, "1.1.0", 'b');
    let manifest = registry.bundle_dir(id, &active.version).join("manifest.json");
    let before = fs::read(&manifest).unwrap();

    assert!(prepare_installations(&registry.root).is_err());
    assert!(registry.installed_manifest(id).unwrap().is_none());
    assert!(registry.begin_material_operation(id, active.clone()).is_err());
    assert!(!record_path(&registry.root, id).exists());
    assert_eq!(fs::read(&manifest).unwrap(), before);

    create_record(
        &registry.root,
        id,
        InstallRecord {
            active: Some(active),
            ..Default::default()
        },
    )
    .unwrap();
    material(&registry, "2.0.0", 'c');
    prepare_installations(&registry.root).unwrap();
    assert_eq!(
        sdable_core::managed_storage::read_envelope_header(&record_path(&registry.root, id))
            .unwrap()
            .schema_version,
        1
    );
    assert_eq!(
        registry.installed_manifest(id).unwrap().unwrap().version,
        "1.1.0"
    );
}

fn installed(registry: &PreviewBundleRegistry) -> Material {
    let id = PreviewBundleId::Web;
    let active = material(registry, "1.0.0", 'a');
    create_record(
        &registry.root,
        id,
        InstallRecord {
            active: Some(active.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    active
}

#[test]
fn damaged_installation_record_does_not_fall_back_to_directory_selection() {
    let (_temp, registry) = registry();
    installed(&registry);
    prepare_installations(&registry.root).unwrap();
    fs::write(record_path(&registry.root, PreviewBundleId::Web), b"{}").unwrap();
    material(&registry, "2.0.0", 'b');
    assert!(registry.installed_manifest(PreviewBundleId::Web).is_err());
    assert!(prepare_installations(&registry.root).is_err());
    assert!(registry.bundle_dir(PreviewBundleId::Web, "1.0.0").exists());
    assert!(registry.bundle_dir(PreviewBundleId::Web, "2.0.0").exists());
}

#[test]
fn precommit_recovery_keeps_old_activity_and_cleans_only_its_candidate() {
    let (_temp, registry) = registry();
    installed(&registry);
    prepare_installations(&registry.root).unwrap();
    let candidate = Material {
        version: "1.1.0".into(),
        digest: "b".repeat(64),
    };
    let operation = registry
        .begin_material_operation(PreviewBundleId::Web, candidate)
        .unwrap();
    material(&registry, "1.1.0", 'b');
    registry.recover_installation(PreviewBundleId::Web).unwrap();
    let record = registry
        .install_record(PreviewBundleId::Web)
        .unwrap()
        .unwrap();
    assert_eq!(record.active.unwrap().version, "1.0.0");
    assert!(record.operation.is_none());
    assert!(!registry.bundle_dir(PreviewBundleId::Web, "1.1.0").exists());
    assert!(registry.bundle_dir(PreviewBundleId::Web, "1.0.0").exists());
    assert!(!registry
        .bundle_root(PreviewBundleId::Web)
        .join(format!(".retired-{}-1.1.0", operation.request_id))
        .exists());
}

#[test]
fn committed_new_material_remains_active_while_old_retirement_is_retryable() {
    let (_temp, registry) = registry();
    let old = installed(&registry);
    prepare_installations(&registry.root).unwrap();
    let candidate = Material {
        version: "1.1.0".into(),
        digest: "b".repeat(64),
    };
    let operation = registry
        .begin_material_operation(PreviewBundleId::Web, candidate)
        .unwrap();
    material(&registry, "1.1.0", 'b');
    registry
        .commit_material_operation(PreviewBundleId::Web, &operation)
        .unwrap();
    fs::write(
        registry
            .bundle_dir(PreviewBundleId::Web, &old.version)
            .join("manifest.json"),
        b"{}",
    )
    .unwrap();
    assert!(registry.recover_installation(PreviewBundleId::Web).is_err());
    assert_eq!(
        registry
            .installed_manifest(PreviewBundleId::Web)
            .unwrap()
            .unwrap()
            .version,
        "1.1.0"
    );
    assert!(registry
        .installation_operation(PreviewBundleId::Web)
        .1
        .is_some());
    let old_manifest = InstalledManifest {
        service_protocol: service::ServiceBundleProtocol::CURRENT,
        protocol_version: PreviewBundleId::Web.protocol_version(),
        id: "web".into(),
        version: old.version.clone(),
        entry: "provider.mjs".into(),
        sha256: old.digest,
    };
    fs::write(
        registry
            .bundle_dir(PreviewBundleId::Web, "1.0.0")
            .join("manifest.json"),
        serde_json::to_vec(&old_manifest).unwrap(),
    )
    .unwrap();
    registry.recover_installation(PreviewBundleId::Web).unwrap();
    assert!(!registry.bundle_dir(PreviewBundleId::Web, "1.0.0").exists());
    assert!(registry
        .installation_operation(PreviewBundleId::Web)
        .1
        .is_none());
}
