#![cfg(test)]
#![allow(
    clippy::disallowed_methods,
    reason = "Synchronous Rust test entry points explicitly drive awaited owner operations"
)]
use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use ed25519_dalek::{Signer, SigningKey};

pub(crate) async fn install_live_asset(root: &Path) -> ManagedComponent {
    let mut owner = ManagedComponent::tilt_from_configuration(
        root.to_path_buf(),
        crate::application_configuration::test_preview_configuration(),
    )
    .unwrap();
    owner.delivery_tasks = Some(crate::managed_component_delivery::tests::task_owner().0);
    owner.source_kind = "test".into();
    owner.catalog_url = Some(std::env::var("SDABLE_TILT_LIVE_CATALOG").unwrap());
    assert!(owner.install(use_guard(&owner)).await.unwrap().ready);
    owner
}

const FIXTURE_ARCHIVE: &str = if cfg!(windows) {
    "source.zip"
} else {
    "source.tar.gz"
};

fn fixture(root: &Path) -> ManagedComponent {
    fixture_version(root, "0.37.7", b"fixture")
}

fn fixture_version(root: &Path, version: &str, content: &[u8]) -> ManagedComponent {
    let archive = root.join(FIXTURE_ARCHIVE);
    if cfg!(windows) {
        use std::io::Write;
        let mut writer = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
        for name in Kind::Tilt.required_files() {
            writer
                .start_file(
                    name,
                    zip::write::SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Stored),
                )
                .unwrap();
            writer.write_all(content).unwrap();
        }
        writer.finish().unwrap();
    } else {
        let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
            fs::File::create(&archive).unwrap(),
            flate2::Compression::default(),
        ));
        for name in Kind::Tilt.required_files() {
            let mut header = tar::Header::new_gnu();
            header.set_size(content.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder.append_data(&mut header, name, content).unwrap();
        }
        builder.into_inner().unwrap().finish().unwrap();
    }
    let signing = SigningKey::from_bytes(&[42; 32]);
    let mut asset = Asset {
        schema_version: 1,
        version: version.into(),
        platform: if cfg!(windows) { "windows" } else { "darwin" }.into(),
        arch: std::env::consts::ARCH.into(),
        upstream_url: "https://example.invalid/tilt.tar.gz".into(),
        url: tauri::Url::from_file_path(&archive).unwrap().to_string(),
        size_bytes: fs::metadata(&archive).unwrap().len(),
        sha256: format!("{:x}", Sha256::digest(fs::read(&archive).unwrap())),
        binary_sha256: format!("{:x}", Sha256::digest(content)),
        entry: Kind::Tilt.entry().into(),
        required_files: Kind::Tilt
            .required_files()
            .into_iter()
            .map(String::from)
            .collect(),
        notices_text: "Fixture notice and upstream source".into(),
        signature: String::new(),
    };
    asset.signature = BASE64.encode(
        signing
            .sign(asset.signing_payload(Kind::Tilt).as_bytes())
            .to_bytes(),
    );
    let catalog = root.join("catalog.json");
    fs::write(&catalog, serde_json::to_vec(&asset).unwrap()).unwrap();
    let mut delivery_configuration = crate::application_configuration::test_preview_configuration();
    delivery_configuration.environment = crate::application_configuration::Environment::Test;
    delivery_configuration.catalog_url = tauri::Url::from_file_path(&catalog).unwrap().to_string();
    delivery_configuration.public_key = BASE64.encode(signing.verifying_key().as_bytes());
    ManagedComponent {
        kind: Kind::Tilt,
        delivery_configuration,
        root: root.join("managed"),
        delivery_tasks: Some(crate::managed_component_delivery::tests::task_owner().0),
        catalog_url: Some(tauri::Url::from_file_path(&catalog).unwrap().to_string()),
        source_kind: "test".into(),
        public_key: BASE64.encode(signing.verifying_key().as_bytes()),
        distribution: Distribution {
            version: asset.version.clone(),
            platform: if cfg!(windows) {
                "win32-x64"
            } else {
                "darwin-arm64"
            }
            .into(),
            url: asset.upstream_url,
            archive_sha256: asset.sha256,
            binary_sha256: asset.binary_sha256,
        },
    }
}

