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

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
fn read_list_uses_installed_records_and_explicit_checks_only() {
    tauri::async_runtime::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let registry = PreviewBundleRegistry::for_test(
            directory.path().join("installed"),
            None,
            String::new(),
        );
        assert!(
            registry
                .read_list()
                .iter()
                .all(|status| !status.checked && status.requirements.is_empty())
        );
        let checked = registry
            .status(PreviewBundleId::Web, &supported_node())
            .await
            .unwrap();
        assert!(checked.checked);
        assert_eq!(
            registry.read_list()[0].requirements.len(),
            checked.requirements.len()
        );
        assert!(registry.read_list()[0].checked);
        registry.invalidate_observations();
        assert!(
            registry
                .read_list()
                .iter()
                .all(|status| !status.checked && status.requirements.is_empty())
        );
    });
}

#[test]
fn unknown_bundle_is_rejected() {
    assert!(PreviewBundleId::parse("ios").is_err());
}

#[test]
fn protocol_version_is_explicit() {
    assert_eq!(PREVIEW_BUNDLE_PROTOCOL_VERSION, 1);
    assert_eq!(PreviewBundleId::Web.protocol_version(), 1);
    assert_eq!(PreviewBundleId::Tauri.protocol_version(), 1);
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
fn tauri_bundle_is_verified_and_published_atomically() {
    tauri::async_runtime::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let artifact = directory.path().join("tauri.tar.gz");
        let file = File::create(&artifact).unwrap();
        let mut builder = Builder::new(GzEncoder::new(file, Compression::default()));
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
            b"console.log('provider');\n",
            0o644,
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
        append(
            &mut builder,
            "preview-tauri/integration",
            b"integration-adapter\n",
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
        let key = SigningKey::from_bytes(&[7_u8; 32]);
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
        let catalog = serde_json::json!({ "schemaVersion": 1, "bundles": [bundle] });
        let catalog_path = directory.path().join("catalog-v1.json");
        fs::write(&catalog_path, serde_json::to_vec_pretty(&catalog).unwrap()).unwrap();
        let registry = PreviewBundleRegistry::for_test(
            directory.path().join("installed"),
            Some(format!("file://{}", catalog_path.display())),
            BASE64.encode(key.verifying_key().to_bytes()),
        );
        let node = supported_node();
        assert!(
            !registry
                .status(PreviewBundleId::Tauri, &node)
                .await
                .unwrap()
                .installed
        );
        let installed = registry
            .install(PreviewBundleId::Tauri, &node)
            .await
            .unwrap();
        assert!(installed.installed);
        assert!(registry.entry(PreviewBundleId::Tauri).unwrap().is_file());
        assert!(
            registry
                .bundle_dir(PreviewBundleId::Tauri, "0.1.1")
                .join("preview-tauri/cua-driver")
                .is_file()
        );
        assert!(
            !fs::read_dir(directory.path().join("installed"))
                .unwrap()
                .filter_map(Result::ok)
                .any(|entry| {
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    name.starts_with(".tauri-") && entry.path().is_dir()
                })
        );
        assert_eq!(
            registry
                .install_record(PreviewBundleId::Tauri)
                .unwrap()
                .unwrap()
                .active
                .unwrap()
                .version,
            "0.1.1"
        );
        fs::remove_file(artifact).unwrap();
        assert!(
            registry
                .install(PreviewBundleId::Tauri, &node)
                .await
                .is_err()
        );
        assert!(
            registry
                .status(PreviewBundleId::Tauri, &node)
                .await
                .unwrap()
                .installed
        );
    });
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
fn every_preview_uses_the_sdable_node_runtime_status() {
    tauri::async_runtime::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let registry = PreviewBundleRegistry::for_test(
            directory.path().join("installed"),
            None,
            String::new(),
        );
        let node = supported_node();
        for bundle in registry.list(&node).await.unwrap() {
            let requirement = bundle
                .requirements
                .iter()
                .find(|requirement| requirement.id == "node")
                .expect("Node requirement");
            assert!(requirement.ready);
            assert_eq!(requirement.detail.as_deref(), Some("v24.15.0"));
            assert!(!requirement.configurable);
        }
    });
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
fn web_preview_has_no_external_container_executable_requirement() {
    tauri::async_runtime::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let registry = PreviewBundleRegistry::for_test(
            directory.path().join("installed"),
            None,
            String::new(),
        );

        let requirement_ids = registry
            .status(PreviewBundleId::Web, &supported_node())
            .await
            .unwrap()
            .requirements
            .into_iter()
            .map(|requirement| requirement.id)
            .collect::<Vec<_>>();

        assert_eq!(requirement_ids, ["node", "capture-browser"]);
    });
}

