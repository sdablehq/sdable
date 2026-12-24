#![cfg(test)]
use super::*;
use std::{process::Command, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    name: String,
}

fn valid(value: &Settings) -> Result<(), String> {
    if value.name.trim().is_empty() {
        Err("empty name".into())
    } else {
        Ok(())
    }
}

fn sample() -> Settings {
    Settings {
        name: "first".into(),
    }
}
fn identity() -> Identity {
    Identity::application("app.settings", 2)
}

#[test]
fn stale_snapshot_and_two_logical_owners_cannot_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let store = ManagedJson::create(&path, identity(), sample(), valid).unwrap();
    let stale = store.snapshot().unwrap();
    assert!(matches!(
        ManagedJson::<Settings>::open(&path, identity(), valid),
        Err(StorageError::Busy)
    ));
    let saved = store
        .update(&stale.revision, |candidate| {
            candidate.name = "second".into();
            Ok(())
        })
        .unwrap();
    assert_ne!(saved.revision, stale.revision);
    assert!(matches!(
        store.update(&stale.revision, |_| Ok(())),
        Err(StorageError::Conflict)
    ));
    assert_eq!(
        read_current::<Settings>(&path, &identity(), valid)
            .unwrap()
            .value
            .name,
        "second"
    );
    drop(store);
    assert_eq!(
        ManagedJson::<Settings>::open(&path, identity(), valid)
            .unwrap()
            .snapshot()
            .unwrap()
            .value
            .name,
        "second"
    );
}

#[test]
fn admission_preflight_runs_under_writer_lease_before_first_publish_or_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let deny = |target: &Path| {
        assert!(matches!(
            WriterLease::try_acquire(target),
            Err(StorageError::Busy)
        ));
        Err(StorageError::KnownUncommitted("pending receipt".into()))
    };
    assert!(matches!(
        ManagedJson::create_checked(&path, identity(), sample(), valid, deny),
        Err(StorageError::KnownUncommitted(_))
    ));
    assert!(
        !path.exists(),
        "rejected create must not materialize a default"
    );
    let store = ManagedJson::create(&path, identity(), sample(), valid).unwrap();
    let original = fs::read(&path).unwrap();
    drop(store);
    assert!(matches!(
        ManagedJson::<Settings>::open_checked(&path, identity(), valid, deny),
        Err(StorageError::KnownUncommitted(_))
    ));
    assert_eq!(fs::read(&path).unwrap(), original);
    assert!(ManagedJson::<Settings>::open(&path, identity(), valid).is_ok());
}

#[test]
fn independent_process_respects_stable_lease_across_target_replace() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let store = ManagedJson::create(&path, identity(), sample(), valid).unwrap();
    let current = store.snapshot().unwrap();
    store
        .update(&current.revision, |candidate| {
            candidate.name = "new".into();
            Ok(())
        })
        .unwrap();
    let child = std::env::current_exe().unwrap();
    let run = |busy: bool| {
        let output = Command::new(&child)
            .arg("--exact")
            .arg("managed_storage::tests::lease_child_probe")
            .env("SDABLE_TEST_LOCK_TARGET", &path)
            .env("SDABLE_TEST_LOCK_EXPECT_BUSY", if busy { "1" } else { "0" })
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    run(true);
    drop(store);
    run(false);
}

#[test]
fn lease_child_probe() {
    let Ok(path) = std::env::var("SDABLE_TEST_LOCK_TARGET") else {
        return;
    };
    let result = WriterLease::try_acquire(Path::new(&path));
    if std::env::var("SDABLE_TEST_LOCK_EXPECT_BUSY").unwrap() == "1" {
        assert!(matches!(result, Err(StorageError::Busy)));
    } else {
        assert!(result.is_ok(), "lease should be released: {result:?}");
    }
}

struct BeforeWriteFailure;
impl publication::FaultHook for BeforeWriteFailure {
    fn before_write(&self) -> Result<(), StorageError> {
        Err(StorageError::KnownUncommitted(
            "injected before write".into(),
        ))
    }
}

struct AfterPublishFailure;
impl publication::FaultHook for AfterPublishFailure {
    fn after_publish(&self) -> Result<(), StorageError> {
        Err(
            StorageError::CommitUncertain("injected directory sync failure".into())
                .with_cause(std::io::Error::other("directory fsync failed")),
        )
    }
}

#[test]
fn prepublication_failure_preserves_memory_and_disk() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let store = ManagedJson::create(&path, identity(), sample(), valid).unwrap();
    let old = store.snapshot().unwrap();
    let disk = fs::read(&path).unwrap();
    let error = store
        .update_inner(
            &old.revision,
            |candidate| {
                candidate.name = "would be new".into();
                Ok(())
            },
            BeforeWriteFailure,
        )
        .unwrap_err();
    assert!(matches!(error, StorageError::KnownUncommitted(_)));
    assert_eq!(fs::read(&path).unwrap(), disk);
    assert_eq!(store.snapshot().unwrap().revision, old.revision);
    let temporary: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".tmp"))
        .collect();
    assert!(temporary.is_empty());
}

