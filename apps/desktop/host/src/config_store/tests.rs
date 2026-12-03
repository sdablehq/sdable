#![cfg(test)]
use super::*;
use serde::Deserialize;
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct Configuration {
    selected: String,
}

#[test]
fn two_readers_cannot_overwrite_a_committed_edit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("configuration.json");
    let store = ConfigurationStore::fixture(
        &path,
        Identity::application("test.configuration"),
        Configuration {
            selected: "original".into(),
        },
        |_| Ok(()),
    )
    .unwrap();
    let stale = store.view().unwrap().revision.unwrap();
    store
        .lock()
        .unwrap()
        .commit(Configuration {
            selected: "first".into(),
        })
        .unwrap();
    assert!(
        store
            .lock()
            .unwrap()
            .require_revision(&stale)
            .unwrap_err()
            .is_rejection()
    );
    assert_eq!(store.verified().unwrap().selected, "first");
}

#[test]
fn process_default_cannot_overwrite_failed_storage() {
    let store = ConfigurationStore::unavailable(
        Configuration {
            selected: "safe".into(),
        },
        "damaged original".into(),
    );
    let mut read = store.lock().unwrap();
    assert!(read.view().revision.is_none());
    assert!(
        read.commit(Configuration {
            selected: "replacement".into()
        })
        .is_err()
    );
    drop(read);
    assert!(store.verified().is_err());
    assert_eq!(store.lock().unwrap().selected, "safe");
}

#[test]
fn missing_database_never_creates_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("app.sqlite3");
    assert!(
        ConfigurationStore::<Configuration>::open(
            &path,
            Identity::application("test.configuration"),
            |_| Ok(())
        )
        .is_err()
    );
    assert!(!path.exists());
}
