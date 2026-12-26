#![cfg(test)]
use super::*;

#[cfg(unix)]
#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
fn partial_uninstall_cleanup_remains_detached_and_retries_after_reopen() {
    tauri::async_runtime::block_on(async {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().unwrap();
        let registry = PreviewBundleRegistry::for_test(
            directory.path().join("installed"),
            None,
            String::new(),
        );
        write_installed_version(&registry, PreviewBundleId::Tauri, "0.1.1");
        write_installed_version(&registry, PreviewBundleId::Tauri, "0.1.2");
        PreviewBundleRegistry::seed_test_installation(
            &registry.root,
            PreviewBundleId::Tauri,
            "0.1.2",
            &["0.1.1"],
            &"0".repeat(64),
        );
        let current = registry.bundle_dir(PreviewBundleId::Tauri, "0.1.2");
        let protected = current.join("protected");
        fs::create_dir(&protected).unwrap();
        fs::write(protected.join("retained.txt"), "retained").unwrap();
        fs::set_permissions(&protected, fs::Permissions::from_mode(0o500)).unwrap();

        let result = registry
            .uninstall(PreviewBundleId::Tauri, &supported_node(), |_| Ok(()))
            .await
            .unwrap();
        assert!(!result.installed);
        assert!(result.installed_version.is_none());
        assert!(result.cleanup_pending);
        assert!(
            !registry
                .bundle_dir(PreviewBundleId::Tauri, "0.1.1")
                .exists()
        );
        let record = registry
            .install_record(PreviewBundleId::Tauri)
            .unwrap()
            .unwrap();
        assert_eq!(record.active, None);
        let operation = record.operation.unwrap();
        assert_eq!(operation.phase, installation::OperationPhase::Retiring);
        let retired = registry
            .bundle_root(PreviewBundleId::Tauri)
            .join(format!(".retired-{}-0.1.2", operation.request_id));
        assert!(!current.exists());
        assert!(retired.exists());
        assert!(retired.join("protected/retained.txt").exists());
        let first_diagnostic = result.diagnostic.as_ref().unwrap();
        assert_eq!(first_diagnostic["code"].as_u64(), Some(50519));
        let error_id = first_diagnostic["data"]["errorId"].as_str().unwrap();

        let reopened = PreviewBundleRegistry::for_test(registry.root.clone(), None, String::new());
        let listed = reopened
            .read_list()
            .into_iter()
            .find(|status| status.id == "tauri")
            .unwrap();
        assert!(listed.cleanup_pending);
        assert_eq!(
            listed.diagnostic.as_ref().unwrap()["code"].as_u64(),
            Some(50519)
        );
        assert_eq!(
            listed.diagnostic.as_ref().unwrap()["data"]["errorId"]
                .as_str()
                .unwrap(),
            error_id
        );
        prepare_installations(&reopened.root).unwrap();
        let after_startup_retry = reopened
            .status(PreviewBundleId::Tauri, &supported_node())
            .await
            .unwrap();
        assert!(after_startup_retry.cleanup_pending);
        assert_eq!(
            after_startup_retry.diagnostic.as_ref().unwrap()["data"]["errorId"]
                .as_str()
                .unwrap(),
            error_id
        );

        fs::set_permissions(retired.join("protected"), fs::Permissions::from_mode(0o700)).unwrap();
        let settled = reopened
            .retry_cleanup(PreviewBundleId::Tauri, &supported_node())
            .await
            .unwrap();
        assert!(!settled.installed);
        assert!(!settled.cleanup_pending);
        assert!(!reopened.bundle_root(PreviewBundleId::Tauri).exists());
        assert!(
            !reopened
                .retry_cleanup(PreviewBundleId::Tauri, &supported_node())
                .await
                .unwrap()
                .cleanup_pending
        );

        let later = installation::Material {
            version: "0.2.0".into(),
            digest: "0".repeat(64),
        };
        let operation = reopened
            .begin_material_operation(PreviewBundleId::Tauri, later)
            .unwrap();
        write_installed_version(&reopened, PreviewBundleId::Tauri, "0.2.0");
        reopened
            .commit_material_operation(PreviewBundleId::Tauri, &operation)
            .unwrap();
        reopened
            .recover_installation(PreviewBundleId::Tauri)
            .unwrap();
        let stale_retry = reopened
            .retry_cleanup(PreviewBundleId::Tauri, &supported_node())
            .await
            .unwrap();
        assert!(stale_retry.installed);
        assert_eq!(stale_retry.installed_version.as_deref(), Some("0.2.0"));
        assert!(
            reopened
                .bundle_dir(PreviewBundleId::Tauri, "0.2.0")
                .exists()
        );
    });
}