#[test]
fn postpublication_failure_fences_until_reconcile() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let store = ManagedJson::create(&path, identity(), sample(), valid).unwrap();
    let old = store.snapshot().unwrap();
    let error = store
        .update_inner(
            &old.revision,
            |candidate| {
                candidate.name = "published".into();
                Ok(())
            },
            AfterPublishFailure,
        )
        .unwrap_err();
    assert!(matches!(
        error.root_failure(),
        StorageError::CommitUncertain(_)
    ));
    assert!(matches!(
        error,
        StorageError::Caused { ref cause, .. }
            if cause.find_source::<std::io::Error>().is_some()
    ));
    assert!(matches!(store.snapshot(), Err(StorageError::Fenced)));
    assert!(matches!(
        store.update(&old.revision, |_| Ok(())),
        Err(StorageError::Fenced)
    ));
    assert_eq!(
        read_current::<Settings>(&path, &identity(), valid)
            .unwrap()
            .value
            .name,
        "published"
    );
    assert_eq!(
        store.reconcile().unwrap(),
        ReconcileOutcome::CandidateCommitted
    );
    assert_eq!(store.snapshot().unwrap().value.name, "published");
    drop(store);
    assert_eq!(
        ManagedJson::<Settings>::open(&path, identity(), valid)
            .unwrap()
            .snapshot()
            .unwrap()
            .value
            .name,
        "published"
    );
}

#[test]
fn restored_backup_gets_fresh_identity_and_old_edit_conflicts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let store = ManagedJson::create(&path, identity(), sample(), valid).unwrap();
    let old = store.snapshot().unwrap();
    let before = fs::read(&path).unwrap();
    let changed = store
        .update(&old.revision, |candidate| {
            candidate.name = "second".into();
            Ok(())
        })
        .unwrap();
    drop(store);
    let lease = WriterLease::try_acquire(&path).unwrap();
    let (restored, bytes) = serialize_current(&identity(), &sample(), valid).unwrap();
    publish_bytes(&lease, &path, &bytes, PublicationMode::Replace).unwrap();
    drop(lease);
    assert_ne!(restored.revision, old.revision);
    assert_ne!(restored.revision, changed.revision);
    assert_ne!(before, fs::read(&path).unwrap());
    let reopened = ManagedJson::<Settings>::open(&path, identity(), valid).unwrap();
    assert!(matches!(
        reopened.update(&old.revision, |_| Ok(())),
        Err(StorageError::Conflict)
    ));
    assert!(matches!(
        reopened.update(&changed.revision, |_| Ok(())),
        Err(StorageError::Conflict)
    ));
}

#[test]
fn unknown_or_future_content_is_never_replaced_by_create_or_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(&path, b"{\"name\":\"old\"}").unwrap();
    assert!(matches!(
        ManagedJson::<Settings>::open(&path, identity(), valid),
        Err(StorageError::Legacy)
    ));
    assert!(matches!(
        ManagedJson::create(&path, identity(), sample(), valid),
        Err(StorageError::AlreadyExists)
    ));
    let raw = fs::read(&path).unwrap();
    assert_eq!(raw, b"{\"name\":\"old\"}");
    let (snapshot, bytes) =
        serialize_current(&Identity::application("app.settings", 99), &sample(), valid).unwrap();
    assert!(!snapshot.revision.as_str().is_empty());
    fs::write(&path, &bytes).unwrap();
    assert!(matches!(
        ManagedJson::<Settings>::open(&path, identity(), valid),
        Err(StorageError::FutureVersion(99))
    ));
    assert_eq!(fs::read(&path).unwrap(), bytes);
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LenientSettings {
    #[serde(default)]
    enabled: bool,
}

#[test]
fn current_data_cannot_silently_drop_unknown_or_defaulted_fields() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let identity = Identity::application("app.lenient", 1);
    let store = ManagedJson::create(
        &path,
        identity.clone(),
        LenientSettings { enabled: true },
        |_| Ok(()),
    )
    .unwrap();
    drop(store);
    let original = fs::read(&path).unwrap();
    for damaged in [
        serde_json::json!({"enabled": true, "unexpected": "must survive"}),
        serde_json::json!({}),
    ] {
        let mut envelope: serde_json::Value = serde_json::from_slice(&original).unwrap();
        envelope["data"] = damaged;
        let bytes = serde_json::to_vec_pretty(&envelope).unwrap();
        fs::write(&path, &bytes).unwrap();
        let read = read_current::<LenientSettings>(&path, &identity, |_| Ok(())).unwrap_err();
        assert!(matches!(read.root_failure(), StorageError::Corrupt(_)));
        let open = ManagedJson::<LenientSettings>::open(&path, identity.clone(), |_| Ok(()))
            .err()
            .unwrap();
        assert!(matches!(open.root_failure(), StorageError::Corrupt(_)));
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn malformed_managed_json_keeps_serde_cause_and_corrupt_class() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(&path, b"{bad").unwrap();
    let error = read_envelope_header(&path).unwrap_err();
    assert!(matches!(error.root_failure(), StorageError::Corrupt(_)));
    let StorageError::Caused { cause, .. } = &error else {
        panic!("serde failure must keep its source");
    };
    assert!(cause.find_source::<serde_json::Error>().is_some());
    let diagnostic = crate::error::ErrorScope::named("storageMaintenance")
        .source(error)
        .diagnostic_data();
    assert!(diagnostic["sources"].as_array().unwrap().len() >= 2);
}

