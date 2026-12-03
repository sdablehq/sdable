#![cfg(test)]
use super::*;

fn node() -> sdable_core::node_runtime::NodeRuntimeStatus {
    sdable_core::node_runtime::NodeRuntimeStatus {
        available: true,
        supported: true,
        command: Some("/fixture/node".into()),
        version: Some("v24.15.0".into()),
        source: Some("custom".into()),
        minimum_version: "20.19.0".into(),
        npm: None,
    }
}

fn install_record(registry: &PreviewBundleRegistry, version: &str) -> PathBuf {
    let path = registry.bundle_root(PreviewBundleId::Web).join(version);
    fs::create_dir_all(&path).unwrap();
    fs::write(
        path.join("manifest.json"),
        serde_json::to_vec(&InstalledManifest {
            service_protocol: service::ServiceBundleProtocol::CURRENT,
            protocol_version: PREVIEW_BUNDLE_PROTOCOL_VERSION,
            id: "web".into(),
            version: version.into(),
            entry: "provider.mjs".into(),
            sha256: "a".repeat(64),
        })
        .unwrap(),
    )
    .unwrap();
    path
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
fn absent_bundle_location_is_unknown_and_source_is_the_configured_catalog() {
    tauri::async_runtime::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let source = "https://downloads.example/catalog-v1.json";
        let registry = PreviewBundleRegistry::new(
            directory.path().join("installed"),
            Some(source.into()),
            String::new(),
        );
        let initial = registry.read_list();
        assert!(initial.iter().all(|status| status.installed_path.is_none()));
        assert!(
            initial
                .iter()
                .all(|status| status.catalog_url.as_deref() == Some(source))
        );
        assert!(!directory.path().join("installed").exists());
        let checked = registry
            .status(PreviewBundleId::Web, &node())
            .await
            .unwrap();
        assert_eq!(checked.installed_path, None);
        assert_eq!(checked.catalog_url.as_deref(), Some(source));
        assert!(!checked.installed);
    });
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
fn older_installed_location_follows_the_selected_manifest_and_survives_check_cache() {
    tauri::async_runtime::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let registry =
            PreviewBundleRegistry::new(directory.path().join("installed"), None, String::new());
        let installed = install_record(&registry, "1.0.0");
        PreviewBundleRegistry::seed_test_installation(
            &registry.root,
            PreviewBundleId::Web,
            "1.0.0",
            &[],
            &"a".repeat(64),
        );
        let expected = installed.display().to_string();
        let initial = registry.read_list().remove(0);
        assert_eq!(initial.installed_path.as_deref(), Some(expected.as_str()));
        assert_eq!(initial.catalog_url, None);
        assert!(!initial.update_available);
        assert_eq!(initial.version, None);
        let checked = registry
            .status(PreviewBundleId::Web, &node())
            .await
            .unwrap();
        assert_eq!(checked.installed_path, initial.installed_path);
        assert_eq!(
            registry.read_list()[0].installed_path,
            initial.installed_path
        );
        let json = serde_json::to_value(&checked).unwrap();
        assert_eq!(json["installedPath"], expected);
        assert!(json["catalogUrl"].is_null());
    });
}

#[test]
fn current_installed_location_uses_the_same_selection_as_version_comparison() {
    let directory = tempfile::tempdir().unwrap();
    let registry =
        PreviewBundleRegistry::new(directory.path().join("installed"), None, String::new());
    install_record(&registry, "1.0.0");
    let current = install_record(&registry, "1.1.0");
    PreviewBundleRegistry::seed_test_installation(
        &registry.root,
        PreviewBundleId::Web,
        "1.1.0",
        &["1.0.0"],
        &"a".repeat(64),
    );
    let status = registry.read_list().remove(0);
    assert_eq!(status.installed_version.as_deref(), Some("1.1.0"));
    assert_eq!(status.installed_path, Some(current.display().to_string()));
    assert!(!status.update_available);
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root enters the async production owner"
)]
#[test]
fn unreadable_manifest_keeps_installation_identity_and_reports_read_failure() {
    tauri::async_runtime::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let registry =
            PreviewBundleRegistry::new(directory.path().join("installed"), None, String::new());
        let path = install_record(&registry, "1.0.0");
        PreviewBundleRegistry::seed_test_installation(
            &registry.root,
            PreviewBundleId::Web,
            "1.0.0",
            &[],
            &"a".repeat(64),
        );
        fs::write(path.join("manifest.json"), "{}").unwrap();
        let checked = registry
            .status(PreviewBundleId::Web, &node())
            .await
            .unwrap();
        assert!(checked.installed);
        assert!(checked.error.is_some());
        assert_eq!(checked.catalog_url, None);
    });
}

