#![cfg(test)]

use super::*;
use crate::application_configuration::{Environment, test_preview_configuration};

fn owner(root: &Path) -> ManagedComponent {
    let mut config = test_preview_configuration();
    config.environment = Environment::Test;
    config.catalog_url = tauri::Url::from_file_path(root.join("catalog.json"))
        .unwrap()
        .to_string();
    let mut owner = ManagedComponent::speech(root, config).unwrap();
    owner.delivery_tasks = Some(delivery::tests::task_owner().0);
    owner
}

#[tokio::test]
async fn offline_import_cannot_authorize_an_unsigned_catalog_or_bad_data() {
    let temp = tempfile::tempdir().unwrap();
    let owner = owner(temp.path());
    let file = temp.path().join("original.gguf");
    std::fs::write(&file, b"wrong").unwrap();
    std::fs::write(
        temp.path().join("catalog.json"),
        serde_json::to_vec(&local_import()).unwrap(),
    )
    .unwrap();
    assert!(owner.prepare_speech(None, |_| {}).await.is_err());
    assert!(
        owner
            .prepare_speech(Some(file.clone()), |_| {})
            .await
            .is_err()
    );
    assert_eq!(std::fs::read(file).unwrap(), b"wrong");
    assert!(!owner.directory().exists());
}

#[tokio::test]
async fn cancelling_after_first_chunk_does_not_publish_or_keep_the_writer_lease() {
    let temp = tempfile::tempdir().unwrap();
    let owner = owner(temp.path());
    let file = temp.path().join("import.gguf");
    std::fs::File::create(&file)
        .unwrap()
        .set_len(pin().size_bytes)
        .unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    tokio::select! {
        biased;
        chunk = rx.recv() => {
            let bytes = chunk.unwrap();
            assert!(bytes > 0 && bytes < pin().size_bytes);
        },
        _ = owner.prepare_speech(Some(file.clone()), move |bytes| { let _ = tx.try_send(bytes); }) =>
            panic!("import completed before cancellation"),
    }
    assert!(file.is_file());
    assert!(!owner.directory().exists());
    owner.remove_speech().await.unwrap();
    assert!(!owner.directory().exists());
}

#[test]
#[ignore = "requires a local verified GGUF file and an ephemeral signed catalog"]
fn signed_model_install_and_offline_import_respect_publication_boundary() {
    tauri::async_runtime::block_on(async {
        let temp = tempfile::tempdir().unwrap();
        let mut owner = owner(temp.path());
        owner.catalog_url = Some(std::env::var("SDABLE_TEST_SPEECH_CATALOG").unwrap());
        owner.public_key = std::env::var("SDABLE_TEST_COMPONENT_PUBLIC_KEY").unwrap();
        let original = PathBuf::from(std::env::var_os("SDABLE_TEST_SPEECH_MODEL").unwrap());
        let commit = owner.prepare_speech(None, |_| {}).await.unwrap();
        assert!(!owner.directory().exists());
        assert!(commit().unwrap().ready);
        let entry = owner.entry().unwrap().unwrap();
        assert_ne!(
            native_filesystem::file_identity(&entry).unwrap(),
            native_filesystem::file_identity(&original).unwrap()
        );
        verify(&entry).unwrap();
        // A metadata-only status may be fast, but reinstall must catch same-size damage.
        use std::io::Write;
        let mut changed = std::fs::OpenOptions::new()
            .write(true)
            .open(&entry)
            .unwrap();
        changed.write_all(b"bad!").unwrap();
        drop(changed);
        assert!(
            owner
                .prepare_speech(Some(original.clone()), |_| {})
                .await
                .is_err()
        );
        owner.remove_speech().await.unwrap();
        assert!(!entry.exists());
        owner.catalog_url = None;
        let install = owner
            .prepare_speech(Some(original.clone()), |_| {})
            .await
            .unwrap();
        assert!(install().unwrap().ready);
        assert!(owner.entry().unwrap().is_some());
        owner.remove_speech().await.unwrap();
        verify(&original).unwrap();
    });
}
