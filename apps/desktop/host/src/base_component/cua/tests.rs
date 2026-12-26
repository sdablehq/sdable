#![cfg(test)]
use super::super::{Action, ComponentStatus};
use super::*;

#[test]
#[ignore = "requires both pinned driver archives"]
fn pinned_archives_extract_verify_and_detect_replacement() {
    for (windows, variable) in [
        (false, "SDABLE_TEST_CUA_MAC"),
        (true, "SDABLE_TEST_CUA_WINDOWS"),
    ] {
        let pin = Pin::read(windows).unwrap();
        let archive = std::env::var_os(variable).expect("missing pinned CUA archive");
        let directory = tempfile::tempdir().unwrap();
        let bytes = fs::read(&archive).unwrap();
        assert_eq!(bytes.len() as u64, pin.size_bytes);
        assert_eq!(format!("{:x}", Sha256::digest(&bytes)), pin.archive_sha256);
        pin.extract(Path::new(&archive), directory.path()).unwrap();
        fs::write(directory.path().join(pin.entry()), b"changed").unwrap();
        assert!(pin.verify(directory.path()).is_err());
    }
}

fn owner(root: &Path) -> ManagedComponent {
    let mut config = crate::application_configuration::test_preview_configuration();
    config.environment = crate::application_configuration::Environment::Test;
    if let Ok(catalog) = std::env::var("SDABLE_TEST_CUA_CATALOG") {
        config.catalog_url = catalog;
        config.public_key = std::env::var("SDABLE_TEST_COMPONENT_PUBLIC_KEY").unwrap();
    }
    let mut owner = ManagedComponent::cua_from_configuration(root, config).unwrap();
    owner.delivery_tasks = Some(delivery::tests::task_owner().0);
    owner
}

#[test]
fn never_accept_a_bundle_driver_or_remove_a_leased_version() {
    let root = tempfile::tempdir().unwrap();
    let owner = owner(root.path());
    let pin = Pin::read(cfg!(windows)).unwrap();
    let bundle = root.path().join("preview-tauri");
    fs::create_dir(&bundle).unwrap();
    fs::write(bundle.join(pin.entry()), b"fixture").unwrap();
    assert!(!owner.status_blocking(false).installed);
    assert!(owner.acquire().is_err());
    let lock = owner.lock(false).unwrap();
    assert!(owner.lock(true).is_err());
    let result: Result<ComponentStatus, crate::response::CommandError> =
        tauri::async_runtime::block_on(async {
            crate::command_error_scope!("storageMaintenance", async {
                owner.shared_operation(Action::Remove).await
            })
        });
    assert!(result.is_err());
    drop(lock);
    assert!(owner.lock(true).is_ok());
    assert!(bundle.join(pin.entry()).is_file());
}

#[test]
#[ignore = "requires both pinned upstream archives and a signed test catalog"]
fn install_once_reuse_offline_share_across_sessions_and_remove() {
    tauri::async_runtime::block_on(async {
        let root = tempfile::tempdir().unwrap();
        let first_owner = owner(root.path());
        let second_owner = owner(root.path());
        let checked = first_owner.shared_operation(Action::Check).await.unwrap();
        assert!(
            checked.checked && checked.error.is_none() && !checked.installed,
            "{checked:?}"
        );
        assert!(
            first_owner
                .shared_operation(Action::Install)
                .await
                .unwrap()
                .ready
        );
        let catalog = tauri::Url::parse(&first_owner.delivery_configuration.catalog_url)
            .unwrap()
            .to_file_path()
            .unwrap();
        let published = fs::read(&catalog).unwrap();
        let dir = first_owner.directory();
        for name in [
            "asset-v1.json",
            "THIRD-PARTY-NOTICES.txt",
            "asset-v1.json.lock",
            "THIRD-PARTY-NOTICES.txt.lock",
        ] {
            let file = dir.join(name);
            if file.exists() {
                fs::remove_file(file).unwrap();
            }
        }
        assert!(
            first_owner
                .shared_operation(Action::Status)
                .await
                .unwrap()
                .update_available
        );
        assert!(first_owner.acquire().is_err());
        let archive: super::super::Asset = serde_json::from_slice(&published).unwrap();
        let source = tauri::Url::parse(&archive.url)
            .unwrap()
            .to_file_path()
            .unwrap();
        assert!(source.starts_with(catalog.parent().unwrap()));
        let hidden = source.with_extension("offline");
        fs::rename(&source, &hidden).unwrap();
        assert!(
            first_owner
                .shared_operation(Action::Install)
                .await
                .unwrap()
                .ready
        );
        fs::rename(&hidden, &source).unwrap();
        let mut tampered: super::super::Asset = serde_json::from_slice(&published).unwrap();
        tampered.signature = "invalid".into();
        fs::write(&catalog, serde_json::to_vec(&tampered).unwrap()).unwrap();
        assert!(
            second_owner
                .shared_operation(Action::Check)
                .await
                .unwrap()
                .error
                .is_some()
        );
        assert!(
            second_owner
                .shared_operation(Action::Install)
                .await
                .is_err()
        );
        fs::remove_file(&catalog).unwrap();
        let first = first_owner.acquire().unwrap();
        let second = second_owner.acquire().unwrap();
        assert_eq!(first.path, second.path);
        drop(first);
        assert!(
            second_owner
                .shared_operation(Action::Status)
                .await
                .unwrap()
                .in_use
        );
        assert!(first_owner.shared_operation(Action::Remove).await.is_err());
        assert!(first_owner.shared_operation(Action::Install).await.is_err());
        let path = second.path.clone();
        drop(second);
        fs::write(&catalog, published).unwrap();
        fs::write(path, b"corrupt").unwrap();
        let damaged = first_owner.shared_operation(Action::Status).await.unwrap();
        assert!(damaged.installed && !damaged.ready && !damaged.update_available);
        assert!(first_owner.acquire().is_err());
        assert!(first_owner.shared_operation(Action::Install).await.is_err());
        assert!(
            !first_owner
                .shared_operation(Action::Remove)
                .await
                .unwrap()
                .installed
        );
    });
}

#[cfg(windows)]
#[test]
#[ignore = "explicit Windows private-pipe acceptance only"]
fn installed_driver_private_pipe_and_shutdown() {
    tauri::async_runtime::block_on(async {
        let root = tempfile::tempdir().unwrap();
        let owner = owner(root.path());
        assert!(owner.shared_operation(Action::Install).await.unwrap().ready);
        let driver = owner.acquire().unwrap();
        crate::native_preview::verify_transport(&driver.path).unwrap();
        drop(driver);
        assert!(
            !owner
                .shared_operation(Action::Remove)
                .await
                .unwrap()
                .installed
        );
    });
}
