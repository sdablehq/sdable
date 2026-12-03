#![cfg(test)]
use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use ed25519_dalek::{Signer, SigningKey};
use flate2::{Compression, write::GzEncoder};
use sha2::{Digest, Sha256};
use std::fs::File;
use tar::{Builder, Header};

fn supported_node() -> sdable_core::node_runtime::NodeRuntimeStatus {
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

fn write_installed_version(registry: &PreviewBundleRegistry, id: PreviewBundleId, version: &str) {
    let directory = registry.bundle_root(id).join(version);
    write_version_directory(&directory, id, version);
}

fn write_version_directory(directory: &Path, id: PreviewBundleId, version: &str) {
    fs::create_dir_all(&directory).unwrap();
    fs::create_dir_all(directory.join("preview-tauri")).unwrap();
    fs::create_dir_all(directory.join("service-bundle")).unwrap();
    fs::write(directory.join("service-bundle/entry.mjs"), "export {};").unwrap();
    fs::write(
        directory.join("service-bundle/bundle-writer-lock"),
        "holder",
    )
    .unwrap();
    fs::write(
        directory.join("service-bundle/protocol.json"),
        r#"{"protocolVersion":1,"resourceProtocolVersion":1}"#,
    )
    .unwrap();
    fs::write(
        directory.join("preview-tauri/provider.mjs"),
        "export default {};",
    )
    .unwrap();
    fs::write(directory.join("service-bundle/entry.mjs"), "export {};").unwrap();
    fs::write(directory.join("preview-tauri/integration"), "planner").unwrap();
    fs::write(directory.join("preview-tauri/cua-driver"), "native-adapter").unwrap();
    for module in ["cua-computer.mjs", "cua-sdk.mjs", "worker.mjs"] {
        fs::write(directory.join("preview-tauri").join(module), "export {};").unwrap();
    }
    fs::write(
        directory.join("preview-tauri/application-identity.mjs"),
        "identity",
    )
    .unwrap();
    fs::write(
        directory.join("preview-tauri/process-path"),
        "native-identity",
    )
    .unwrap();
    fs::write(
        directory.join("bundle-materials.json"),
        serde_json::to_vec(&serde_json::json!({
            "schemaVersion": 1, "id": id.as_str(), "entry": "preview-tauri/provider.mjs",
            "requiredFiles": ["preview-tauri/provider.mjs", "service-bundle/entry.mjs",
                "service-bundle/protocol.json", "service-bundle/bundle-writer-lock"]
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        directory.join("manifest.json"),
        serde_json::to_vec_pretty(&InstalledManifest {
            service_protocol: service::ServiceBundleProtocol::CURRENT,
            protocol_version: id.protocol_version(),
            id: id.as_str().into(),
            version: version.into(),
            entry: "preview-tauri/provider.mjs".into(),
            sha256: "0".repeat(64),
        })
        .unwrap(),
    )
    .unwrap();
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
fn install_obeys_the_existing_service_use_os_guard() {
    tauri::async_runtime::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let registry = PreviewBundleRegistry::for_test(
            directory.path().join("installed"),
            None,
            String::new(),
        );
        let _service_use = registry.service_guard(false).unwrap();
        assert!(
            registry
                .install(PreviewBundleId::Tauri, &supported_node())
                .await
                .unwrap_err()
                .as_error()
                .to_string()
                .contains("Bundle operation is in progress")
        );
        assert!(!registry.has_installed_material(PreviewBundleId::Tauri));
    });
}

#[test]
fn old_service_protocol_is_rejected_before_material_can_run() {
    let directory = tempfile::tempdir().unwrap();
    let registry =
        PreviewBundleRegistry::for_test(directory.path().join("installed"), None, String::new());
    write_installed_version(&registry, PreviewBundleId::Tauri, "0.1.1");
    PreviewBundleRegistry::seed_test_installation(
        &registry.root,
        PreviewBundleId::Tauri,
        "0.1.1",
        &[],
        &"0".repeat(64),
    );
    let directory = registry.bundle_dir(PreviewBundleId::Tauri, "0.1.1");
    let path = directory.join("manifest.json");
    let current: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for obsolete in [
        serde_json::json!({"protocolVersion": 2, "resourceProtocolVersion": 1}),
        serde_json::json!({"protocolVersion": 1, "resourceProtocolVersion": 2}),
    ] {
        fs::write(
            directory.join("service-bundle/protocol.json"),
            obsolete.to_string(),
        )
        .unwrap();
        assert!(service::validate_service_protocol(&directory).is_err());
        let mut installed = current.clone();
        installed["serviceProtocol"] = obsolete;
        fs::write(&path, installed.to_string()).unwrap();
        assert!(registry.service_reference(PreviewBundleId::Tauri).is_err());
    }
    let mut historical = current;
    historical
        .as_object_mut()
        .unwrap()
        .remove("serviceProtocol");
    fs::write(path, historical.to_string()).unwrap();
    assert!(registry.entry(PreviewBundleId::Tauri).is_err());
}

#[test]
fn immutable_publication_never_reuses_a_staging_name_or_overwrites_a_version() {
    let directory = tempfile::tempdir().unwrap();
    let registry =
        PreviewBundleRegistry::for_test(directory.path().join("installed"), None, String::new());
    let parent = registry.bundle_root(PreviewBundleId::Tauri);
    fs::create_dir_all(&parent).unwrap();
    let first = tempfile::Builder::new()
        .prefix(".staging-")
        .tempdir_in(&parent)
        .unwrap();
    let second = tempfile::Builder::new()
        .prefix(".staging-")
        .tempdir_in(&parent)
        .unwrap();
    assert_ne!(first.path(), second.path());
    let destination = registry.bundle_dir(PreviewBundleId::Tauri, "0.1.1");
    write_version_directory(&destination, PreviewBundleId::Tauri, "0.1.1");
    write_version_directory(second.path(), PreviewBundleId::Tauri, "0.1.1");
    let old = fs::read(destination.join("manifest.json")).unwrap();
    assert!(
        crate::managed_component_delivery::publish_staged_with(
            second.path(),
            &destination,
            || Ok(()),
            || Ok(())
        )
        .unwrap_err()
        .as_error()
        .to_string()
        .contains("cannot be overwritten")
    );
    assert_eq!(fs::read(destination.join("manifest.json")).unwrap(), old);
    assert!(first.path().is_dir() && second.path().is_dir());
}

#[test]
fn immutable_publication_preserves_old_version_before_rename_and_reopens_after_uncertainty() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("installed");
    let registry = PreviewBundleRegistry::for_test(root.clone(), None, String::new());
    write_installed_version(&registry, PreviewBundleId::Tauri, "0.0.9");
    PreviewBundleRegistry::seed_test_installation(
        &registry.root,
        PreviewBundleId::Tauri,
        "0.0.9",
        &[],
        &"0".repeat(64),
    );
    let parent = registry.bundle_root(PreviewBundleId::Tauri);
    let staging = tempfile::Builder::new()
        .prefix(".staging-")
        .tempdir_in(&parent)
        .unwrap();
    write_version_directory(staging.path(), PreviewBundleId::Tauri, "0.1.1");
    let destination = registry.bundle_dir(PreviewBundleId::Tauri, "0.1.1");
    let before = crate::managed_component_delivery::publish_staged_with(
        staging.path(),
        &destination,
        || Err("injected pre-rename failure".into()),
        || Ok(()),
    );
    assert!(
        before
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("pre-rename")
    );
    assert!(!destination.exists());
    assert_eq!(
        registry.entry(PreviewBundleId::Tauri).unwrap(),
        registry
            .bundle_dir(PreviewBundleId::Tauri, "0.0.9")
            .join("preview-tauri/provider.mjs")
    );

    let after = crate::managed_component_delivery::publish_staged_with(
        staging.path(),
        &destination,
        || Ok(()),
        || Err("injected parent sync failure".into()),
    );
    assert!(
        after
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("commit uncertain")
    );
    assert!(destination.join("manifest.json").is_file());
    assert!(
        registry
            .bundle_dir(PreviewBundleId::Tauri, "0.0.9")
            .is_dir()
    );
    let reopened = PreviewBundleRegistry::for_test(root, None, String::new());
    assert_eq!(
        reopened.entry(PreviewBundleId::Tauri).unwrap(),
        reopened
            .bundle_dir(PreviewBundleId::Tauri, "0.0.9")
            .join("preview-tauri/provider.mjs")
    );
    assert!(
        crate::managed_component_delivery::publish_staged_with(
            staging.path(),
            &destination,
            || Ok(()),
            || Ok(())
        )
        .unwrap_err()
        .as_error()
        .to_string()
        .contains("cannot be overwritten")
    );
}

#[test]
fn stable_versions_are_compared_without_treating_mismatch_as_upgrade() {
    assert_eq!(
        compare_bundle_versions("1.2.9", "1.10.0").unwrap(),
        std::cmp::Ordering::Less
    );
    assert_eq!(
        compare_bundle_versions("2.0.0", "1.10.0").unwrap(),
        std::cmp::Ordering::Greater
    );
    assert!(compare_bundle_versions("1.0.0-beta", "1.0.0").is_err());
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
fn signed_catalog_controls_candidate_refresh_upgrade_and_uninstall() {
    tauri::async_runtime::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let artifact = directory.path().join("tauri.tar.gz");
        let file = File::create(&artifact).unwrap();
        let mut builder = tar::Builder::new(GzEncoder::new(file, Compression::default()));
        append(
            &mut builder,
            "preview-tauri/application-identity.mjs",
            b"export {};",
            0o644,
        );
        append(
            &mut builder,
            "preview-tauri/process-path",
            b"native-identity",
            0o755,
        );
        append(
            &mut builder,
            "preview-tauri/provider.mjs",
            b"export default {};\n",
            0o644,
        );
        append(
            &mut builder,
            "preview-tauri/integration",
            b"planner\n",
            0o755,
        );
        append(
            &mut builder,
            "service-bundle/entry.mjs",
            b"export {};\n",
            0o644,
        );
        append(
            &mut builder,
            "service-bundle/bundle-writer-lock",
            b"holder\n",
            0o755,
        );
        for path in &["service-bundle/protocol.json"] {
            let contents: &[u8] = if *path == "service-bundle/protocol.json" {
                br#"{"protocolVersion":1,"resourceProtocolVersion":1}"#
            } else {
                b"export {};\n"
            };
            append(&mut builder, path, contents, 0o644);
        }
        append(
            &mut builder,
            "preview-tauri/cua-driver",
            b"native-adapter\n",
            0o755,
        );
        for module in ["cua-computer.mjs", "cua-sdk.mjs", "worker.mjs"] {
            append(
                &mut builder,
                &format!("preview-tauri/{module}"),
                b"export {};\n",
                0o644,
            );
        }
        append(
            &mut builder,
            "bundle-materials.json",
            &serde_json::to_vec(&serde_json::json!({
                "schemaVersion": 1, "id": "tauri", "entry": "preview-tauri/provider.mjs",
                "requiredFiles": ["preview-tauri/provider.mjs", "service-bundle/entry.mjs",
                    "service-bundle/protocol.json", "service-bundle/bundle-writer-lock",
                    "preview-tauri/worker.mjs"]
            }))
            .unwrap(),
            0o644,
        );
        builder.into_inner().unwrap().finish().unwrap();
        let bytes = fs::read(&artifact).unwrap();
        let key = SigningKey::from_bytes(&[9_u8; 32]);
        let mut bundle = RemoteBundle {
            id: "tauri".into(),
            version: "0.1.1".into(),
            protocol_version: PREVIEW_BUNDLE_PROTOCOL_VERSION,
            platform: if std::env::consts::OS == "macos" {
                "darwin".into()
            } else {
                std::env::consts::OS.into()
            },
            arch: std::env::consts::ARCH.into(),
            url: "tauri.tar.gz".into(),
            size_bytes: bytes.len() as u64,
            sha256: format!("{:x}", Sha256::digest(&bytes)),
            signature: String::new(),
            entry: "preview-tauri/provider.mjs".into(),
        };
        bundle.signature = BASE64.encode(key.sign(signing_payload(&bundle).as_bytes()).to_bytes());
        let catalog_path = directory.path().join("catalog-v1.json");
        let write_catalog = |bundles: Vec<RemoteBundle>| {
            fs::write(
                &catalog_path,
                serde_json::to_vec_pretty(
                    &serde_json::json!({ "schemaVersion": 1, "bundles": bundles }),
                )
                .unwrap(),
            )
            .unwrap();
        };
        write_catalog(vec![bundle.clone()]);
        let registry = PreviewBundleRegistry::for_test(
            directory.path().join("installed"),
            Some(format!(
                "file://{}",
                directory.path().join("catalog-v1.json").display()
            )),
            BASE64.encode(key.verifying_key().to_bytes()),
        );
        let node = supported_node();
        write_installed_version(&registry, PreviewBundleId::Tauri, "0.0.9");
        PreviewBundleRegistry::seed_test_installation(
            &registry.root,
            PreviewBundleId::Tauri,
            "0.0.9",
            &[],
            &"0".repeat(64),
        );

        let old = registry
            .list(&node)
            .await
            .unwrap()
            .into_iter()
            .find(|item| item.id == "tauri")
            .unwrap();
        assert!(old.installed);
        assert_eq!(old.installed_version.as_deref(), Some("0.0.9"));
        assert!(old.update_available);
        assert!(
            registry
                .install(PreviewBundleId::Tauri, &node)
                .await
                .is_err()
        );

        let upgraded = registry
            .upgrade(PreviewBundleId::Tauri, &node, |_| Ok(()))
            .await
            .unwrap();
        assert_eq!(upgraded.installed_version.as_deref(), Some("0.1.1"));
        assert!(!upgraded.update_available);
        assert!(
            registry
                .upgrade(PreviewBundleId::Tauri, &node, |_| Ok(()))
                .await
                .is_err()
        );

        bundle.version = "0.1.2".into();
        bundle.signature = BASE64.encode(key.sign(signing_payload(&bundle).as_bytes()).to_bytes());
        write_catalog(vec![bundle.clone()]);
        let checked = registry.list(&node).await.unwrap();
        assert_eq!(
            checked
                .iter()
                .find(|item| item.id == "web")
                .unwrap()
                .version,
            None
        );
        let next = checked.into_iter().find(|item| item.id == "tauri").unwrap();
        assert_eq!(next.version.as_deref(), Some("0.1.2"));
        assert!(next.update_available);
        assert_eq!(
            registry.entry(PreviewBundleId::Tauri).unwrap(),
            registry
                .bundle_dir(PreviewBundleId::Tauri, "0.1.1")
                .join("preview-tauri/provider.mjs")
        );

        let mut changed = bundle.clone();
        changed.version = "0.1.3".into();
        changed.signature =
            BASE64.encode(key.sign(signing_payload(&changed).as_bytes()).to_bytes());
        write_catalog(vec![changed]);
        assert!(
            registry
                .upgrade(PreviewBundleId::Tauri, &node, |_| Ok(()))
                .await
                .unwrap_err()
                .as_error()
                .to_string()
                .contains("catalog changed")
        );
        assert_eq!(
            registry
                .read_list()
                .into_iter()
                .find(|item| item.id == "tauri")
                .unwrap()
                .installed_version
                .as_deref(),
            Some("0.1.1")
        );
        write_catalog(vec![bundle.clone()]);
        registry.list(&node).await.unwrap();

        let mut invalid = bundle.clone();
        invalid.signature = BASE64.encode([0_u8; 64]);
        write_catalog(vec![invalid]);
        let failed = registry
            .list(&node)
            .await
            .unwrap()
            .into_iter()
            .find(|item| item.id == "tauri")
            .unwrap();
        assert_eq!(failed.version, None);
        assert!(!failed.update_available);
        assert!(
            failed
                .error
                .as_deref()
                .is_some_and(|error| error.contains("signature"))
        );
        assert!(
            registry
                .upgrade(PreviewBundleId::Tauri, &node, |_| Ok(()))
                .await
                .is_err()
        );
        assert!(registry.entry(PreviewBundleId::Tauri).unwrap().is_file());

        write_catalog(vec![]);
        let missing = registry
            .list(&node)
            .await
            .unwrap()
            .into_iter()
            .find(|item| item.id == "tauri")
            .unwrap();
        assert!(!missing.update_available);
        assert!(
            missing
                .error
                .as_deref()
                .is_some_and(|error| error.contains("unavailable"))
        );
        write_catalog(vec![bundle.clone(), bundle.clone()]);
        let duplicate = registry
            .list(&node)
            .await
            .unwrap()
            .into_iter()
            .find(|item| item.id == "tauri")
            .unwrap();
        assert!(
            duplicate
                .error
                .as_deref()
                .is_some_and(|error| error.contains("duplicate"))
        );
        let prior_entry = registry.entry(PreviewBundleId::Tauri).unwrap();
        let prior_bytes = fs::read(&prior_entry).unwrap();
        write_catalog(vec![bundle.clone()]);
        registry.list(&node).await.unwrap();
        let mut cross_environment = bundle.clone();
        cross_environment.url = "https://remote.invalid/tauri.tar.gz".into();
        write_catalog(vec![cross_environment]);
        assert!(
            registry
                .upgrade(PreviewBundleId::Tauri, &node, |_| Ok(()))
                .await
                .unwrap_err()
                .as_error()
                .to_string()
                .contains("environment")
        );
        let rejected = registry
            .read_list()
            .into_iter()
            .find(|item| item.id == "tauri")
            .unwrap();
        assert!(
            rejected
                .error
                .as_deref()
                .is_some_and(|error| error.contains("environment"))
        );
        assert_eq!(rejected.installed_version.as_deref(), Some("0.1.1"));
        assert_eq!(fs::read(&prior_entry).unwrap(), prior_bytes);
        write_catalog(vec![bundle]);
        registry.list(&node).await.unwrap();
        let second = registry
            .upgrade(PreviewBundleId::Tauri, &node, |_| Ok(()))
            .await
            .unwrap();
        assert_eq!(second.installed_version.as_deref(), Some("0.1.2"));

        let removed = registry
            .uninstall(PreviewBundleId::Tauri, &node, |_| Ok(()))
            .await
            .unwrap();
        assert!(!removed.installed);
        assert!(removed.installed_version.is_none());
        assert!(!removed.cleanup_pending);
        assert!(!registry.bundle_root(PreviewBundleId::Tauri).exists());

        write_installed_version(&registry, PreviewBundleId::Tauri, "3.0.0");
        let newer = registry
            .status(PreviewBundleId::Tauri, &node)
            .await
            .unwrap();
        assert!(!newer.update_available);
        assert!(newer.error.is_none());
        assert!(
            registry
                .upgrade(PreviewBundleId::Tauri, &node, |_| Ok(()))
                .await
                .is_err()
        );
    });
}

fn append(builder: &mut Builder<GzEncoder<File>>, path: &str, contents: &[u8], mode: u32) {
    let mut header = Header::new_gnu();
    header.set_size(contents.len() as u64);
    header.set_mode(mode);
    header.set_cksum();
    builder.append_data(&mut header, path, contents).unwrap();
}

#[path = "uninstall_tests.rs"]
mod uninstall_tests;