#[cfg(unix)]
#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
fn uninstall_commit_failure_preserves_complete_old_material() {
    tauri::async_runtime::block_on(async {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().unwrap();
        let registry = PreviewBundleRegistry::for_test(
            directory.path().join("installed"),
            None,
            String::new(),
        );
        write_installed_version(&registry, PreviewBundleId::Tauri, "0.1.1");
        PreviewBundleRegistry::seed_test_installation(
            &registry.root,
            PreviewBundleId::Tauri,
            "0.1.1",
            &[],
            &"0".repeat(64),
        );
        // Fault the commit, after creating the same lock as a prior installation.
        drop(registry.service_guard(true).unwrap());
        let mut permissions = fs::metadata(&registry.root).unwrap().permissions();
        permissions.set_mode(0o500);
        fs::set_permissions(&registry.root, permissions).unwrap();
        let mut checked = false;
        let failed = registry
            .uninstall(PreviewBundleId::Tauri, &supported_node(), |_| {
                checked = true;
                Ok(())
            })
            .await;
        let mut permissions = fs::metadata(&registry.root).unwrap().permissions();
        permissions.set_mode(0o700);
        fs::set_permissions(&registry.root, permissions).unwrap();

        assert!(checked, "usage was checked under the exclusive guard");
        assert!(failed.is_err());
        let record = registry
            .install_record(PreviewBundleId::Tauri)
            .unwrap()
            .unwrap();
        assert_eq!(record.active.unwrap().version, "0.1.1");
        assert!(record.operation.is_none());
        assert!(
            registry
                .bundle_dir(PreviewBundleId::Tauri, "0.1.1")
                .exists()
        );
    });
}

#[cfg(unix)]
#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
fn settlement_write_failure_keeps_detached_operation_and_primary_error() {
    tauri::async_runtime::block_on(async {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().unwrap();
        let registry = PreviewBundleRegistry::for_test(
            directory.path().join("installed"),
            None,
            String::new(),
        );
        write_installed_version(&registry, PreviewBundleId::Tauri, "0.1.1");
        PreviewBundleRegistry::seed_test_installation(
            &registry.root,
            PreviewBundleId::Tauri,
            "0.1.1",
            &[],
            &"0".repeat(64),
        );
        let operation = registry
            .begin_uninstall_operation(PreviewBundleId::Tauri)
            .unwrap();
        fs::remove_dir_all(registry.bundle_root(PreviewBundleId::Tauri)).unwrap();
        // Fault the commit, after creating the same lock as a prior installation.
        drop(registry.service_guard(true).unwrap());
        let mut permissions = fs::metadata(&registry.root).unwrap().permissions();
        permissions.set_mode(0o500);
        fs::set_permissions(&registry.root, permissions).unwrap();
        let failed = registry
            .retry_cleanup(PreviewBundleId::Tauri, &supported_node())
            .await;
        let mut permissions = fs::metadata(&registry.root).unwrap().permissions();
        permissions.set_mode(0o700);
        fs::set_permissions(&registry.root, permissions).unwrap();

        let error = failed.unwrap_err();
        let diagnostic = crate::response::diagnostic("previewBundleCleanupFailed", error);
        assert!(
            !diagnostic["data"]["handlingErrors"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        let pending = registry
            .install_record(PreviewBundleId::Tauri)
            .unwrap()
            .unwrap();
        assert!(pending.active.is_none());
        assert_eq!(pending.operation.unwrap().request_id, operation.request_id);
        assert!(!registry.bundle_root(PreviewBundleId::Tauri).exists());
        let settled = registry
            .retry_cleanup(PreviewBundleId::Tauri, &supported_node())
            .await
            .unwrap();
        assert!(!settled.installed);
        assert!(!settled.cleanup_pending);
    });
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
fn uninstall_rechecks_usage_under_exclusive_guard() {
    tauri::async_runtime::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let registry = PreviewBundleRegistry::for_test(
            directory.path().join("installed"),
            None,
            String::new(),
        );
        write_installed_version(&registry, PreviewBundleId::Tauri, "0.1.1");
        PreviewBundleRegistry::seed_test_installation(
            &registry.root,
            PreviewBundleId::Tauri,
            "0.1.1",
            &[],
            &"0".repeat(64),
        );
        let source = registry.bundle_root(PreviewBundleId::Tauri);
        let result = registry
            .uninstall(PreviewBundleId::Tauri, &supported_node(), |_| {
                assert!(
                    registry.service_guard(false).is_err(),
                    "exclusive guard is held during usage read"
                );
                Err("Bundle is occupied".into())
            })
            .await;
        assert!(result.is_err());
        assert!(
            source.is_dir(),
            "failed usage read must preserve installed material"
        );
        let record = registry
            .install_record(PreviewBundleId::Tauri)
            .unwrap()
            .unwrap();
        assert_eq!(record.active.unwrap().version, "0.1.1");
        assert!(record.operation.is_none());
    });
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
fn uninstall_rejects_a_shared_bundle_use_without_detaching_material() {
    tauri::async_runtime::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let registry = PreviewBundleRegistry::for_test(
            directory.path().join("installed"),
            None,
            String::new(),
        );
        write_installed_version(&registry, PreviewBundleId::Tauri, "0.1.1");
        PreviewBundleRegistry::seed_test_installation(
            &registry.root,
            PreviewBundleId::Tauri,
            "0.1.1",
            &[],
            &"0".repeat(64),
        );
        let _service_use = registry.service_guard(false).unwrap();
        assert!(
            registry
                .uninstall(PreviewBundleId::Tauri, &supported_node(), |_| Ok(()))
                .await
                .is_err()
        );
        let record = registry
            .install_record(PreviewBundleId::Tauri)
            .unwrap()
            .unwrap();
        assert_eq!(record.active.unwrap().version, "0.1.1");
        assert!(record.operation.is_none());
        assert!(
            registry
                .bundle_dir(PreviewBundleId::Tauri, "0.1.1")
                .exists()
        );
    });
}