#[test]
fn signed_asset_installs_reopens_reuses_and_uninstalls_without_app_resources() {
    tauri::async_runtime::block_on(async {
        let root = tempfile::tempdir().unwrap();
        let owner = fixture(root.path());
        assert!(owner.entry().unwrap().is_none());
        assert!(!owner.report_status(false, false).await.unwrap().ready);
        assert!(!owner.root.exists());
        assert!(owner.install(use_guard(&owner)).await.unwrap().ready);
        let entry = owner.entry().unwrap().unwrap();
        let modified = fs::metadata(&entry).unwrap().modified().unwrap();
        assert!(
            owner
                .clone()
                .install(use_guard(&owner))
                .await
                .unwrap()
                .ready
        );
        assert_eq!(fs::metadata(&entry).unwrap().modified().unwrap(), modified);
        assert!(!owner.uninstall(use_guard(&owner)).await.unwrap().installed);
        assert!(owner.entry().unwrap().is_none());
    });
}

#[test]
fn failed_download_and_interrupted_staging_cannot_replace_committed_assets() {
    tauri::async_runtime::block_on(async {
        let root = tempfile::tempdir().unwrap();
        let owner = fixture(root.path());
        fs::create_dir_all(owner.root.join(".staging-interrupted/material")).unwrap();
        fs::write(root.path().join(FIXTURE_ARCHIVE), b"bad archive").unwrap();
        assert!(owner.install(use_guard(&owner)).await.is_err());
        assert!(owner.clone().entry().unwrap().is_none());
        assert!(!owner.directory().exists());
    });
}

#[test]
fn release_source_does_not_fall_back_and_signature_binds_notices() {
    tauri::async_runtime::block_on(async {
        let root = tempfile::tempdir().unwrap();
        let owner = fixture(root.path());
        assert!(owner.install(use_guard(&owner)).await.unwrap().ready);
        let before = fs::read(owner.entry().unwrap().unwrap()).unwrap();
        let mut release = owner.clone();
        release.source_kind = "release".into();
        release.delivery_configuration.environment =
            crate::application_configuration::Environment::Production;
        assert!(
            release
                .install(use_guard(&release))
                .await
                .unwrap_err()
                .as_error()
                .to_string()
                .contains("environment")
        );
        let path = root.path().join("catalog.json");
        let mut asset: Asset = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        asset.notices_text = "changed".into();
        fs::write(&path, serde_json::to_vec(&asset).unwrap()).unwrap();
        assert!(
            owner
                .install(use_guard(&owner))
                .await
                .unwrap_err()
                .as_error()
                .to_string()
                .contains("signature")
        );
        assert_eq!(fs::read(owner.entry().unwrap().unwrap()).unwrap(), before);
    });
}

#[test]
#[ignore = "requires the signed real Tilt catalog at SDABLE_TILT_LIVE_CATALOG"]
fn signed_upstream_asset_installs_and_executes_outside_workspace() {
    tauri::async_runtime::block_on(async {
        let root = tempfile::tempdir().unwrap();
        let mut owner = ManagedComponent::tilt_from_configuration(
            root.path().join("managed"),
            crate::application_configuration::test_preview_configuration(),
        )
        .unwrap();
        owner.delivery_tasks = Some(crate::managed_component_delivery::tests::task_owner().0);
        owner.source_kind = "test".into();
        owner.catalog_url = Some(std::env::var("SDABLE_TILT_LIVE_CATALOG").unwrap());
        assert!(owner.install(use_guard(&owner)).await.unwrap().ready);
        let entry = owner.clone().entry().unwrap().unwrap();
        let output = std::process::Command::new(entry)
            .arg("version")
            .current_dir(root.path())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout).starts_with("v0.37.7,"));
        assert!(!owner.uninstall(use_guard(&owner)).await.unwrap().ready);
    });
}

#[test]
fn upstream_version_change_keeps_old_asset_and_recovers_by_explicit_retry() {
    tauri::async_runtime::block_on(async {
        let root = tempfile::tempdir().unwrap();
        let old = fixture(root.path());
        old.install(use_guard(&old)).await.unwrap();
        let current = fixture_version(root.path(), "0.37.8", b"new upstream bytes");
        let archive = fs::read(root.path().join(FIXTURE_ARCHIVE)).unwrap();
        fs::write(root.path().join(FIXTURE_ARCHIVE), b"incomplete download").unwrap();
        assert!(current.install(use_guard(&current)).await.is_err());
        let status = current.report_status(false, false).await.unwrap();
        assert!(status.installed && status.update_available && !status.ready);
        assert_eq!(status.installed_version.as_deref(), Some("0.37.7"));
        let old_entry = old.clone().entry().unwrap().unwrap();
        let prior_bytes = fs::read(&old_entry).unwrap();
        let catalog_path = root.path().join("catalog.json");
        let valid_catalog = fs::read(&catalog_path).unwrap();
        let mut cross_environment: Asset = serde_json::from_slice(&valid_catalog).unwrap();
        cross_environment.url = "https://remote.invalid/tilt.tar.gz".into();
        fs::write(
            &catalog_path,
            serde_json::to_vec(&cross_environment).unwrap(),
        )
        .unwrap();
        assert!(
            current
                .install(use_guard(&current))
                .await
                .unwrap_err()
                .as_error()
                .to_string()
                .contains("environment")
        );
        assert_eq!(fs::read(&old_entry).unwrap(), prior_bytes);
        assert_eq!(
            current
                .report_status(false, false)
                .await
                .unwrap()
                .installed_version
                .as_deref(),
            Some("0.37.7")
        );
        fs::write(&catalog_path, valid_catalog).unwrap();
        fs::write(root.path().join(FIXTURE_ARCHIVE), archive).unwrap();
        assert!(current.install(use_guard(&current)).await.unwrap().ready);
        assert!(old.clone().entry().unwrap().is_some());
        assert!(
            !current
                .uninstall(use_guard(&current))
                .await
                .unwrap()
                .installed
        );
        assert!(old.entry().unwrap().is_none());
    });
}

