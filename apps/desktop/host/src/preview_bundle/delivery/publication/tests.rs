#![cfg(test)]
#![cfg(unix)]
#![allow(
    clippy::disallowed_methods,
    reason = "Test roots drive and cancel caller waits around the real admitted component operation"
)]
use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};
use std::{
    os::unix::{ffi::OsStrExt, fs::OpenOptionsExt},
    time::Duration,
};

#[test]
fn dropped_publication_wait_keeps_service_exclusion_and_settles_preparing_on_success_and_failure() {
    tauri::async_runtime::block_on(async {
        for fail_download in [false, true] {
            let root = tempfile::tempdir().unwrap();
            let archive = root.path().join("web.tar.gz");
            let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
                fs::File::create(&archive).unwrap(),
                flate2::Compression::default(),
            ));
            for (name, contents) in [
                ("service-bundle/entry.mjs", "export {};"),
                (
                    "service-bundle/protocol.json",
                    r#"{"protocolVersion":1,"resourceProtocolVersion":1}"#,
                ),
                (
                    "bundle-materials.json",
                    r#"{"schemaVersion":1,"id":"web","entry":"service-bundle/entry.mjs","requiredFiles":["service-bundle/entry.mjs","service-bundle/protocol.json"]}"#,
                ),
            ] {
                let mut header = tar::Header::new_gnu();
                header.set_size(contents.len() as u64);
                header.set_mode(0o644);
                header.set_cksum();
                builder
                    .append_data(&mut header, name, contents.as_bytes())
                    .unwrap();
            }
            builder.into_inner().unwrap().finish().unwrap();
            let bytes = fs::read(&archive).unwrap();
            let key = SigningKey::from_bytes(&[19; 32]);
            let mut bundle = RemoteBundle {
                id: "web".into(),
                version: "1.0.0".into(),
                protocol_version: 1,
                platform: "darwin".into(),
                arch: std::env::consts::ARCH.into(),
                url: "web.tar.gz".into(),
                size_bytes: bytes.len() as u64,
                sha256: format!("{:x}", Sha256::digest(&bytes)),
                signature: String::new(),
                entry: "service-bundle/entry.mjs".into(),
            };
            bundle.signature =
                BASE64.encode(key.sign(signing_payload(&bundle).as_bytes()).to_bytes());
            let catalog =
                serde_json::to_vec(&serde_json::json!({"schemaVersion":1,"bundles":[bundle]}))
                    .unwrap();
            if fail_download {
                fs::write(&archive, b"bad").unwrap();
            }
            let fifo = root.path().join("catalog-pause");
            let path = std::ffi::CString::new(fifo.as_os_str().as_bytes()).unwrap();
            assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
            let mut registry = PreviewBundleRegistry::new(
                root.path().join("installed"),
                Some(format!("file://{}", fifo.display())),
                BASE64.encode(key.verifying_key().to_bytes()),
            );
            let (tasks, failures) = crate::managed_component_delivery::tests::task_owner();
            registry.delivery_tasks = Some(tasks.clone());
            let node = sdable_core::node_runtime::NodeRuntimeStatus {
                available: true,
                supported: true,
                command: Some("/managed/node".into()),
                version: Some("v24.15.0".into()),
                minimum_version: "20.19.0".into(),
                source: None,
                npm: None,
            };
            let worker = registry.clone();
            let worker_node = node.clone();
            let waiter =
                tokio::spawn(
                    async move { worker.install(PreviewBundleId::Web, &worker_node).await },
                );
            let mut release = tokio::time::timeout(Duration::from_secs(10), async {
                loop {
                    match fs::OpenOptions::new()
                        .write(true)
                        .custom_flags(libc::O_NONBLOCK)
                        .open(&fifo)
                    {
                        Ok(file) => break file,
                        Err(error) if error.raw_os_error() == Some(libc::ENXIO) => {
                            tokio::time::sleep(Duration::from_millis(5)).await
                        }
                        Err(error) => panic!("could not release fixture Catalog: {error}"),
                    }
                }
            })
            .await
            .unwrap();
            waiter.abort();
            assert!(waiter.await.unwrap_err().is_cancelled());
            assert!(registry.service_guard(true).is_err());
            assert!(
                tasks
                    .supervisor
                    .finish_work(Duration::from_millis(20))
                    .await
                    .is_err()
            );
            assert!(
                registry
                    .uninstall(PreviewBundleId::Web, &node, |_| Ok(()))
                    .await
                    .is_err()
            );
            std::io::Write::write_all(&mut release, &catalog).unwrap();
            drop(release);
            tasks
                .supervisor
                .finish_work(Duration::from_secs(10))
                .await
                .unwrap();
            drop(registry.service_guard(true).unwrap());
            assert_eq!(failures.lock().unwrap().len(), usize::from(fail_download));
            let record = registry
                .install_record(PreviewBundleId::Web)
                .unwrap()
                .unwrap();
            assert!(record.operation.is_none());
            assert_eq!(record.active.is_some(), !fail_download);
            assert!(!fs::read_dir(&registry.root).unwrap().any(|entry| {
                entry
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .contains("download")
            }));
            if fail_download {
                fs::write(&archive, bytes).unwrap();
                let catalog_path = root.path().join("catalog.json");
                fs::write(&catalog_path, &catalog).unwrap();
                registry.catalog_url = Some(format!("file://{}", catalog_path.display()));
                assert!(
                    registry
                        .install(PreviewBundleId::Web, &node)
                        .await
                        .unwrap()
                        .ready
                );
            } else {
                assert!(
                    registry
                        .uninstall(PreviewBundleId::Web, &node, |_| Ok(()))
                        .await
                        .unwrap()
                        .installed_version
                        .is_none()
                );
            }
        }
    });
}