#[test]
fn invalid_signature_is_rejected_before_installation() {
    let bundle = RemoteBundle {
        id: "tauri".into(),
        version: "0.1.1".into(),
        protocol_version: PREVIEW_BUNDLE_PROTOCOL_VERSION,
        platform: "darwin".into(),
        arch: "aarch64".into(),
        url: "tauri.tar.gz".into(),
        size_bytes: 10,
        sha256: "0".repeat(64),
        signature: BASE64.encode([0_u8; 64]),
        entry: "preview-tauri/provider.mjs".into(),
    };
    let key = SigningKey::from_bytes(&[7_u8; 32]);
    assert!(
        validate_remote_bundle(
            PreviewBundleId::Tauri,
            &bundle,
            &BASE64.encode(key.verifying_key().to_bytes())
        )
        .is_err()
    );
}

#[test]
fn release_public_key_accepts_the_node_packager_signature_contract() {
    let bundle = RemoteBundle {
        id: "tauri".into(),
        version: "1.1.0".into(),
        protocol_version: PREVIEW_BUNDLE_PROTOCOL_VERSION,
        platform: "darwin".into(),
        arch: "aarch64".into(),
        url: "tauri.tar.gz".into(),
        size_bytes: 10,
        sha256: "0".repeat(64),
        signature: "A0wGXMkzSsBecQgj3VcMnG25OQuUYsrLacNGjO8IncdV3pQ5ypNvXEMuRR2pn6lSbnpR1fX0B21s2/KeG0BxAA==".into(),
        entry: "provider.mjs".into(),
    };
    let key: [u8; 32] = BASE64
        .decode(TRUSTED_PUBLIC_KEY.trim())
        .unwrap()
        .try_into()
        .unwrap();
    let signature =
        ed25519_dalek::Signature::try_from(BASE64.decode(&bundle.signature).unwrap().as_slice())
            .unwrap();
    ed25519_dalek::VerifyingKey::from_bytes(&key)
        .unwrap()
        .verify_strict(signing_payload(&bundle).as_bytes(), &signature)
        .unwrap();
    assert!(
        validate_remote_bundle(PreviewBundleId::Tauri, &bundle, TRUSTED_PUBLIC_KEY.trim())
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("catalog entry")
    );
}

fn append(builder: &mut Builder<GzEncoder<File>>, path: &str, contents: &[u8], mode: u32) {
    let mut header = Header::new_gnu();
    header.set_path(path).unwrap();
    header.set_size(contents.len() as u64);
    header.set_mode(mode);
    header.set_cksum();
    builder.append(&header, contents).unwrap();
}

impl PreviewBundleRegistry {
    pub(crate) fn seed_test_installation(
        root: &Path,
        id: PreviewBundleId,
        active: &str,
        inactive: &[&str],
        digest: &str,
    ) {
        let material = |version: &str| installation::Material {
            version: version.to_owned(),
            digest: digest.to_owned(),
        };
        installation::create_record(
            root,
            id,
            installation::InstallRecord {
                active: Some(material(active)),
                inactive: inactive.iter().map(|v| material(v)).collect(),
                ..Default::default()
            },
        )
        .unwrap();
    }

    pub(crate) fn for_test(root: PathBuf, catalog: Option<String>, key: String) -> Self {
        Self::new(root, catalog, key)
    }
}