#[test]
fn interrupted_retirement_reopens_as_pending_and_explicit_uninstall_finishes_cleanup() {
    tauri::async_runtime::block_on(async {
        let root = tempfile::tempdir().unwrap();
        let owner = fixture(root.path());
        owner.install(use_guard(&owner)).await.unwrap();
        let retired = owner
            .root
            .join(format!(".retired-{}", owner.distribution.archive_sha256));
        fs::rename(owner.directory(), &retired).unwrap();
        let reopened = owner.clone();
        let status = reopened.report_status(false, false).await.unwrap();
        assert!(!status.installed && !status.ready && status.cleanup_pending);
        assert!(reopened.entry().unwrap().is_none());
        let status = reopened.uninstall(use_guard(&reopened)).await.unwrap();
        assert!(!status.installed && !status.cleanup_pending);
        assert!(!retired.exists());
    });
}

#[test]
fn owner_failure_keeps_identity_through_command_and_status_projection() {
    tauri::async_runtime::block_on(async {
        let root = tempfile::tempdir().unwrap();
        let mut owner = fixture(root.path());
        owner.source_kind = "release".into();
        owner.delivery_configuration.environment =
            crate::application_configuration::Environment::Production;
        let error = owner.install(use_guard(&owner)).await.unwrap_err();
        let typed = error
            .find_source::<sdable_core::error::ScopedError>()
            .unwrap()
            .clone();
        let diagnostic = crate::response::diagnostic("check_tilt", error.clone());
        let recovered = crate::response::error_from_response(&diagnostic).unwrap();
        let response = crate::response::transport_error(
            sdable_core::error::ErrorScope::named("install_tilt"),
            error,
        );
        assert_eq!(typed.code.get(), 90514);
        assert_eq!(
            typed.diagnostic_data()["errorId"],
            recovered.diagnostic_data()["errorId"]
        );
        assert_eq!(
            typed.diagnostic_data()["errorId"],
            response.diagnostic_data()["errorId"]
        );
    });
}

#[test]
fn shared_catalog_resolution_rejects_cross_environment_artifact_urls() {
    tauri::async_runtime::block_on(async {
        use crate::application_configuration::Environment;
        for (catalog, artifact, environment) in [
            (
                "file:///fixture/catalog.json",
                "https://remote.invalid/archive.tar.gz",
                Environment::Test,
            ),
            (
                "https://release.invalid/catalog.json",
                "file:///fixture/archive.tar.gz",
                Environment::Production,
            ),
        ] {
            assert!(
                delivery::resolve_artifact_url(catalog, artifact, environment)
                    .unwrap_err()
                    .as_error()
                    .to_string()
                    .contains("environment")
            );
        }
        assert_eq!(
            delivery::resolve_artifact_url(
                "file:///fixture/catalog.json",
                "archive.tar.gz",
                Environment::Test,
            )
            .unwrap(),
            "file:///fixture/archive.tar.gz"
        );
    });
}