#[test]
fn admission_detects_external_revision_without_refreshing_owner() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let store = ManagedJson::create(&path, identity(), sample(), valid).unwrap();
    let old = store.snapshot().unwrap();
    let (_, changed_bytes) = serialize_current(
        &identity(),
        &Settings {
            name: "external".into(),
        },
        valid,
    )
    .unwrap();
    fs::write(&path, changed_bytes).unwrap();
    assert!(matches!(
        store.verified_snapshot(),
        Err(StorageError::Conflict)
    ));
    assert_eq!(store.snapshot().unwrap().revision, old.revision);
    assert!(matches!(
        store.update(&old.revision, |_| Ok(())),
        Err(StorageError::Conflict)
    ));
}

#[cfg(unix)]
#[test]
fn symlinked_target_and_lock_sidecar_are_rejected() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let outside_file = outside.path().join("outside.json");
    fs::write(&outside_file, b"sensitive").unwrap();
    let path = dir.path().join("settings.json");
    symlink(&outside_file, &path).unwrap();
    assert!(matches!(
        read_current::<Settings>(&path, &identity(), valid),
        Err(StorageError::Corrupt(_))
    ));
    assert!(matches!(
        ManagedJson::create(&path, identity(), sample(), valid),
        Err(StorageError::AlreadyExists)
    ));
    assert_eq!(fs::read(&outside_file).unwrap(), b"sensitive");
    fs::remove_file(&path).unwrap();
    let lock = lock_path_for(&path).unwrap();
    fs::remove_file(&lock).unwrap();
    symlink(&outside_file, &lock).unwrap();
    assert!(matches!(
        WriterLease::try_acquire(&path),
        Err(StorageError::InvalidIdentity)
    ));
    assert_eq!(fs::read(&outside_file).unwrap(), b"sensitive");
}

#[test]
fn clones_share_one_owner_lock_and_publish_sequence() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let store = Arc::new(ManagedJson::create(&path, identity(), sample(), valid).unwrap());
    let old = store.snapshot().unwrap();
    let stale = old.revision.clone();
    let left = Arc::clone(&store);
    let right = Arc::clone(&store);
    let first = std::thread::spawn(move || {
        left.update(&old.revision, |candidate| {
            candidate.name = "left".into();
            Ok(())
        })
    });
    let second = std::thread::spawn(move || {
        right.update(&stale, |candidate| {
            candidate.name = "right".into();
            Ok(())
        })
    });
    let a = first.join().unwrap();
    let b = second.join().unwrap();
    assert_eq!(usize::from(a.is_ok()) + usize::from(b.is_ok()), 1);
}

#[test]
fn replaced_temporary_is_neither_published_nor_removed() {
    struct Substitute(std::path::PathBuf);
    impl publication::FaultHook for Substitute {
        fn before_write(&self) -> Result<(), StorageError> {
            let entry = std::fs::read_dir(&self.0)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .find(|path| path.extension().is_some_and(|ext| ext == "tmp"))
                .unwrap();
            std::fs::rename(&entry, self.0.join("moved")).unwrap();
            std::fs::write(&entry, b"replacement").unwrap();
            Ok(())
        }
    }
    for mode in [PublicationMode::CreateNew, PublicationMode::Replace] {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("data");
        if mode == PublicationMode::Replace {
            std::fs::write(&path, b"before").unwrap();
        }
        let lease = WriterLease::try_acquire(&path).unwrap();
        let error = publication::publish_bytes_inner(
            &lease,
            &path,
            b"expected",
            mode,
            Substitute(root.path().to_owned()),
        )
        .unwrap_err();
        assert!(matches!(
            error.root_failure(),
            StorageError::KnownUncommitted(_)
        ));
        assert_eq!(
            std::fs::read(&path).ok(),
            (mode == PublicationMode::Replace).then(|| b"before".to_vec())
        );
        let entry = std::fs::read_dir(root.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|ext| ext == "tmp"))
            .unwrap();
        assert_eq!(std::fs::read(entry).unwrap(), b"replacement");
    }
}
