#![cfg(test)]
use super::*;
use tempfile::tempdir;

#[test]
fn setup_guide_completion_is_global_and_round_trips() {
    let directory = tempdir().expect("tempdir");
    let path = directory.path().join("preferences.json");
    let identity = crate::managed_storage::Identity::application("app.preferences", 1);
    let owner = crate::managed_storage::ManagedJson::create(
        &path,
        identity.clone(),
        PreferenceStore::default(),
        PreferenceStore::validate_storage,
    )
    .expect("initialize");
    let mut store = owner.snapshot().unwrap().value;
    assert!(!store.setup_guide().setup_guide_completed);
    let completed = store.set_setup_guide_completed_global(true);
    assert!(completed.setup_guide_completed);
    let current = owner.snapshot().unwrap();
    owner
        .update(&current.revision, |candidate| {
            *candidate = store;
            Ok(())
        })
        .expect("persist");
    drop(owner);
    let reloaded: PreferenceStore =
        crate::managed_storage::read_current(&path, &identity, PreferenceStore::validate_storage)
            .expect("reload")
            .value;
    assert!(reloaded.setup_guide().setup_guide_completed);
}

#[test]
fn legacy_first_guide_facts_require_explicit_conversion() {
    let directory = tempdir().expect("tempdir");
    let path = directory.path().join("preferences.json");
    let legacy = serde_json::json!({
        "firstGuide": {
            "firstGuideCompleted": true,
            "firstGuideSeen": true
        },
        "projects": {
            "legacy-project": {
                "projectId": "legacy-project",
                "firstGuideCompleted": true,
                "firstGuideSeen": true
            }
        }
    });
    fs::write(&path, serde_json::to_string(&legacy).expect("json")).expect("write");
    assert!(matches!(
        crate::managed_storage::ManagedJson::<PreferenceStore>::open(
            &path,
            crate::managed_storage::Identity::application("app.preferences", 1),
            PreferenceStore::validate_storage,
        ),
        Err(crate::managed_storage::StorageError::Legacy)
    ));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        serde_json::to_string(&legacy).unwrap()
    );
}