#[test]
fn environment_registry_projects_the_selected_catalog_without_installing() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("bundles");
    let registry = PreviewBundleRegistry::from_configuration(
        root.clone(),
        crate::application_configuration::test_preview_configuration(),
    );
    let expected = crate::application_configuration::test_preview_configuration().catalog_url;
    assert!(
        registry
            .read_list()
            .iter()
            .all(|item| item.catalog_url.as_deref() == Some(expected.as_str()))
    );
    assert!(!root.exists());
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root exercises installed facts through async admission"
)]
#[test]
fn catalog_failure_does_not_reject_usable_installed_material() {
    let directory = tempfile::tempdir().unwrap();
    let (registry, _, _, _) = crate::service_bundle::tests::fixture(directory.path());
    let failure = sdable_core::error::ErrorScope::named("previewBundleMaterialsInvalid")
        .message("catalog detection failed");
    registry
        .candidates
        .lock()
        .unwrap()
        .insert("web".into(), Err(failure.clone().into()));
    tauri::async_runtime::block_on(async {
        let status = registry
            .status(PreviewBundleId::Web, &node())
            .await
            .unwrap();
        assert!(status.ready);
        assert_eq!(status.installed_version.as_deref(), Some("2.0.0"));
        assert_eq!(
            status.diagnostic.unwrap()["data"]["errorId"],
            serde_json::json!(failure.error_id())
        );
    });
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root exercises the shared installed-record error producer"
)]
#[test]
fn corrupt_installation_record_is_typed_before_availability_or_status_consumes_it() {
    let directory = tempfile::tempdir().unwrap();
    let (registry, _, _, _) = crate::service_bundle::tests::fixture(directory.path());
    let record = installation::record_path(&registry.root, PreviewBundleId::Web);
    fs::write(record, "{").unwrap();
    let availability = registry
        .configuration_material_available(PreviewBundleId::Web, None)
        .unwrap_err();
    assert!(
        availability
            .find_source::<sdable_core::error::ScopedError>()
            .is_some()
    );
    let response = crate::response::diagnostic("changeStartupFailed", availability);
    assert_eq!(
        response["code"],
        sdable_core::error::ErrorScope::named("previewBundleMaterialsInvalid")
            .descriptor()
            .code
            .get()
    );
    tauri::async_runtime::block_on(async {
        let (_, failure) = registry
            .status_observation(PreviewBundleId::Web, &node())
            .await
            .unwrap();
        let failure = failure.unwrap();
        assert!(
            failure
                .find_source::<sdable_core::error::ScopedError>()
                .is_some()
        );
        let response = crate::response::diagnostic("changeStartupFailed", failure);
        let status = registry.read_list().remove(0).diagnostic.unwrap();
        assert_eq!(status["code"], response["code"]);
        assert_eq!(status["data"]["errorId"], response["data"]["errorId"]);
    });
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root exercises combined material and catalog failure through the real owners"
)]
#[test]
fn catalog_failure_cannot_replace_material_observation_and_refresh_invalidates_it() {
    let directory = tempfile::tempdir().unwrap();
    let (mut registry, _, _, _) = crate::service_bundle::tests::fixture(directory.path());
    let catalog = directory.path().join("catalog.json");
    fs::write(&catalog, r#"{"schemaVersion":1,"bundles":[]}"#).unwrap();
    registry.catalog_url = Some(format!("file://{}", catalog.display()));
    registry.delivery_configuration.environment =
        crate::application_configuration::Environment::Test;
    let catalog_failure = sdable_core::error::ErrorScope::named("previewIntegrationProtocol")
        .message("catalog detection failed");
    registry
        .candidates
        .lock()
        .unwrap()
        .insert("web".into(), Err(catalog_failure.clone().into()));
    fs::write(
        directory.path().join("bundles/web/2.0.0/manifest.json"),
        "{}",
    )
    .unwrap();
    tauri::async_runtime::block_on(async {
        let (_, failure) = registry
            .status_observation(PreviewBundleId::Web, &node())
            .await
            .unwrap();
        let failure = failure.unwrap();
        let response = crate::response::diagnostic("changeStartupFailed", failure);
        let status = registry.read_list().remove(0);
        assert!(status.checked);
        let diagnostic = status.diagnostic.unwrap();
        assert_eq!(diagnostic["code"], response["code"]);
        assert_eq!(diagnostic["data"]["errorId"], response["data"]["errorId"]);
        assert_ne!(
            diagnostic["data"]["errorId"],
            serde_json::json!(catalog_failure.error_id())
        );
        let _ = registry.refresh_catalog().await;
        let refreshed = registry.read_list().remove(0);
        assert!(
            !refreshed.checked,
            "catalog owner refresh invalidates the old explicit observation"
        );
        assert_ne!(
            refreshed.diagnostic.unwrap()["data"]["errorId"],
            response["data"]["errorId"]
        );
    });
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root observes actual installation preparation and recovery"
)]
#[test]
fn preparing_recovery_invalidates_observation_without_changing_active_material() {
    let directory = tempfile::tempdir().unwrap();
    let (registry, _, _, _) = crate::service_bundle::tests::fixture(directory.path());
    let id = PreviewBundleId::Web;
    let _guard = registry.service_guard(true).unwrap();
    tauri::async_runtime::block_on(async {
        let initial = registry.status(id, &node()).await.unwrap();
        assert!(initial.ready);
        assert!(initial.diagnostic.is_none());
        let active = registry.install_record(id).unwrap().unwrap().active;
        registry
            .begin_material_operation(
                id,
                installation::Material {
                    version: "3.0.0".into(),
                    digest: "b".repeat(64),
                },
            )
            .unwrap();
        assert!(!registry.read_list().remove(0).checked);
        let preparing = registry.status(id, &node()).await.unwrap();
        let diagnostic = preparing.diagnostic.unwrap();
        assert!(
            registry
                .install_record(id)
                .unwrap()
                .unwrap()
                .operation
                .is_some()
        );
        assert_eq!(
            registry.read_list().remove(0).diagnostic.unwrap()["data"]["errorId"],
            diagnostic["data"]["errorId"]
        );
        registry.recover_installation(id).unwrap();
        let recovered_record = registry.install_record(id).unwrap().unwrap();
        assert_eq!(recovered_record.active, active);
        assert!(recovered_record.operation.is_none());
        let recovered = registry.read_list().remove(0);
        assert!(!recovered.checked);
        assert_eq!(recovered.installed_version, preparing.installed_version);
        assert_eq!(recovered.installed, preparing.installed);
        assert_eq!(recovered.cleanup_pending, preparing.cleanup_pending);
        assert!(recovered.diagnostic.is_none());
        let checked = registry.status(id, &node()).await.unwrap();
        assert!(checked.ready);
        assert!(checked.diagnostic.is_none());
    });
}