#[test]
fn async_status_reports_real_read_failure_and_explicit_retry_recovers() {
    let root = tempfile::tempdir().unwrap();
    let owner = fixture(root.path());
    fs::write(&owner.root, b"not a component directory").unwrap();
    tauri::async_runtime::block_on(async {
        let (_, failure) = owner.status_observation(false, false).await.unwrap();
        let failure = failure.unwrap();
        let typed = failure
            .find_source::<sdable_core::error::ScopedError>()
            .unwrap();
        assert_eq!(typed.code.get(), 90514);
        fs::remove_file(&owner.root).unwrap();
        let retried = owner.report_status(false, false).await.unwrap();
        assert!(!retried.installed && !retried.ready);
    });
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root exercises immutable publication through the async owner"
)]
#[test]
fn async_publication_failure_releases_use_lease_and_explicit_retry_installs() {
    let root = tempfile::tempdir().unwrap();
    let owner = fixture(root.path());
    let registry = crate::preview_bundle::PreviewBundleRegistry::from_configuration(
        root.path().join("bundles"),
        crate::application_configuration::test_preview_configuration(),
    );
    let archive = root.path().join(FIXTURE_ARCHIVE);
    let original = fs::read(&archive).unwrap();
    fs::write(&archive, b"incomplete download").unwrap();
    tauri::async_runtime::block_on(async {
        assert!(
            owner
                .install(registry.service_guard(true).unwrap())
                .await
                .is_err()
        );
        assert!(owner.entry().unwrap().is_none());
        fs::write(&archive, original).unwrap();
        assert!(
            owner
                .install(registry.service_guard(true).unwrap())
                .await
                .unwrap()
                .ready
        );
        assert!(
            !owner
                .uninstall(registry.service_guard(true).unwrap())
                .await
                .unwrap()
                .installed
        );
    });
}

fn use_guard(owner: &ManagedComponent) -> crate::preview_bundle::ServiceUseGuard {
    crate::preview_bundle::PreviewBundleRegistry::from_configuration(
        owner.root.with_extension("bundle-use"),
        crate::application_configuration::test_preview_configuration(),
    )
    .service_guard(true)
    .unwrap()
}

#[path = "cancellation_tests.rs"]
mod cancellation_tests;

#[test]
fn uninstall_preserves_unowned_directories_and_unlisted_files() {
    tauri::async_runtime::block_on(async {
        let root = tempfile::tempdir().unwrap();
        let owner = fixture(root.path());
        let unrelated = owner.root.join("a".repeat(64));
        let retired = owner.root.join(format!(".retired-{}", "b".repeat(64)));
        for path in [&unrelated, &retired] {
            fs::create_dir_all(path).unwrap();
            fs::write(path.join("private"), b"untouched").unwrap();
        }
        assert!(!owner.status_blocking(false).installed);
        assert!(owner.install(use_guard(&owner)).await.unwrap().ready);
        let extra = owner.directory().join("unowned");
        fs::write(&extra, b"untouched").unwrap();
        assert!(
            owner
                .uninstall(use_guard(&owner))
                .await
                .unwrap()
                .error
                .is_some()
        );
        assert_eq!(fs::read(&extra).unwrap(), b"untouched");
        fs::remove_file(&extra).unwrap();
        assert!(!owner.uninstall(use_guard(&owner)).await.unwrap().installed);
        for path in [&unrelated, &retired] {
            assert_eq!(fs::read(path.join("private")).unwrap(), b"untouched");
        }
    });
}

#[test]
fn replaced_component_stage_is_neither_published_nor_removed() {
    let root = tempfile::tempdir().unwrap();
    let stage = super::installation::ComponentStage::new(root.path()).unwrap();
    let original = root.path().join("moved");
    let destination = root.path().join("live");
    fs::rename(stage.path(), &original).unwrap();
    fs::create_dir(stage.path()).unwrap();
    let marker = stage.path().join("unrelated");
    fs::write(&marker, b"keep").unwrap();
    assert!(stage.publish(&destination).is_err());
    drop(stage);
    assert_eq!(fs::read(marker).unwrap(), b"keep");
    assert!(!destination.exists());
    assert!(original.is_dir());
}

#[test]
#[ignore = "requires signed upstream fixture from the local component verification script"]
fn staged_tilt_catalog_round_trip() {
    tauri::async_runtime::block_on(async {
        let root = tempfile::tempdir().unwrap();
        let mut config = crate::application_configuration::test_preview_configuration();
        config.environment = crate::application_configuration::Environment::Test;
        config.catalog_url = std::env::var("SDABLE_TEST_TILT_CATALOG").unwrap();
        config.public_key = std::env::var("SDABLE_TEST_COMPONENT_PUBLIC_KEY").unwrap();
        let mut owner =
            ManagedComponent::tilt_from_configuration(root.path().join("tilt"), config).unwrap();
        owner.delivery_tasks = Some(crate::managed_component_delivery::tests::task_owner().0);
        assert!(owner.install(use_guard(&owner)).await.unwrap().ready);
        assert!(owner.entry().unwrap().unwrap().is_file());
        assert!(!owner.uninstall(use_guard(&owner)).await.unwrap().installed);
    });
}
