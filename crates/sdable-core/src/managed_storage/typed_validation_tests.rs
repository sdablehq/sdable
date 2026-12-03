#![cfg(test)]
use super::*;
use crate::error::{ErrorScope, ScopedError};

fn assert_cause(error: StorageError, original: &ScopedError) {
    assert!(matches!(error.root_failure(), StorageError::Validation(_)));
    let input = ErrorInput::source(error);
    assert_eq!(
        input.find_source::<std::io::Error>().unwrap().kind(),
        std::io::ErrorKind::NotFound
    );
    let displayed = input.as_error().to_string();
    assert!(!displayed.is_empty());
    let captured = ErrorScope::named("storageMaintenance").capture(input);
    assert_eq!(captured.code, original.code);
    assert_eq!(captured.error_id(), original.error_id());
}

#[test]
fn sourced_validation_rejects_without_publication_and_reopens_after_retry() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("settings.json");
    let identity = Identity::application("typed-validator", 1);
    let original = ErrorScope::named("projectPreparation")
        .source(fs::read(root.path().join("missing-dependency")).unwrap_err());
    let cause = ErrorInput::from(original.clone());
    let validate = move |value: &u32| {
        if *value == 0 {
            Err(cause.clone())
        } else {
            Ok(())
        }
    };

    let creation = ManagedJson::create_typed(&path, identity.clone(), 0, validate.clone());
    assert_cause(creation.err().unwrap(), &original);
    assert!(!path.exists());

    let owner = ManagedJson::create_typed(&path, identity.clone(), 1, validate.clone()).unwrap();
    let before = owner.verified_snapshot().unwrap();
    let bytes = fs::read(&path).unwrap();
    let failure = owner
        .update(&before.revision, |value| {
            *value = 0;
            Ok(())
        })
        .unwrap_err();
    assert_cause(failure, &original);
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(owner.verified_snapshot().unwrap().revision, before.revision);
    let next = owner
        .update(&before.revision, |value| {
            *value = 2;
            Ok(())
        })
        .unwrap();
    assert_eq!(next.value, 2);
    drop(owner);

    let committed = fs::read(&path).unwrap();
    let cause = ErrorInput::from(original.clone());
    let reject = move |_: &u32| Err(cause.clone());
    let opening = ManagedJson::open_typed(&path, identity.clone(), reject.clone());
    assert_cause(opening.err().unwrap(), &original);
    assert_cause(
        read_current_typed(&path, &identity, reject).unwrap_err(),
        &original,
    );
    assert_eq!(fs::read(&path).unwrap(), committed);

    let reopened = ManagedJson::open_typed(&path, identity, validate).unwrap();
    let restored = reopened.verified_snapshot().unwrap();
    assert_eq!(restored.value, 2);
    assert_eq!(restored.revision, next.revision);
}
