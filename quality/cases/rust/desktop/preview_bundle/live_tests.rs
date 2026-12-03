#![cfg(test)]
use super::*;

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
#[ignore = "requires SDABLE_TEST_BUNDLE_CATALOG pointing to signed release artifacts"]
fn signed_release_bundles_install_reopen_and_uninstall() {
    tauri::async_runtime::block_on(async {
        let catalog = std::env::var("SDABLE_TEST_BUNDLE_CATALOG").expect("release catalog URL");
        let directory = tempfile::tempdir().expect("isolated Bundle install root");
        let root = directory.path().join("bundles");
        let registry = PreviewBundleRegistry::for_test(
            root.clone(),
            Some(catalog.clone()),
            TRUSTED_PUBLIC_KEY.trim().to_string(),
        );
        let node = crate::control_plane::blocking::run("Live Bundle Node probe", || {
            Ok(sdable_core::node_runtime::detect_node_runtime(
                crate::control_plane::process::command_executor().as_ref(),
                &sdable_core::node_runtime::NodeRuntimeConfiguration::default(),
            )?)
        })
        .await
        .unwrap();
        assert!(node.available && node.supported, "{node:?}");
        for id in [PreviewBundleId::Web, PreviewBundleId::Tauri] {
            assert!(!registry.status(id, &node).await.unwrap().installed);
            let installed = registry
                .install(id, &node)
                .await
                .expect("signed release install");
            assert!(installed.installed, "{installed:?}");
            assert_eq!(
                installed.installed_version.as_deref(),
                installed.version.as_deref()
            );
            assert!(!installed.update_available);
            let entry = registry.entry(id).expect("published release entry");
            assert!(entry.is_file());
            assert!(
                registry.install(id, &node).await.is_err(),
                "reject reinstall"
            );
            assert!(
                registry.upgrade(id, &node, |_| Ok(())).await.is_err(),
                "reject equal version upgrade"
            );
            let reopened = PreviewBundleRegistry::for_test(
                root.clone(),
                Some(catalog.clone()),
                TRUSTED_PUBLIC_KEY.trim().to_string(),
            );
            assert_eq!(reopened.entry(id).unwrap(), entry);
            let reopened_status = reopened
                .read_list()
                .into_iter()
                .find(|item| item.id == id.as_str())
                .unwrap();
            assert_eq!(reopened_status.version, None);
            assert_eq!(
                reopened_status.installed_version,
                installed.installed_version
            );
            assert!(
                reopened
                    .read_list()
                    .iter()
                    .find(|item| item.id == id.as_str())
                    .unwrap()
                    .installed
            );
            assert!(
                !reopened
                    .uninstall(id, &node, |_| Ok(()))
                    .await
                    .expect("uninstall release")
                    .installed
            );
            assert!(reopened.entry(id).is_err());
            assert!(
                reopened.uninstall(id, &node, |_| Ok(())).await.is_err(),
                "reject absent uninstall"
            );
            eprintln!(
                "PASS {} signed release {} install/reopen/version gates/uninstall",
                id.as_str(),
                installed.version.as_deref().unwrap_or("unknown")
            );
        }
    });
}

fn historical_tauri_install(root: &Path, archive: &Path) -> installation::Material {
    historical_preview_install(
        root,
        archive,
        PreviewBundleId::Tauri,
        1,
        "preview-tauri/provider.mjs",
        "448876ca3ef9d577f992c0782139d84f153f9e9ae3ed9f85ab95e7b415cac41e",
    )
}

