#![cfg(test)]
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

#[test]
fn never_accept_a_bundle_driver_or_remove_a_leased_version() {
    let root = tempfile::tempdir().unwrap();
    let owner = ManagedCua(root.path().join("components/cua"));
    let pin = Pin::read(cfg!(windows)).unwrap();
    let bundle = root.path().join("preview-tauri");
    fs::create_dir(&bundle).unwrap();
    fs::write(bundle.join(pin.entry()), b"fixture").unwrap();
    assert!(!owner.status().unwrap().installed);
    assert!(owner.acquire().is_err());
    let lock = owner.lock(false).unwrap();
    assert!(owner.remove().is_err());
    drop(lock);
    owner.remove().unwrap();
    assert!(bundle.join(pin.entry()).is_file());
}

#[test]
#[ignore = "requires pinned archive for this host"]
fn install_once_reuse_offline_share_across_sessions_and_remove() {
    tauri::async_runtime::block_on(async {
        let root = tempfile::tempdir().unwrap();
        let owner = ManagedCua::new(root.path());
        let path = std::env::var_os(if cfg!(windows) {
            "SDABLE_TEST_CUA_WINDOWS"
        } else {
            "SDABLE_TEST_CUA_MAC"
        })
        .unwrap();
        let url = tauri::Url::from_file_path(path).unwrap();
        let network = DownloadConfiguration {
            connect_timeout_seconds: 5,
            request_timeout_seconds: 30,
        };
        owner
            .install(Environment::Test, Some(url.to_string()), network.clone())
            .await
            .unwrap();
        assert!(owner.status().unwrap().valid);
        owner
            .install(Environment::Test, None, network.clone())
            .await
            .unwrap();
        let first = owner.acquire().unwrap();
        let second = ManagedCua::new(root.path()).acquire().unwrap();
        assert_eq!(first.path, second.path);
        drop(first);
        assert!(owner.remove().is_err());
        let path = second.path.clone();
        drop(second);
        fs::write(path, b"corrupt").unwrap();
        assert!(!owner.status().unwrap().valid);
        assert!(owner.acquire().is_err());
        assert!(
            owner
                .install(Environment::Test, None, network)
                .await
                .is_err()
        );
        owner.remove().unwrap();
        assert!(!owner.status().unwrap().installed);
    });
}