fn historical_preview_install(
    root: &Path,
    archive: &Path,
    id: PreviewBundleId,
    protocol_version: u32,
    entry: &str,
    expected_digest: &str,
) -> installation::Material {
    use sha2::{Digest, Sha256};
    let bytes = fs::read(archive).expect("historical release archive");
    let digest = format!("{:x}", Sha256::digest(&bytes));
    assert_eq!(digest, expected_digest);
    let directory = root.join(id.as_str()).join("0.1.0");
    fs::create_dir_all(&directory).unwrap();
    tar::Archive::new(flate2::read::GzDecoder::new(bytes.as_slice()))
        .unpack(&directory)
        .unwrap();
    assert!(!directory.join("service-bundle/protocol.json").exists());
    let manifest = serde_json::json!({
        "protocolVersion": protocol_version,
        "id": id.as_str(), "version": "0.1.0", "entry": entry, "sha256": digest,
    });
    fs::write(
        directory.join("manifest.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    PreviewBundleRegistry::seed_test_installation(root, id, "0.1.0", &[], &digest);
    installation::Material {
        version: "0.1.0".into(),
        digest,
    }
}

fn assert_active_tauri(registry: &PreviewBundleRegistry, expected: &installation::Material) {
    let active = registry
        .active_material(PreviewBundleId::Tauri)
        .unwrap()
        .unwrap();
    assert_eq!(&active, expected);
    let status = registry
        .read_list()
        .into_iter()
        .find(|item| item.id == "tauri")
        .unwrap();
    assert!(status.installed);
    assert_eq!(
        status.installed_version.as_deref(),
        Some(expected.version.as_str())
    );
    if expected.version == "0.1.0" {
        assert!(registry.entry(PreviewBundleId::Tauri).is_err());
        assert!(
            !registry
                .bundle_dir(PreviewBundleId::Tauri, &expected.version)
                .join("bundle-materials.json")
                .exists()
        );
    } else {
        assert!(
            registry
                .configuration_material_available(PreviewBundleId::Tauri, None)
                .unwrap()
        );
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
#[ignore = "requires SDABLE_TEST_BUNDLE_CATALOG and SDABLE_TEST_OLD_TAURI_ARCHIVE"]
fn signed_tauri_release_upgrades_real_old_material_and_preserves_it_on_protocol_failure() {
    tauri::async_runtime::block_on(async {
        use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
        use ed25519_dalek::{Signer, SigningKey};
        use serde_json::json;
        use sha2::{Digest, Sha256};
        use std::time::Duration;

        let catalog =
            std::env::var("SDABLE_TEST_BUNDLE_CATALOG").expect("signed release catalog URL");
        let old_archive = PathBuf::from(
            std::env::var("SDABLE_TEST_OLD_TAURI_ARCHIVE")
                .expect("actual historical Tauri archive"),
        );
        let directory = tempfile::tempdir().expect("isolated release verification");
        let node = crate::control_plane::blocking::run("Live Bundle Node probe", || {
            Ok(sdable_core::node_runtime::detect_node_runtime(
                crate::control_plane::process::command_executor().as_ref(),
                &sdable_core::node_runtime::NodeRuntimeConfiguration::default(),
            )?)
        })
        .await
        .unwrap();
        assert!(node.available && node.supported, "{node:?}");

        let candidate_root = directory.path().join("candidate");
        let candidate = PreviewBundleRegistry::for_test(
            candidate_root,
            Some(catalog.clone()),
            TRUSTED_PUBLIC_KEY.trim().to_string(),
        );
        let installed = candidate
            .install(PreviewBundleId::Tauri, &node)
            .await
            .expect("signed candidate install");
        assert_eq!(installed.installed_version.as_deref(), Some("0.1.1"));
        let new_manifest = candidate.read_manifest(PreviewBundleId::Tauri).unwrap();
        let source = candidate.bundle_dir(PreviewBundleId::Tauri, "0.1.1");
        let key = SigningKey::from_bytes(&[23_u8; 32]);
        let public_key = BASE64.encode(key.verifying_key().to_bytes());
        let original_protocol = fs::read(source.join("service-bundle/protocol.json")).unwrap();
        let original_materials = fs::read(source.join("bundle-materials.json")).unwrap();
        fs::remove_file(source.join("manifest.json")).unwrap();

        for (name, protocol) in [
            ("missing-materials", Some(original_protocol.as_slice())),
            ("missing", None),
            (
                "incompatible",
                Some(br#"{"protocolVersion":2,"resourceProtocolVersion":2}"#.as_slice()),
            ),
        ] {
            let material_path = source.join("bundle-materials.json");
            if name == "missing-materials" {
                fs::remove_file(&material_path).unwrap();
            } else {
                fs::write(&material_path, &original_materials).unwrap();
            }
            let protocol_path = source.join("service-bundle/protocol.json");
            match protocol {
                Some(bytes) => fs::write(&protocol_path, bytes).unwrap(),
                None => fs::remove_file(&protocol_path).unwrap(),
            }
            let archive = directory.path().join(format!("{name}.tar.gz"));
            let encoder = flate2::write::GzEncoder::new(
                fs::File::create(&archive).unwrap(),
                flate2::Compression::default(),
            );
            let mut builder = tar::Builder::new(encoder);
            builder.append_dir_all(".", &source).unwrap();
            builder.into_inner().unwrap().finish().unwrap();
            let bytes = fs::read(&archive).unwrap();
            let mut bundle = RemoteBundle {
                id: "tauri".into(),
                version: "0.1.1".into(),
                protocol_version: PreviewBundleId::Tauri.protocol_version(),
                platform: if std::env::consts::OS == "macos" {
                    "darwin"
                } else {
                    std::env::consts::OS
                }
                .into(),
                arch: std::env::consts::ARCH.into(),
                url: format!("{name}.tar.gz"),
                size_bytes: bytes.len() as u64,
                sha256: format!("{:x}", Sha256::digest(&bytes)),
                signature: String::new(),
                entry: new_manifest.entry.clone(),
            };
            bundle.signature =
                BASE64.encode(key.sign(signing_payload(&bundle).as_bytes()).to_bytes());
            let failure_catalog = directory.path().join(format!("{name}.json"));
            fs::write(
                &failure_catalog,
                serde_json::to_vec(&json!({"schemaVersion":1,"bundles":[bundle]})).unwrap(),
            )
            .unwrap();
            let root = directory.path().join(name);
            let historical = historical_tauri_install(&root, &old_archive);
            let url = format!("file://{}", failure_catalog.display());
            let registry = PreviewBundleRegistry::for_test(
                root.clone(),
                Some(url.clone()),
                public_key.clone(),
            );
            let _ = registry.refresh_catalog().await;
            assert!(
                registry
                    .status(PreviewBundleId::Tauri, &node)
                    .await
                    .unwrap()
                    .update_available
            );
            let error = registry
                .upgrade(PreviewBundleId::Tauri, &node, |_| Ok(()))
                .await
                .unwrap_err();
            let detail = error.as_error().to_string();
            assert!(
                detail.contains(if name == "missing-materials" {
                    "materials declaration is unavailable"
                } else if protocol.is_none() {
                    "required material is missing"
                } else {
                    "incompatible"
                }),
                "{detail}"
            );
            assert_active_tauri(&registry, &historical);
            assert!(!root.join("tauri/0.1.1").exists());
            let reopened = PreviewBundleRegistry::for_test(root, Some(url), public_key.clone());
            assert_active_tauri(&reopened, &historical);
            eprintln!(
                "PASS {name} signed candidate rejected; historical active identity retained after reopen: {detail}"
            );
        }
        fs::write(
            source.join("service-bundle/protocol.json"),
            original_protocol,
        )
        .unwrap();

        let root = directory.path().join("upgrade");
        let historical = historical_tauri_install(&root, &old_archive);
        let registry = PreviewBundleRegistry::for_test(
            root.clone(),
            Some(catalog.clone()),
            TRUSTED_PUBLIC_KEY.trim().to_string(),
        );
        let _ = registry.refresh_catalog().await;
        assert_active_tauri(&registry, &historical);
        assert!(
            registry
                .service_reference(PreviewBundleId::Tauri)
                .unwrap_err()
                .as_error()
                .to_string()
                .contains("manifest is invalid")
        );
        assert!(
            registry
                .status(PreviewBundleId::Tauri, &node)
                .await
                .unwrap()
                .update_available
        );
        let upgraded = registry
            .upgrade(PreviewBundleId::Tauri, &node, |_| Ok(()))
            .await
            .expect("real old release upgrade");
        assert_eq!(upgraded.installed_version.as_deref(), Some("0.1.1"));
        assert_active_tauri(&registry, &installation::Material::from(&new_manifest));
        assert!(!root.join("tauri/0.1.0").exists());
        let reopened = PreviewBundleRegistry::for_test(
            root,
            Some(catalog),
            TRUSTED_PUBLIC_KEY.trim().to_string(),
        );
        assert_active_tauri(&reopened, &installation::Material::from(&new_manifest));
        let reference = reopened.service_reference(PreviewBundleId::Tauri).unwrap();
        let node_path = PathBuf::from(node.command.as_ref().expect("probed Node command"));
        let call = |request| {
            crate::service_bundle::call(
                &reopened,
                &node_path,
                &reference,
                request,
                Duration::from_secs(30),
            )
        };
        let schema = call(json!({"action":"schema"})).await.unwrap();
        assert!(schema.is_object(), "{schema}");
        let templates = call(json!({"action":"templates"})).await.unwrap();
        let configuration = templates
            .as_array()
            .expect("Tauri templates")
            .first()
            .expect("Tauri template")["configuration"]
            .clone();
        let validated =
            call(json!({"action":"validate","configuration":configuration,"dependencyIds":[]}))
                .await
                .unwrap();
        assert!(validated["timeoutSeconds"].is_number(), "{validated}");
        eprintln!(
            "PASS actual signed Tauri 0.1.0 -> 0.1.1 Registry upgrade/reopen/schema/templates/validate; not native Preview or Agent evidence"
        );
    });
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
#[ignore = "requires signed catalog and SDABLE_TEST_OLD_WEB_ARCHIVE"]
fn signed_web_release_upgrades_real_old_material_without_rewriting_history() {
    tauri::async_runtime::block_on(async {
        let catalog = std::env::var("SDABLE_TEST_BUNDLE_CATALOG").unwrap();
        let archive = PathBuf::from(std::env::var("SDABLE_TEST_OLD_WEB_ARCHIVE").unwrap());
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("bundles");
        let historical = historical_preview_install(
            &root,
            &archive,
            PreviewBundleId::Web,
            2,
            "sdable-preview-host",
            "aa00eb1c5f38478cc620fb58d1930985e32f16a1d7431209d95883f9cf4d074c",
        );
        let old_directory = root.join("web/0.1.0");
        let old_manifest = fs::read(old_directory.join("manifest.json")).unwrap();
        let registry = PreviewBundleRegistry::for_test(
            root.clone(),
            Some(catalog.clone()),
            TRUSTED_PUBLIC_KEY.trim().into(),
        );
        assert_eq!(
            registry.active_material(PreviewBundleId::Web).unwrap(),
            Some(historical)
        );
        assert!(registry.entry(PreviewBundleId::Web).is_err());
        assert!(!old_directory.join("bundle-materials.json").exists());
        let _ = registry.refresh_catalog().await;
        let node = crate::control_plane::blocking::run("Live Bundle Node probe", || {
            Ok(sdable_core::node_runtime::detect_node_runtime(
                crate::control_plane::process::command_executor().as_ref(),
                &sdable_core::node_runtime::NodeRuntimeConfiguration::default(),
            )?)
        })
        .await
        .unwrap();
        assert!(
            registry
                .status(PreviewBundleId::Web, &node)
                .await
                .unwrap()
                .update_available
        );
        assert_eq!(
            fs::read(old_directory.join("manifest.json")).unwrap(),
            old_manifest
        );
        let upgraded = registry
            .upgrade(PreviewBundleId::Web, &node, |_| Ok(()))
            .await
            .unwrap();
        assert_eq!(upgraded.installed_version.as_deref(), Some("0.1.1"));
        assert!(!old_directory.exists());
        let reopened =
            PreviewBundleRegistry::for_test(root, Some(catalog), TRUSTED_PUBLIC_KEY.trim().into());
        assert!(
            reopened
                .configuration_material_available(PreviewBundleId::Web, None)
                .unwrap()
        );
        assert!(reopened.entry(PreviewBundleId::Web).unwrap().is_file());
        assert!(
            reopened
                .web_capture_dir()
                .unwrap()
                .join("playwright-core/index.mjs")
                .is_file()
        );
        let reference = reopened.service_reference(PreviewBundleId::Web).unwrap();
        let schema = crate::service_bundle::call(
            &reopened,
            Path::new(node.command.as_ref().unwrap()),
            &reference,
            serde_json::json!({"action":"schema"}),
            std::time::Duration::from_secs(30),
        )
        .await
        .unwrap();
        assert!(schema.is_object());
        eprintln!(
            "PASS actual historical Web 0.1.0 -> 0.1.1 upgrade/reopen/schema; historical native entry retained before explicit upgrade"
        );
    });
}
